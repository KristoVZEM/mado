package dev.kristovzem.mado

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.os.Build
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import kotlin.concurrent.thread

@InvokeArg
class InstalarArgs {
  lateinit var apk: String
}

/**
 * Pasa a Android un APK que Rust ya comprobó. Android pregunta antes de instalar, exige que lo firme la misma clave que la app
 * instalada y, al terminar, la cierra. Solo lo llama Rust.
 */
@TauriPlugin
class InstaladorPlugin(private val actividad: Activity) : Plugin(actividad) {
  private var enCurso: Instalacion? = null

  @Command
  fun instalar(orden: Invoke) {
    thread(name = "instalador") {
      try {
        val apk = File(orden.parseArgs(InstalarArgs::class.java).apk)
        val instalador = actividad.packageManager.packageInstaller
        // Un intento anterior que se quedó sin respuesta.
        enCurso?.terminar(false)
        instalador.mySessions.forEach { runCatching { instalador.abandonSession(it.sessionId) } }

        val datos = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        datos.setAppPackageName(actividad.packageName)
        datos.setSize(apk.length())
        val id = instalador.createSession(datos)
        instalador.openSession(id).use { sesion ->
          sesion.openWrite("mado", 0, apk.length()).use { salida ->
            apk.inputStream().use { it.copyTo(salida) }
            sesion.fsync(salida)
          }
          sesion.commit(Instalacion(orden, id).also { enCurso = it }.avisos().intentSender)
        }
      } catch (e: Exception) {
        orden.reject(e.javaClass.simpleName)
      }
    }
  }

  /** Escucha lo que dice Android de una instalación y contesta una sola vez. */
  private inner class Instalacion(private val orden: Invoke, private val id: Int) : BroadcastReceiver() {
    private val accion = "${actividad.packageName}.INSTALACION"
    private var contestada = false

    fun avisos(): PendingIntent {
      ContextCompat.registerReceiver(actividad, this, IntentFilter(accion), ContextCompat.RECEIVER_NOT_EXPORTED)
      // Mutable: Android añade el resultado al intent.
      val mutable = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
      val aviso = Intent(accion).setPackage(actividad.packageName)
      return PendingIntent.getBroadcast(actividad, id, aviso, PendingIntent.FLAG_UPDATE_CURRENT or mutable)
    }

    override fun onReceive(contexto: Context, aviso: Intent) {
      if (aviso.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1) != id) return
      when (val estado = aviso.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
        PackageInstaller.STATUS_PENDING_USER_ACTION -> preguntar(aviso)
        PackageInstaller.STATUS_SUCCESS -> terminar(true)
        PackageInstaller.STATUS_FAILURE_ABORTED -> terminar(false)
        else -> contestar { orden.reject("estado $estado") }
      }
    }

    private fun preguntar(aviso: Intent) {
      try {
        actividad.startActivity(IntentCompat.getParcelableExtra(aviso, Intent.EXTRA_INTENT, Intent::class.java)!!)
      } catch (e: Exception) {
        contestar { orden.reject(e.javaClass.simpleName) }
      }
    }

    fun terminar(instalada: Boolean) = contestar { orden.resolve(JSObject().apply { put("instalada", instalada) }) }

    @Synchronized
    private fun contestar(respuesta: () -> Unit) {
      if (contestada) return
      contestada = true
      runCatching { actividad.unregisterReceiver(this) }
      respuesta()
    }
  }
}
