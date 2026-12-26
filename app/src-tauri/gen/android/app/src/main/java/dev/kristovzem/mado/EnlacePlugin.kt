package dev.kristovzem.mado

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class AbrirArgs {
  lateinit var direccion: String
}

/** Abre AniList en el navegador y entrega a Rust el enlace `mado://` con el que vuelve. Lo comprueba `enlace.rs`. */
@TauriPlugin
class EnlacePlugin(private val actividad: Activity) : Plugin(actividad) {
  companion object {
    private var canal: Channel? = null
    /** Android puede cerrar Mado mientras se autoriza: el enlace llega entonces antes de que Rust escuche. */
    private var pendiente: String? = null

    @Synchronized
    fun recibir(intent: Intent) {
      if (intent.action != Intent.ACTION_VIEW) return
      pendiente = intent.dataString ?: return
      entregar()
    }

    @Synchronized
    private fun escucharEn(nuevo: Channel) {
      canal = nuevo
      entregar()
    }

    private fun entregar() {
      val destino = canal ?: return
      val enlace = pendiente ?: return
      pendiente = null
      destino.send(JSObject().put("direccion", enlace))
    }
  }

  @Command
  fun escuchar(invoke: Invoke) {
    escucharEn(invoke.parseArgs(EscucharArgs::class.java).canal)
    invoke.resolve()
  }

  @Command
  fun abrir(invoke: Invoke) {
    val direccion = Uri.parse(invoke.parseArgs(AbrirArgs::class.java).direccion)
    try {
      actividad.startActivity(Intent(Intent.ACTION_VIEW, direccion).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject(e.javaClass.simpleName)
    }
  }
}
