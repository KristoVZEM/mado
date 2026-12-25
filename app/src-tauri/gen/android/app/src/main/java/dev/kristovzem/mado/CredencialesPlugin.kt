package dev.kristovzem.mado

import android.app.Activity
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Base64
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import java.security.UnrecoverableKeyException
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@InvokeArg
class PeticionCredencial {
  lateinit var usuario: String
  var valor: String? = null
}

/** El token de AniList y la clave de TMDB, cifrados con una clave que no sale del Keystore. Solo lo llama Rust. */
@TauriPlugin
class CredencialesPlugin(private val actividad: Activity) : Plugin(actividad) {
  private val datos get() = actividad.getSharedPreferences("credenciales", Context.MODE_PRIVATE)

  @Command
  fun guardar(orden: Invoke) = atender(orden) { p ->
    val cifrador = Cipher.getInstance(CIFRADO).apply { init(Cipher.ENCRYPT_MODE, clave() ?: crearClave()) }
    cifrador.updateAAD(p.usuario.toByteArray())
    val cifrado = cifrador.iv + cifrador.doFinal(p.valor!!.toByteArray())
    check(datos.edit().putString(p.usuario, Base64.encodeToString(cifrado, Base64.NO_WRAP)).commit())
    null
  }

  @Command
  fun leer(orden: Invoke) = atender(orden) { p ->
    val guardado = datos.getString(p.usuario, null) ?: return@atender null
    try {
      descifrar(p.usuario, Base64.decode(guardado, Base64.NO_WRAP))
    } catch (e: Exception) {
      if (!esIrrecuperable(e)) throw e
      // Lo cifrado ya no se puede abrir nunca: se olvida, y la interfaz pide conectar otra vez.
      datos.edit().remove(p.usuario).commit()
      null
    }
  }

  @Command
  fun borrar(orden: Invoke) = atender(orden) { p ->
    check(datos.edit().remove(p.usuario).commit())
    null
  }

  private fun descifrar(usuario: String, cifrado: ByteArray): String {
    val clave = clave() ?: throw UnrecoverableKeyException()
    val cifrador = Cipher.getInstance(CIFRADO)
    cifrador.init(Cipher.DECRYPT_MODE, clave, GCMParameterSpec(128, cifrado, 0, LARGO_IV))
    cifrador.updateAAD(usuario.toByteArray())
    return String(cifrador.doFinal(cifrado, LARGO_IV, cifrado.size - LARGO_IV))
  }

  private fun esIrrecuperable(e: Exception) =
    e is AEADBadTagException || e is UnrecoverableKeyException || e is KeyPermanentlyInvalidatedException

  private fun clave(): SecretKey? =
    KeyStore.getInstance(ALMACEN).apply { load(null) }.getKey(ALIAS, null) as SecretKey?

  private fun crearClave(): SecretKey {
    val usos = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
    val detalle = KeyGenParameterSpec.Builder(ALIAS, usos)
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
      .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
      .setKeySize(256)
      .build()
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ALMACEN).apply { init(detalle) }.generateKey()
  }

  /** Responde siempre, y de un fallo solo cuenta su clase: el mensaje podría llevar datos. */
  private fun atender(orden: Invoke, hacer: (PeticionCredencial) -> String?) {
    try {
      val valor = hacer(orden.parseArgs(PeticionCredencial::class.java))
      orden.resolve(JSObject().apply { put("valor", valor) })
    } catch (e: Exception) {
      orden.reject(e.javaClass.simpleName)
    }
  }

  private companion object {
    const val ALMACEN = "AndroidKeyStore"
    const val ALIAS = "mado-credenciales"
    const val CIFRADO = "AES/GCM/NoPadding"
    const val LARGO_IV = 12
  }
}
