//! Comandos de Tauri del reproductor. Todos `async`: nunca bloquean el hilo principal.

use super::{EstadoMpv, crear, reglas};
use crate::datos::comandos::Datos;
use crate::datos::descargas as filas;
use crate::descargas::nombres::ruta_en_raiz;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, State};

/// Crea mpv si no existe. Repetirlo (otra reproducción, una recarga de la ventana) no hace nada.
#[tauri::command(async)]
pub fn mpv_iniciar(app: AppHandle, estado: State<'_, EstadoMpv>, hwdec: String) -> Result<(), String> {
    let mut reproductor = estado.bloquear();
    if reproductor.is_none() {
        *reproductor = Some(crear(&app, &hwdec)?);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn mpv_fijar(estado: State<'_, EstadoMpv>, propiedad: String, valor: Value) -> Result<(), String> {
    let valor = reglas::validar_propiedad(&propiedad, &valor)?;
    estado.con(|i| i.fijar(&propiedad, &valor))
}

#[tauri::command(async)]
pub fn mpv_cargar(
    app: AppHandle,
    estado: State<'_, EstadoMpv>,
    url: String,
    inicio: Option<f64>,
    user_agent: String,
    cabeceras: BTreeMap<String, String>,
) -> Result<(), String> {
    let carga = reglas::validar_carga(&url, inicio, &user_agent, &cabeceras)?;
    estado.con(|i| i.cargar(&carga))?;
    // Streaming: la descarga en curso se pausa hasta que se pare el vídeo (lo decide Rust, no la ventana).
    crate::descargas::avisar(&app, crate::descargas::servicio::Orden::Streaming(true));
    Ok(())
}

/// Lo que se espera a que el archivo responda (un NAS apagado no debe colgar el Reproductor).
const PLAZO_ARCHIVO: Duration = Duration::from_secs(5);

/// Reproduce un episodio descargado. La ventana da la fila (`aid`, `numero`), nunca una ruta: la ruta sale de la base
/// y se valida como cualquier otra. No es streaming, así que la cola de descargas sigue (o se reanuda).
#[tauri::command(async)]
pub async fn cargar_descarga(
    app: AppHandle,
    estado: State<'_, EstadoMpv>,
    datos: State<'_, Datos>,
    aid: i64,
    numero: f64,
    inicio: Option<f64>,
) -> Result<(), String> {
    let fila = {
        let guardia = datos.0.lock().map_err(|_| "la base de datos quedó en un estado inconsistente".to_string())?;
        match &*guardia {
            Ok(conn) => filas::leer(conn, aid, numero).map_err(|e| e.to_string())?,
            Err(motivo) => return Err(motivo.clone()),
        }
    };
    let fila = fila.filter(|f| f.estado == "completa").ok_or("La descarga no está")?;
    let ruta = ruta_en_raiz(Path::new(&fila.raiz), &fila.carpeta, &fila.archivo)?;
    let comprobar = ruta.clone();
    let tarea = tokio::task::spawn_blocking(move || comprobar.is_file());
    let existe = tokio::time::timeout(PLAZO_ARCHIVO, tarea).await.ok().and_then(Result::ok);
    match existe {
        Some(true) => {}
        Some(false) => return Err("Falta el archivo".into()),
        None => return Err("La carpeta no responde".into()),
    }
    let carga = reglas::validar_carga_local(&ruta, inicio)?;
    estado.con(|i| i.cargar(&carga))?;
    crate::descargas::avisar(&app, crate::descargas::servicio::Orden::Streaming(false));
    Ok(())
}

#[tauri::command(async)]
pub fn mpv_saltar(estado: State<'_, EstadoMpv>, segundos: f64, modo: String) -> Result<(), String> {
    let [s, m] = reglas::validar_salto(segundos, &modo)?;
    estado.con(|i| i.orden(&["seek", &s, &m]))
}

#[tauri::command(async)]
pub fn mpv_detener(app: AppHandle, estado: State<'_, EstadoMpv>) -> Result<(), String> {
    let resultado = estado.con(|i| i.orden(&["stop"]));
    crate::descargas::avisar(&app, crate::descargas::servicio::Orden::Streaming(false));
    resultado
}

/// Destruye mpv antes de salir de verdad (X sin bandeja, actualizador). Sin instancia, no hace nada.
#[tauri::command(async)]
pub fn mpv_cerrar(app: AppHandle, estado: State<'_, EstadoMpv>) -> Result<(), String> {
    let reproductor = estado.bloquear().take();
    if let Some(reproductor) = reproductor {
        reproductor.destruir();
    }
    crate::descargas::avisar(&app, crate::descargas::servicio::Orden::Streaming(false));
    Ok(())
}
