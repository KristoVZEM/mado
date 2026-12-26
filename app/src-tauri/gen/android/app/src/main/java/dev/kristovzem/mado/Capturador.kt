package dev.kristovzem.mado

import android.annotation.SuppressLint
import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient

/**
 * Abre la página de un servidor en un WebView sin ventana y se queda con la dirección del vídeo que pide, sin descargarlo.
 * Las reglas las pone `resolver.rs`, que vuelve a comprobar el resultado. No sale del dominio, no recibe nada de Mado y los
 * certificados no válidos se rechazan (es lo que hace `WebViewClient` si no se le dice otra cosa).
 */
@SuppressLint("SetJavaScriptEnabled")
class Capturador(contexto: Context, private val a: CapturarArgs, private val alTerminar: (String?) -> Unit) {
  private val principal = Handler(Looper.getMainLooper())
  private val web = WebView(contexto)
  private var hecho = false

  init {
    web.settings.apply {
      javaScriptEnabled = true
      mediaPlaybackRequiresUserGesture = false
      allowFileAccess = false
      allowContentAccess = false
    }
    CookieManager.getInstance().setAcceptThirdPartyCookies(web, false)
    web.webViewClient = object : WebViewClient() {
      override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest) = !esDelServidor(r.url)

      // En otro hilo. También corta aquí la página principal: un formulario no pasa por `shouldOverrideUrlLoading`.
      override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest): WebResourceResponse? {
        val delServidor = esDelServidor(r.url)
        if (delServidor && r.url.lastPathSegment == a.archivo) {
          terminar(r.url.toString())
          return vacia()
        }
        return if (r.isForMainFrame && !delServidor) vacia() else null
      }
    }
    web.layout(0, 0, 1280, 720) // sin tamaño, el reproductor de la página no arranca
    web.loadUrl(a.url)
    principal.postDelayed({ terminar(null) }, a.plazoMs)
  }

  private fun vacia() = WebResourceResponse("text/plain", "utf-8", ByteArray(0).inputStream())

  private fun esDelServidor(url: Uri): Boolean {
    val host = url.host ?: return false
    return url.scheme == "https" && url.userInfo == null && (host == a.dominio || host.endsWith(".${a.dominio}"))
  }

  private fun terminar(url: String?) {
    principal.post {
      if (hecho) return@post
      hecho = true
      principal.removeCallbacksAndMessages(null)
      web.stopLoading()
      web.destroy()
      // Mado no usa cookies: las que haya son de la página del servidor.
      CookieManager.getInstance().removeAllCookies(null)
      alTerminar(url)
    }
  }
}
