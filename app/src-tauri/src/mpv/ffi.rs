//! Enlace con libmpv, cargada en tiempo de ejecución. Las declaraciones están escritas a partir de `mpv/client.h` y, en
//! Linux, de `mpv/render.h` y `mpv/render_gl.h` (licencia ISC, pensada para que otros escriban sus enlaces) y cubren solo lo que usa Mado.

use libloading::Library;
use std::ffi::{CStr, c_char, c_double, c_int, c_ulong, c_void};
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub const BIBLIOTECA: &str = "libmpv-2.dll";
#[cfg(target_os = "linux")]
pub const BIBLIOTECA: &str = "libmpv.so.2";

/// `mpv_handle`, opaco.
#[repr(C)]
pub struct MpvHandle {
    _privado: [u8; 0],
}

pub const FORMATO_NINGUNO: c_int = 0;
pub const FORMATO_FLAG: c_int = 3;
pub const FORMATO_DOUBLE: c_int = 5;

/// `MPV_ERROR_OPTION_NOT_FOUND`: esa libmpv se compiló sin la opción.
pub const OPCION_DESCONOCIDA: c_int = -5;

pub const EVENTO_SHUTDOWN: c_int = 1;
pub const EVENTO_REGISTRO: c_int = 2;
pub const EVENTO_INICIO: c_int = 6;
pub const EVENTO_FIN: c_int = 7;
pub const EVENTO_PROPIEDAD: c_int = 22;

#[repr(C)]
pub struct MpvEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct MpvEventProperty {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct MpvEventEndFile {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: c_int,
}

#[repr(C)]
pub struct MpvEventLogMessage {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

type FnVersion = unsafe extern "C" fn() -> c_ulong;
pub type FnCrear = unsafe extern "C" fn() -> *mut MpvHandle;
/// `mpv_set_option_string` y `mpv_set_property_string` comparten firma.
pub type FnTexto = unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int;
pub type FnIniciar = unsafe extern "C" fn(*mut MpvHandle) -> c_int;
pub type FnObservar = unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int) -> c_int;
pub type FnPedirRegistro = unsafe extern "C" fn(*mut MpvHandle, *const c_char) -> c_int;
pub type FnEsperar = unsafe extern "C" fn(*mut MpvHandle, c_double) -> *mut MpvEvent;
pub type FnDespertar = unsafe extern "C" fn(*mut MpvHandle);
pub type FnPropiedad = unsafe extern "C" fn(*mut MpvHandle, *const c_char, c_int, *mut c_void) -> c_int;
pub type FnOrden = unsafe extern "C" fn(*mut MpvHandle, *mut *const c_char) -> c_int;
type FnTextoError = unsafe extern "C" fn(c_int) -> *const c_char;
pub type FnDestruir = unsafe extern "C" fn(*mut MpvHandle);

/// La API de render, con la que Mado pinta el vídeo en su propia ventana. Solo en Linux: en Windows pinta mpv.
#[cfg(target_os = "linux")]
pub mod render {
    use super::*;

    /// `mpv_render_context`, opaco.
    #[repr(C)]
    pub struct Contexto {
        _privado: [u8; 0],
    }

    /// `mpv_render_param`: una lista de estos termina en `FIN`.
    #[repr(C)]
    pub struct Param {
        pub tipo: c_int,
        pub datos: *mut c_void,
    }

    pub const FIN: c_int = 0;
    pub const TIPO_API: c_int = 1;
    pub const INICIO_OPENGL: c_int = 2;
    pub const FBO_OPENGL: c_int = 3;
    pub const VOLTEAR: c_int = 4;
    pub const PANTALLA_WAYLAND: c_int = 9;
    pub const ESPERAR_MOMENTO: c_int = 12;

    /// Bit de `mpv_render_context_update`: hay un fotograma que pintar.
    pub const HAY_FOTOGRAMA: u64 = 1;

    #[repr(C)]
    pub struct InicioOpengl {
        pub direccion: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
        pub datos: *mut c_void,
    }

    #[repr(C)]
    pub struct FboOpengl {
        pub fbo: c_int,
        pub ancho: c_int,
        pub alto: c_int,
        pub formato: c_int,
    }

    pub type FnAviso = unsafe extern "C" fn(*mut c_void);
    pub type FnCrear = unsafe extern "C" fn(*mut *mut Contexto, *mut MpvHandle, *mut Param) -> c_int;
    pub type FnFijarAviso = unsafe extern "C" fn(*mut Contexto, Option<FnAviso>, *mut c_void);
    pub type FnActualizar = unsafe extern "C" fn(*mut Contexto) -> u64;
    pub type FnPintar = unsafe extern "C" fn(*mut Contexto, *mut Param) -> c_int;
    pub type FnContexto = unsafe extern "C" fn(*mut Contexto);

    pub struct Funciones {
        pub crear: FnCrear,
        pub fijar_aviso: FnFijarAviso,
        pub actualizar: FnActualizar,
        pub pintar: FnPintar,
        pub pintado: FnContexto,
        pub liberar: FnContexto,
    }
}

/// Las funciones de libmpv que usa Mado. `_biblioteca` la mantiene cargada mientras viva la estructura.
pub struct Libmpv {
    pub crear: FnCrear,
    pub opcion: FnTexto,
    pub iniciar: FnIniciar,
    pub observar: FnObservar,
    pub pedir_registro: FnPedirRegistro,
    pub esperar: FnEsperar,
    pub despertar: FnDespertar,
    pub propiedad: FnPropiedad,
    pub propiedad_texto: FnTexto,
    pub orden: FnOrden,
    pub destruir: FnDestruir,
    #[cfg(target_os = "linux")]
    pub render: render::Funciones,
    texto_error: FnTextoError,
    _biblioteca: Library,
}

/// En `carpeta` o en su `lib` (donde la dejan los instaladores y `tauri dev`). Nunca en el sistema: podría ser otra versión.
pub fn buscar(carpeta: &Path) -> Option<PathBuf> {
    [carpeta.join(BIBLIOTECA), carpeta.join("lib").join(BIBLIOTECA)].into_iter().find(|r| r.is_file())
}

/// `MPV_MAKE_VERSION(major, minor)` = `major << 16 | minor`. Mado está escrito contra la API 2.x.
pub fn comprobar_version(version: c_ulong) -> Result<(), String> {
    let (mayor, menor) = (version >> 16, version & 0xffff);
    if mayor == 2 {
        Ok(())
    } else {
        Err(format!("{BIBLIOTECA} no es compatible (API {mayor}.{menor}, hace falta 2.x)"))
    }
}

impl Libmpv {
    pub fn cargar(ruta: &Path) -> Result<Libmpv, String> {
        // SAFETY: cargar una biblioteca ejecuta su código de inicio; es la fijada por hash en `deps/libmpv.json`.
        let biblioteca = unsafe { Library::new(ruta) }.map_err(|e| {
            // El detalle dice qué falta en el sistema, pero no es un texto para la ventana.
            log::error!("[mpv] {e}");
            format!("no se pudo cargar {BIBLIOTECA}")
        })?;
        macro_rules! simbolo {
            ($tipo:ty, $nombre:literal) => {
                // SAFETY: cada tipo coincide con la firma de la función en las cabeceras de mpv.
                *unsafe { biblioteca.get::<$tipo>(concat!($nombre, "\0").as_bytes()) }
                    .map_err(|_| format!("a {BIBLIOTECA} le falta {}", $nombre))?
            };
        }
        let version: FnVersion = simbolo!(FnVersion, "mpv_client_api_version");
        // SAFETY: sin argumentos ni estado.
        comprobar_version(unsafe { version() })?;
        let crear: FnCrear = simbolo!(FnCrear, "mpv_create");
        let opcion: FnTexto = simbolo!(FnTexto, "mpv_set_option_string");
        let iniciar: FnIniciar = simbolo!(FnIniciar, "mpv_initialize");
        let observar: FnObservar = simbolo!(FnObservar, "mpv_observe_property");
        let pedir_registro: FnPedirRegistro = simbolo!(FnPedirRegistro, "mpv_request_log_messages");
        let esperar: FnEsperar = simbolo!(FnEsperar, "mpv_wait_event");
        let despertar: FnDespertar = simbolo!(FnDespertar, "mpv_wakeup");
        let propiedad: FnPropiedad = simbolo!(FnPropiedad, "mpv_set_property");
        let propiedad_texto: FnTexto = simbolo!(FnTexto, "mpv_set_property_string");
        let orden: FnOrden = simbolo!(FnOrden, "mpv_command");
        let texto_error: FnTextoError = simbolo!(FnTextoError, "mpv_error_string");
        let destruir: FnDestruir = simbolo!(FnDestruir, "mpv_terminate_destroy");
        #[cfg(target_os = "linux")]
        let render = render::Funciones {
            crear: simbolo!(render::FnCrear, "mpv_render_context_create"),
            fijar_aviso: simbolo!(render::FnFijarAviso, "mpv_render_context_set_update_callback"),
            actualizar: simbolo!(render::FnActualizar, "mpv_render_context_update"),
            pintar: simbolo!(render::FnPintar, "mpv_render_context_render"),
            pintado: simbolo!(render::FnContexto, "mpv_render_context_report_swap"),
            liberar: simbolo!(render::FnContexto, "mpv_render_context_free"),
        };
        Ok(Libmpv {
            crear,
            opcion,
            iniciar,
            observar,
            pedir_registro,
            esperar,
            despertar,
            propiedad,
            propiedad_texto,
            orden,
            destruir,
            #[cfg(target_os = "linux")]
            render,
            texto_error,
            _biblioteca: biblioteca,
        })
    }

    /// Texto de un código de error de mpv (negativo). Nunca contiene datos del vídeo.
    pub fn texto_de_error(&self, codigo: c_int) -> String {
        // SAFETY: `mpv_error_string` devuelve una cadena estática o NULL.
        let p = unsafe { (self.texto_error)(codigo) };
        if p.is_null() {
            return format!("error {codigo} de mpv");
        }
        // SAFETY: cadena C estática de libmpv.
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_de_la_api() {
        assert!(comprobar_version(0x0002_0007).is_ok());
        assert!(comprobar_version(0x0002_0000).is_ok());
        let e = comprobar_version(0x0001_0109).unwrap_err();
        assert!(e.contains("API 1.265"), "{e}");
        assert!(comprobar_version(0x0003_0000).is_err());
    }

    #[test]
    fn busca_junto_al_exe_y_en_lib() {
        let base = std::env::temp_dir().join(format!("mado-ffi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("lib")).unwrap();
        assert_eq!(buscar(&base), None);
        std::fs::write(base.join("lib").join(BIBLIOTECA), b"x").unwrap();
        assert_eq!(buscar(&base), Some(base.join("lib").join(BIBLIOTECA)));
        std::fs::write(base.join(BIBLIOTECA), b"x").unwrap();
        assert_eq!(buscar(&base), Some(base.join(BIBLIOTECA)));
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn una_dll_que_no_es_libmpv_da_error_claro() {
        let ruta = std::env::temp_dir().join(format!("mado-falsa-{}.bin", std::process::id()));
        std::fs::write(&ruta, b"no es una dll").unwrap();
        let e = Libmpv::cargar(&ruta).err().expect("debe fallar");
        assert_eq!(e, format!("no se pudo cargar {BIBLIOTECA}"));
        std::fs::remove_file(&ruta).unwrap();
    }

    #[test]
    #[ignore = "necesita la libmpv de lib/ (node scripts/descargar-libmpv.ts); cargo test -- --ignored"]
    fn carga_la_dll_real() {
        let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("lib").join(BIBLIOTECA);
        let lib = Libmpv::cargar(&ruta).expect("cargar");
        assert!(!lib.texto_de_error(-1).is_empty());
    }
}
