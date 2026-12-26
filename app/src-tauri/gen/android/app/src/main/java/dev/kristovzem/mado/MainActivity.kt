package dev.kristovzem.mado

import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.webkit.WebSettings
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AlertDialog
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding
import androidx.webkit.WebViewCompat
import com.google.android.material.dialog.MaterialAlertDialogBuilder

/** La versión para la que Vite compila la interfaz. `webviewMinimo.test.ts` comprueba que coincidan. */
private const val WEBVIEW_MINIMO = 111

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // Iconos claros en las barras del sistema: detrás queda el fondo oscuro del tema.
    val barras = SystemBarStyle.dark(Color.TRANSPARENT)
    enableEdgeToEdge(barras, barras)
    super.onCreate(savedInstanceState)
    apartarDeLasBarras(findViewById(android.R.id.content))
    avisarSiElWebViewEsAntiguo()
  }

  /**
   * Deja la interfaz fuera de la barra de estado (que se queda con los toques), la cámara, los gestos y el teclado.
   * Se hace aquí y no con `env(safe-area-inset-*)` porque el WebView no da esa medida hasta la versión 136.
   */
  private fun apartarDeLasBarras(vista: View) {
    ViewCompat.setOnApplyWindowInsetsListener(vista) { v, margenes ->
      val m = margenes.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime(),
      )
      v.updatePadding(m.left, m.top, m.right, m.bottom)
      WindowInsetsCompat.CONSUMED
    }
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
