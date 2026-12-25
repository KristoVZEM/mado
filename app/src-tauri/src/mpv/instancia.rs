//! Una instancia de mpv: creación, hilo de eventos, órdenes y destrucción ordenada.

use super::ffi::{self, Libmpv, MpvEvent, MpvEventEndFile, MpvEventLogMessage, MpvEventProperty, MpvHandle};
use super::reglas::{self, Carga, EventoMpv, Formato, TopeRegistro, ValorCrudo, ValorMpv};
use std::borrow::Cow;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

/// Lo máximo que se espera a que mpv se cierre; después la app sigue sin él.
pub const TOPE_CIERRE: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy)]
struct Puntero(*mut MpvHandle);

// SAFETY: la API cliente de mpv se puede llamar desde cualquier hilo, salvo `mpv_wait_event`, que solo llama el hilo de
// eventos de esta instancia.
unsafe impl Send for Puntero {}
unsafe impl Sync for Puntero {}

pub struct Instancia {
    lib: &'static Libmpv,
    h: Puntero,
    parar: Arc<AtomicBool>,
    hilo: Option<JoinHandle<()>>,
}

impl Instancia {
    /// Crea mpv con `opciones`, observa `reglas::OBSERVADAS` y arranca el hilo que llama a `emitir` con cada evento.
    pub fn crear(
        lib: &'static Libmpv,
        opciones: &[(&str, String)],
        emitir: impl Fn(EventoMpv) + Send + 'static,
    ) -> Result<Instancia, String> {
        // SAFETY: sin argumentos; devuelve NULL si falla.
        let h = Puntero(unsafe { (lib.crear)() });
        if h.0.is_null() {
            return Err("no se pudo crear mpv".into());
        }
        if let Err(e) = preparar(lib, h, opciones) {
            // SAFETY: handle válido y sin hilo de eventos todavía.
            unsafe { (lib.destruir)(h.0) };
            return Err(e);
        }
        let parar = Arc::new(AtomicBool::new(false));
        let señal = Arc::clone(&parar);
        let hilo = std::thread::Builder::new()
            .name("mpv-eventos".into())
            .spawn(move || bucle(lib, h, &señal, emitir));
        match hilo {
            Ok(hilo) => Ok(Instancia { lib, h, parar, hilo: Some(hilo) }),
            Err(_) => {
                // SAFETY: handle válido y nadie espera eventos en él.
                unsafe { (lib.destruir)(h.0) };
                Err("no se pudo crear el hilo de eventos de mpv".into())
            }
        }
    }

    /// El `mpv_handle`, para unirlo a la superficie donde pinta. Vale hasta `destruir`.
    pub fn manejador(&self) -> *mut MpvHandle {
        self.h.0
    }

    pub fn fijar(&self, nombre: &str, valor: &ValorMpv) -> Result<(), String> {
        let n = texto_c(nombre)?;
        let r = match valor {
            ValorMpv::Flag(b) => {
                let mut v = c_int::from(*b);
                // SAFETY: `v` vive hasta que vuelve la llamada; mpv copia el valor.
                unsafe { (self.lib.propiedad)(self.h.0, n.as_ptr(), ffi::FORMATO_FLAG, (&raw mut v).cast::<c_void>()) }
            }
            ValorMpv::Double(d) => {
                let mut v = *d;
                // SAFETY: igual que arriba.
                unsafe {
                    (self.lib.propiedad)(self.h.0, n.as_ptr(), ffi::FORMATO_DOUBLE, (&raw mut v).cast::<c_void>())
                }
            }
            ValorMpv::Texto(t) => {
                let t = texto_c(t)?;
                // SAFETY: cadenas C válidas durante la llamada.
                unsafe { (self.lib.propiedad_texto)(self.h.0, n.as_ptr(), t.as_ptr()) }
            }
        };
        comprobar(self.lib, r)
    }

    /// Una orden de mpv con sus argumentos. Solo la llaman los comandos de la lista cerrada.
    pub fn orden(&self, argumentos: &[&str]) -> Result<(), String> {
        let textos = argumentos.iter().map(|a| texto_c(a)).collect::<Result<Vec<_>, _>>()?;
        let mut punteros: Vec<*const c_char> = textos.iter().map(|t| t.as_ptr()).collect();
        punteros.push(std::ptr::null());
        // SAFETY: lista terminada en NULL de cadenas que viven hasta que vuelve la llamada.
        comprobar(self.lib, unsafe { (self.lib.orden)(self.h.0, punteros.as_mut_ptr()) })
    }

    /// Cabeceras, agente y `loadfile`, en ese orden: mpv usa las cabeceras vigentes al abrir el vídeo.
    pub fn cargar(&self, carga: &Carga) -> Result<(), String> {
        self.fijar("user-agent", &ValorMpv::Texto(carga.user_agent.clone()))?;
        self.fijar("http-header-fields", &ValorMpv::Texto(carga.cabeceras.clone()))?;
        let mut argumentos = vec!["loadfile"];
        argumentos.extend(carga.argumentos.iter().map(String::as_str));
        self.orden(&argumentos)
    }

    /// Para el hilo de eventos y destruye mpv, con tope. Nunca se llama desde el hilo principal: la ventana de mpv es
    /// hija de la de Mado y, si el hilo principal se bloquea esperando a mpv, se bloquean los dos.
    pub fn destruir(mut self) {
        self.parar.store(true, Ordering::Release);
        // SAFETY: handle válido; despierta a `mpv_wait_event` (o hace que la siguiente llamada vuelva al momento).
        unsafe { (self.lib.despertar)(self.h.0) };
        let (lib, h, hilo) = (self.lib, self.h, self.hilo.take());
        let (listo, esperar) = mpsc::channel();
        let ayudante = std::thread::Builder::new().name("mpv-cierre".into()).spawn(move || {
            // Se captura `Puntero` entero (que es `Send`), no solo su campo: así lo exige la captura parcial de closures.
            let h = h;
            if let Some(hilo) = hilo {
                let _ = hilo.join();
            }
            // SAFETY: el hilo de eventos ya terminó; nadie más usa el handle.
            unsafe { (lib.destruir)(h.0) };
            let _ = listo.send(());
        });
        if ayudante.is_err() || esperar.recv_timeout(TOPE_CIERRE).is_err() {
            log::warn!("[mpv] no se cerró a tiempo; la app sigue sin esperarlo");
        }
    }
}

fn texto_c(texto: &str) -> Result<CString, String> {
    CString::new(texto).map_err(|_| "texto con un carácter nulo".to_string())
}

fn comprobar(lib: &Libmpv, codigo: c_int) -> Result<(), String> {
    if codigo >= 0 { Ok(()) } else { Err(lib.texto_de_error(codigo)) }
}

fn preparar(lib: &Libmpv, h: Puntero, opciones: &[(&str, String)]) -> Result<(), String> {
    for (nombre, valor) in opciones {
        let (n, v) = (texto_c(nombre)?, texto_c(valor)?);
        // SAFETY: handle sin inicializar (las opciones van antes de `mpv_initialize`) y cadenas válidas.
        let r = unsafe { (lib.opcion)(h.0, n.as_ptr(), v.as_ptr()) };
        if r == ffi::OPCION_DESCONOCIDA && reglas::APAGAN_SCRIPTS.contains(nombre) {
            continue;
        }
        comprobar(lib, r)
            .map_err(|e| format!("opción {nombre} de mpv: {e}"))?;
    }
    // SAFETY: handle válido.
    comprobar(lib, unsafe { (lib.iniciar)(h.0) })?;
    for (i, (nombre, formato)) in reglas::OBSERVADAS.iter().enumerate() {
        let n = texto_c(nombre)?;
        let f = match formato {
            Formato::Flag => ffi::FORMATO_FLAG,
            Formato::Double => ffi::FORMATO_DOUBLE,
        };
        // SAFETY: handle iniciado y cadena válida.
        comprobar(lib, unsafe { (lib.observar)(h.0, i as u64, n.as_ptr(), f) })?;
    }
    let nivel = texto_c("error")?;
    // SAFETY: handle iniciado y cadena válida.
    comprobar(lib, unsafe { (lib.pedir_registro)(h.0, nivel.as_ptr()) })
}

fn bucle(lib: &Libmpv, h: Puntero, parar: &AtomicBool, emitir: impl Fn(EventoMpv)) {
    let mut tope = TopeRegistro::default();
    while !parar.load(Ordering::Acquire) {
        // SAFETY: solo este hilo llama a `mpv_wait_event`; el evento es válido hasta la siguiente llamada y nunca NULL.
        let evento = unsafe { &*(lib.esperar)(h.0, -1.0) };
        match evento.event_id {
            ffi::EVENTO_SHUTDOWN => break,
            ffi::EVENTO_PROPIEDAD => {
                // SAFETY: con este id, `data` apunta a un `mpv_event_property`.
                if let Some(e) = unsafe { leer_propiedad(evento) } {
                    emitir(e);
                }
            }
            ffi::EVENTO_FIN => {
                // SAFETY: con este id, `data` apunta a un `mpv_event_end_file`.
                let fin = unsafe { &*evento.data.cast::<MpvEventEndFile>() };
                let motivo = reglas::motivo_fin(fin.reason);
                if motivo == "error" {
                    log::warn!("[mpv] el vídeo terminó con error: {}", lib.texto_de_error(fin.error));
                }
                emitir(EventoMpv::Fin { motivo });
            }
            ffi::EVENTO_INICIO => tope.reiniciar(),
            ffi::EVENTO_REGISTRO if tope.permitir() => {
                // SAFETY: con este id, `data` apunta a un `mpv_event_log_message`.
                let m = unsafe { &*evento.data.cast::<MpvEventLogMessage>() };
                // SAFETY: cadenas C de libmpv, válidas hasta la siguiente espera.
                let (prefijo, texto) = unsafe { (texto_rust(m.prefix), texto_rust(m.text)) };
                log::warn!("[mpv] {prefijo}: {}", reglas::recortar_urls(texto.trim_end()));
            }
            _ => {}
        }
    }
}

/// # Safety
/// `evento.data` debe apuntar a un `mpv_event_property` válido.
unsafe fn leer_propiedad(evento: &MpvEvent) -> Option<EventoMpv> {
    // SAFETY: lo garantiza quien llama.
    let p = unsafe { &*evento.data.cast::<MpvEventProperty>() };
    // SAFETY: `name` es una cadena C de libmpv.
    let nombre = unsafe { CStr::from_ptr(p.name) }.to_str().ok()?;
    let valor = match p.format {
        ffi::FORMATO_NINGUNO => ValorCrudo::Ninguno,
        // SAFETY: con formato flag, `data` apunta a un `int`.
        ffi::FORMATO_FLAG => ValorCrudo::Flag(unsafe { *p.data.cast::<c_int>() } != 0),
        // SAFETY: con formato double, `data` apunta a un `double`.
        ffi::FORMATO_DOUBLE => ValorCrudo::Double(unsafe { *p.data.cast::<f64>() }),
        _ => ValorCrudo::Otro,
    };
    reglas::evento_propiedad(nombre, valor)
}

/// # Safety
/// `p` debe ser NULL o una cadena C válida.
unsafe fn texto_rust<'a>(p: *const c_char) -> Cow<'a, str> {
    if p.is_null() {
        return Cow::Borrowed("");
    }
    // SAFETY: lo garantiza quien llama.
    unsafe { CStr::from_ptr(p) }.to_string_lossy()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::OnceLock;
    use std::time::Instant;

    fn lib() -> &'static Libmpv {
        static LIB: OnceLock<Libmpv> = OnceLock::new();
        LIB.get_or_init(|| {
            let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("lib").join(ffi::BIBLIOTECA);
            Libmpv::cargar(&ruta).expect("hace falta la libmpv de lib/: node scripts/descargar-libmpv.ts")
        })
    }

    fn sin_ventana() -> Vec<(&'static str, String)> {
        vec![("vo", "null".to_owned()), ("ao", "null".to_owned()), ("idle", "yes".to_owned())]
    }

    #[test]
    #[ignore = "necesita la libmpv de lib/; cargo test -- --ignored"]
    fn crea_fija_recibe_el_evento_y_se_destruye_a_tiempo() {
        let (tx, rx) = mpsc::channel();
        let instancia = Instancia::crear(lib(), &sin_ventana(), move |e| {
            let _ = tx.send(e);
        })
        .expect("crear");
        instancia.fijar("volume", &ValorMpv::Double(37.0)).expect("fijar");
        instancia.orden(&["stop"]).expect("stop");
        let limite = Instant::now() + Duration::from_secs(3);
        let mut visto = false;
        while !visto && Instant::now() < limite {
            if let Ok(EventoMpv::Propiedad { nombre: "volume", valor }) = rx.recv_timeout(Duration::from_millis(200)) {
                visto = valor == serde_json::json!(37.0);
            }
        }
        assert!(visto, "no llegó el cambio de volumen");
        let t0 = Instant::now();
        instancia.destruir();
        assert!(t0.elapsed() < TOPE_CIERRE, "tardó {:?}", t0.elapsed());
    }

    #[test]
    #[ignore = "necesita la libmpv de lib/; cargo test -- --ignored"]
    fn la_libmpv_acepta_las_opciones_de_la_app() {
        Instancia::crear(lib(), &reglas::opciones_iniciales("auto-copy", sin_ventana()), |_| {}).expect("crear").destruir();
        let inventada = [("opcion-que-no-existe", "no".to_owned())];
        assert!(Instancia::crear(lib(), &inventada, |_| {}).is_err());
    }

    /// Carga un archivo local (sin agente ni cabeceras) y espera a que mpv dé su duración.
    fn duracion_al_cargar(ruta: &Path) -> Option<f64> {
        let (tx, rx) = mpsc::channel();
        let instancia = Instancia::crear(lib(), &sin_ventana(), move |e| {
            let _ = tx.send(e);
        })
        .expect("crear");
        let carga = crate::mpv::reglas::validar_carga_local(ruta, Some(2.0)).expect("validar");
        instancia.cargar(&carga).expect("cargar con user-agent y cabeceras vacíos");
        let limite = Instant::now() + Duration::from_secs(5);
        let mut duracion = None;
        while duracion.is_none() && Instant::now() < limite {
            if let Ok(EventoMpv::Propiedad { nombre: "duration", valor }) = rx.recv_timeout(Duration::from_millis(200)) {
                duracion = valor.as_f64().filter(|d| *d > 0.0);
            }
        }
        instancia.destruir();
        duracion
    }

    /// `MADO_MP4_PRUEBA`: un `.mp4` corto en una unidad local (p. ej. generado con
    /// `mpv.exe av://lavfi:testsrc=duration=20 --o=prueba.mp4 --of=mp4 --ovc=mpeg4`).
    #[test]
    #[ignore = "necesita la libmpv de lib/, MADO_MP4_PRUEBA y acceso a \\\\localhost\\C$; cargo test -- --ignored"]
    fn reproduce_un_archivo_descargado_local_y_por_unc_con_espacios_y_coma() {
        let origen = std::env::var("MADO_MP4_PRUEBA").expect("falta MADO_MP4_PRUEBA");
        let carpeta = std::env::temp_dir().join("mado unc, prueba");
        std::fs::create_dir_all(&carpeta).unwrap();
        let local = carpeta.join("X, uno - 01.mp4");
        std::fs::copy(&origen, &local).unwrap();
        let texto = local.to_str().unwrap();
        let (unidad, resto) = texto.split_once(':').unwrap();
        let unc = std::path::PathBuf::from(format!("\\\\localhost\\{unidad}${resto}"));
        let (d_local, d_unc) = (duracion_al_cargar(&local), duracion_al_cargar(&unc));
        let _ = std::fs::remove_dir_all(&carpeta);
        assert!(d_local.is_some(), "sin duración en local");
        assert!(d_unc.is_some(), "sin duración por UNC");
    }

    #[test]
    #[ignore = "necesita la libmpv de lib/; cargo test -- --ignored"]
    fn un_error_de_mpv_sale_como_texto() {
        let instancia = Instancia::crear(lib(), &sin_ventana(), |_| {}).expect("crear");
        let e = instancia.fijar("volume", &ValorMpv::Texto("no es un número".into())).unwrap_err();
        assert!(!e.is_empty());
        assert!(instancia.orden(&["orden-que-no-existe"]).is_err());
        instancia.destruir();
    }
}
