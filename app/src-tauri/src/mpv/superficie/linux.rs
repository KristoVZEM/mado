//! Linux: Wayland no deja que mpv pinte en una ventana ajena, así que pinta Mado con la API de render de libmpv, en un
//! `gtk::GLArea` colocado debajo del WebView.
//!
//! GTK y el contexto de OpenGL son del hilo principal. Los comandos llegan por otros hilos y le pasan el trabajo con
//! `en_gtk`; mpv avisa de cada fotograma desde los suyos y aquí solo se encola.

use super::FONDO;
use crate::mpv::ffi::render::{self, Contexto, FboOpengl, InicioOpengl, Param};
use crate::mpv::ffi::{Libmpv, MpvHandle};
use crate::mpv::reglas::EventoMpv;
use gtk::prelude::*;
use gtk::{gio, glib};
use libloading::Library;
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;
use tauri::window::Color;
use tauri::{AppHandle, Manager, Runtime};

/// Lo que se espera a que el hilo de GTK atienda un encargo.
const PLAZO_GTK: Duration = Duration::from_secs(3);
/// Al cerrar se espera menos: la app se está yendo.
const PLAZO_SOLTAR: Duration = Duration::from_millis(1500);

type FnDireccion = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type FnGetIntegerv = unsafe extern "C" fn(c_uint, *mut c_int);

const GL_DRAW_FRAMEBUFFER_BINDING: c_uint = 0x8CA6;

struct Render {
    lib: &'static Libmpv,
    contexto: *mut Contexto,
    get_integerv: FnGetIntegerv,
}

struct Capa {
    area: gtk::GLArea,
    render: Option<Render>,
}

thread_local! {
    /// Solo existe en el hilo de GTK. Nunca se tiene prestada al llamar a GTK: sus señales vuelven a entrar aquí.
    static CAPA: RefCell<Option<Capa>> = const { RefCell::new(None) };
}

/// Ya hay un aviso de fotograma encolado en el hilo de GTK.
static AVISADO: AtomicBool = AtomicBool::new(false);

/// Mete la zona del vídeo, oculta, debajo del WebView de la ventana principal. Se llama en `setup`, en el hilo de GTK.
pub fn montar<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let ventana = app.get_webview_window("main").ok_or("no está la ventana principal")?;
    let caja = ventana.default_vbox().map_err(|e| e.to_string())?;
    let web = caja
        .children()
        .into_iter()
        .find(|h| h.type_().name() == "WebKitWebView")
        .ok_or("la ventana principal no tiene WebView")?;

    let area = gtk::GLArea::new();
    // Mostrar la ventana muestra todo lo que lleva dentro; el vídeo solo aparece cuando hay reproductor.
    area.set_no_show_all(true);
    area.set_auto_render(false);
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.connect_render(|area, _| {
        pintar(area);
        glib::Propagation::Stop
    });
    area.connect_resize(|area, _, _| area.queue_render());
    // La ventana se destruye con mpv vivo: el contexto de OpenGL se va con ella y el de mpv tiene que irse antes.
    area.connect_unrealize(|_| liberar());

    caja.remove(&web);
    let capa = gtk::Overlay::new();
    capa.add(&area);
    capa.add_overlay(&web);
    caja.pack_start(&capa, true, true, 0);
    poner_fondo(&caja)?;
    capa.show();
    CAPA.set(Some(Capa { area, render: None }));
    Ok(())
}

/// Fondo opaco detrás del vídeo y del WebView. Tauri hace transparente también la ventana, y se veía el escritorio al abrir
/// Mado y, al agrandarla, por los bordes hasta que el WebView pintaba la zona nueva.
fn poner_fondo(caja: &gtk::Box) -> Result<(), String> {
    let Color(r, g, b, _) = FONDO;
    let estilo = gtk::CssProvider::new();
    estilo.load_from_data(format!("box {{ background-color: rgb({r}, {g}, {b}); }}").as_bytes()).map_err(|e| e.to_string())?;
    caja.style_context().add_provider(&estilo, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    Ok(())
}

/// La carpeta de recursos: junto al ejecutable en desarrollo y dentro del AppImage al distribuirla.
pub fn carpeta_biblioteca<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().resource_dir().ok()
}

pub struct Superficie(());

impl Superficie {
    /// Enseña la zona del vídeo y comprueba que hay OpenGL. Va antes de crear mpv.
    pub fn crear<R: Runtime>(_app: &AppHandle<R>) -> Result<Superficie, String> {
        en_gtk(PLAZO_GTK, None, || {
            // SAFETY: cadena constante. mpv se niega a arrancar con otro formato de números, y GTK pone el del usuario.
            unsafe { libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr()) };
            let area = area()?;
            area.show();
            area.realize();
            area.make_current();
            match area.error() {
                None => Ok(()),
                Some(e) => {
                    area.hide();
                    Err(format!("no hay OpenGL para el vídeo: {e}"))
                }
            }
        })
        .unwrap_or_else(|| Err("la ventana no respondió a tiempo".into()))?;
        Ok(Superficie(()))
    }

    pub fn opciones(&self) -> Vec<(&'static str, String)> {
        vec![
            ("vo", "libmpv".to_owned()),
            // mpv 0.41 no verifica los certificados HTTPS si no se le pide; el de Windows, más nuevo, lo hace solo.
            ("tls-verify", "yes".to_owned()),
            // El nombre que enseña el mezclador de sonido del escritorio.
            ("audio-client-name", "Mado".to_owned()),
        ]
    }

    /// Une mpv, ya iniciado y sin vídeo cargado, con la zona del vídeo. Si falla, no queda nada que soltar.
    pub fn conectar(&self, lib: &'static Libmpv, h: *mut MpvHandle) -> Result<(), String> {
        let h = Mpv(h);
        // Una vez empezado se espera hasta el final: quien llama destruye mpv si esto falla.
        en_gtk(PLAZO_GTK, None, move || {
            let h = h;
            conectar_en_gtk(lib, h.0)
        })
        .unwrap_or_else(|| Err("la ventana no respondió a tiempo".into()))
    }

    /// Suelta el contexto de render y esconde la zona del vídeo. Con `false` no se pudo: mpv no se puede destruir, porque el
    /// contexto que aún lo usa quedaría apuntando a memoria liberada.
    pub fn soltar(&self) -> bool {
        en_gtk(PLAZO_SOLTAR, Some(PLAZO_SOLTAR), liberar).is_some()
    }
}

impl Drop for Superficie {
    fn drop(&mut self) {
        glib::MainContext::default().invoke(|| {
            if let Ok(area) = area() {
                area.hide();
            }
        });
    }
}

struct Mpv(*mut MpvHandle);
// SAFETY: la API de mpv se puede llamar desde cualquier hilo; crear el contexto de render, desde el de OpenGL.
unsafe impl Send for Mpv {}

/// Ejecuta `f` en el hilo de GTK y espera su resultado. `None`: no llegó a empezar en `plazo` (y ya no lo hará) o, si
/// `en_marcha` pone un tope, empezó y no acabó a tiempo.
fn en_gtk<T: Send + 'static>(
    plazo: Duration,
    en_marcha: Option<Duration>,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    let tomado = Arc::new(AtomicBool::new(false));
    let turno = Arc::clone(&tomado);
    glib::MainContext::default().invoke(move || {
        if !turno.swap(true, Ordering::AcqRel) {
            let _ = tx.send(f());
        }
    });
    if let Ok(v) = rx.recv_timeout(plazo) {
        return Some(v);
    }
    if !tomado.swap(true, Ordering::AcqRel) {
        return None;
    }
    match en_marcha {
        None => rx.recv().ok(),
        Some(tope) => rx.recv_timeout(tope).ok(),
    }
}

fn area() -> Result<gtk::GLArea, String> {
    CAPA.with_borrow(|c| c.as_ref().map(|c| c.area.clone())).ok_or_else(|| "la ventana no tiene zona de vídeo".into())
}

fn conectar_en_gtk(lib: &'static Libmpv, h: *mut MpvHandle) -> Result<(), String> {
    if CAPA.with_borrow(|c| c.as_ref().is_some_and(|c| c.render.is_some())) {
        return Err("la zona del vídeo aún la usa el reproductor anterior".into());
    }
    let area = area()?;
    area.make_current();
    let direccion = direcciones_de_gl()?;
    // SAFETY: `direccion` busca funciones de OpenGL por su nombre.
    let get_integerv = unsafe { direccion(c"glGetIntegerv".as_ptr()) };
    if get_integerv.is_null() {
        return Err("a OpenGL le falta glGetIntegerv".into());
    }
    // SAFETY: es `glGetIntegerv`, con esa firma en cualquier versión de OpenGL.
    let get_integerv = unsafe { std::mem::transmute::<*mut c_void, FnGetIntegerv>(get_integerv) };

    let mut inicio = InicioOpengl { direccion: buscar_funcion, datos: direccion as *mut c_void };
    let mut params = vec![
        Param { tipo: render::TIPO_API, datos: c"opengl".as_ptr().cast_mut().cast() },
        Param { tipo: render::INICIO_OPENGL, datos: (&raw mut inicio).cast() },
    ];
    // Con ella, la imagen decodificada por la tarjeta gráfica se pinta sin copiarla a memoria.
    if let Some(pantalla) = pantalla_wayland(&area) {
        params.push(Param { tipo: render::PANTALLA_WAYLAND, datos: pantalla });
    }
    params.push(Param { tipo: render::FIN, datos: std::ptr::null_mut() });

    let mut contexto = std::ptr::null_mut();
    // SAFETY: mpv iniciado, OpenGL activo en este hilo y lista terminada en `FIN` que vive hasta que vuelve la llamada.
    let codigo = unsafe { (lib.render.crear)(&raw mut contexto, h, params.as_mut_ptr()) };
    if codigo < 0 {
        return Err(format!("mpv no puede pintar en la ventana: {}", lib.texto_de_error(codigo)));
    }
    CAPA.with_borrow_mut(|c| {
        if let Some(c) = c {
            c.render = Some(Render { lib, contexto, get_integerv });
        }
    });
    // SAFETY: contexto recién creado; el aviso no usa sus datos.
    unsafe { (lib.render.fijar_aviso)(contexto, Some(hay_cambios), std::ptr::null_mut()) };
    Ok(())
}

/// Libera el contexto de render, si lo hay, y esconde la zona del vídeo.
fn liberar() {
    let Some((area, render)) = CAPA.with_borrow_mut(|c| c.as_mut().map(|c| (c.area.clone(), c.render.take()))) else {
        return;
    };
    if let Some(r) = render {
        area.make_current();
        // SAFETY: contexto válido, que ya nadie más puede ver, con OpenGL activo en su hilo. Tras quitar el aviso, mpv no
        // vuelve a llamarlo.
        unsafe {
            (r.lib.render.fijar_aviso)(r.contexto, None, std::ptr::null_mut());
            (r.lib.render.liberar)(r.contexto);
        }
    }
    area.hide();
}

/// mpv tiene algo nuevo. Llega desde sus hilos y con sus cerrojos tomados: aquí no se puede llamar a mpv.
unsafe extern "C" fn hay_cambios(_: *mut c_void) {
    if AVISADO.swap(true, Ordering::AcqRel) {
        return;
    }
    // Por delante del WebView: un fotograma tarde se ve.
    glib::MainContext::default().invoke_with_priority(glib::Priority::HIGH, || {
        AVISADO.store(false, Ordering::Release);
        let area = CAPA.with_borrow(|c| {
            let c = c.as_ref()?;
            let r = c.render.as_ref()?;
            // SAFETY: contexto válido mientras esté en `CAPA`, en su hilo.
            let cambios = unsafe { (r.lib.render.actualizar)(r.contexto) };
            (cambios & render::HAY_FOTOGRAMA != 0).then(|| c.area.clone())
        });
        if let Some(area) = area {
            area.queue_render();
        }
    });
}

/// Pinta el fotograma actual. GTK ya dejó activos el contexto de OpenGL y el FBO de `area`.
fn pintar(area: &gtk::GLArea) {
    CAPA.with_borrow(|c| {
        let Some(r) = c.as_ref().and_then(|c| c.render.as_ref()) else { return };
        let mut fbo = 0;
        // SAFETY: OpenGL activo y puntero de salida válido.
        unsafe { (r.get_integerv)(GL_DRAW_FRAMEBUFFER_BINDING, &raw mut fbo) };
        let escala = area.scale_factor();
        let mut destino =
            FboOpengl { fbo, ancho: area.allocated_width() * escala, alto: area.allocated_height() * escala, formato: 0 };
        let mut voltear: c_int = 1;
        // Esperar al momento exacto del fotograma pararía la interfaz: comparten hilo.
        let mut esperar: c_int = 0;
        let mut params = [
            Param { tipo: render::FBO_OPENGL, datos: (&raw mut destino).cast() },
            Param { tipo: render::VOLTEAR, datos: (&raw mut voltear).cast() },
            Param { tipo: render::ESPERAR_MOMENTO, datos: (&raw mut esperar).cast() },
            Param { tipo: render::FIN, datos: std::ptr::null_mut() },
        ];
        // SAFETY: contexto válido, en su hilo y con OpenGL activo; los parámetros viven hasta que vuelve la llamada.
        unsafe {
            (r.lib.render.pintar)(r.contexto, params.as_mut_ptr());
            (r.lib.render.pintado)(r.contexto);
        }
    });
}

/// `get_proc_address` de mpv: `datos` es la función que da `direcciones_de_gl`.
unsafe extern "C" fn buscar_funcion(datos: *mut c_void, nombre: *const c_char) -> *mut c_void {
    // SAFETY: `datos` se rellena en `conectar_en_gtk` con una `FnDireccion`, y `nombre` es una cadena C de mpv.
    unsafe { std::mem::transmute::<*mut c_void, FnDireccion>(datos)(nombre) }
}

/// Cómo se buscan las funciones del contexto de OpenGL activo: GTK usa EGL en Wayland y GLX en X11.
fn direcciones_de_gl() -> Result<FnDireccion, String> {
    /// # Safety
    /// `T` debe ser el tipo de la función.
    unsafe fn funcion<T: Copy>(biblioteca: &str, nombre: &str) -> Option<T> {
        // SAFETY: son las bibliotecas de OpenGL del sistema, que GTK ya tiene cargadas.
        let b = unsafe { Library::new(biblioteca) }.ok()?;
        // SAFETY: lo garantiza quien llama.
        let f = *unsafe { b.get::<T>(nombre.as_bytes()) }.ok()?;
        // La función tiene que seguir siendo válida: la biblioteca no se descarga nunca.
        std::mem::forget(b);
        Some(f)
    }
    type FnContextoActual = unsafe extern "C" fn() -> *mut c_void;
    // SAFETY: firmas de EGL y GLX; `eglGetCurrentContext` no recibe nada y se puede llamar siempre.
    unsafe {
        let con_egl = funcion::<FnContextoActual>("libEGL.so.1", "eglGetCurrentContext").is_some_and(|f| !f().is_null());
        if con_egl {
            funcion("libEGL.so.1", "eglGetProcAddress")
        } else {
            funcion("libGL.so.1", "glXGetProcAddressARB")
        }
    }
    .ok_or_else(|| "no se encontraron las funciones de OpenGL".into())
}

/// El `wl_display` de GTK, si la sesión es de Wayland. Se busca en tiempo de ejecución: un GTK sin Wayland no lo trae.
fn pantalla_wayland(area: &gtk::GLArea) -> Option<*mut c_void> {
    type FnPantalla = unsafe extern "C" fn(*mut gtk::gdk::ffi::GdkDisplay) -> *mut c_void;
    let pantalla = area.display();
    if pantalla.type_().name() != "GdkWaylandDisplay" {
        return None;
    }
    let proceso = libloading::os::unix::Library::this();
    // SAFETY: firma de `gdk/wayland/gdkwayland.h`.
    let f = unsafe { proceso.get::<FnPantalla>(b"gdk_wayland_display_get_wl_display") }.ok()?;
    // SAFETY: `pantalla` es un `GdkWaylandDisplay` vivo durante la llamada.
    let p = unsafe { f(pantalla.as_ptr()) };
    (!p.is_null()).then_some(p)
}

/// Evita que la pantalla se apague o se bloquee mientras se ve un episodio. En Windows lo hace mpv; con la API de render le
/// toca a la app.
pub struct Pantalla {
    viendo: Viendo,
    avisos: Option<mpsc::Sender<bool>>,
}

impl Pantalla {
    pub fn nueva() -> Pantalla {
        let (tx, rx) = mpsc::channel();
        // D-Bus puede tardar, así que va en su hilo. Termina solo cuando se destruye el reproductor.
        let hilo = std::thread::Builder::new().name("pantalla-despierta".into()).spawn(move || mantener_despierta(&rx));
        Pantalla { viendo: Viendo::default(), avisos: hilo.is_ok().then_some(tx) }
    }

    pub fn al_evento(&self, evento: &EventoMpv) {
        if let EventoMpv::Fin { .. } = evento {
            // mpv ya soltó el vídeo, pero glibc no devuelve esa memoria al sistema por su cuenta. Tarda unos milisegundos.
            // SAFETY: no recibe punteros y se puede llamar desde cualquier hilo.
            unsafe { libc::malloc_trim(0) };
        }
        if let (Some(viendo), Some(avisos)) = (self.viendo.cambio(evento), &self.avisos) {
            let _ = avisos.send(viendo);
        }
    }
}

/// Si hay un vídeo en marcha, según los eventos de mpv.
#[derive(Default)]
struct Viendo {
    con_video: Cell<bool>,
    pausa: Cell<bool>,
    ultimo: Cell<bool>,
}

impl Viendo {
    /// El estado nuevo, solo si cambió.
    fn cambio(&self, evento: &EventoMpv) -> Option<bool> {
        match evento {
            EventoMpv::Propiedad { nombre: "duration", valor } => self.con_video.set(!valor.is_null()),
            EventoMpv::Propiedad { nombre: "pause", valor } => self.pausa.set(valor.as_bool().unwrap_or(false)),
            EventoMpv::Fin { .. } => self.con_video.set(false),
            EventoMpv::Propiedad { .. } => {}
        }
        let ahora = self.con_video.get() && !self.pausa.get();
        (self.ultimo.replace(ahora) != ahora).then_some(ahora)
    }
}

fn mantener_despierta(avisos: &mpsc::Receiver<bool>) {
    let mut permiso = None;
    let mut avisado = false;
    for viendo in avisos {
        if viendo && permiso.is_none() {
            let respuesta = salvapantallas("Inhibit", &("Mado", "Reproduciendo un episodio").to_variant());
            permiso = respuesta.as_ref().ok().and_then(|r| r.try_child_get::<u32>(0).ok().flatten());
            if permiso.is_none() && !avisado {
                avisado = true;
                log::warn!("[mpv] la pantalla puede apagarse durante el vídeo: el escritorio no atiende la petición");
            }
        } else if !viendo && let Some(p) = permiso.take() {
            let _ = salvapantallas("UnInhibit", &(p,).to_variant());
        }
    }
    if let Some(p) = permiso {
        let _ = salvapantallas("UnInhibit", &(p,).to_variant());
    }
}

/// `org.freedesktop.ScreenSaver`, que ofrecen GNOME, KDE, Xfce, Cinnamon y MATE.
fn salvapantallas(metodo: &str, argumentos: &glib::Variant) -> Result<glib::Variant, glib::Error> {
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?.call_sync(
        Some("org.freedesktop.ScreenSaver"),
        "/org/freedesktop/ScreenSaver",
        "org.freedesktop.ScreenSaver",
        metodo,
        Some(argumentos),
        None,
        gio::DBusCallFlags::NONE,
        2000,
        gio::Cancellable::NONE,
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::{Value, json};

    fn propiedad(nombre: &'static str, valor: Value) -> EventoMpv {
        EventoMpv::Propiedad { nombre, valor }
    }

    #[test]
    fn pinta_mado_y_se_verifican_los_certificados() {
        let o = std::mem::ManuallyDrop::new(Superficie(())).opciones();
        for esperada in [("vo", "libmpv"), ("tls-verify", "yes")] {
            assert!(o.iter().any(|(n, v)| (*n, v.as_str()) == esperada), "falta {esperada:?}");
        }
    }

    #[test]
    fn la_pantalla_solo_se_mantiene_despierta_con_un_video_en_marcha() {
        let v = Viendo::default();
        assert_eq!(v.cambio(&propiedad("pause", json!(false))), None, "sin vídeo");
        assert_eq!(v.cambio(&propiedad("duration", json!(1440.0))), Some(true));
        assert_eq!(v.cambio(&propiedad("time-pos", json!(3.0))), None, "no se repite");
        assert_eq!(v.cambio(&propiedad("pause", json!(true))), Some(false));
        assert_eq!(v.cambio(&propiedad("pause", json!(false))), Some(true));
        assert_eq!(v.cambio(&EventoMpv::Fin { motivo: "stop" }), Some(false));
        assert_eq!(v.cambio(&propiedad("duration", Value::Null)), None);
    }

    /// Una sola prueba: el contexto principal es único en el proceso y las pruebas corren a la vez.
    #[test]
    fn un_encargo_devuelve_su_resultado_y_si_llega_tarde_no_se_ejecuta() {
        let contexto = glib::MainContext::default();
        let _mio = contexto.acquire().expect("el contexto principal está libre");

        let hilo = std::thread::spawn(|| en_gtk(Duration::from_secs(5), None, || 7));
        while !hilo.is_finished() {
            contexto.iteration(false);
        }
        assert_eq!(hilo.join().unwrap(), Some(7));

        // Nadie atiende el contexto mientras dura el plazo.
        let hecho = Arc::new(AtomicBool::new(false));
        let marca = Arc::clone(&hecho);
        let hilo = std::thread::spawn(move || {
            en_gtk(Duration::from_millis(50), None, move || marca.store(true, Ordering::SeqCst))
        });
        assert_eq!(hilo.join().unwrap(), None);
        while contexto.iteration(false) {}
        assert!(!hecho.load(Ordering::SeqCst));
    }
}
