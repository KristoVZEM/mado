//! Windows: mpv crea su propia ventana, hija de la de Mado (`wid`), y pinta solo.

use super::FONDO;
use crate::mpv::ffi::{Libmpv, MpvHandle};
use crate::mpv::reglas::EventoMpv;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};
use windows_sys::Win32::Graphics::Dwm::{DWM_BB_ENABLE, DWM_BLURBEHIND, DwmEnableBlurBehindWindow};

pub struct Superficie {
    wid: isize,
}

/// Deja transparente solo el WebView, que es lo que mpv necesita. Tauri hace transparente también la ventana, y al
/// agrandarla se veía el escritorio por los bordes hasta que el WebView pintaba la zona nueva.
pub fn montar<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let ventana = app.get_webview_window("main").ok_or("no está la ventana principal")?;
    let sin_transparencia =
        DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE, fEnable: 0, hRgnBlur: std::ptr::null_mut(), fTransitionOnMaximized: 0 };
    // SAFETY: la ventana existe y la estructura vive hasta que vuelve la llamada.
    let r = unsafe { DwmEnableBlurBehindWindow(mango(&ventana)? as _, &sin_transparencia) };
    if r < 0 {
        return Err(format!("la ventana sigue transparente (código {r:#x})"));
    }
    // La ventana ignora el alfa y queda opaca; en el WebView, alfa 0 es transparente.
    ventana.set_background_color(Some(FONDO)).map_err(|e| e.to_string())
}

fn mango<R: Runtime>(ventana: &WebviewWindow<R>) -> Result<isize, String> {
    match ventana.window_handle().map_err(|_| "la ventana no tiene identificador")?.as_raw() {
        RawWindowHandle::Win32(w) => Ok(w.hwnd.get()),
        _ => Err("la ventana no es de Win32".into()),
    }
}

/// La carpeta del exe: el instalador deja la DLL en su `lib`.
pub fn carpeta_biblioteca<R: Runtime>(_app: &AppHandle<R>) -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

impl Superficie {
    pub fn crear<R: Runtime>(app: &AppHandle<R>) -> Result<Superficie, String> {
        let ventana = app.get_webview_window("main").ok_or("no está la ventana principal")?;
        Ok(Superficie { wid: mango(&ventana)? })
    }

    pub fn opciones(&self) -> Vec<(&'static str, String)> {
        vec![("vo", "gpu-next".to_owned()), ("force-window", "yes".to_owned()), ("wid", self.wid.to_string())]
    }

    pub fn conectar(&self, _lib: &'static Libmpv, _h: *mut MpvHandle) -> Result<(), String> {
        Ok(())
    }

    pub fn soltar(&self) -> bool {
        true
    }
}

/// En Windows, mpv ya evita que se apague la pantalla mientras reproduce.
pub struct Pantalla;

impl Pantalla {
    pub fn nueva() -> Pantalla {
        Pantalla
    }

    pub fn al_evento(&self, _evento: &EventoMpv) {}
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mpv_pinta_en_la_ventana_de_mado() {
        let o = Superficie { wid: 4242 }.opciones();
        let valor = |n: &str| o.iter().find(|(k, _)| *k == n).map(|(_, v)| v.as_str());
        assert_eq!(valor("vo"), Some("gpu-next"));
        assert_eq!(valor("wid"), Some("4242"));
        assert_eq!(valor("force-window"), Some("yes"));
    }
}
