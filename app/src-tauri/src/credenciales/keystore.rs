//! Android: `CredencialesPlugin.kt` cifra cada valor con una clave que no sale del Keystore.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use tauri::Wry;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};

static ALMACEN: OnceLock<PluginHandle<Wry>> = OnceLock::new();

#[derive(Serialize)]
struct Peticion<'a> {
    usuario: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    valor: Option<&'a str>,
}

#[derive(Deserialize)]
struct Respuesta {
    valor: Option<String>,
}

pub(crate) fn complemento() -> TauriPlugin<Wry> {
    Builder::new("credenciales")
        .setup(|_, api| {
            let _ = ALMACEN.set(api.register_android_plugin("dev.kristovzem.mado", "CredencialesPlugin")?);
            Ok(())
        })
        .build()
}

fn pedir(orden: &str, usuario: &str, valor: Option<&str>, fallo: &str) -> Result<Option<String>, String> {
    let almacen = ALMACEN.get().ok_or("el almacén de credenciales no está disponible")?;
    almacen.run_mobile_plugin::<Respuesta>(orden, Peticion { usuario, valor }).map(|r| r.valor).map_err(|e| {
        // El complemento solo manda el nombre de la excepción, nunca el valor.
        log::warn!("[credenciales] {orden}: {e}");
        fallo.to_string()
    })
}

pub(crate) fn guardar(usuario: &str, valor: &str) -> Result<(), String> {
    pedir("guardar", usuario, Some(valor), "no se pudo guardar el token en el almacén de credenciales").map(|_| ())
}

pub(crate) fn leer(usuario: &str) -> Result<Option<String>, String> {
    pedir("leer", usuario, None, "no se pudo leer el token del almacén de credenciales")
}

pub(crate) fn borrar(usuario: &str) -> Result<(), String> {
    pedir("borrar", usuario, None, "no se pudo borrar el token del almacén de credenciales").map(|_| ())
}
