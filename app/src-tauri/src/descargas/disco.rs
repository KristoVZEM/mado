//! Mínimo de espacio libre y raíz accesible. Lo que depende del sistema está en `plataforma`.

use std::path::PathBuf;
use std::time::Duration;

pub const MIN_LIBRE: u64 = 1024 * 1024 * 1024;

pub async fn raiz_accesible(raiz: PathBuf, tope: Duration) -> Option<bool> {
    let tarea = tokio::task::spawn_blocking(move || raiz.is_dir());
    tokio::time::timeout(tope, tarea).await.ok().and_then(Result::ok)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn raiz_accesible_distingue() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let temporal = std::env::temp_dir();
        let ausente = temporal.join("mado-no-existe-seguro");
        assert_eq!(rt.block_on(raiz_accesible(temporal, Duration::from_secs(2))), Some(true));
        assert_eq!(rt.block_on(raiz_accesible(ausente, Duration::from_secs(2))), Some(false));
    }
}
