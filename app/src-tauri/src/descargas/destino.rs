//! Qué URL admite el motor y qué cabeceras lleva cada una. Las cabeceras las pone Rust: la ventana solo aporta la URL.

use crate::resolver::{MP4UPLOAD, is_plain_https, validate_stream};
use tauri::Url;

pub const MAX_USER_AGENT: usize = 512;
const ZILLA: &str = "player.zilla-networks.com";

/// Las cinco cabeceras sin las que los segmentos de Zilla dan 403 (descubiertas el 2026-11-02; ver `core/src/zilla.ts`).
const CABECERAS_ZILLA: [(&str, &str); 5] = [
    ("referer", "https://player.zilla-networks.com/"),
    ("origin", "https://player.zilla-networks.com"),
    ("sec-fetch-site", "same-origin"),
    ("sec-fetch-mode", "cors"),
    ("sec-fetch-dest", "empty"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Servidor {
    Hls,
    Mp4Upload,
}

pub trait Destino: Send + Sync {
    fn admite(&self, url: &Url) -> bool;
    fn cabeceras(&self, url: &Url) -> Vec<(&'static str, String)>;
}

fn es_zilla(url: &Url) -> bool {
    is_plain_https(url) && url.host_str() == Some(ZILLA) && url.port().is_none()
}

fn es_mp4upload(url: &Url) -> bool {
    validate_stream(&MP4UPLOAD, url.as_str()).is_ok()
}

pub struct DestinoReal;

impl Destino for DestinoReal {
    fn admite(&self, url: &Url) -> bool {
        es_zilla(url) || es_mp4upload(url)
    }
    fn cabeceras(&self, url: &Url) -> Vec<(&'static str, String)> {
        if es_zilla(url) {
            CABECERAS_ZILLA.iter().map(|(n, v)| (*n, (*v).to_string())).collect()
        } else {
            vec![("referer", "https://www.mp4upload.com/".to_string())]
        }
    }
}

/// En pruebas: solo `http://127.0.0.1:<puerto>`, con una cabecera de marca para comprobar que se envían.
#[cfg(test)]
pub struct DestinoPrueba {
    pub puerto: u16,
}

#[cfg(test)]
impl Destino for DestinoPrueba {
    fn admite(&self, url: &Url) -> bool {
        url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port() == Some(self.puerto)
    }
    fn cabeceras(&self, _: &Url) -> Vec<(&'static str, String)> {
        vec![("referer", "https://prueba/".to_string())]
    }
}

/// La URL que entrega la ventana tras resolver. El tipo de servidor se decide por la URL, no por la etiqueta de la
/// fuente (`_etiqueta` se conserva por compatibilidad con la ventana y no se usa para validar).
pub fn validar_resuelta(_etiqueta: &str, url: &str, user_agent: &str) -> Result<(Url, Servidor), String> {
    if user_agent.is_empty() || user_agent.len() > MAX_USER_AGENT || user_agent.chars().any(char::is_control) {
        return Err("user-agent no válido".into());
    }
    let u = Url::parse(url).map_err(|_| "URL no válida".to_string())?;
    let id = u.path().strip_prefix("/m3u8/").unwrap_or("");
    let es_hls = es_zilla(&u)
        && !id.is_empty()
        && id.len() <= 64
        && id.bytes().all(|b| b.is_ascii_hexdigit())
        && u.query().is_none();
    if es_hls {
        Ok((u, Servidor::Hls))
    } else if es_mp4upload(&u) {
        Ok((u, Servidor::Mp4Upload))
    } else {
        Err("URL no admitida para descargar".into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hls_solo_la_lista_de_zilla() {
        let (u, s) = validar_resuelta("HLS", "https://player.zilla-networks.com/m3u8/0123abcd", "UA").unwrap();
        assert_eq!((u.as_str(), s), ("https://player.zilla-networks.com/m3u8/0123abcd", Servidor::Hls));
        for mala in [
            "https://player.zilla-networks.com/otra/0123abcd",
            "http://player.zilla-networks.com/m3u8/0123abcd",
            "https://user:pw@player.zilla-networks.com/m3u8/0123abcd",
            "https://evil.example/m3u8/0123abcd",
            "https://player.zilla-networks.com/m3u8/zz!",
        ] {
            assert!(validar_resuelta("HLS", mala, "UA").is_err(), "{mala}");
        }
    }

    #[test]
    fn mp4upload_con_las_reglas_del_resolutor() {
        assert!(validar_resuelta("MP4Upload", "https://a4.mp4upload.com:183/d/abc/video.mp4", "UA").is_ok());
        assert!(validar_resuelta("MP4Upload", "https://evil.example/video.mp4", "UA").is_err());
        assert!(validar_resuelta("Voe", "https://voe.sx/x", "UA").is_err());
    }

    #[test]
    fn el_tipo_sale_de_la_url_y_no_de_la_etiqueta() {
        let (_, s) = validar_resuelta("Otro", "https://player.zilla-networks.com/m3u8/0123abcd", "UA").unwrap();
        assert_eq!(s, Servidor::Hls);
        let (_, s) = validar_resuelta("HLS", "https://a4.mp4upload.com:183/d/abc/video.mp4", "UA").unwrap();
        assert_eq!(s, Servidor::Mp4Upload);
        assert!(validar_resuelta("HLS", "https://evil.example/m3u8/ab", "UA").is_err());
        assert!(validar_resuelta("MP4Upload", "basura", "UA").is_err());
    }

    #[test]
    fn user_agent_acotado() {
        assert!(validar_resuelta("HLS", "https://player.zilla-networks.com/m3u8/ab", "a\nb").is_err());
        assert!(validar_resuelta("HLS", "https://player.zilla-networks.com/m3u8/ab", &"x".repeat(600)).is_err());
    }

    #[test]
    fn el_destino_real_admite_zilla_y_mp4upload_y_pone_sus_cabeceras() {
        let d = DestinoReal;
        let z = Url::parse("https://player.zilla-networks.com/segs/ab/001.html").unwrap();
        assert!(d.admite(&z));
        let nombres: Vec<_> = d.cabeceras(&z).into_iter().map(|(n, _)| n).collect();
        assert_eq!(nombres, ["referer", "origin", "sec-fetch-site", "sec-fetch-mode", "sec-fetch-dest"]);
        let m = Url::parse("https://a4.mp4upload.com:183/d/abc/video.mp4").unwrap();
        assert!(d.admite(&m));
        assert_eq!(d.cabeceras(&m), vec![("referer", "https://www.mp4upload.com/".to_string())]);
        assert!(!d.admite(&Url::parse("https://evil.example/").unwrap()));
        assert!(!d.admite(&Url::parse("http://player.zilla-networks.com/x").unwrap()));
    }
}
