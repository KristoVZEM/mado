package dev.kristovzem.mado

import android.graphics.Color
import android.os.Bundle
import android.view.View
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // Iconos claros en las barras del sistema: detrás queda el fondo oscuro del tema.
    val barras = SystemBarStyle.dark(Color.TRANSPARENT)
    enableEdgeToEdge(barras, barras)
    super.onCreate(savedInstanceState)
    apartarDeLasBarras(findViewById(android.R.id.content))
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
}
