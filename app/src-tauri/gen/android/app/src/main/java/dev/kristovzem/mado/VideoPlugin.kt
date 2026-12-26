package dev.kristovzem.mado

import android.app.Activity
import android.os.Handler
import android.os.Looper
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class EscucharArgs {
  lateinit var canal: Channel
}

@InvokeArg
class PantallaArgs {
  var activa: Boolean = false
}

@InvokeArg
class IconosArgs {
  var oscuros: Boolean = false
}

@InvokeArg
class CargarArgs {
  lateinit var url: String
  lateinit var userAgent: String
  var cabeceras: Map<String, String> = emptyMap()
  var inicio: Double = 0.0
  var hls: Boolean = false
}

@InvokeArg
class FijarArgs {
  lateinit var propiedad: String
  var activo: Boolean = false
  var numero: Double = 0.0
}

@InvokeArg
class SaltarArgs {
  var segundos: Double = 0.0
  var relativo: Boolean = false
}

@InvokeArg
class CapturarArgs {
  lateinit var url: String
  lateinit var dominio: String
  lateinit var archivo: String
  var plazoMs: Long = 20_000
}

/**
 * Las órdenes de `video/mod.rs`, que ya las validó, y los eventos de vuelta. Solo lo llama Rust: la interfaz no tiene permiso.
 * El reproductor es de la actividad y no de aquí: Tauri crea este complemento una vez, y Android puede recrear la actividad.
 */
@TauriPlugin
class VideoPlugin(activity: Activity) : Plugin(activity) {
  companion object {
    @Volatile private var canal: Channel? = null

    fun avisar(nombre: String, valor: Any?) {
      canal?.send(JSObject().put("tipo", "propiedad").put("nombre", nombre).put("valor", valor))
    }

    /** `detalle` va al registro: solo códigos, nunca una URL. */
    fun terminar(motivo: String, detalle: String) {
      canal?.send(JSObject().put("tipo", "fin").put("motivo", motivo).put("detalle", detalle))
    }
  }

  private val principal = Handler(Looper.getMainLooper())

  /** Media3 y las vistas solo se tocan desde el hilo principal. El fallo lleva el nombre de la excepción, no su texto. */
  private fun enPrincipal(invoke: Invoke, accion: (MainActivity) -> Unit) {
    principal.post {
      val actividad = MainActivity.actual ?: return@post invoke.reject("sin ventana")
      try {
        accion(actividad)
      } catch (e: Exception) {
        invoke.reject(e.javaClass.simpleName)
      }
    }
  }

  @Command
  fun escuchar(invoke: Invoke) {
    canal = invoke.parseArgs(EscucharArgs::class.java).canal
    invoke.resolve()
  }

  @Command
  fun pantalla(invoke: Invoke) {
    val a = invoke.parseArgs(PantallaArgs::class.java)
    enPrincipal(invoke) { it.pantallaDeVideo(a.activa); invoke.resolve() }
  }

  @Command
  fun iconos(invoke: Invoke) {
    val a = invoke.parseArgs(IconosArgs::class.java)
    enPrincipal(invoke) { it.iconosOscuros(a.oscuros); invoke.resolve() }
  }

  /** Las medidas de ahora. Los cambios llegan solos a la página, con el evento `mado:bordes`. */
  @Command
  fun bordes(invoke: Invoke) = enPrincipal(invoke) {
    val b = it.bordes
    invoke.resolve(JSObject().put("arriba", b.arriba).put("abajo", b.abajo).put("teclado", b.teclado))
  }

  @Command
  fun cargar(invoke: Invoke) {
    val a = invoke.parseArgs(CargarArgs::class.java)
    enPrincipal(invoke) { it.jugador.cargar(a); invoke.resolve() }
  }

  @Command
  fun fijar(invoke: Invoke) {
    val a = invoke.parseArgs(FijarArgs::class.java)
    enPrincipal(invoke) {
      when (a.propiedad) {
        "pause" -> it.jugador.pausar(a.activo)
        "mute" -> it.jugador.silenciar(a.activo)
        "speed" -> it.jugador.velocidad(a.numero.toFloat())
        "keepaspect" -> it.jugador.encajar(proporcion = a.activo)
        "panscan" -> it.jugador.encajar(recorte = a.numero > 0)
      }
      invoke.resolve()
    }
  }

  @Command
  fun saltar(invoke: Invoke) {
    val a = invoke.parseArgs(SaltarArgs::class.java)
    enPrincipal(invoke) { it.jugador.saltar(a.segundos, a.relativo); invoke.resolve() }
  }

  @Command
  fun detener(invoke: Invoke) = enPrincipal(invoke) { it.jugador.detener(); invoke.resolve() }

  @Command
  fun cerrar(invoke: Invoke) = enPrincipal(invoke) { it.jugador.cerrar(); invoke.resolve() }

  @Command
  fun capturar(invoke: Invoke) {
    val a = invoke.parseArgs(CapturarArgs::class.java)
    enPrincipal(invoke) {
      Capturador(it, a) { url -> if (url == null) invoke.reject("sin captura") else invoke.resolve(JSObject().put("url", url)) }
    }
  }
}
