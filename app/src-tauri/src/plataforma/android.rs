//! Android: abrir el navegador y recibir los enlaces `mado://` (`EnlacePlugin.kt`).

use serde::de::IgnoredAny;
use serde_json::{Value, json};
use std::sync::OnceLock;
use tauri::Wry;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};

static ENLACE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

pub(crate) fn complemento() -> TauriPlugin<Wry> {
    Builder::new("enlace")
        .setup(|_, api| {
            let _ = ENLACE.set(api.register_android_plugin("dev.kristovzem.mado", "EnlacePlugin")?);
            Ok(())
        })
        .build()
}

/// Los errores no dan detalles: podrían llevar el enlace, y con él el token.
fn pedir(orden: &str, datos: Value, fallo: &str) -> Result<(), String> {
    let enlace = ENLACE.get().ok_or(fallo)?;
    enlace.run_mobile_plugin::<IgnoredAny>(orden, datos).map(|_| ()).map_err(|_| fallo.into())
}

/// Abre una dirección en el navegador predeterminado. Sale siempre de `enlace.rs`, nunca de la ventana.
pub(crate) fn abrir_en_navegador(direccion: &str) -> Result<(), String> {
    pedir("abrir", json!({ "direccion": direccion }), "no se encontró un navegador")
}

/// Lo declara `AndroidManifest.xml`.
pub(crate) fn registrar_enlace() -> Result<(), String> {
    Ok(())
}

pub(crate) fn escuchar_enlaces(al_llegar: impl Fn(String) + Send + Sync + 'static) -> Result<(), String> {
    let canal = Channel::<Value>::new(move |cuerpo| {
        if let InvokeResponseBody::Json(texto) = cuerpo
            && let Ok(Value::Object(mut mensaje)) = serde_json::from_str(&texto)
            && let Some(Value::String(enlace)) = mensaje.remove("direccion")
        {
            al_llegar(enlace);
        }
        Ok(())
    });
    pedir("escuchar", json!({ "canal": canal }), "no se pudo preparar la vuelta del navegador")
}
