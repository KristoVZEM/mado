//! Elegir y guardar archivos en Android, que no da rutas sino permisos: `ArchivosPlugin.kt` copia lo elegido a una carpeta
//! privada y los comandos de datos reciben una ruta normal. La carpeta se vacía al terminar y al abrir la app.

use crate::datos::comandos::{Datos, carpeta_de_datos, exportar_copia};
use crate::datos::{copia, respaldo};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{AppHandle, Manager, State, Wry};

/// Para qué es lo que hay en la carpeta temporal. Cada uso tiene la suya: exportar no borra una importación a medias.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Uso {
    Copia,
    Ukiku,
    Exportar,
}

impl Uso {
    fn carpeta(self) -> &'static str {
        match self {
            Uso::Copia => "copia",
            Uso::Ukiku => "ukiku",
            Uso::Exportar => "exportar",
        }
    }
}

static ARCHIVOS: OnceLock<PluginHandle<Wry>> = OnceLock::new();

#[derive(Deserialize)]
struct Respuesta {
    estado: String,
    nombre: Option<String>,
}

/// Un archivo elegido, ya copiado a la carpeta privada. `nombre` es el que tenía, solo para enseñarlo.
#[derive(Serialize)]
pub struct Elegido {
    ruta: PathBuf,
    nombre: String,
}

pub fn complemento() -> TauriPlugin<Wry> {
    Builder::new("archivos")
        .setup(|app, api| {
            let _ = ARCHIVOS.set(api.register_android_plugin("dev.kristovzem.mado", "ArchivosPlugin")?);
            // Restos de una vez que el sistema cerró la app a medias.
            for uso in [Uso::Copia, Uso::Ukiku, Uso::Exportar] {
                vaciar(app, uso);
            }
            Ok(())
        })
        .build()
}

fn temporal(app: &AppHandle, uso: Uso) -> Result<PathBuf, String> {
    app.path().app_cache_dir().map(|c| c.join("archivos").join(uso.carpeta())).map_err(|e| {
        log::error!("[archivos] {e}");
        "No se encontró la carpeta temporal de la app.".to_string()
    })
}

fn vaciar(app: &AppHandle, uso: Uso) {
    let Ok(carpeta) = temporal(app, uso) else { return };
    if let Err(e) = std::fs::remove_dir_all(carpeta)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("[archivos] no se pudo vaciar la carpeta temporal: {}", e.kind());
    }
}

fn preparar(app: &AppHandle, uso: Uso) -> Result<PathBuf, String> {
    vaciar(app, uso);
    let carpeta = temporal(app, uso)?;
    std::fs::create_dir_all(&carpeta).map_err(|e| format!("No se pudo preparar la carpeta temporal ({}).", e.kind()))?;
    Ok(carpeta)
}

/// `None` si se canceló; `Err(ajeno)` si lo elegido no es lo que se pedía.
async fn pedir(orden: &str, datos: serde_json::Value, ajeno: &str) -> Result<Option<Respuesta>, String> {
    let archivos = ARCHIVOS.get().ok_or("el selector de archivos no está disponible")?;
    let r: Respuesta = archivos.run_mobile_plugin_async(orden, datos).await.map_err(|e| {
        // El complemento solo manda el nombre de la excepción, nunca una ruta.
        log::warn!("[archivos] {orden}: {e}");
        "Android no pudo leer o guardar el archivo.".to_string()
    })?;
    match r.estado.as_str() {
        "listo" => Ok(Some(r)),
        "cancelado" => Ok(None),
        _ => Err(ajeno.to_string()),
    }
}

/// Deja lo elegido en la carpeta temporal; si no hay nada que usar, la vacía.
async fn elegir(app: &AppHandle, uso: Uso, tope: u64, ajeno: &str) -> Result<Option<(PathBuf, Respuesta)>, String> {
    let carpeta = preparar(app, uso)?;
    let orden = if matches!(uso, Uso::Ukiku) { "elegirUkiku" } else { "elegirCopia" };
    let r = pedir(orden, json!({ "carpeta": carpeta, "tope": tope }), ajeno).await;
    if !matches!(r, Ok(Some(_))) {
        vaciar(app, uso);
    }
    Ok(r?.map(|r| (carpeta, r)))
}

/// Pide una copia de Mado. Lo elegido se queda en la carpeta temporal hasta `archivos_soltar`.
#[tauri::command]
pub async fn archivos_elegir_copia(app: AppHandle) -> Result<Option<Elegido>, String> {
    let elegida = elegir(&app, Uso::Copia, i64::MAX as u64, "Ese archivo no parece una copia de Mado.").await?;
    Ok(elegida.map(|(carpeta, r)| Elegido {
        ruta: carpeta.join("copia.db"),
        nombre: r.nombre.unwrap_or_else(|| "la copia elegida".into()),
    }))
}

/// Pide los archivos de la copia de Ukiku y devuelve la carpeta donde quedan, hasta `archivos_soltar`.
#[tauri::command]
pub async fn archivos_elegir_ukiku(app: AppHandle) -> Result<Option<PathBuf>, String> {
    let ajeno = "Ninguno de esos archivos es de la copia de Ukiku: se llaman history, following y favs.";
    Ok(elegir(&app, Uso::Ukiku, copia::MAX_BYTES + 1, ajeno).await?.map(|(carpeta, _)| carpeta))
}

#[tauri::command(async)]
pub fn archivos_soltar(app: AppHandle, uso: Uso) {
    vaciar(&app, uso);
}

/// Guarda `origen` donde elija el usuario, con `nombre` como sugerencia. Devuelve el nombre final, o `None` si canceló.
async fn guardar(origen: &Path, nombre: &str) -> Result<Option<String>, String> {
    let r = pedir("guardar", json!({ "origen": origen, "nombre": nombre }), "").await?;
    Ok(r.map(|r| r.nombre.unwrap_or_else(|| nombre.to_string())))
}

#[tauri::command]
pub async fn archivos_exportar(app: AppHandle, datos: State<'_, Datos>, nombre: String) -> Result<Option<String>, String> {
    let origen = preparar(&app, Uso::Exportar)?.join("copia.db");
    let hecho = match exportar_copia(app.clone(), datos, origen.to_string_lossy().into_owned()) {
        Ok(()) => guardar(&origen, &nombre).await,
        Err(e) => Err(e),
    };
    vaciar(&app, Uso::Exportar);
    hecho
}

/// El registro de errores, para adjuntarlo al informar de un fallo.
#[tauri::command]
pub async fn archivos_guardar_registro(app: AppHandle) -> Result<Option<String>, String> {
    let origen = app.path().app_log_dir().map_err(|e| e.to_string())?.join("mado.log");
    if !origen.is_file() {
        return Err("Todavía no hay registro.".into());
    }
    guardar(&origen, "mado.log").await
}

/// Las copias que guarda la app: en Android su carpeta es privada y no hay otra forma de llegar a ellas.
#[tauri::command(async)]
pub fn listar_respaldos(app: AppHandle) -> Result<Vec<PathBuf>, String> {
    Ok(respaldo::listar(&carpeta_de_datos(&app)?.join("copias")))
}
