package dev.kristovzem.mado

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.io.FileNotFoundException
import kotlin.concurrent.thread

@InvokeArg
class ElegirArgs {
  /** Carpeta privada donde dejar lo elegido. La crea y la vacía Rust. */
  lateinit var carpeta: String
  /** Bytes que se copian de cada archivo como mucho. */
  var tope: Long = Long.MAX_VALUE
}

@InvokeArg
class GuardarArgs {
  lateinit var origen: String
  lateinit var nombre: String
}

/**
 * Los selectores de archivos del sistema. Android da permiso para un archivo y no una ruta: lo elegido se copia a la carpeta
 * privada que dice Rust, y lo que se guarda sale de ella. No necesita permiso de almacenamiento. Solo lo llama Rust.
 */
@TauriPlugin
class ArchivosPlugin(private val actividad: Activity) : Plugin(actividad) {
  private val contenido get() = actividad.contentResolver

  @Command
  fun elegirCopia(orden: Invoke) = lanzar(orden, abrir(varios = false), "copiaElegida")

  @ActivityCallback
  fun copiaElegida(orden: Invoke, resultado: ActivityResult) = atender(orden, resultado) { datos ->
    val uri = datos.data ?: throw FileNotFoundException()
    // Antes de copiar: quien se equivoque y elija un vídeo no espera a que se copie entero.
    if (!esSqlite(uri)) return@atender respuesta("ajeno")
    copiar(uri, File(orden.parseArgs(ElegirArgs::class.java).carpeta, "copia.db"), Long.MAX_VALUE)
    respuesta("listo", nombreDe(uri))
  }

  @Command
  fun elegirUkiku(orden: Invoke) = lanzar(orden, abrir(varios = true), "ukikuElegida")

  @ActivityCallback
  fun ukikuElegida(orden: Invoke, resultado: ActivityResult) = atender(orden, resultado) { datos ->
    val a = orden.parseArgs(ElegirArgs::class.java)
    val elegidos = datos.clipData?.let { c -> (0 until c.itemCount).map { c.getItemAt(it).uri } } ?: listOfNotNull(datos.data)
    var copiados = 0
    for (uri in elegidos) {
      val nombre = nombreDe(uri)?.let { DE_UKIKU.matchEntire(it) }?.groupValues?.get(1) ?: continue
      copiar(uri, File(a.carpeta, nombre), a.tope)
      copiados++
    }
    respuesta(if (copiados > 0) "listo" else "ajeno")
  }

  @Command
  fun guardar(orden: Invoke) {
    val a = orden.parseArgs(GuardarArgs::class.java)
    // Con un tipo más concreto, algunos selectores añaden su propia extensión al nombre.
    val pedir = Intent(Intent.ACTION_CREATE_DOCUMENT).setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, a.nombre)
    lanzar(orden, pedir, "destinoElegido")
  }

  @ActivityCallback
  fun destinoElegido(orden: Invoke, resultado: ActivityResult) = atender(orden, resultado) { datos ->
    val destino = datos.data ?: throw FileNotFoundException()
    try {
      val salida = contenido.openOutputStream(destino, "wt") ?: throw FileNotFoundException()
      salida.use { s -> File(orden.parseArgs(GuardarArgs::class.java).origen).inputStream().use { it.copyTo(s) } }
    } catch (e: Exception) {
      // Una copia a medias es peor que ninguna.
      runCatching { DocumentsContract.deleteDocument(contenido, destino) }
      throw e
    }
    respuesta("listo", nombreDe(destino))
  }

  private fun abrir(varios: Boolean) =
    Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, varios)

  private fun lanzar(orden: Invoke, pedir: Intent, alVolver: String) {
    try {
      startActivityForResult(orden, pedir.addCategory(Intent.CATEGORY_OPENABLE), alVolver)
    } catch (e: Exception) {
      orden.reject(e.javaClass.simpleName)
    }
  }

  /** Copia fuera del hilo de la interfaz y responde siempre. De un fallo solo cuenta su clase: el mensaje puede llevar rutas. */
  private fun atender(orden: Invoke, resultado: ActivityResult, hacer: (Intent) -> JSObject) {
    val datos = resultado.data
    if (resultado.resultCode != Activity.RESULT_OK || datos == null) return orden.resolve(respuesta("cancelado"))
    thread(name = "archivos") {
      try {
        orden.resolve(hacer(datos))
      } catch (e: Exception) {
        orden.reject(e.javaClass.simpleName)
      }
    }
  }

  private fun respuesta(estado: String, nombre: String? = null) = JSObject().apply {
    put("estado", estado)
    put("nombre", nombre)
  }

  private fun copiar(uri: Uri, destino: File, tope: Long) {
    val entrada = contenido.openInputStream(uri) ?: throw FileNotFoundException()
    entrada.use { e ->
      destino.outputStream().use { s ->
        val trozo = ByteArray(64 * 1024)
        var quedan = tope
        while (quedan > 0) {
          val n = e.read(trozo, 0, minOf(trozo.size.toLong(), quedan).toInt())
          if (n < 0) break
          s.write(trozo, 0, n)
          quedan -= n
        }
      }
    }
  }

  private fun esSqlite(uri: Uri): Boolean {
    val cabecera = ByteArray(CABECERA_SQLITE.size)
    val entrada = contenido.openInputStream(uri) ?: throw FileNotFoundException()
    entrada.use {
      var leidos = 0
      while (leidos < cabecera.size) {
        val n = it.read(cabecera, leidos, cabecera.size - leidos)
        if (n < 0) return false
        leidos += n
      }
    }
    return cabecera.contentEquals(CABECERA_SQLITE)
  }

  private fun nombreDe(uri: Uri): String? =
    contenido.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
      if (it.moveToFirst()) it.getString(0) else null
    }

  private companion object {
    val CABECERA_SQLITE = "SQLite format 3\u0000".toByteArray()

    /** Al bajarlos o compartirlos, los archivos de Ukiku pueden ganar un « (1)» o una extensión que no tenían. */
    val DE_UKIKU = Regex("""(history|following|favs)(?: ?\(\d+\))?(?:\.(?:txt|json|bin))?""")
  }
}
