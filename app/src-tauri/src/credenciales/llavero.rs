//! Windows y Linux: el almacén de credenciales del sistema.

use crate::plataforma;
use keyring::Entry;

const SERVICIO: &str = crate::migracion::IDENTIFICADOR;

fn entrada(usuario: &str) -> Result<Entry, String> {
    Entry::new(SERVICIO, usuario).map_err(|e| explicar(&e, "no se pudo abrir el almacén de credenciales"))
}

pub(crate) fn guardar(usuario: &str, valor: &str) -> Result<(), String> {
    guardar_en(&entrada(usuario)?, valor)
}

pub(crate) fn leer(usuario: &str) -> Result<Option<String>, String> {
    leer_de(&entrada(usuario)?)
}

pub(crate) fn borrar(usuario: &str) -> Result<(), String> {
    borrar_de(&entrada(usuario)?)
}

/// El motivo que el usuario puede arreglar, si lo hay; si no, `generico`. Nunca incluye el valor.
fn explicar(e: &keyring::Error, generico: &str) -> String {
    plataforma::motivo_credenciales(e).unwrap_or(generico).to_string()
}

fn guardar_en(e: &Entry, valor: &str) -> Result<(), String> {
    let mut r = e.set_password(valor);
    if r.as_ref().is_err_and(plataforma::falta_llavero) {
        plataforma::crear_llavero()?;
        r = e.set_password(valor);
    }
    r.map_err(|e| explicar(&e, "no se pudo guardar el token en el almacén de credenciales"))
}

fn leer_de(e: &Entry) -> Result<Option<String>, String> {
    match e.get_password() {
        Ok(t) => Ok(Some(t)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) if plataforma::falta_llavero(&e) => Ok(None),
        Err(e) => Err(explicar(&e, "no se pudo leer el token del almacén de credenciales")),
    }
}

fn borrar_de(e: &Entry) -> Result<(), String> {
    match e.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) if plataforma::falta_llavero(&e) => Ok(()),
        Err(e) => Err(explicar(&e, "no se pudo borrar el token del almacén de credenciales")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Sin una característica del sistema, `keyring` compila con un almacén simulado que olvida el token.
    #[test]
    fn el_almacen_es_el_del_sistema_y_no_el_simulado() {
        use keyring::credential::CredentialPersistence;
        let p = keyring::default::default_credential_builder().persistence();
        assert!(matches!(p, CredentialPersistence::UntilDelete), "almacén sin persistencia");
    }

    /// Ubuntu con inicio de sesión automático: el llavero no existe hasta que alguien guarda algo.
    #[cfg(target_os = "linux")]
    #[test]
    fn sin_llavero_creado_no_hay_nada_guardado() {
        let e = Entry::new_with_credential(Box::new(keyring::mock::MockCredential::default()));
        let falla = || {
            let m: &keyring::mock::MockCredential = e.get_credential().downcast_ref().unwrap();
            m.set_error(keyring::Error::NoStorageAccess(Box::new(dbus_secret_service::Error::NoResult)));
        };
        falla();
        assert_eq!(leer_de(&e).unwrap(), None);
        falla();
        borrar_de(&e).unwrap();
    }

    /// Toca el almacén real (con otro nombre de servicio): se corre a mano con
    /// `cargo test --manifest-path app/src-tauri/Cargo.toml -- --ignored almacen_real`.
    #[test]
    #[ignore]
    fn guardar_leer_y_borrar_en_el_almacen_real() {
        let e = keyring::Entry::new("dev.kristovzem.mado.prueba", "anilist-token").unwrap();
        assert_eq!(leer_de(&e).unwrap(), None);
        guardar_en(&e, "abc.def-ghi_jkl").unwrap();
        assert_eq!(leer_de(&e).unwrap().as_deref(), Some("abc.def-ghi_jkl"));
        borrar_de(&e).unwrap();
        borrar_de(&e).unwrap(); // borrar de nuevo no es un error
        assert_eq!(leer_de(&e).unwrap(), None);
    }
}
