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
import androidx.core.view.doOnNextLayout
import androidx.core.view.updateLayoutParams
import androidx.webkit.WebViewCompat
import com.google.android.material.dialog.MaterialAlertDialogBuilder
import kotlin.math.roundToInt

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
  private var barras = Insets.NONE
  private var teclado = 0
  private var densidad = 0
  private var letra = 1f
  /** Un píxel de margen de más, solo mientras el WebView se vuelve a medir. */
  private var remedir = 0

  /** Lo que tapan la barra de estado y la de navegación, en píxeles de la página. La interfaz pinta por debajo y deja ese hueco. */
  data class Bordes(val arriba: Float, val abajo: Float, val teclado: Boolean)

  val bordes: Bordes
    get() {
      val escala = resources.displayMetrics.density
      val b = if (isInPictureInPictureMode) Insets.NONE else barras
      return Bordes(b.top / escala, if (teclado > 0) 0f else b.bottom / escala, teclado > 0)
    }

  override fun onCreate(savedInstanceState: Bundle?) {
    // Iconos claros al abrir, sobre el fondo oscuro; después los elige la interfaz (`iconosOscuros`).
    val estilo = SystemBarStyle.dark(Color.TRANSPARENT)
    enableEdgeToEdge(estilo, estilo)
    jugador = Jugador(this)
    actual = this
    densidad = resources.configuration.densityDpi
    letra = resources.configuration.fontScale
    super.onCreate(savedInstanceState)
    // Si Android recrea la actividad, repite el enlace con el que se abrió la primera vez.
    if (savedInstanceState == null) EnlacePlugin.recibir(intent)
    volumeControlStream = AudioManager.STREAM_MUSIC
    escucharMargenes()
    avisarSiElWebViewEsAntiguo()
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    EnlacePlugin.recibir(intent)
  }

  override fun onWebViewCreate(webView: WebView) {
    interfaz = webView
    webView.post(::colocarInterfaz)
  }

  /**
   * Los lados y el teclado se dejan fuera de la interfaz con márgenes. Arriba y abajo la página llega hasta el borde y recibe
   * las medidas (`Bordes`), porque el WebView no las da con `env(safe-area-inset-*)` hasta la versión 136. El vídeo, que va
   * debajo, ocupa siempre toda la pantalla.
   */
  private fun escucharMargenes() {
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content)) { _, m ->
      barras = m.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      teclado = m.getInsets(WindowInsetsCompat.Type.ime()).bottom
      colocarInterfaz()
      WindowInsetsCompat.CONSUMED
    }
  }

  private fun colocarInterfaz() {
    val pagina = interfaz ?: return
    val lados = if (isInPictureInPictureMode) Insets.NONE else barras
    pagina.updateLayoutParams<MarginLayoutParams> { setMargins(lados.left, 0, lados.right + remedir, teclado) }
    val b = bordes
    val detalle = "{arriba:${b.arriba},abajo:${b.abajo},teclado:${b.teclado}}"
    pagina.evaluateJavascript("window.dispatchEvent(new CustomEvent('mado:bordes',{detail:$detalle}))", null)
  }

  /**
   * El tamaño de letra y el de pantalla del sistema no recrean la actividad (`configChanges`): los plugins de Tauri se quedarían
   * con la anterior y Atrás cerraría la app. A cambio, hay que dárselos aquí al WebView.
   */
  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    val pagina = interfaz ?: return
    if (newConfig.fontScale != letra) {
      letra = newConfig.fontScale
      pagina.settings.textZoom = (letra * 100).roundToInt()
    }
    if (newConfig.densityDpi != densidad) {
      densidad = newConfig.densityDpi
      // Toma la densidad nueva, pero la página conserva el ancho de antes hasta que el WebView cambia de tamaño.
      remedir = 1
      colocarInterfaz()
      pagina.doOnNextLayout {
        remedir = 0
        it.post(::colocarInterfaz)
      }
    }
  }

  /** Iconos oscuros en las barras del sistema cuando detrás hay un fondo claro. */
  fun iconosOscuros(oscuros: Boolean) {
    val control = WindowCompat.getInsetsController(window, window.decorView)
    control.isAppearanceLightStatusBars = oscuros
    control.isAppearanceLightNavigationBars = oscuros
  }

  /** El Reproductor: sin barras del sistema (vuelven un momento al deslizar desde el borde) y, en un móvil, en horizontal. */
  fun pantallaDeVideo(activa: Boolean) {
    val control = WindowCompat.getInsetsController(window, window.decorView)
    control.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    if (activa) control.hide(WindowInsetsCompat.Type.systemBars()) else control.show(WindowInsetsCompat.Type.systemBars())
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
