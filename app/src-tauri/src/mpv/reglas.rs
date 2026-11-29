//! Lista cerrada de lo que la ventana puede pedir a mpv y traducción de sus eventos. Lógica pura, sin FFI.

use serde_json::Value;

/// Valores de `hwdec` que ofrece Ajustes (`HWDECS` en `app/src/lib/reproduccion.ts`).
pub const HWDECS: [&str; 3] = ["auto-safe", "auto-copy", "no"];

/// Un valor ya validado, listo para `mpv_set_property`.
#[derive(Debug, Clone, PartialEq)]
pub enum ValorMpv {
    Flag(bool),
    Double(f64),
    Texto(String),
}

fn invalido(campo: &str) -> String {
    format!("valor no válido para {campo}")
}

/// Un nombre que llega de la ventana se recorta antes de ponerlo en un mensaje.
fn nombre_corto(nombre: &str) -> String {
    nombre.chars().take(40).collect()
}

pub fn validar_hwdec(valor: &str) -> Result<&'static str, String> {
    HWDECS.iter().copied().find(|h| *h == valor).ok_or_else(|| invalido("hwdec"))
}

/// Las únicas propiedades que la ventana puede cambiar, cada una con su tipo y su rango.
pub fn validar_propiedad(nombre: &str, valor: &Value) -> Result<ValorMpv, String> {
    let en_rango = |min: f64, max: f64| {
        valor
            .as_f64()
            .filter(|v| v.is_finite() && (min..=max).contains(v))
            .map(ValorMpv::Double)
            .ok_or_else(|| invalido(nombre))
    };
    match nombre {
        "pause" | "mute" | "keepaspect" => valor.as_bool().map(ValorMpv::Flag).ok_or_else(|| invalido(nombre)),
        "volume" => en_rango(0.0, 100.0),
        "speed" => en_rango(0.25, 4.0),
        "panscan" => en_rango(0.0, 1.0),
        "hwdec" => validar_hwdec(valor.as_str().unwrap_or("")).map(|h| ValorMpv::Texto(h.to_owned())),
        _ => Err(format!("propiedad no permitida: {}", nombre_corto(nombre))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flags_validos_y_tipo_equivocado() {
        for p in ["pause", "mute", "keepaspect"] {
            assert_eq!(validar_propiedad(p, &json!(true)), Ok(ValorMpv::Flag(true)));
            assert_eq!(validar_propiedad(p, &json!(false)), Ok(ValorMpv::Flag(false)));
            assert!(validar_propiedad(p, &json!(1)).is_err(), "{p} con número");
            assert!(validar_propiedad(p, &json!("yes")).is_err(), "{p} con texto");
        }
    }

    #[test]
    fn numeros_dentro_y_fuera_de_rango() {
        assert_eq!(validar_propiedad("volume", &json!(0)), Ok(ValorMpv::Double(0.0)));
        assert_eq!(validar_propiedad("volume", &json!(100)), Ok(ValorMpv::Double(100.0)));
        assert!(validar_propiedad("volume", &json!(101)).is_err());
        assert!(validar_propiedad("volume", &json!(-1)).is_err());
        assert_eq!(validar_propiedad("speed", &json!(1.25)), Ok(ValorMpv::Double(1.25)));
        assert!(validar_propiedad("speed", &json!(0.1)).is_err());
        assert!(validar_propiedad("speed", &json!(5)).is_err());
        assert_eq!(validar_propiedad("panscan", &json!(1)), Ok(ValorMpv::Double(1.0)));
        assert!(validar_propiedad("panscan", &json!(1.5)).is_err());
        assert!(validar_propiedad("volume", &json!(true)).is_err());
        assert!(validar_propiedad("volume", &json!(null)).is_err());
    }

    #[test]
    fn hwdec_solo_los_de_ajustes() {
        for h in HWDECS {
            assert_eq!(validar_propiedad("hwdec", &json!(h)), Ok(ValorMpv::Texto(h.to_owned())));
        }
        assert!(validar_propiedad("hwdec", &json!("d3d11va")).is_err());
        assert!(validar_propiedad("hwdec", &json!(1)).is_err());
        assert_eq!(validar_hwdec("auto-safe"), Ok("auto-safe"));
        assert!(validar_hwdec("").is_err());
    }

    #[test]
    fn propiedades_fuera_de_la_lista_se_rechazan() {
        for p in ["run", "script", "scripts", "user-agent", "http-header-fields", "input-ipc-server", "wid", ""] {
            let e = validar_propiedad(p, &json!("x")).unwrap_err();
            assert!(e.starts_with("propiedad no permitida"), "{p}: {e}");
        }
    }

    #[test]
    fn el_error_no_contiene_el_valor() {
        let e = validar_propiedad("volume", &json!(999_999)).unwrap_err();
        assert!(!e.contains("999"), "{e}");
    }
}
