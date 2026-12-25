//! Dónde pinta mpv: detrás del WebView transparente, de una forma en cada sistema.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub(super) use linux::{Pantalla, Superficie, carpeta_biblioteca, montar};
#[cfg(windows)]
pub(super) use windows::{Pantalla, Superficie, carpeta_biblioteca, montar};
