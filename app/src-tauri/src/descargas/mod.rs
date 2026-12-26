//! Descargas: cola persistente, motor HTTP y nombres de archivo. Ver `SPEC.md` (temporal) y `contexts/mado.md`.

#[cfg(desktop)]
pub mod comandos;
pub mod destino;
pub mod disco;
pub mod m3u8;
pub mod motor;
pub mod nombres;
pub mod politica;
pub mod servicio;
pub mod sonda;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Idioma {
    #[serde(rename = "SUB")]
    Sub,
    #[serde(rename = "DUB")]
    Dub,
}

impl Idioma {
    pub fn como_texto(self) -> &'static str {
        match self {
            Idioma::Sub => "SUB",
            Idioma::Dub => "DUB",
        }
    }
    pub fn de_texto(s: &str) -> Option<Idioma> {
        match s {
            "SUB" => Some(Idioma::Sub),
            "DUB" => Some(Idioma::Dub),
            _ => None,
        }
    }
}

/// Manda una orden al servicio de descargas si ya arrancó (si no, no hace nada).
pub fn avisar(app: &tauri::AppHandle, orden: servicio::Orden) {
    use tauri::Manager;
    if let Some(d) = app.try_state::<servicio::Descargas>() {
        let _ = d.0.send(orden);
    }
}

