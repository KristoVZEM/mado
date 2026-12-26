//! Actualizar Mado en Android. El actualizador de Tauri no instala en móviles, pero sí lee `latest.json` y comprueba la firma
//! y la versión firmada. Aquí se descarga con el cliente HTTP de la app, y `InstaladorPlugin.kt` pasa el APK a Android.

use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{AppHandle, Manager, State, Url, Wry};
use tauri_plugin_http::reqwest::{Client, Response, StatusCode, header::ACCEPT};
use tauri_plugin_updater::{Update, UpdaterExt};

const MAX_LATEST: u64 = 1024 * 1024;
const MAX_APK: u64 = 200 * 1024 * 1024;

static INSTALADOR: OnceLock<PluginHandle<Wry>> = OnceLock::new();

/// La versión que ofreció la última comprobación.
#[derive(Default)]
pub struct Ofrecida(Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct VersionNueva {
    version: String,
    body: Option<String>,
}

/// Los mismos avisos que manda el actualizador de escritorio.
#[derive(Clone, Serialize)]
#[serde(tag = "event", content = "data")]
pub enum Avance {
    #[serde(rename_all = "camelCase")]
    Started { content_length: Option<u64> },
    #[serde(rename_all = "camelCase")]
    Progress { chunk_length: usize },
}

#[derive(Deserialize)]
struct Resultado {
    instalada: bool,
}

pub fn complemento() -> TauriPlugin<Wry> {
    Builder::new("instalador")
        .setup(|app, api| {
            let _ = INSTALADOR.set(api.register_android_plugin("dev.kristovzem.mado", "InstaladorPlugin")?);
            app.manage(Ofrecida::default());
            // El APK de la actualización anterior: Android cierra la app al instalarlo.
            if let Ok(apk) = ruta_apk(app) {
                let _ = std::fs::remove_file(apk);
            }
            Ok(())
        })
        .build()
}

fn ruta_apk(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_cache_dir().map_err(|e| e.to_string())?.join("actualizacion.apk"))
}

/// La dirección de `latest.json`: la misma de `tauri.conf.json` que usa el escritorio.
fn direccion(app: &AppHandle) -> Result<Url, String> {
    let ajustes = app.config().plugins.0.get("updater");
    let url = ajustes.and_then(|u| u["endpoints"][0].as_str()).ok_or("falta la dirección de las actualizaciones")?;
    url.parse().map_err(|_| "la dirección de las actualizaciones no es válida".to_string())
}

/// El error original lleva la dirección: se cambia por la palabra que la interfaz busca en `claseDeError` para hablar de la
/// conexión.
fn de_red<E>(_: E) -> String {
    "network".into()
}

async fn pedir(app: &AppHandle, url: Url, acepta: &str) -> Result<Response, String> {
    let cliente = Client::builder()
        .user_agent("Mado")
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        // Tampoco en una redirección. Solo una compilación de prueba tiene una dirección sin https.
        .https_only(direccion(app)?.scheme() == "https")
        .build()
        .map_err(de_red)?;
    cliente.get(url).header(ACCEPT, acepta).send().await.map_err(de_red)
}

async fn leer(mut r: Response, tope: u64, mut avisar: impl FnMut(usize)) -> Result<Vec<u8>, String> {
    if !r.status().is_success() {
        return Err(format!("respuesta {}", r.status().as_u16()));
    }
    let mut todo = Vec::new();
    while let Some(trozo) = r.chunk().await.map_err(de_red)? {
        if (todo.len() + trozo.len()) as u64 > tope {
            return Err("la descarga es demasiado grande".into());
        }
        avisar(trozo.len());
        todo.extend_from_slice(&trozo);
    }
    Ok(todo)
}

/// Pregunta si hay una versión nueva. Los errores salen con las palabras que clasifica `claseDeError` en la interfaz.
#[tauri::command]
pub async fn actualizacion_buscar(app: AppHandle, ofrecida: State<'_, Ofrecida>) -> Result<Option<VersionNueva>, String> {
    let r = pedir(&app, direccion(&app)?, "application/json").await?;
    if r.status() == StatusCode::NOT_FOUND {
        return Err("no valid release json".into());
    }
    let latest = serde_json::from_slice(&leer(r, MAX_LATEST, |_| {}).await?).map_err(|_| "latest.json no se entiende")?;
    let actualizador = app
        .updater_builder()
        .target(format!("android-{}", std::env::consts::ARCH))
        .build()
        .map_err(|e| e.to_string())?;
    // `restore_update` exige que la firma lleve la versión: no se puede ofrecer una vieja como si fuera nueva.
    let nueva = actualizador.restore_update(latest).map_err(|e| e.to_string())?;
    let respuesta = nueva.as_ref().map(|u| VersionNueva { version: u.version.clone(), body: u.body.clone() });
    *ofrecida.0.lock().unwrap() = nueva;
    Ok(respuesta)
}

/// Descarga el APK ofrecido y lo guarda en la caché privada solo si la firma es correcta.
#[tauri::command]
pub async fn actualizacion_descargar(app: AppHandle, ofrecida: State<'_, Ofrecida>, avance: Channel<Avance>) -> Result<(), String> {
    let nueva = ofrecida.0.lock().unwrap().clone().ok_or("no hay ninguna versión nueva")?;
    let r = pedir(&app, nueva.download_url.clone(), "application/octet-stream").await?;
    let _ = avance.send(Avance::Started { content_length: r.content_length() });
    let apk = leer(r, MAX_APK, |n| {
        let _ = avance.send(Avance::Progress { chunk_length: n });
    })
    .await?;
    nueva.verify(&apk).map_err(|e| {
        log::error!("[actualizacion] descarga rechazada: {e}");
        "la firma no es correcta".to_string()
    })?;
    std::fs::write(ruta_apk(&app)?, apk).map_err(|e| format!("no se pudo guardar ({})", e.kind()))
}

/// Pide a Android que instale lo descargado. Si se acepta, Android cierra la app; `false` es que se canceló.
#[tauri::command]
pub async fn actualizacion_instalar(app: AppHandle) -> Result<bool, String> {
    let instalador = INSTALADOR.get().ok_or("el instalador no está disponible")?;
    let r: Resultado = instalador
        .run_mobile_plugin_async("instalar", json!({ "apk": ruta_apk(&app)? }))
        .await
        .map_err(|e| {
            log::error!("[actualizacion] Android no la instaló: {e}");
            "Android no la instaló".to_string()
        })?;
    Ok(r.instalada)
}
