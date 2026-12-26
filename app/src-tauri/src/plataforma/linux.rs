//! Linux: tamaño de la ventana, gestor de archivos, límite de descriptores y llavero del sistema.

use gtk::gdk::WindowState;
use gtk::glib;
use gtk::prelude::*;
use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_window_state::StateFlags;

/// En Linux nunca hubo una versión con el nombre `ukiku-pc`: no hay nada que migrar.
pub(crate) const HUBO_NOMBRE_ANTERIOR: bool = false;

/// Lo que recuerda `tauri-plugin-window-state` de la ventana principal. El tamaño no: en Wayland lo mide con la sombra y la
/// barra de título y luego se lo aplica al contenido, así que la ventana crecería cada vez que se abre.
pub(crate) const ESTADO_DE_VENTANA: StateFlags = StateFlags::POSITION.union(StateFlags::MAXIMIZED);

/// Lo que tiene que pasar sin cambios de tamaño para guardarlo: al arrastrar el borde llegan muchos seguidos, y al maximizar
/// en X11 el tamaño puede llegar antes que el estado.
const TAMANO_ASENTADO: Duration = Duration::from_millis(300);

/// Devuelve a la ventana principal el tamaño de la última vez y lo guarda cuando cambia, sin contar los de maximizada, a
/// pantalla completa o pegada a un lado. Se llama en `setup`, en el hilo de GTK.
pub(crate) fn recordar_tamano<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let ventana = app.get_webview_window("main").ok_or("no está la ventana principal")?;
    let ventana = ventana.gtk_window().map_err(|e| e.to_string())?;
    let archivo = app.path().app_config_dir().map_err(|e| e.to_string())?.join("tamano-ventana.json");
    let guardado = Rc::new(Cell::new(leer_tamano(&archivo)));
    if let Some((ancho, alto)) = guardado.get() {
        ventana.resize(ancho, alto);
    }
    let espera = Rc::new(RefCell::new(None::<glib::SourceId>));
    ventana.connect_configure_event(move |ventana, _| {
        if let Some(anterior) = espera.take() {
            anterior.remove();
        }
        let (ventana, archivo, guardado, turno) = (ventana.clone(), archivo.clone(), guardado.clone(), espera.clone());
        espera.replace(Some(glib::timeout_add_local_once(TAMANO_ASENTADO, move || {
            turno.take();
            let tamano = ventana.size();
            if !esta_suelta(&ventana) || guardado.replace(Some(tamano)) == Some(tamano) {
                return;
            }
            if let Err(e) = guardar_tamano(&archivo, tamano) {
                log::warn!("[plataforma] no se pudo guardar el tamaño de la ventana: {e}");
            }
        })));
        false
    });
    Ok(())
}

/// Si el tamaño que tiene la ventana es el que eligió el usuario.
fn esta_suelta(ventana: &gtk::ApplicationWindow) -> bool {
    let ajena = WindowState::MAXIMIZED
        | WindowState::FULLSCREEN
        | WindowState::ICONIFIED
        | WindowState::WITHDRAWN
        | WindowState::TILED
        | WindowState::TOP_TILED
        | WindowState::RIGHT_TILED
        | WindowState::BOTTOM_TILED
        | WindowState::LEFT_TILED;
    ventana.window().is_some_and(|v| !v.state().intersects(ajena))
}

fn leer_tamano(archivo: &Path) -> Option<(i32, i32)> {
    let texto = std::fs::read_to_string(archivo).ok()?;
    serde_json::from_str(&texto).ok().filter(|(ancho, alto)| *ancho > 0 && *alto > 0)
}

fn guardar_tamano(archivo: &Path, tamano: (i32, i32)) -> std::io::Result<()> {
    if let Some(carpeta) = archivo.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    std::fs::write(archivo, serde_json::to_string(&tamano)?)
}

/// Limita las zonas de memoria de glibc. Por defecto hay casi una por hilo, y las que usan los de mpv se quedan medio vacías
/// sin devolver nada al sistema. Va lo primero: las que ya existan no se quitan.
pub(crate) fn preparar_memoria() {
    // SAFETY: solo cambia un ajuste interno de glibc. Si no lo acepta, todo sigue como estaba.
    unsafe { libc::mallopt(libc::M_ARENA_MAX, 2) };
}

/// Le da a Mado su propio índice de GStreamer cuando va en un AppImage. WebKit usa los complementos de dentro del paquete, y el
/// índice de siempre lo comparten todas las apps: cada una borraría lo de la otra y tendría que volver a buscar los suyos.
pub(crate) fn preparar_entorno() {
    if std::env::var_os("APPDIR").is_none() {
        return;
    }
    if let Some(indice) = indice_de_gstreamer(std::env::var_os("XDG_CACHE_HOME"), std::env::var_os("HOME")) {
        // SAFETY: es de lo primero que hace la app: aún no hay otros hilos que lean el entorno.
        unsafe { std::env::set_var("GST_REGISTRY_1_0", indice) };
    }
}

fn indice_de_gstreamer(cache: Option<OsString>, casa: Option<OsString>) -> Option<PathBuf> {
    // Una ruta relativa en XDG_CACHE_HOME no vale, según su especificación.
    let cache = cache.map(PathBuf::from).filter(|c| c.is_absolute()).or_else(|| Some(PathBuf::from(casa?).join(".cache")))?;
    Some(cache.join("dev.kristovzem.mado").join("gstreamer.bin"))
}

/// Sube el límite de archivos abiertos hasta el máximo que permite el sistema. Con el de fábrica (1024), una pérdida de
/// descriptores al pintar congela el vídeo: pasa en menos de un minuto con mpv 0.41 sin el parche que lleva la de Mado.
pub(crate) fn preparar_proceso() -> Result<(), String> {
    let mut limite = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: puntero a una estructura propia y válida.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limite) } != 0 {
        return Err(format!("no se pudo leer: {}", std::io::Error::last_os_error()));
    }
    limite.rlim_cur = limite.rlim_max;
    // SAFETY: igual que arriba; no se pide más que el máximo que dio el sistema.
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limite) } != 0 {
        return Err(format!("no se pudo subir: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

/// Las bibliotecas con las que mpv descodifica con la gráfica, en el orden en que dependen unas de otras.
const LIBVA: [&str; 3] = ["libva.so.2", "libva-drm.so.2", "libva-wayland.so.2"];

/// Dónde las deja cada familia de distribuciones: Fedora y openSUSE, Debian y Ubuntu, y Arch.
const CARPETAS_DEL_SISTEMA: [&str; 3] = ["/usr/lib64", "/usr/lib/x86_64-linux-gnu", "/usr/lib"];

/// Se llama antes de cargar libmpv. El AppImage lleva la libva de la distribución donde se compila, que no sirve con los
/// controladores de otra: los busca en otra carpeta y no acepta los que sean más nuevos que ella, y sin eso el vídeo se
/// descodifica por software. Con la del sistema ya cargada, libmpv usa esa. La de dentro queda para quien no la tenga.
pub(crate) fn preparar_libmpv() {
    for carpeta in CARPETAS_DEL_SISTEMA.map(Path::new) {
        let rutas = LIBVA.map(|nombre| carpeta.join(nombre));
        if !rutas.iter().all(|r| r.exists()) {
            continue;
        }
        // SAFETY: son bibliotecas del sistema, las mismas que cargaría libmpv fuera de un AppImage.
        let cargadas = rutas.map(|r| unsafe { Library::open(Some(r), RTLD_NOW | RTLD_GLOBAL) });
        // Se quedan cargadas hasta que se cierre Mado: libmpv las usa por su nombre.
        if cargadas.map(|b| b.map(std::mem::forget)).iter().all(Result::is_ok) {
            return;
        }
    }
    log::warn!("[plataforma] el sistema no tiene libva: puede que el vídeo se descodifique por software");
}

/// Abre la carpeta en el gestor de archivos. La ruta sale siempre de la base o de Tauri, nunca de la ventana.
pub(crate) fn abrir_carpeta(carpeta: &Path) -> Result<(), String> {
    if !carpeta.is_dir() {
        return Err("la carpeta no existe".into());
    }
    let mut orden = Command::new("xdg-open");
    orden.arg(carpeta).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    entorno_del_sistema(&mut orden);
    let mut hijo = orden.spawn().map_err(|e| format!("no se pudo abrir el gestor de archivos: {}", e.kind()))?;
    // Alguien tiene que recoger el proceso al terminar, y `xdg-open` puede tardar lo que tarde el gestor de archivos.
    std::thread::spawn(move || hijo.wait());
    Ok(())
}

/// Abre una dirección en el navegador predeterminado. Sale siempre de `enlace.rs`, nunca de la ventana.
pub(crate) fn abrir_en_navegador(direccion: &str) -> Result<(), String> {
    let mut orden = Command::new("xdg-open");
    orden.arg(direccion).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    entorno_del_sistema(&mut orden);
    let mut hijo = orden.spawn().map_err(|e| format!("no se pudo abrir el navegador: {}", e.kind()))?;
    // Sin navegador, `xdg-open` termina enseguida con un error. Si el navegador lo abre él, no termina hasta que se cierre.
    let limite = Instant::now() + Duration::from_secs(2);
    while Instant::now() < limite {
        match hijo.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(_)) => return Err("no se encontró un navegador".into()),
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    std::thread::spawn(move || hijo.wait());
    Ok(())
}

/// El archivo que le dice al escritorio que los enlaces `mado://` los abre Mado.
const ARCHIVO_ENLACE: &str = "dev.kristovzem.mado-enlace.desktop";

/// Un AppImage no se instala: el enlace lo registra Mado para el usuario. Se hace cada vez que se va a usar, porque el archivo
/// puede haber cambiado de sitio.
pub(crate) fn registrar_enlace() -> Result<(), String> {
    let fallo = |e: std::io::Error| format!("no se pudo registrar el enlace de Mado: {}", e.kind());
    let programa = match std::env::var_os("APPIMAGE").filter(|a| !a.is_empty()) {
        Some(a) => PathBuf::from(a),
        None => std::env::current_exe().map_err(fallo)?,
    };
    let contenido = archivo_de_enlace(&programa).ok_or("la ruta de Mado tiene caracteres que el sistema no admite")?;
    let datos = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|d| d.is_absolute());
    let datos = datos.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    let carpeta = datos.ok_or("no se encontró la carpeta del usuario")?.join("applications");
    std::fs::create_dir_all(&carpeta).map_err(fallo)?;
    std::fs::write(carpeta.join(ARCHIVO_ENLACE), contenido).map_err(fallo)?;
    // Algunos escritorios solo miran este índice. No todos los sistemas traen el programa, y sin él basta con `xdg-mime`.
    let _ = orden_del_sistema("update-desktop-database").arg(&carpeta).status();
    let hecho = orden_del_sistema("xdg-mime").args(["default", ARCHIVO_ENLACE, "x-scheme-handler/mado"]).status();
    if hecho.map_err(fallo)?.success() { Ok(()) } else { Err("no se pudo registrar el enlace de Mado".into()) }
}

fn orden_del_sistema(programa: &str) -> Command {
    let mut orden = Command::new(programa);
    orden.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    entorno_del_sistema(&mut orden);
    orden
}

/// `NoDisplay`: no es otra entrada del menú, solo dice quién abre el enlace.
fn archivo_de_enlace(programa: &Path) -> Option<String> {
    let ruta = programa.to_str().filter(|r| !r.chars().any(char::is_control))?;
    let mut exec = String::new();
    for c in ruta.chars() {
        match c {
            // Dos veces: la barra que escapa dentro de las comillas también se escapa en el valor.
            '\\' => exec.push_str(r"\\\\"),
            '"' | '`' | '$' => exec.extend(['\\', '\\', c]),
            '%' => exec.push_str("%%"),
            _ => exec.push(c),
        }
    }
    Some(format!(
        "[Desktop Entry]\nType=Application\nName=Mado\nExec=\"{exec}\" %u\nTerminal=false\nNoDisplay=true\n\
         MimeType=x-scheme-handler/mado;\n"
    ))
}

/// Quita del entorno de otro programa lo que pone el AppImage: apunta a bibliotecas de dentro del paquete, que no son las
/// de ese programa.
pub(crate) fn entorno_del_sistema(orden: &mut Command) {
    let Some(appdir) = std::env::var("APPDIR").ok().filter(|a| !a.is_empty()) else { return };
    for (nombre, valor) in cambios_de_entorno(std::env::vars_os(), &appdir) {
        match valor {
            Some(v) => orden.env(nombre, v),
            None => orden.env_remove(nombre),
        };
    }
}

/// Las variables que cambia `entorno_del_sistema` si el paquete está en `appdir`. `None` = quitar la variable.
fn cambios_de_entorno(
    variables: impl Iterator<Item = (OsString, OsString)>,
    appdir: &str,
) -> Vec<(OsString, Option<OsString>)> {
    let dentro = format!("{}/", appdir.trim_end_matches('/'));
    variables
        .filter_map(|(nombre, valor)| {
            if ["APPDIR", "APPIMAGE", "ARGV0"].iter().any(|n| nombre == *n) {
                return Some((nombre, None));
            }
            let texto = valor.to_str()?;
            let es_del_paquete = |parte: &&str| format!("{}/", parte.trim_end_matches('/')).starts_with(&dentro);
            if !texto.split(':').any(|p| es_del_paquete(&p)) {
                return None;
            }
            let resto = texto.split(':').filter(|p| !p.is_empty() && !es_del_paquete(p)).collect::<Vec<_>>().join(":");
            Some((nombre, (!resto.is_empty()).then(|| resto.into())))
        })
        .collect()
}

/// Explica los fallos del llavero que el usuario puede arreglar.
pub(crate) fn motivo_credenciales(e: &keyring::Error) -> Option<&'static str> {
    match e {
        keyring::Error::PlatformFailure(_) => {
            Some("no hay un llavero del sistema disponible (GNOME Keyring o KWallet)")
        }
        keyring::Error::NoStorageAccess(_) => Some("el llavero del sistema está bloqueado"),
        _ => None,
    }
}

/// El llavero predeterminado aún no existe. Pasa en Ubuntu con inicio de sesión automático, hasta que una app guarda
/// algo. `keyring` no lo crea: da el mismo error que con un llavero bloqueado.
pub(crate) fn falta_llavero(e: &keyring::Error) -> bool {
    matches!(e, keyring::Error::NoStorageAccess(x)
        if matches!(x.downcast_ref(), Some(dbus_secret_service::Error::NoResult)))
}

/// Crea el llavero predeterminado. El sistema abre su propia ventana para que el usuario elija la contraseña, y esto
/// espera a que responda. El nombre es el que usan las demás apps cuando les toca crearlo.
pub(crate) fn crear_llavero() -> Result<(), String> {
    use dbus_secret_service::{EncryptionType, Error, SecretService};
    SecretService::connect(EncryptionType::Dh)
        .and_then(|s| s.create_collection("Default keyring", "default").map(|_| ()))
        .map_err(|e| match e {
            Error::Prompt => "se canceló la creación del llavero del sistema".into(),
            _ => "no se pudo crear el llavero del sistema".into(),
        })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_tamano_guardado_se_lee_igual_y_uno_estropeado_se_ignora() {
        let archivo = std::env::temp_dir().join(format!("mado-tamano-{}", std::process::id())).join("tamano-ventana.json");
        assert_eq!(leer_tamano(&archivo), None);
        guardar_tamano(&archivo, (1100, 680)).unwrap();
        assert_eq!(leer_tamano(&archivo), Some((1100, 680)));
        for malo in ["", "{}", "[0,680]", "[1100,-1]"] {
            std::fs::write(&archivo, malo).unwrap();
            assert_eq!(leer_tamano(&archivo), None, "{malo:?}");
        }
        std::fs::remove_dir_all(archivo.parent().unwrap()).unwrap();
    }

    #[test]
    fn el_indice_de_gstreamer_va_en_la_cache_de_mado() {
        let v = |x: &str| Some(OsString::from(x));
        let ruta = |x: &str| Some(PathBuf::from(x));
        assert_eq!(indice_de_gstreamer(v("/c"), v("/home/ana")), ruta("/c/dev.kristovzem.mado/gstreamer.bin"));
        let en_casa = ruta("/home/ana/.cache/dev.kristovzem.mado/gstreamer.bin");
        assert_eq!(indice_de_gstreamer(None, v("/home/ana")), en_casa);
        assert_eq!(indice_de_gstreamer(v("rel"), v("/home/ana")), en_casa);
        assert_eq!(indice_de_gstreamer(None, None), None);
    }

    #[test]
    fn preparar_el_proceso_deja_el_limite_en_el_maximo() {
        preparar_proceso().unwrap();
        let mut limite = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        // SAFETY: puntero a una estructura propia y válida.
        assert_eq!(unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limite) }, 0);
        assert_eq!(limite.rlim_cur, limite.rlim_max);
    }

    #[test]
    fn el_entorno_del_appimage_no_llega_al_gestor_de_archivos() {
        let v = |n: &str, x: &str| (OsString::from(n), OsString::from(x));
        let entorno = [
            v("LD_LIBRARY_PATH", "/tmp/.mount_Mado1/usr/lib"),
            v("XDG_DATA_DIRS", "/tmp/.mount_Mado1/usr/share:/usr/local/share:/usr/share"),
            v("PATH", "/usr/bin:/tmp/.mount_Mado1/usr/bin/:/bin"),
            v("HOME", "/home/ana"),
            v("OTRA", "/tmp/.mount_Mado10/usr"),
            v("APPDIR", "/tmp/.mount_Mado1"),
            v("APPIMAGE", "/home/ana/Mado.AppImage"),
        ];
        let c = cambios_de_entorno(entorno.into_iter(), "/tmp/.mount_Mado1");
        let s = |n: &str, x: Option<&str>| (OsString::from(n), x.map(OsString::from));
        assert_eq!(
            c,
            [
                s("LD_LIBRARY_PATH", None),
                s("XDG_DATA_DIRS", Some("/usr/local/share:/usr/share")),
                s("PATH", Some("/usr/bin:/bin")),
                s("APPDIR", None),
                s("APPIMAGE", None),
            ]
        );
    }

    #[test]
    fn el_archivo_del_enlace_abre_este_mado_aunque_la_ruta_tenga_simbolos() {
        let exec = |ruta: &str| {
            let t = archivo_de_enlace(Path::new(ruta)).unwrap();
            assert!(t.contains("\nMimeType=x-scheme-handler/mado;\n") && t.contains("\nNoDisplay=true\n"));
            t.lines().find_map(|l| l.strip_prefix("Exec=")).unwrap().to_string()
        };
        assert_eq!(exec("/home/ana/Mis apps/Mado.AppImage"), r#""/home/ana/Mis apps/Mado.AppImage" %u"#);
        assert_eq!(exec("/a/50% $x"), r#""/a/50%% \\$x" %u"#);
        assert_eq!(exec(r#"/a/"b\c"#), r#""/a/\\"b\\\\c" %u"#);
        assert_eq!(archivo_de_enlace(Path::new("/a/b\nExec=otro")), None);
    }

    #[test]
    fn los_fallos_del_llavero_se_explican() {
        let fallo = || Box::new(std::io::Error::other("x"));
        assert!(motivo_credenciales(&keyring::Error::PlatformFailure(fallo())).unwrap().contains("no hay un llavero"));
        assert!(motivo_credenciales(&keyring::Error::NoStorageAccess(fallo())).unwrap().contains("bloqueado"));
        assert_eq!(motivo_credenciales(&keyring::Error::NoEntry), None);
    }

    #[test]
    fn un_llavero_sin_crear_no_es_un_llavero_bloqueado() {
        let sin_acceso = |e: dbus_secret_service::Error| keyring::Error::NoStorageAccess(Box::new(e));
        assert!(falta_llavero(&sin_acceso(dbus_secret_service::Error::NoResult)));
        assert!(!falta_llavero(&sin_acceso(dbus_secret_service::Error::Locked)));
        assert!(!falta_llavero(&sin_acceso(dbus_secret_service::Error::Prompt)));
        assert!(!falta_llavero(&keyring::Error::NoEntry));
    }
}
