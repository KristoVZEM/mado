//! Ayudas compartidas por las pruebas.

use std::sync::atomic::{AtomicU32, Ordering};

/// Dos carpetas absolutas en el sistema donde corren las pruebas. No hace falta que existan.
pub const RAIZ: &str = if cfg!(windows) { r"C:\Videos\Mado" } else { "/videos/Mado" };
pub const OTRA_RAIZ: &str = if cfg!(windows) { "E:/A" } else { "/otra/A" };

static SECUENCIA: AtomicU32 = AtomicU32::new(0);

/// Sufijo para archivos y carpetas temporales de prueba. El contador es necesario: las pruebas corren en hilos y el
/// reloj de Windows repite valores, así que con pid y hora dos pruebas compartían carpeta y una borraba la de la otra.
pub fn unico() -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    format!("{}-{nanos}-{}", std::process::id(), SECUENCIA.fetch_add(1, Ordering::Relaxed))
}

#[test]
fn unico_no_se_repite_entre_hilos() {
    let hilos: Vec<_> = (0..8).map(|_| std::thread::spawn(|| (0..2000).map(|_| unico()).collect::<Vec<_>>())).collect();
    let todos: Vec<String> = hilos.into_iter().flat_map(|h| h.join().unwrap()).collect();
    let distintos: std::collections::HashSet<_> = todos.iter().collect();
    assert_eq!(distintos.len(), todos.len());
}
