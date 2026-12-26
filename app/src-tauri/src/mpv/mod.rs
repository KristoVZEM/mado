//! Reproductor: libmpv cargada en tiempo de ejecución, con una lista cerrada de órdenes y propiedades.

pub mod comandos;
pub(crate) mod ffi;
pub(crate) mod instancia;
mod superficie;

pub(crate) use crate::reglas_video as reglas;
use instancia::Instancia;
use superficie::{Pantalla, Superficie};
use std::sync::{Mutex, MutexGuard, OnceLock};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime};

/// mpv y el sitio de la ventana donde pinta.
pub struct Reproductor {
    instancia: Instancia,
    superficie: Superficie,
}

impl Reproductor {
    /// Deja de pintar y destruye mpv. Nunca desde el hilo principal: los dos pasos lo necesitan libre.
    pub fn destruir(self) {
        if self.superficie.soltar() {
            self.instancia.destruir();
        } else {
            log::error!("[mpv] la ventana no soltó el vídeo a tiempo; mpv se queda sin cerrar hasta que termine la app");
        }
    }
}

/// El reproductor de la ventana principal, si ya se creó.
#[derive(Default)]
pub struct EstadoMpv(Mutex<Option<Reproductor>>);

impl EstadoMpv {
    fn bloquear(&self) -> MutexGuard<'_, Option<Reproductor>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn con<T>(&self, f: impl FnOnce(&Instancia) -> Result<T, String>) -> Result<T, String> {
        self.bloquear().as_ref().map_or_else(|| Err("mpv no está iniciado".to_string()), |r| f(&r.instancia))
    }
}

static LIBMPV: OnceLock<ffi::Libmpv> = OnceLock::new();

fn libmpv<R: Runtime>(app: &AppHandle<R>) -> Result<&'static ffi::Libmpv, String> {
    if let Some(lib) = LIBMPV.get() {
        return Ok(lib);
    }
    let dir = superficie::carpeta_biblioteca(app).ok_or_else(|| "no se encontró la carpeta de la app".to_string())?;
    let ruta = ffi::buscar(&dir).ok_or_else(|| format!("no se encontró {}", ffi::BIBLIOTECA))?;
    crate::plataforma::preparar_libmpv();
    let lib = ffi::Libmpv::cargar(&ruta)?;
    Ok(LIBMPV.get_or_init(|| lib))
}

/// Prepara la ventana principal para el vídeo. Se llama en `setup`; si falla, la app sirve igual, sin reproductor.
pub fn preparar_ventana<R: Runtime>(app: &AppHandle<R>) {
    if let Err(e) = superficie::montar(app) {
        log::error!("[mpv] la ventana no puede enseñar vídeo: {e}");
    }
}

fn crear<R: Runtime>(app: &AppHandle<R>, hwdec: &str) -> Result<Reproductor, String> {
    let hwdec = reglas::validar_hwdec(hwdec)?;
    let lib = libmpv(app)?;
    let superficie = Superficie::crear(app)?;
    let opciones = reglas::opciones_iniciales(hwdec, superficie.opciones());
    let (emisor, pantalla) = (app.clone(), Pantalla::nueva());
    let instancia = Instancia::crear(lib, &opciones, move |evento| {
        pantalla.al_evento(&evento);
        // Si falla, la app se está cerrando: no hay a quién avisar.
        let _ = emisor.emit_to("main", "mpv", evento);
    })?;
    if let Err(e) = superficie.conectar(lib, instancia.manejador()) {
        instancia.destruir();
        return Err(e);
    }
    Ok(Reproductor { instancia, superficie })
}

/// Salida de la app con mpv vivo («Salir» de la bandeja, `app.exit`): se retiene, se destruye mpv fuera del hilo
/// principal y se vuelve a salir. La segunda vez ya no hay instancia y la salida sigue.
pub fn al_salir<R: Runtime>(app: &AppHandle<R>, evento: &RunEvent) {
    let RunEvent::ExitRequested { code, api, .. } = evento else { return };
    let Some(reproductor) = app.state::<EstadoMpv>().bloquear().take() else { return };
    api.prevent_exit();
    let (app, codigo) = (app.clone(), code.unwrap_or(0));
    tauri::async_runtime::spawn_blocking(move || {
        reproductor.destruir();
        app.exit(codigo);
    });
}
