//! Lista HLS de Zilla, validada por lista de admitidas: lo que no se conoce rompe la concatenación y es «fuente cambiada».

use tauri::Url;

pub const MAX_SEGMENTOS: usize = 2000;

#[derive(Debug, Clone, PartialEq)]
pub struct ListaHls {
    pub init: Url,
    pub segmentos: Vec<Url>,
}

const ADMITIDAS: [&str; 4] = ["#EXT-X-VERSION:", "#EXT-X-TARGETDURATION:", "#EXT-X-MEDIA-SEQUENCE:", "#EXTINF:"];

/// Acepta solo URIs absolutas del mismo origen que la lista (esquema, host y puerto) y sin credenciales.
/// Que la lista sea https y de Zilla se exige fuera de este módulo.
fn uri_valida(texto: &str, lista: &Url) -> Result<Url, String> {
    let u = Url::parse(texto).map_err(|_| "lista HLS: URI no absoluta".to_string())?;
    if u.origin() != lista.origin() || !u.username().is_empty() || u.password().is_some() {
        return Err("lista HLS: segmento fuera del servidor".into());
    }
    Ok(u)
}

pub fn analizar(texto: &str, url_lista: &Url) -> Result<ListaHls, String> {
    let mut lineas = texto.lines().map(str::trim).filter(|l| !l.is_empty());
    if lineas.next() != Some("#EXTM3U") {
        return Err("lista HLS: no empieza por #EXTM3U".into());
    }
    let (mut vod, mut fin, mut init, mut segmentos) = (false, false, None, Vec::new());
    // Un #EXTINF debe ir seguido de la URI de su segmento: uno suelto delata una lista truncada o rara.
    let mut extinf_pendiente = false;
    for l in lineas {
        if fin {
            return Err("lista HLS: contenido tras #EXT-X-ENDLIST".into());
        }
        if l == "#EXT-X-PLAYLIST-TYPE:VOD" {
            vod = true;
        } else if l == "#EXT-X-ENDLIST" {
            if extinf_pendiente {
                return Err("lista HLS: #EXTINF sin segmento".into());
            }
            fin = true;
        } else if let Some(resto) = l.strip_prefix("#EXT-X-MAP:URI=\"") {
            let uri = resto.strip_suffix('"').ok_or("lista HLS: #EXT-X-MAP con atributos no admitidos")?;
            // Un atributo extra (p. ej. BYTERANGE) deja comillas dentro de la URI: se rechaza.
            if uri.contains('"') {
                return Err("lista HLS: #EXT-X-MAP con atributos no admitidos".into());
            }
            if init.is_some() {
                return Err("lista HLS: más de un #EXT-X-MAP".into());
            }
            init = Some(uri_valida(uri, url_lista)?);
        } else if l.starts_with('#') {
            if !ADMITIDAS.iter().any(|a| l.starts_with(a)) {
                return Err("lista HLS: etiqueta no admitida".into());
            }
            if l.starts_with("#EXTINF:") {
                if extinf_pendiente {
                    return Err("lista HLS: #EXTINF sin segmento".into());
                }
                extinf_pendiente = true;
            }
        } else {
            extinf_pendiente = false;
            segmentos.push(uri_valida(l, url_lista)?);
            if segmentos.len() > MAX_SEGMENTOS {
                return Err("lista HLS: demasiados segmentos".into());
            }
        }
    }
    match (vod, fin, init) {
        (true, true, Some(init)) if !segmentos.is_empty() => Ok(ListaHls { init, segmentos }),
        _ => Err("lista HLS: falta VOD, #EXT-X-MAP, #EXT-X-ENDLIST o segmentos".into()),
    }
}

/// FNV-1a de 64 bits: estable entre versiones de Rust (a diferencia de `DefaultHasher`).
pub fn huella(lista: &ListaHls) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for u in std::iter::once(&lista.init).chain(&lista.segmentos) {
        for b in u.as_str().bytes().chain(std::iter::once(b'\n')) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const REAL: &str = include_str!("prueba-lista.m3u8");
    fn url() -> Url { Url::parse("https://player.zilla-networks.com/m3u8/0123456789abcdef0123456789abcdef").unwrap() }

    #[test]
    fn analiza_la_lista_real_recortada() {
        let l = analizar(REAL, &url()).unwrap();
        assert!(l.init.as_str().ends_with("/init.html"));
        assert_eq!(l.segmentos.len(), 4);
        assert!(l.segmentos[3].as_str().ends_with("/003.html"));
    }

    #[test]
    fn la_huella_es_estable_y_cambia_con_la_lista() {
        let a = analizar(REAL, &url()).unwrap();
        assert_eq!(huella(&a), huella(&analizar(REAL, &url()).unwrap()));
        assert_eq!(huella(&a).len(), 16);
        let b = analizar(&REAL.replace("003.html", "004.html"), &url()).unwrap();
        assert_ne!(huella(&a), huella(&b));
    }

    #[test]
    fn crlf_tambien_vale() {
        assert_eq!(analizar(&REAL.replace('\n', "\r\n"), &url()).unwrap().segmentos.len(), 4);
    }

    fn rechaza(texto: &str) {
        assert!(analizar(texto, &url()).is_err(), "debía rechazar:\n{texto}");
    }

    #[test]
    fn rechaza_etiquetas_no_admitidas() {
        for extra in [
            "#EXT-X-KEY:METHOD=AES-128,URI=\"https://player.zilla-networks.com/k\"",
            "#EXT-X-STREAM-INF:BANDWIDTH=1",
            "#EXT-X-BYTERANGE:100@0",
            "#EXT-X-DISCONTINUITY",
            "#EXT-X-PROGRAM-DATE-TIME:2026-01-01T00:00:00Z",
        ] {
            rechaza(&REAL.replace("#EXT-X-ENDLIST", &format!("{extra}\n#EXT-X-ENDLIST")));
        }
        rechaza(&REAL.replace("init.html\"", "init.html\",BYTERANGE=\"100@0\""));
    }

    #[test]
    fn rechaza_listas_incompletas_o_ajenas() {
        rechaza(&REAL.replace("#EXT-X-ENDLIST", ""));
        rechaza(&REAL.replace("#EXT-X-PLAYLIST-TYPE:VOD", "#EXT-X-PLAYLIST-TYPE:EVENT"));
        rechaza(&REAL.lines().filter(|l| !l.starts_with("#EXT-X-MAP")).collect::<Vec<_>>().join("\n"));
        rechaza(&REAL.replace("https://player.zilla-networks.com/segs/0123456789abcdef0123456789abcdef/001.html", "https://otro.example/001.html"));
        rechaza(&REAL.replace("https://player.zilla-networks.com/segs/0123456789abcdef0123456789abcdef/001.html", "001.html"));
        rechaza(&REAL.replace("https://player.zilla-networks.com/segs/0123456789abcdef0123456789abcdef/001.html", "http://player.zilla-networks.com/001.html"));
        rechaza("hola");
        rechaza("#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-MAP:URI=\"https://player.zilla-networks.com/i\"\n#EXT-X-ENDLIST\n");
    }

    #[test]
    fn rechaza_contenido_tras_el_fin_dos_map_y_extinf_sin_segmento() {
        rechaza(&format!("{REAL}\nhttps://player.zilla-networks.com/segs/x/004.html\n"));
        rechaza(&format!("{REAL}\n#EXTINF:1,\n"));
        let map = REAL.lines().find(|l| l.starts_with("#EXT-X-MAP")).unwrap();
        rechaza(&REAL.replace(map, &format!("{map}\n{map}")));
        // Un #EXTINF colgado justo antes del fin, o dos seguidos sin segmento entre medias.
        rechaza(&REAL.replace("#EXT-X-ENDLIST", "#EXTINF:1,\n#EXT-X-ENDLIST"));
        rechaza(&REAL.replace("#EXT-X-ENDLIST", "#EXTINF:1,\n#EXTINF:1,\nhttps://player.zilla-networks.com/segs/x/004.html\n#EXT-X-ENDLIST"));
    }

    #[test]
    fn rechaza_otro_puerto_del_mismo_host() {
        rechaza(&REAL.replace("https://player.zilla-networks.com/segs/0123456789abcdef0123456789abcdef/001.html", "https://player.zilla-networks.com:8443/x"));
    }

    #[test]
    fn acepta_segmentos_del_mismo_origen_en_http_local() {
        let lista = Url::parse("http://127.0.0.1:5000/lista").unwrap();
        let t = "#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-MAP:URI=\"http://127.0.0.1:5000/init\"\n#EXTINF:1,\nhttp://127.0.0.1:5000/s/0\n#EXT-X-ENDLIST\n";
        assert_eq!(analizar(t, &lista).unwrap().segmentos.len(), 1);
        assert!(analizar(&t.replace("5000/s/0", "5001/s/0"), &lista).is_err());
    }

    #[test]
    fn la_huella_de_la_lista_real_no_cambia() {
        // La huella se guarda en disco: si este valor cambia, las descargas a medias dejarían de reanudarse.
        assert_eq!(huella(&analizar(REAL, &url()).unwrap()), "607008a4df660d84");
    }

    #[test]
    fn rechaza_demasiados_segmentos() {
        let mut t = String::from("#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-MAP:URI=\"https://player.zilla-networks.com/i\"\n");
        for i in 0..=MAX_SEGMENTOS {
            t.push_str(&format!("#EXTINF:1,\nhttps://player.zilla-networks.com/s/{i}\n"));
        }
        t.push_str("#EXT-X-ENDLIST\n");
        rechaza(&t);
    }
}
