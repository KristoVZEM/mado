//! Lista cerrada de lo que la ventana puede pedir a mpv y traducción de sus eventos. Lógica pura, sin FFI.

use serde_json::Value;
use std::collections::BTreeMap;
use tauri::Url;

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

pub const MAX_CABECERAS: usize = 16;
pub const MAX_USER_AGENT: usize = 512;
pub const MAX_SALTO_S: f64 = 86_400.0;

/// Lo que hace falta para cargar un vídeo, ya validado.
#[derive(Debug, PartialEq)]
pub struct Carga {
    /// Argumentos de `loadfile`, sin el nombre de la orden.
    pub argumentos: Vec<String>,
    pub user_agent: String,
    /// Valor de `http-header-fields`: `Nombre: valor` separados por comas.
    pub cabeceras: String,
}

/// Valida la carga de un vídeo. Solo `https` sin credenciales (la misma regla que `resolver.rs`), y un inicio > 0
/// añade `start=` como hacía `argumentosLoadfile` en TS (mpv >= 0.38: url, flags, índice, opciones).
pub fn validar_carga(
    url: &str,
    inicio: Option<f64>,
    user_agent: &str,
    cabeceras: &BTreeMap<String, String>,
) -> Result<Carga, String> {
    let analizada = Url::parse(url).map_err(|_| invalido("url"))?;
    if !crate::resolver::is_plain_https(&analizada) || analizada.host_str().is_none_or(str::is_empty) {
        return Err(invalido("url"));
    }
    let argumentos = match inicio {
        None => vec![url.to_owned()],
        Some(s) if !s.is_finite() || s < 0.0 => return Err(invalido("inicio")),
        Some(s) if s == 0.0 => vec![url.to_owned()],
        Some(s) => vec![url.to_owned(), "replace".to_owned(), "-1".to_owned(), format!("start={s}")],
    };
    if user_agent.len() > MAX_USER_AGENT || user_agent.chars().any(char::is_control) {
        return Err(invalido("user_agent"));
    }
    Ok(Carga { argumentos, user_agent: user_agent.to_owned(), cabeceras: unir_cabeceras(cabeceras)? })
}

/// Cabeceras para `http-header-fields`, con las reglas que tenía `cabecerasMpv()` en TS: mpv separa por comas, así
/// que ni el nombre ni el valor pueden llevarlas; tampoco `\` (escape de mpv), `:` en el nombre ni saltos de línea.
pub fn unir_cabeceras(cabeceras: &BTreeMap<String, String>) -> Result<String, String> {
    if cabeceras.len() > MAX_CABECERAS {
        return Err(invalido("cabeceras"));
    }
    let mut partes = Vec::with_capacity(cabeceras.len());
    for (nombre, valor) in cabeceras {
        let mal = nombre.is_empty()
            || nombre.contains([',', ':', '\\'])
            || valor.contains([',', '\\'])
            || nombre.chars().chain(valor.chars()).any(char::is_control);
        if mal {
            return Err(format!("la cabecera «{}» no se puede pasar a mpv", nombre_corto(nombre)));
        }
        partes.push(format!("{nombre}: {valor}"));
    }
    Ok(partes.join(","))
}

/// Argumentos de `seek`: segundos y modo (`relativo` o `absoluto`).
pub fn validar_salto(segundos: f64, modo: &str) -> Result<[String; 2], String> {
    if !segundos.is_finite() || segundos.abs() > MAX_SALTO_S {
        return Err(invalido("segundos"));
    }
    let modo = match modo {
        "relativo" => "relative",
        "absoluto" => "absolute",
        _ => return Err(invalido("modo")),
    };
    Ok([segundos.to_string(), modo.to_owned()])
}

/// Opciones con las que se crea mpv. Solo `hwdec` (ya validado) y `wid` vienen de fuera.
pub fn opciones_iniciales(hwdec: &'static str, wid: i64) -> Vec<(&'static str, String)> {
    vec![
        ("vo", "gpu-next".to_owned()),
        ("hwdec", hwdec.to_owned()),
        ("keep-open", "yes".to_owned()),
        ("force-window", "yes".to_owned()),
        ("ytdl", "no".to_owned()),
        ("wid", wid.to_string()),
        // Refuerzo: sin scripts internos de mpv (Mado no los usa) y sin configuración del usuario; las tres últimas ya
        // son el valor por defecto de libmpv.
        ("load-scripts", "no".to_owned()),
        ("config", "no".to_owned()),
        ("input-default-bindings", "no".to_owned()),
        ("osc", "no".to_owned()),
    ]
}

/// Formato con el que se observa una propiedad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Formato {
    Flag,
    Double,
}

/// Propiedades que mpv avisa al cambiar. La ventana no puede pedir otras.
pub const OBSERVADAS: [(&str, Formato); 10] = [
    ("pause", Formato::Flag),
    ("time-pos", Formato::Double),
    ("duration", Formato::Double),
    ("eof-reached", Formato::Flag),
    ("volume", Formato::Double),
    ("mute", Formato::Flag),
    ("speed", Formato::Double),
    ("paused-for-cache", Formato::Flag),
    ("seeking", Formato::Flag),
    ("demuxer-cache-time", Formato::Double),
];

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

    use std::collections::BTreeMap;

    fn cabeceras(pares: &[(&str, &str)]) -> BTreeMap<String, String> {
        pares.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())).collect()
    }

    const URL: &str = "https://x.test/a.m3u8";

    #[test]
    fn argumentos_de_loadfile_como_argumentos_loadfile_de_ts() {
        let c = validar_carga(URL, None, "UA", &BTreeMap::new()).unwrap();
        assert_eq!(c.argumentos, vec![URL]);
        assert_eq!(validar_carga(URL, Some(0.0), "UA", &BTreeMap::new()).unwrap().argumentos, vec![URL]);
        assert_eq!(
            validar_carga(URL, Some(123.456), "UA", &BTreeMap::new()).unwrap().argumentos,
            vec![URL, "replace", "-1", "start=123.456"]
        );
        assert_eq!(validar_carga(URL, Some(600.0), "UA", &BTreeMap::new()).unwrap().argumentos[3], "start=600");
        assert!(validar_carga(URL, Some(-3.0), "UA", &BTreeMap::new()).is_err());
        assert!(validar_carga(URL, Some(f64::NAN), "UA", &BTreeMap::new()).is_err());
        assert!(validar_carga(URL, Some(f64::INFINITY), "UA", &BTreeMap::new()).is_err());
    }

    #[test]
    fn url_solo_https_sin_credenciales() {
        for mala in [
            "http://x.test/a.m3u8",
            "https://u:p@x.test/a.m3u8",
            "file:///C:/Windows/win.ini",
            "C:\\video.mp4",
            // (no vale `https:///a.m3u8`: el parser WHATWG ignora las barras de más y lo lee como host `a.m3u8`)
            "",
        ] {
            let e = validar_carga(mala, None, "UA", &BTreeMap::new()).unwrap_err();
            assert_eq!(e, "valor no válido para url", "{mala}");
        }
    }

    #[test]
    fn cabeceras_como_cabeceras_mpv_de_ts() {
        assert_eq!(
            unir_cabeceras(&cabeceras(&[("referer", "https://a.test/"), ("origin", "https://a.test")])).unwrap(),
            "origin: https://a.test,referer: https://a.test/"
        );
        assert_eq!(unir_cabeceras(&BTreeMap::new()).unwrap(), "");
        for mala in [
            cabeceras(&[("accept", "a,b")]),
            cabeceras(&[("a,b", "x")]),
            cabeceras(&[("a:b", "x")]),
            cabeceras(&[("a", "x\r\nb: y")]),
            cabeceras(&[("a", "x\\")]),
            cabeceras(&[("a\\b", "x")]),
            cabeceras(&[("", "x")]),
        ] {
            assert!(unir_cabeceras(&mala).is_err(), "{mala:?}");
        }
        let muchas: BTreeMap<String, String> = (0..17).map(|i| (format!("h{i}"), "v".to_owned())).collect();
        assert!(unir_cabeceras(&muchas).is_err());
    }

    #[test]
    fn el_error_de_una_cabecera_no_contiene_su_valor() {
        let e = unir_cabeceras(&cabeceras(&[("authorization", "token,SECRETO")])).unwrap_err();
        assert!(e.contains("authorization"), "{e}");
        assert!(!e.contains("SECRETO"), "{e}");
    }

    #[test]
    fn user_agent_sin_control_y_con_tope() {
        assert!(validar_carga(URL, None, "Mado/0.17", &BTreeMap::new()).is_ok());
        assert!(validar_carga(URL, None, "a\nb", &BTreeMap::new()).is_err());
        assert!(validar_carga(URL, None, &"x".repeat(513), &BTreeMap::new()).is_err());
    }

    #[test]
    fn saltos() {
        assert_eq!(validar_salto(-10.0, "relativo").unwrap(), ["-10".to_owned(), "relative".to_owned()]);
        assert_eq!(validar_salto(85.0, "relativo").unwrap()[0], "85");
        assert_eq!(validar_salto(1234.5, "absoluto").unwrap(), ["1234.5".to_owned(), "absolute".to_owned()]);
        assert!(validar_salto(f64::NAN, "relativo").is_err());
        assert!(validar_salto(86_401.0, "absoluto").is_err());
        assert!(validar_salto(10.0, "relative").is_err());
    }

    #[test]
    fn opciones_iniciales_fijas() {
        let o = opciones_iniciales("auto-copy", 4242);
        let valor = |n: &str| o.iter().find(|(k, _)| *k == n).map(|(_, v)| v.as_str());
        assert_eq!(valor("vo"), Some("gpu-next"));
        assert_eq!(valor("hwdec"), Some("auto-copy"));
        assert_eq!(valor("wid"), Some("4242"));
        assert_eq!(valor("ytdl"), Some("no"));
        assert_eq!(valor("load-scripts"), Some("no"));
        assert_eq!(valor("config"), Some("no"));
        assert_eq!(valor("input-default-bindings"), Some("no"));
        assert_eq!(valor("osc"), Some("no"));
        assert_eq!(valor("keep-open"), Some("yes"));
        assert_eq!(valor("force-window"), Some("yes"));
        assert_eq!(valor("input-vo-keyboard"), None);
    }

    #[test]
    fn observadas_las_diez_de_hoy() {
        let nombres: Vec<&str> = OBSERVADAS.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            nombres,
            [
                "pause",
                "time-pos",
                "duration",
                "eof-reached",
                "volume",
                "mute",
                "speed",
                "paused-for-cache",
                "seeking",
                "demuxer-cache-time"
            ]
        );
    }
}
