//! Lista cerrada de lo que la ventana puede pedir al reproductor y traducción de sus eventos: libmpv en escritorio (`mpv/`)
//! y Media3 en Android (`video/`). Lógica pura, sin FFI.

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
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
        Some(0.0) => vec![url.to_owned()],
        Some(s) => vec![url.to_owned(), "replace".to_owned(), "-1".to_owned(), format!("start={s}")],
    };
    if user_agent.len() > MAX_USER_AGENT || user_agent.chars().any(char::is_control) {
        return Err(invalido("user_agent"));
    }
    Ok(Carga { argumentos, user_agent: user_agent.to_owned(), cabeceras: unir_cabeceras(cabeceras)? })
}

/// Si una URL ya validada es una lista HLS. La de Zilla no lleva extensión, y Media3 necesita que se le diga; mpv lo mira solo.
#[cfg(any(mobile, test))]
pub fn es_hls(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| {
        u.path().ends_with(".m3u8") || u.path_segments().is_some_and(|mut partes| partes.any(|p| p == "m3u8"))
    })
}

/// Carga de un episodio descargado: ruta absoluta `.mp4` (ya comprobada contra su raíz al componerla), sin agente ni
/// cabeceras. La ruta va como argumento de `loadfile`, sin separar por comas: las del nombre no importan.
pub fn validar_carga_local(ruta: &Path, inicio: Option<f64>) -> Result<Carga, String> {
    let texto = ruta.to_str().ok_or_else(|| invalido("ruta"))?;
    let es_mp4 = ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
    if !ruta.is_absolute() || !es_mp4 || texto.chars().any(char::is_control) {
        return Err(invalido("ruta"));
    }
    let argumentos = match inicio {
        Some(s) if !s.is_finite() || s < 0.0 => return Err(invalido("inicio")),
        None | Some(0.0) => vec![texto.to_owned()],
        Some(s) => vec![texto.to_owned(), "replace".to_owned(), "-1".to_owned(), format!("start={s}")],
    };
    Ok(Carga { argumentos, user_agent: String::new(), cabeceras: String::new() })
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

/// Opciones que apagan los scripts internos de mpv. La libmpv de Linux se compila sin intérprete y no las conoce: ahí no
/// hay nada que apagar.
pub const APAGAN_SCRIPTS: [&str; 3] = ["ytdl", "load-scripts", "osc"];

/// Opciones con las que se crea mpv. Solo vienen de fuera `salida` (cómo pinta en cada sistema: `Superficie::opciones`) y
/// `hwdec`, ya validado.
pub fn opciones_iniciales(hwdec: &'static str, salida: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    let mut opciones = salida;
    opciones.extend([
        ("hwdec", hwdec.to_owned()),
        ("keep-open", "yes".to_owned()),
        ("ytdl", "no".to_owned()),
        // Refuerzo: sin scripts internos de mpv (Mado no los usa) y sin configuración del usuario; las tres últimas ya
        // son el valor por defecto de libmpv.
        ("load-scripts", "no".to_owned()),
        ("config", "no".to_owned()),
        ("input-default-bindings", "no".to_owned()),
        ("osc", "no".to_owned()),
    ]);
    opciones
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

/// Lo que la ventana recibe de mpv, como evento de Tauri `mpv`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum EventoMpv {
    Propiedad { nombre: &'static str, valor: Value },
    Fin { motivo: &'static str },
}

/// Valor de una propiedad tal como lo da mpv, ya leído del puntero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValorCrudo {
    Ninguno,
    Flag(bool),
    Double(f64),
    Otro,
}

/// Solo se emiten las propiedades observadas; un número no finito o un valor ausente va como `null`.
pub fn evento_propiedad(nombre: &str, valor: ValorCrudo) -> Option<EventoMpv> {
    let &(nombre, _) = OBSERVADAS.iter().find(|(n, _)| *n == nombre)?;
    let valor = match valor {
        ValorCrudo::Flag(b) => Value::Bool(b),
        ValorCrudo::Double(d) => serde_json::Number::from_f64(d).map_or(Value::Null, Value::Number),
        ValorCrudo::Ninguno | ValorCrudo::Otro => Value::Null,
    };
    Some(EventoMpv::Propiedad { nombre, valor })
}

/// Motivos de fin que manda `VideoPlugin.kt`. `formato`: el móvil no puede decodificar ese vídeo.
#[cfg(any(mobile, test))]
const FIN_EXTERNO: [&str; 2] = ["error", "formato"];

/// Un evento que llega de Kotlin: solo pasan las propiedades observadas, `flotante` y los motivos conocidos, y solo valores
/// simples.
#[cfg(any(mobile, test))]
pub fn evento_externo(evento: &Value) -> Option<EventoMpv> {
    let texto = |campo: &str| evento.get(campo).and_then(Value::as_str);
    match texto("tipo")? {
        "propiedad" => {
            let nombre = texto("nombre")?;
            let nombre = OBSERVADAS.iter().map(|(n, _)| *n).chain(["flotante"]).find(|n| *n == nombre)?;
            let valor = evento.get("valor").filter(|v| v.is_boolean() || v.is_number()).cloned().unwrap_or(Value::Null);
            Some(EventoMpv::Propiedad { nombre, valor })
        }
        "fin" => {
            let motivo = texto("motivo")?;
            FIN_EXTERNO.into_iter().find(|m| *m == motivo).map(|motivo| EventoMpv::Fin { motivo })
        }
        _ => None,
    }
}

/// `mpv_end_file_reason` de `client.h`.
pub fn motivo_fin(razon: i32) -> &'static str {
    match razon {
        0 => "eof",
        2 => "stop",
        3 => "quit",
        4 => "error",
        5 => "redirect",
        _ => "otro",
    }
}

/// Quita query y fragmento de cada `http(s)://` del texto, como `lib/registro.ts`: las URL de vídeo llevan tokens.
pub fn recortar_urls(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(i) = inicio_de_url(resto) {
        let (antes, desde) = resto.split_at(i);
        salida.push_str(antes);
        let fin = desde.find(|c: char| c.is_whitespace() || c == '"' || c == '\'').unwrap_or(desde.len());
        let url = &desde[..fin];
        salida.push_str(url.split(['?', '#']).next().unwrap_or(url));
        resto = &desde[fin..];
    }
    salida.push_str(resto);
    salida
}

fn inicio_de_url(texto: &str) -> Option<usize> {
    match (texto.find("https://"), texto.find("http://")) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Mensajes de error de mpv que se anotan por cada vídeo cargado, para no llenar el registro (1 MiB, 2 archivos).
pub const TOPE_MENSAJES: u32 = 50;

pub struct TopeRegistro {
    quedan: u32,
}

impl Default for TopeRegistro {
    fn default() -> Self {
        Self { quedan: TOPE_MENSAJES }
    }
}

impl TopeRegistro {
    pub fn permitir(&mut self) -> bool {
        if self.quedan == 0 {
            return false;
        }
        self.quedan -= 1;
        true
    }

    pub fn reiniciar(&mut self) {
        self.quedan = TOPE_MENSAJES;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pruebas_comunes::RAIZ;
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
    fn carga_local_solo_mp4_absoluto_y_con_inicio() {
        let raiz = Path::new(RAIZ);
        let ruta = raiz.join("Frieren, la maga").join("Frieren, la maga - 03.mp4");
        let texto = ruta.to_str().unwrap();
        let c = validar_carga_local(&ruta, Some(90.0)).unwrap();
        assert_eq!(c.argumentos, vec![texto, "replace", "-1", "start=90"]);
        assert_eq!((c.user_agent.as_str(), c.cabeceras.as_str()), ("", ""));
        assert_eq!(validar_carga_local(&ruta, None).unwrap().argumentos, vec![texto]);
        assert_eq!(validar_carga_local(&ruta, Some(0.0)).unwrap().argumentos, vec![texto]);
        #[cfg(windows)]
        assert!(validar_carga_local(Path::new("\\\\nas\\anime\\X\\X - 01.MP4"), None).is_ok());
        assert!(validar_carga_local(&raiz.join("X - 01.MP4"), None).is_ok());
        assert!(validar_carga_local(Path::new("relativa.mp4"), None).is_err());
        assert!(validar_carga_local(&raiz.join("y.exe"), None).is_err());
        assert!(validar_carga_local(&raiz.join("y.mp4"), Some(-1.0)).is_err());
        assert!(validar_carga_local(&raiz.join("y.mp4"), Some(f64::NAN)).is_err());
        assert!(validar_carga_local(&raiz.join("a\nb.mp4"), None).is_err());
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
        let o = opciones_iniciales("auto-copy", vec![("vo", "x".to_owned())]);
        let valor = |n: &str| o.iter().find(|(k, _)| *k == n).map(|(_, v)| v.as_str());
        assert_eq!(valor("vo"), Some("x"));
        assert_eq!(valor("hwdec"), Some("auto-copy"));
        assert_eq!(valor("ytdl"), Some("no"));
        assert_eq!(valor("load-scripts"), Some("no"));
        assert_eq!(valor("config"), Some("no"));
        assert_eq!(valor("input-default-bindings"), Some("no"));
        assert_eq!(valor("osc"), Some("no"));
        assert_eq!(valor("keep-open"), Some("yes"));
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

    #[test]
    fn eventos_de_propiedad() {
        assert_eq!(
            evento_propiedad("pause", ValorCrudo::Flag(true)),
            Some(EventoMpv::Propiedad { nombre: "pause", valor: json!(true) })
        );
        assert_eq!(
            evento_propiedad("time-pos", ValorCrudo::Double(12.5)),
            Some(EventoMpv::Propiedad { nombre: "time-pos", valor: json!(12.5) })
        );
        assert_eq!(
            evento_propiedad("duration", ValorCrudo::Ninguno),
            Some(EventoMpv::Propiedad { nombre: "duration", valor: Value::Null })
        );
        assert_eq!(
            evento_propiedad("time-pos", ValorCrudo::Double(f64::NAN)),
            Some(EventoMpv::Propiedad { nombre: "time-pos", valor: Value::Null })
        );
        assert_eq!(
            evento_propiedad("volume", ValorCrudo::Otro),
            Some(EventoMpv::Propiedad { nombre: "volume", valor: Value::Null })
        );
        assert_eq!(evento_propiedad("path", ValorCrudo::Flag(true)), None);
    }

    #[test]
    fn forma_json_de_los_eventos() {
        let p = serde_json::to_value(EventoMpv::Propiedad { nombre: "mute", valor: json!(false) }).unwrap();
        assert_eq!(p, json!({ "tipo": "propiedad", "nombre": "mute", "valor": false }));
        let f = serde_json::to_value(EventoMpv::Fin { motivo: "error" }).unwrap();
        assert_eq!(f, json!({ "tipo": "fin", "motivo": "error" }));
    }

    #[test]
    fn hls_por_la_ruta_y_no_por_los_parametros() {
        assert!(es_hls("https://player.test/m3u8/abc123"));
        assert!(es_hls("https://x.test/lista/index.m3u8?t=1"));
        assert!(!es_hls("https://a4.mp4upload.com:183/d/abc/video.mp4"));
        assert!(!es_hls("https://x.test/video.mp4?de=/m3u8/"));
        assert!(!es_hls("no es una url"));
    }

    #[test]
    fn eventos_de_kotlin_solo_los_del_contrato() {
        let propiedad = |nombre, valor| Some(EventoMpv::Propiedad { nombre, valor });
        let e = |v: Value| evento_externo(&v);
        assert_eq!(e(json!({ "tipo": "propiedad", "nombre": "time-pos", "valor": 12.5 })), propiedad("time-pos", json!(12.5)));
        assert_eq!(e(json!({ "tipo": "propiedad", "nombre": "flotante", "valor": true })), propiedad("flotante", json!(true)));
        assert_eq!(e(json!({ "tipo": "propiedad", "nombre": "duration" })), propiedad("duration", Value::Null));
        assert_eq!(e(json!({ "tipo": "propiedad", "nombre": "pause", "valor": { "x": 1 } })), propiedad("pause", Value::Null));
        assert_eq!(e(json!({ "tipo": "propiedad", "nombre": "path", "valor": "x" })), None);
        assert_eq!(e(json!({ "tipo": "fin", "motivo": "formato" })), Some(EventoMpv::Fin { motivo: "formato" }));
        assert_eq!(e(json!({ "tipo": "fin", "motivo": "https://x.test/?t=1" })), None);
        assert_eq!(e(json!({ "tipo": "otro" })), None);
        assert_eq!(e(json!([])), None);
    }

    #[test]
    fn motivos_de_fin() {
        assert_eq!(motivo_fin(0), "eof");
        assert_eq!(motivo_fin(2), "stop");
        assert_eq!(motivo_fin(3), "quit");
        assert_eq!(motivo_fin(4), "error");
        assert_eq!(motivo_fin(5), "redirect");
        assert_eq!(motivo_fin(1), "otro");
        assert_eq!(motivo_fin(-7), "otro");
    }

    #[test]
    fn recorta_el_query_de_las_urls() {
        assert_eq!(
            recortar_urls("Failed to open https://cdn.test/a.m3u8?token=SECRETO&x=1."),
            "Failed to open https://cdn.test/a.m3u8"
        );
        assert_eq!(recortar_urls("http://a.test/b#frag y https://c.test/d?e"), "http://a.test/b y https://c.test/d");
        assert_eq!(recortar_urls("'https://a.test/x?t=1' falló"), "'https://a.test/x' falló");
        assert_eq!(recortar_urls("sin enlaces"), "sin enlaces");
        assert!(!recortar_urls("https://a.test/?SECRETO").contains("SECRETO"));
    }

    #[test]
    fn tope_de_mensajes_por_archivo() {
        let mut t = TopeRegistro::default();
        for _ in 0..TOPE_MENSAJES {
            assert!(t.permitir());
        }
        assert!(!t.permitir());
        t.reiniciar();
        assert!(t.permitir());
    }
}
