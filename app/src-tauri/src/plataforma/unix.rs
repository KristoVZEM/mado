//! Lo común a Linux y Android: espacio en disco y rutas.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub(crate) fn espacio_libre(ruta: &Path) -> Option<u64> {
    let ruta = CString::new(ruta.as_os_str().as_bytes()).ok()?;
    let mut datos = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: cadena C que vive hasta que vuelve la llamada y puntero de salida válido.
    if unsafe { libc::statvfs(ruta.as_ptr(), datos.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: `statvfs` devolvió 0, así que rellenó la estructura.
    let datos = unsafe { datos.assume_init() };
    Some(datos.f_bavail.saturating_mul(datos.f_frsize))
}

/// Mismo texto para la misma carpeta: sin `/` final, salvo la raíz. `\` es un carácter normal y no se toca.
pub(crate) fn normalizar_raiz(texto: &str) -> String {
    let s = texto.trim_end_matches('/');
    if s.is_empty() && texto.starts_with('/') { "/".into() } else { s.into() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_ruta_que_no_existe_no_tiene_dato_de_espacio() {
        assert_eq!(espacio_libre(Path::new("/no/existe/seguro")), None);
    }

    #[test]
    fn normalizar_la_raiz_quita_la_barra_final() {
        assert_eq!(normalizar_raiz("/home/ana/Vídeos/Mado/"), "/home/ana/Vídeos/Mado");
        assert_eq!(normalizar_raiz("/home/ana/Vídeos/Mado"), "/home/ana/Vídeos/Mado");
        assert_eq!(normalizar_raiz("/datos///"), "/datos");
        assert_eq!(normalizar_raiz("/"), "/");
        assert_eq!(normalizar_raiz("//"), "/");
        assert_eq!(normalizar_raiz(r"/datos/a\b"), r"/datos/a\b", "la barra invertida es parte del nombre");
        assert_eq!(normalizar_raiz(""), "");
    }
}
