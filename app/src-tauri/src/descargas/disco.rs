//! Espacio libre, raíz accesible y abrir el Explorador. Solo Windows (como la app).

use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

pub const MIN_LIBRE: u64 = 1024 * 1024 * 1024;

pub fn espacio_libre(ruta: &Path) -> Option<u64> {
    let ancha: Vec<u16> = ruta.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut libre: u64 = 0;
    // SAFETY: cadena terminada en NUL que vive hasta que vuelve la llamada; los punteros de salida son válidos o nulos.
    let ok = unsafe { GetDiskFreeSpaceExW(ancha.as_ptr(), &mut libre, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(libre)
}

pub async fn raiz_accesible(raiz: PathBuf, tope: Duration) -> Option<bool> {
    let tarea = tokio::task::spawn_blocking(move || raiz.is_dir());
    tokio::time::timeout(tope, tarea).await.ok().and_then(Result::ok)
}

/// Abre la carpeta en el Explorador. La ruta sale siempre de la base, nunca de la ventana.
pub fn abrir_en_explorador(carpeta: &Path) -> Result<(), String> {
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

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn hay_espacio_en_la_carpeta_temporal() {
        assert!(espacio_libre(&std::env::temp_dir()).unwrap() > 0);
        assert_eq!(espacio_libre(Path::new("Z:\\no\\existe\\seguro")), None);
    }
    #[test]
    fn raiz_accesible_distingue() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        assert_eq!(rt.block_on(raiz_accesible(std::env::temp_dir(), Duration::from_secs(2))), Some(true));
        assert_eq!(rt.block_on(raiz_accesible(PathBuf::from("Z:\\no\\existe"), Duration::from_secs(2))), Some(false));
    }
}
