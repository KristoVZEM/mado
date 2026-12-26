package dev.kristovzem.mado

import android.app.PictureInPictureParams
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Rect
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Rational
import android.view.Gravity
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.MediaSession
import androidx.media3.ui.AspectRatioFrameLayout

/** Cada cuánto se avisa de la posición mientras se reproduce. */
private const val PULSO_MS = 250L

/** Android no admite ventanas flotantes más alargadas que 2,39:1. */
private const val PROPORCION_MAXIMA = 2.35f

/** Fallos que significan «este móvil no puede con este vídeo»: otro servidor no lo arregla. */
@OptIn(UnstableApi::class)
private val SIN_DECODIFICADOR = setOf(
  PlaybackException.ERROR_CODE_DECODER_INIT_FAILED,
  PlaybackException.ERROR_CODE_DECODER_QUERY_FAILED,
  PlaybackException.ERROR_CODE_DECODING_FORMAT_EXCEEDS_CAPABILITIES,
  PlaybackException.ERROR_CODE_DECODING_FORMAT_UNSUPPORTED,
)

/**
 * Media3 con el contrato de mpv: mismas propiedades y mismos avisos (`reglas_video.rs`). Pinta debajo de la interfaz, que en
 * el Reproductor es transparente. Uno por actividad y siempre desde el hilo principal.
 */
@OptIn(UnstableApi::class)
class Jugador(private val actividad: MainActivity) {
  private val principal = Handler(Looper.getMainLooper())
  private val marco = AspectRatioFrameLayout(actividad)
  private val fondo = FrameLayout(actividad)
  private var exo: ExoPlayer? = null
  private var sesion: MediaSession? = null

  /** Hay un vídeo cargado. */
  private var cargado = false
  private var aLaVista = true
  private var saltando = false
  private var terminado = false
  /** Android le quitó el decodificador con la app escondida: se recupera al volver. */
  private var reponer = false

  private var silencio = false
  private var ritmo = 1f
  private var proporcion = true
  private var recorte = false

  private val pulso = object : Runnable {
    override fun run() {
      avisarPosicion()
      principal.postDelayed(this, PULSO_MS)
    }
  }

  init {
    fondo.setBackgroundColor(Color.BLACK)
    fondo.visibility = View.GONE
    fondo.addView(marco, FrameLayout.LayoutParams(-1, -1, Gravity.CENTER))
    marco.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> actualizarFlotante() }
  }

  private fun preparar(): ExoPlayer {
    exo?.let { return it }
    val audio = AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build()
    // Con foco de audio (una llamada lo pausa) y pausa al desconectar los auriculares.
    val e = ExoPlayer.Builder(actividad).setAudioAttributes(audio, true).setHandleAudioBecomingNoisy(true).build()
    e.addListener(Avisos(e))
    e.setPlaybackSpeed(ritmo)
    e.volume = if (silencio) 0f else 1f
    val superficie = SurfaceView(actividad)
    marco.addView(superficie, FrameLayout.LayoutParams(-1, -1))
    e.setVideoSurfaceView(superficie)
    // Debajo de todo: el WebView se añade a este mismo contenedor.
    actividad.findViewById<ViewGroup>(android.R.id.content).addView(fondo, 0, FrameLayout.LayoutParams(-1, -1))
    // Los botones de los auriculares y los de la ventana flotante. Sin datos del vídeo: otras apps pueden leerlos.
    sesion = MediaSession.Builder(actividad, e).build()
    exo = e
    return e
  }

  fun cargar(a: CargarArgs) {
    val e = preparar()
    val red = DefaultHttpDataSource.Factory().setUserAgent(a.userAgent).setDefaultRequestProperties(a.cabeceras)
    val item = MediaItem.Builder().setUri(a.url)
    if (a.hls) item.setMimeType(MimeTypes.APPLICATION_M3U8)
    saltando = false
    reponer = false
    cargado = true
    fondo.visibility = View.VISIBLE
    e.setMediaSource(DefaultMediaSourceFactory(red).createMediaSource(item.build()), (a.inicio * 1000).toLong())
    e.prepare()
    actualizarFlotante()
  }

  fun pausar(si: Boolean) {
    val e = exo ?: return
    // La app se escondió mientras se resolvía el episodio: que no empiece a sonar sin pantalla.
    if (!si && !aLaVista) return VideoPlugin.avisar("pause", true)
    // Otra app tiene el sonido: hay que volver a pedirlo.
    if (!si && e.playWhenReady && e.playbackSuppressionReason != Player.PLAYBACK_SUPPRESSION_REASON_NONE) e.pause()
    e.playWhenReady = !si
  }

  fun silenciar(si: Boolean) {
    silencio = si
    exo?.volume = if (si) 0f else 1f
    VideoPlugin.avisar("mute", si)
  }

  fun velocidad(v: Float) {
    ritmo = v
    exo?.setPlaybackSpeed(v)
  }

  fun encajar(proporcion: Boolean = this.proporcion, recorte: Boolean = this.recorte) {
    this.proporcion = proporcion
    this.recorte = recorte
    marco.resizeMode = when {
      !proporcion -> AspectRatioFrameLayout.RESIZE_MODE_FILL
      recorte -> AspectRatioFrameLayout.RESIZE_MODE_ZOOM
      else -> AspectRatioFrameLayout.RESIZE_MODE_FIT
    }
  }

  fun saltar(segundos: Double, relativo: Boolean) {
    val e = exo ?: return
    if (!cargado) return
    val destino = (segundos * 1000).toLong() + if (relativo) e.currentPosition else 0
    val fin = if (e.duration == C.TIME_UNSET) Long.MAX_VALUE else e.duration
    saltando = true
    VideoPlugin.avisar("seeking", true)
    e.seekTo(destino.coerceIn(0, fin))
    avisarPosicion()
  }

  fun detener() {
    cargado = false
    principal.removeCallbacks(pulso)
    exo?.stop()
    exo?.clearMediaItems()
    fondo.visibility = View.GONE
    actualizarFlotante()
  }

  fun cerrar() {
    detener()
    sesion?.release()
    sesion = null
    exo?.release()
    exo = null
    marco.removeAllViews()
    (fondo.parent as? ViewGroup)?.removeView(fondo)
  }

  fun alMostrar() {
    aLaVista = true
    if (reponer) {
      reponer = false
      exo?.prepare()
    }
  }

  /** Bloqueo, cambio de app sin ventana flotante o cierre de esta. La ventana flotante no pasa por aquí. */
  fun alEsconder() {
    aLaVista = false
    exo?.pause()
  }

  private fun avisarPosicion() {
    val e = exo ?: return
    if (!cargado) return
    VideoPlugin.avisar("time-pos", e.currentPosition / 1000.0)
    VideoPlugin.avisar("demuxer-cache-time", e.bufferedPosition / 1000.0)
  }

  private fun fallar(motivo: String, detalle: String) {
    exo?.stop()
    VideoPlugin.terminar(motivo, detalle)
  }

  private inner class Avisos(private val e: ExoPlayer) : Player.Listener {
    override fun onPlaybackStateChanged(estado: Int) {
      if (!cargado) return
      if (saltando && (estado == Player.STATE_READY || estado == Player.STATE_ENDED)) {
        saltando = false
        VideoPlugin.avisar("seeking", false)
      }
      if (estado == Player.STATE_READY && e.duration != C.TIME_UNSET) VideoPlugin.avisar("duration", e.duration / 1000.0)
      VideoPlugin.avisar("paused-for-cache", estado == Player.STATE_BUFFERING)
      if (terminado != (estado == Player.STATE_ENDED)) {
        terminado = !terminado
        avisarPosicion()
        VideoPlugin.avisar("eof-reached", terminado)
        // Como mpv al llegar al final. Sin esto, salir con Inicio dejaría flotando el último fotograma.
        if (terminado) e.pause()
      }
    }

    override fun onPlayWhenReadyChanged(reproducir: Boolean, motivo: Int) = pausaCambiada()

    override fun onPlaybackSuppressionReasonChanged(motivo: Int) = pausaCambiada()

    private fun pausaCambiada() {
      avisarPosicion()
      VideoPlugin.avisar("pause", !e.playWhenReady || e.playbackSuppressionReason != Player.PLAYBACK_SUPPRESSION_REASON_NONE)
      actualizarFlotante()
    }

    override fun onIsPlayingChanged(suena: Boolean) {
      fondo.keepScreenOn = suena
      principal.removeCallbacks(pulso)
      if (suena) principal.post(pulso)
    }

    override fun onPlaybackParametersChanged(p: PlaybackParameters) = VideoPlugin.avisar("speed", p.speed)

    override fun onVideoSizeChanged(v: VideoSize) {
      if (v.height > 0) marco.setAspectRatio(v.width * v.pixelWidthHeightRatio / v.height)
      actualizarFlotante()
    }

    /** Si no puede con el vídeo, Media3 no falla: reproduce solo el sonido. */
    override fun onTracksChanged(pistas: Tracks) {
      if (pistas.containsType(C.TRACK_TYPE_VIDEO) && !pistas.isTypeSupported(C.TRACK_TYPE_VIDEO, true)) {
        fallar("formato", "sin decodificador")
      }
    }

    override fun onPlayerError(fallo: PlaybackException) {
      if (fallo.errorCode == PlaybackException.ERROR_CODE_DECODING_RESOURCES_RECLAIMED) {
        if (aLaVista) e.prepare() else reponer = true
        return
      }
      val http = (fallo.cause as? HttpDataSource.InvalidResponseCodeException)?.responseCode
      val detalle = fallo.errorCodeName + if (http == null) "" else " ($http)"
      fallar(if (fallo.errorCode in SIN_DECODIFICADOR) "formato" else "error", detalle)
    }
  }

  // --- Ventana flotante ---

  private val hayFlotante = actividad.packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)

  private fun debeFlotar() = cargado && !terminado && exo?.playWhenReady == true

  private fun parametros(): PictureInPictureParams {
    val video = exo?.videoSize ?: VideoSize.UNKNOWN
    val forma = if (video.height > 0) video.width * video.pixelWidthHeightRatio / video.height else 16f / 9
    val p = PictureInPictureParams.Builder()
      .setAspectRatio(Rational((forma.coerceIn(1 / PROPORCION_MAXIMA, PROPORCION_MAXIMA) * 1000).toInt(), 1000))
    val zona = Rect()
    if (marco.getGlobalVisibleRect(zona)) p.setSourceRectHint(zona)
    if (Build.VERSION.SDK_INT >= 31) p.setAutoEnterEnabled(debeFlotar())
    return p.build()
  }

  private fun actualizarFlotante() {
    if (hayFlotante && !actividad.isDestroyed) actividad.setPictureInPictureParams(parametros())
  }

  /** Android 10 y 11 no entran solos. Lanza `IllegalStateException` si la actividad ya se está parando. */
  fun flotarAlSalir() {
    if (!hayFlotante || Build.VERSION.SDK_INT >= 31 || !debeFlotar()) return
    try {
      actividad.enterPictureInPictureMode(parametros())
    } catch (_: IllegalStateException) {
      // Sin ventana flotante: `alEsconder` pausa.
    }
  }
}
