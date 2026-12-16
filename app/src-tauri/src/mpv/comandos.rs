//! Comandos de Tauri del reproductor. Todos `async`: nunca bloquean el hilo principal.

use super::{EstadoMpv, crear, reglas};
use serde_json::Value;
use std::collections::BTreeMap;
use tauri::{AppHandle, State};

/// Crea mpv si no existe. Repetirlo (otra reproducción, una recarga de la ventana) no hace nada.
#[tauri::command(async)]
pub fn mpv_iniciar(app: AppHandle, estado: State<'_, EstadoMpv>, hwdec: String) -> Result<(), String> {
    let mut instancia = estado.bloquear();
    if instancia.is_none() {
        *instancia = Some(crear(&app, &hwdec)?);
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
    let instancia = estado.bloquear().take();
    if let Some(instancia) = instancia {
        instancia.destruir();
    }
    crate::descargas::avisar(&app, crate::descargas::servicio::Orden::Streaming(false));
    Ok(())
}
