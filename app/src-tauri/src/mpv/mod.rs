//! Reproductor: libmpv cargada en tiempo de ejecución, con una lista cerrada de órdenes y propiedades.

pub mod comandos;
pub(crate) mod ffi;
pub(crate) mod instancia;
pub(crate) mod reglas;

use instancia::Instancia;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime};

/// La instancia de mpv de la ventana principal, si ya se creó.
#[derive(Default)]
pub struct EstadoMpv(Mutex<Option<Instancia>>);

impl EstadoMpv {
    fn bloquear(&self) -> MutexGuard<'_, Option<Instancia>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn con<T>(&self, f: impl FnOnce(&Instancia) -> Result<T, String>) -> Result<T, String> {
        self.bloquear().as_ref().map_or_else(|| Err("mpv no está iniciado".to_string()), f)
    }
}

static LIBMPV: OnceLock<ffi::Libmpv> = OnceLock::new();

fn libmpv() -> Result<&'static ffi::Libmpv, String> {
    if let Some(lib) = LIBMPV.get() {
        return Ok(lib);
    }
    let exe = std::env::current_exe().map_err(|_| "no se encontró la carpeta de la app".to_string())?;
    let dir = exe.parent().map(Path::to_path_buf).ok_or_else(|| "no se encontró la carpeta de la app".to_string())?;
    let ruta = ffi::buscar(&dir).ok_or_else(|| format!("no se encontró {}", ffi::NOMBRE_DLL))?;
    let lib = ffi::Libmpv::cargar(&ruta)?;
    Ok(LIBMPV.get_or_init(|| lib))
}

/// HWND de la ventana principal: mpv pinta ahí, detrás del WebView transparente.
fn wid<R: Runtime>(app: &AppHandle<R>) -> Result<i64, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let ventana = app.get_webview_window("main").ok_or_else(|| "no está la ventana principal".to_string())?;
    let mango = ventana.window_handle().map_err(|_| "la ventana no tiene identificador".to_string())?;
    match mango.as_raw() {
        RawWindowHandle::Win32(w) => Ok(w.hwnd.get() as i64),
        _ => Err("el reproductor solo funciona en Windows por ahora".to_string()),
    }
}

fn crear<R: Runtime>(app: &AppHandle<R>, hwdec: &str) -> Result<Instancia, String> {
    let hwdec = reglas::validar_hwdec(hwdec)?;
    let opciones = reglas::opciones_iniciales(hwdec, wid(app)?);
    let emisor = app.clone();
    Instancia::crear(libmpv()?, &opciones, move |evento| {
        // Si falla, la app se está cerrando: no hay a quién avisar.
        let _ = emisor.emit_to("main", "mpv", evento);
    })
}

/// Salida de la app con mpv vivo («Salir» de la bandeja, `app.exit`): se retiene, se destruye mpv fuera del hilo
/// principal y se vuelve a salir. La segunda vez ya no hay instancia y la salida sigue.
pub fn al_salir<R: Runtime>(app: &AppHandle<R>, evento: &RunEvent) {
    let RunEvent::ExitRequested { code, api, .. } = evento else { return };
    let Some(instancia) = app.state::<EstadoMpv>().bloquear().take() else { return };
    api.prevent_exit();
    let (app, codigo) = (app.clone(), code.unwrap_or(0));
    tauri::async_runtime::spawn_blocking(move || {
        instancia.destruir();
        app.exit(codigo);
    });
}
