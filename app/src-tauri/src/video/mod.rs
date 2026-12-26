//! El reproductor en Android: los mismos comandos y eventos que `mpv/`, atendidos por Media3 (`VideoPlugin.kt`).
//! Todo se valida aquí con las reglas de mpv antes de pasarlo a Kotlin.

use crate::reglas_video::{self as reglas, ValorMpv};
use crate::resolver;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Emitter, Wry};

static VIDEO: OnceLock<PluginHandle<Wry>> = OnceLock::new();
const PLAZO_MAXIMO_MS: u64 = 60_000;

pub fn complemento() -> TauriPlugin<Wry> {
    Builder::new("video")
        .setup(|app, api| {
            let video = api.register_android_plugin("dev.kristovzem.mado", "VideoPlugin")?;
            let app = app.clone();
            let canal = Channel::<Value>::new(move |cuerpo| {
                let InvokeResponseBody::Json(texto) = cuerpo else { return Ok(()) };
                let Ok(mensaje) = serde_json::from_str::<Value>(&texto) else { return Ok(()) };
                if let Some(detalle) = mensaje.get("detalle").and_then(Value::as_str) {
                    log::warn!("[video] {}", reglas::recortar_urls(detalle));
                }
                if let Some(evento) = reglas::evento_externo(&mensaje) {
                    let _ = app.emit_to("main", "mpv", evento);
                }
                Ok(())
            });
            video.run_mobile_plugin::<IgnoredAny>("escuchar", json!({ "canal": canal }))?;
            let _ = VIDEO.set(video);
            Ok(())
        })
        .build()
}

async fn pedir<T: serde::de::DeserializeOwned>(orden: &str, datos: impl Serialize) -> Result<T, String> {
    let video = VIDEO.get().ok_or("el reproductor no está disponible")?;
    // Kotlin solo manda textos fijos o el nombre de la excepción: nunca una URL.
    video.run_mobile_plugin_async(orden, datos).await.map_err(|e| {
        log::warn!("[video] {orden}: {e}");
        "el reproductor no respondió".to_string()
    })
}

async fn ordenar(orden: &str, datos: impl Serialize) -> Result<(), String> {
    pedir::<IgnoredAny>(orden, datos).await.map(|_| ())
}

/// Media3 elige el decodificador: el valor se acepta por el contrato y no se usa.
#[tauri::command]
pub async fn mpv_iniciar(hwdec: String) -> Result<(), String> {
    reglas::validar_hwdec(&hwdec).map(|_| ())
}

#[tauri::command]
pub async fn mpv_fijar(propiedad: String, valor: Value) -> Result<(), String> {
    match reglas::validar_propiedad(&propiedad, &valor)? {
        ValorMpv::Flag(activo) => ordenar("fijar", json!({ "propiedad": propiedad, "activo": activo })).await,
        // El volumen es el del móvil.
        ValorMpv::Double(_) if propiedad == "volume" => Ok(()),
        ValorMpv::Double(numero) => ordenar("fijar", json!({ "propiedad": propiedad, "numero": numero })).await,
        ValorMpv::Texto(_) => Ok(()),
    }
}

#[tauri::command]
pub async fn mpv_cargar(
    url: String,
    inicio: Option<f64>,
    user_agent: String,
    cabeceras: BTreeMap<String, String>,
) -> Result<(), String> {
    reglas::validar_carga(&url, inicio, &user_agent, &cabeceras)?;
    let datos = json!({
        "url": url, "inicio": inicio.unwrap_or(0.0), "userAgent": user_agent, "cabeceras": cabeceras, "hls": reglas::es_hls(&url),
    });
    ordenar("cargar", datos).await
}

#[tauri::command]
pub async fn mpv_saltar(segundos: f64, modo: String) -> Result<(), String> {
    reglas::validar_salto(segundos, &modo)?;
    ordenar("saltar", json!({ "segundos": segundos, "relativo": modo == "relativo" })).await
}

#[tauri::command]
pub async fn mpv_detener() -> Result<(), String> {
    ordenar("detener", json!({})).await
}

#[tauri::command]
pub async fn mpv_cerrar() -> Result<(), String> {
    ordenar("cerrar", json!({})).await
}

/// La interfaz entra en el Reproductor o sale de él: sin barras del sistema y en horizontal, o como estaba.
#[tauri::command]
pub async fn pantalla_video(activa: bool) -> Result<(), String> {
    ordenar("pantalla", json!({ "activa": activa })).await
}

/// Lo que tapan las barras del sistema arriba y abajo, en píxeles de la página, y si el teclado está abierto.
#[derive(Serialize, Deserialize)]
pub struct Bordes {
    arriba: f64,
    abajo: f64,
    teclado: bool,
}

#[tauri::command]
pub async fn pantalla_bordes() -> Result<Bordes, String> {
    pedir("bordes", json!({})).await
}

/// Iconos oscuros en las barras del sistema, para cuando la interfaz pinta detrás un fondo claro.
#[tauri::command]
pub async fn pantalla_iconos(oscuros: bool) -> Result<(), String> {
    ordenar("iconos", json!({ "oscuros": oscuros })).await
}

#[derive(Deserialize)]
struct Captura {
    url: String,
}

/// Lo mismo que en escritorio: carga la página en un WebView sin ventana (`Capturador.kt`) y devuelve la URL del vídeo. Qué
/// página se abre y qué URL se acepta lo deciden las reglas de `resolver.rs`.
#[tauri::command]
pub async fn resolve_webview(server: String, url: String, timeout_ms: u64) -> Result<String, String> {
    let regla = resolver::rule(&server).ok_or_else(|| format!("servidor no soportado: {server}"))?;
    let pagina: tauri::Url = url.parse().map_err(|e| format!("url inválida: {e}"))?;
    if !resolver::page_allowed(regla, &pagina) {
        return Err(format!("la página no pertenece a {}", regla.page_domain));
    }
    let datos = json!({
        "url": pagina, "dominio": regla.page_domain, "archivo": regla.stream_file, "plazoMs": timeout_ms.min(PLAZO_MAXIMO_MS),
    });
    let captura: Captura = pedir("capturar", datos).await.map_err(|_| "sin captura válida (timeout)".to_string())?;
    resolver::validate_stream(regla, &captura.url).map(|u| u.to_string())
}
