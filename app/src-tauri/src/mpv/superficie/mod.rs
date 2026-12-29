//! Dónde pinta mpv: detrás del WebView transparente, de una forma en cada sistema.

use tauri::window::Color;

/// Fondo de la ventana, debajo del vídeo y del WebView: el `--fondo` del tema oscuro (app.css). El alfa 0 es para el WebView.
const FONDO: Color = Color(10, 10, 10, 0);

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub(super) use linux::{Pantalla, Superficie, carpeta_biblioteca, montar};
#[cfg(windows)]
pub(super) use windows::{Pantalla, Superficie, carpeta_biblioteca, montar};
