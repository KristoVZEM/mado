//! Windows: espacio en disco, Explorador, rutas y Administrador de credenciales.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use tauri::{AppHandle, Runtime};
use tauri_plugin_window_state::StateFlags;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Hubo versiones de Windows con el nombre `ukiku-pc`: hay datos que migrar.
pub(crate) const HUBO_NOMBRE_ANTERIOR: bool = true;

/// Lo que recuerda `tauri-plugin-window-state` de la ventana principal.
pub(crate) const ESTADO_DE_VENTANA: StateFlags =
    StateFlags::SIZE.union(StateFlags::POSITION).union(StateFlags::MAXIMIZED);

/// Ya lo hace el complemento.
pub(crate) fn recordar_tamano<R: Runtime>(_app: &AppHandle<R>) -> Result<(), String> {
    Ok(())
}

pub(crate) fn preparar_memoria() {}

pub(crate) fn preparar_entorno() {}

/// En Windows el instalador no cambia el entorno de la app.
pub(crate) fn entorno_del_sistema(_orden: &mut Command) {}

/// En Windows `libmpv-2.dll` no necesita nada antes de cargarse.
pub(crate) fn preparar_libmpv() {}

pub(crate) fn preparar_proceso() -> Result<(), String> {
    Ok(())
}

pub(crate) fn espacio_libre(ruta: &Path) -> Option<u64> {
    let ancha: Vec<u16> = ruta.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut libre: u64 = 0;
    // SAFETY: cadena terminada en NUL que vive hasta que vuelve la llamada; los punteros de salida son válidos o nulos.
    let ok = unsafe { GetDiskFreeSpaceExW(ancha.as_ptr(), &mut libre, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(libre)
}

/// Abre la carpeta en el Explorador. La ruta sale siempre de la base o de Tauri, nunca de la ventana.
pub(crate) fn abrir_carpeta(carpeta: &Path) -> Result<(), String> {
    if !carpeta.is_dir() {
        return Err("la carpeta no existe".into());
    }
    // Entre comillas y en crudo: el Explorador parte el argumento por comas, y una ruta de Windows no puede llevar `"`.
    std::process::Command::new("explorer")
        .raw_arg(format!("\"{}\"", carpeta.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Abre una dirección en el navegador predeterminado. Sale siempre de `enlace.rs`, nunca de la ventana.
pub(crate) fn abrir_en_navegador(direccion: &str) -> Result<(), String> {
    let ancho = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (accion, direccion) = (ancho("open"), ancho(direccion));
    let (nulo, sin_ventana) = (std::ptr::null(), std::ptr::null_mut());
    // SAFETY: cadenas terminadas en NUL que viven hasta que vuelve la llamada; lo demás admite nulos.
    let r = unsafe { ShellExecuteW(sin_ventana, accion.as_ptr(), direccion.as_ptr(), nulo, nulo, SW_SHOWNORMAL) };
    // Por herencia de Windows de 16 bits, hasta 32 es un código de error.
    if r as usize > 32 { Ok(()) } else { Err(format!("no se pudo abrir el navegador (código {})", r as usize)) }
}

/// `mado://` lo registra el instalador y lo quita al desinstalar (`plugins.deep-link` en `tauri.conf.json`).
pub(crate) fn registrar_enlace() -> Result<(), String> {
    Ok(())
}

/// Mismo texto para la misma carpeta: `/` pasa a `\` y sin separador final, salvo la raíz de una unidad (`C:\`).
/// Las rutas literales (`\\?\…`) no cambian sus `/`, que ahí son parte del nombre.
pub(crate) fn normalizar_raiz(texto: &str) -> String {
    let mut s = if texto.starts_with(r"\\?\") { texto.to_string() } else { texto.replace('/', "\\") };
    while s.ends_with('\\') && !es_raiz_de_unidad(&s) {
        s.pop();
    }
    s
}

fn es_raiz_de_unidad(s: &str) -> bool {
    let b = s.strip_prefix(r"\\?\").unwrap_or(s).as_bytes();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// Los mensajes genéricos ya sirven en Windows: el Administrador de credenciales siempre está.
pub(crate) fn motivo_credenciales(_: &keyring::Error) -> Option<&'static str> {
    None
}

/// En Windows el almacén existe siempre.
pub(crate) fn falta_llavero(_: &keyring::Error) -> bool {
    false
}

pub(crate) fn crear_llavero() -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_unidad_no_hay_dato_de_espacio() {
        assert_eq!(espacio_libre(Path::new("Z:\\no\\existe\\seguro")), None);
    }

    #[test]
    fn normalizar_la_raiz_quita_el_separador_final() {
        assert_eq!(normalizar_raiz(r"C:\Videos\Mado\"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz(r"C:\Videos\Mado"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz(r"C:\Videos\Mado\\\"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz("C:/Videos/Mado/"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz(r"C:\"), r"C:\", "la raíz de una unidad conserva su separador");
        assert_eq!(normalizar_raiz(r"C:\\"), r"C:\");
        assert_eq!(normalizar_raiz("d:/"), r"d:\");
        assert_eq!(normalizar_raiz(r"\\nas\anime\"), r"\\nas\anime");
        assert_eq!(normalizar_raiz(r"\\?\C:\"), r"\\?\C:\");
        assert_eq!(normalizar_raiz(r"\\?\C:\Mado\"), r"\\?\C:\Mado");
    }
}
