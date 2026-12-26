package dev.kristovzem.mado

import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.Color
import android.media.AudioManager
import android.net.Uri
import android.os.Bundle
import android.view.ViewGroup.MarginLayoutParams
import android.webkit.WebSettings
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AlertDialog
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.core.view.updateLayoutParams
import androidx.webkit.WebViewCompat
import com.google.android.material.dialog.MaterialAlertDialogBuilder

/** La versión para la que Vite compila la interfaz. `webviewMinimo.test.ts` comprueba que coincidan. */
private const val WEBVIEW_MINIMO = 111

/** Desde este ancho (en dp) es una tablet, y el vídeo sigue la orientación que elija el usuario. */
private const val ANCHO_TABLET = 600

class MainActivity : TauriActivity() {
  companion object {
    /** La actividad en marcha, para las órdenes que llegan de Rust. */
    var actual: MainActivity? = null
      private set
  }

  lateinit var jugador: Jugador
    private set
  private var interfaz: WebView? = null
  private var margenes = Insets.NONE

  override fun onCreate(savedInstanceState: Bundle?) {
    // Iconos claros en las barras del sistema: detrás queda el fondo oscuro del tema.
    val barras = SystemBarStyle.dark(Color.TRANSPARENT)
    enableEdgeToEdge(barras, barras)
    jugador = Jugador(this)
    actual = this
    super.onCreate(savedInstanceState)
    volumeControlStream = AudioManager.STREAM_MUSIC
    escucharMargenes()
    avisarSiElWebViewEsAntiguo()
  }

  override fun onWebViewCreate(webView: WebView) {
    interfaz = webView
    webView.post(::colocarInterfaz)
  }

  /**
   * Deja la interfaz fuera de la barra de estado (que se queda con los toques), la cámara, los gestos y el teclado. El vídeo,
   * que va debajo, ocupa toda la pantalla.
   * Se hace aquí y no con `env(safe-area-inset-*)` porque el WebView no da esa medida hasta la versión 136.
   */
  private fun escucharMargenes() {
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content)) { _, m ->
      margenes = m.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime(),
      )
      colocarInterfaz()
      WindowInsetsCompat.CONSUMED
    }
  }

  private fun colocarInterfaz() {
    val m = if (isInPictureInPictureMode) Insets.NONE else margenes
    interfaz?.updateLayoutParams<MarginLayoutParams> { setMargins(m.left, m.top, m.right, m.bottom) }
  }

  /** El Reproductor: sin barras del sistema (vuelven un momento al deslizar desde el borde) y, en un móvil, en horizontal. */
  fun pantallaDeVideo(activa: Boolean) {
    val barras = WindowCompat.getInsetsController(window, window.decorView)
    barras.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    if (activa) barras.hide(WindowInsetsCompat.Type.systemBars()) else barras.show(WindowInsetsCompat.Type.systemBars())
    val movil = resources.configuration.smallestScreenWidthDp < ANCHO_TABLET
    requestedOrientation =
      if (activa && movil) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
  }

  override fun onStart() {
    super.onStart()
    jugador.alMostrar()
  }

  override fun onUserLeaveHint() {
    super.onUserLeaveHint()
    jugador.flotarAlSalir()
  }

  /** wry para el WebView en cada pausa, pero en la ventana flotante la app sigue a la vista. */
  override fun onPause() {
    super.onPause()
    if (isInPictureInPictureMode) interfaz?.onResume()
  }

  override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: Configuration) {
    super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
    if (isInPictureInPictureMode) interfaz?.onResume()
    colocarInterfaz()
    VideoPlugin.avisar("flotante", isInPictureInPictureMode)
  }

  override fun onStop() {
    jugador.alEsconder()
    super.onStop()
  }

  override fun onDestroy() {
    jugador.cerrar()
    if (actual === this) actual = null
    super.onDestroy()
  }

  /** Con un WebView anterior la página no llega a cargar: sin este aviso solo se vería una pantalla vacía. */
  private fun avisarSiElWebViewEsAntiguo() {
    // La versión del motor, no la del paquete: hay fabricantes que numeran su WebView de otra forma.
    val motor = Regex("""Chrome/(\d+)""").find(WebSettings.getDefaultUserAgent(this))
    val version = motor?.groupValues?.get(1)?.toIntOrNull() ?: return
    if (version >= WEBVIEW_MINIMO) return
    val aviso = MaterialAlertDialogBuilder(this)
      .setTitle(R.string.webview_titulo)
      .setMessage(getString(R.string.webview_texto, WEBVIEW_MINIMO, version))
      .setPositiveButton(R.string.webview_actualizar, null)
      .setNegativeButton(R.string.webview_cerrar) { _, _ -> finish() }
      .setCancelable(false)
      .show()
    // Aparte, para que el aviso siga ahí al volver de la tienda sin haber actualizado.
    aviso.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener { abrirTienda() }
  }

  private fun abrirTienda() {
    val paquete = WebViewCompat.getCurrentWebViewPackage(this)?.packageName ?: "com.google.android.webview"
    for (direccion in listOf("market://details?id=$paquete", "https://play.google.com/store/apps/details?id=$paquete")) {
      try {
        startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(direccion)))
        return
      } catch (_: ActivityNotFoundException) {
        // Sin tienda se prueba con el navegador; sin navegador no hay nada que abrir.
      }
    }
  }
}
