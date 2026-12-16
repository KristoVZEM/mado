//! Qué hacer con cada fallo y si una descarga se puede reanudar. Puro: el servicio aplica las acciones.

use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Motivo { SinRed, Bloqueo, FuenteCambio, Servidor, Disco, SinCarpeta, SinServidor }

impl Motivo {
    pub fn como_texto(self) -> &'static str {
        match self {
            Motivo::SinRed => "sin_red",
            Motivo::Bloqueo => "bloqueo",
            Motivo::FuenteCambio => "fuente_cambio",
            Motivo::Servidor => "servidor",
            Motivo::Disco => "disco",
            Motivo::SinCarpeta => "sin_carpeta",
            Motivo::SinServidor => "sin_servidor",
        }
    }
    pub fn de_texto(s: &str) -> Option<Motivo> {
        [Motivo::SinRed, Motivo::Bloqueo, Motivo::FuenteCambio, Motivo::Servidor, Motivo::Disco, Motivo::SinCarpeta, Motivo::SinServidor]
            .into_iter()
            .find(|m| m.como_texto() == s)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fallo {
    /// Sin respuesta HTTP: red caída, tiempo agotado, conexión cortada.
    SinRespuesta,
    Http(u16),
    /// La respuesta no es lo esperado (lista, MP4, topes).
    Formato(String),
    Disco(String),
    /// La raíz no existe o no se puede abrir (NAS apagado).
    SinCarpeta,
    Cancelada,
    Pausada,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Accion {
    Reintentar(Duration),
    /// Preguntar a AniList; `si_hay_red` es lo que se concluye si responde.
    Sondear { si_hay_red: Motivo },
    ErrorEpisodio(Motivo),
    PausarCola(Motivo),
    Parar,
}

pub fn tras_fallo(fallo: &Fallo, intentos_previos: u32) -> Accion {
    let s = Duration::from_secs;
    match fallo {
        Fallo::SinRespuesta => match intentos_previos {
            0 => Accion::Reintentar(s(2)),
            1 => Accion::Reintentar(s(4)),
            2 => Accion::Reintentar(s(8)),
            _ => Accion::Sondear { si_hay_red: Motivo::Bloqueo },
        },
        // Zilla no caduca enlaces (prueba B del SPEC): un 403/404 es cabeceras rechazadas, caída o bloqueo.
        Fallo::Http(403 | 404) => match intentos_previos {
            0 => Accion::Reintentar(s(2)),
            1 => Accion::Reintentar(s(4)),
            _ => Accion::Sondear { si_hay_red: Motivo::Servidor },
        },
        Fallo::Http(c) if *c == 429 || (500..600).contains(c) => match intentos_previos {
            0 => Accion::Reintentar(s(5)),
            1 => Accion::Reintentar(s(10)),
            2 => Accion::Reintentar(s(20)),
            _ => Accion::ErrorEpisodio(Motivo::Servidor),
        },
        Fallo::Http(_) | Fallo::Formato(_) => Accion::ErrorEpisodio(Motivo::FuenteCambio),
        Fallo::Disco(_) => Accion::PausarCola(Motivo::Disco),
        Fallo::SinCarpeta => Accion::PausarCola(Motivo::SinCarpeta),
        Fallo::Cancelada | Fallo::Pausada => Accion::Parar,
    }
}

pub fn tras_sonda(si_hay_red: Motivo, responde: bool) -> Accion {
    match (responde, si_hay_red) {
        (false, _) => Accion::PausarCola(Motivo::SinRed),
        (true, Motivo::Bloqueo) => Accion::PausarCola(Motivo::Bloqueo),
        (true, m) => Accion::ErrorEpisodio(m),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reanudar {
    DesdeCero,
    Desde { hechos: i64, bytes: i64 },
}

/// Solo HLS, mismo servidor, misma huella y un `.part` al menos tan largo como lo anotado (si es más corto, lo
/// anotado no llegó al disco: corte de luz). Nunca se alarga un archivo con ceros.
/// Con `Desde` y un `.part` más largo que `bytes`, quien reanuda debe recortarlo a `bytes` (lo hace `abrir_parcial`
/// del motor).
pub fn reanudar(
    servidor_fila: Option<&str>,
    huella_fila: Option<&str>,
    hechos: i64,
    bytes: i64,
    servidor_nuevo: &str,
    huella_nueva: Option<&str>,
    tam_part: Option<u64>,
) -> Reanudar {
    let mismo = servidor_fila == Some("HLS") && servidor_nuevo == "HLS" && huella_fila.is_some() && huella_fila == huella_nueva;
    match tam_part {
        Some(t) if mismo && hechos > 0 && bytes > 0 && t >= bytes as u64 => Reanudar::Desde { hechos, bytes },
        _ => Reanudar::DesdeCero,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const S: fn(u64) -> Duration = Duration::from_secs;

    #[test]
    fn sin_respuesta_reintenta_tres_veces_y_luego_sondea() {
        assert_eq!(tras_fallo(&Fallo::SinRespuesta, 0), Accion::Reintentar(S(2)));
        assert_eq!(tras_fallo(&Fallo::SinRespuesta, 1), Accion::Reintentar(S(4)));
        assert_eq!(tras_fallo(&Fallo::SinRespuesta, 2), Accion::Reintentar(S(8)));
        assert_eq!(tras_fallo(&Fallo::SinRespuesta, 3), Accion::Sondear { si_hay_red: Motivo::Bloqueo });
    }

    #[test]
    fn un_403_o_404_reintenta_dos_veces_y_sondea_sin_bloqueo() {
        for c in [403, 404] {
            assert_eq!(tras_fallo(&Fallo::Http(c), 0), Accion::Reintentar(S(2)));
            assert_eq!(tras_fallo(&Fallo::Http(c), 1), Accion::Reintentar(S(4)));
            assert_eq!(tras_fallo(&Fallo::Http(c), 2), Accion::Sondear { si_hay_red: Motivo::Servidor });
        }
    }

    #[test]
    fn la_sonda_decide() {
        assert_eq!(tras_sonda(Motivo::Bloqueo, true), Accion::PausarCola(Motivo::Bloqueo));
        assert_eq!(tras_sonda(Motivo::Servidor, true), Accion::ErrorEpisodio(Motivo::Servidor));
        assert_eq!(tras_sonda(Motivo::Bloqueo, false), Accion::PausarCola(Motivo::SinRed));
        assert_eq!(tras_sonda(Motivo::Servidor, false), Accion::PausarCola(Motivo::SinRed));
    }

    #[test]
    fn el_429_y_los_5xx_esperan_y_luego_el_episodio_falla() {
        for c in [429, 500, 503] {
            assert_eq!(tras_fallo(&Fallo::Http(c), 0), Accion::Reintentar(S(5)));
            assert_eq!(tras_fallo(&Fallo::Http(c), 2), Accion::Reintentar(S(20)));
            assert_eq!(tras_fallo(&Fallo::Http(c), 3), Accion::ErrorEpisodio(Motivo::Servidor));
        }
    }

    #[test]
    fn lo_demas() {
        assert_eq!(tras_fallo(&Fallo::Http(302), 0), Accion::ErrorEpisodio(Motivo::FuenteCambio));
        assert_eq!(tras_fallo(&Fallo::Http(410), 0), Accion::ErrorEpisodio(Motivo::FuenteCambio));
        assert_eq!(tras_fallo(&Fallo::Formato("x".into()), 0), Accion::ErrorEpisodio(Motivo::FuenteCambio));
        assert_eq!(tras_fallo(&Fallo::Disco("lleno".into()), 0), Accion::PausarCola(Motivo::Disco));
        assert_eq!(tras_fallo(&Fallo::SinCarpeta, 0), Accion::PausarCola(Motivo::SinCarpeta));
        assert_eq!(tras_fallo(&Fallo::Cancelada, 0), Accion::Parar);
        assert_eq!(tras_fallo(&Fallo::Pausada, 0), Accion::Parar);
    }

    #[test]
    fn reanudar_solo_con_mismo_servidor_y_misma_huella() {
        let r = |sf, hf, sn, hn, part| reanudar(sf, hf, 10, 7_000, sn, hn, part);
        assert_eq!(r(Some("HLS"), Some("h"), "HLS", Some("h"), Some(7_000)), Reanudar::Desde { hechos: 10, bytes: 7_000 });
        assert_eq!(r(Some("HLS"), Some("h"), "HLS", Some("h"), Some(9_000)), Reanudar::Desde { hechos: 10, bytes: 7_000 }, "más largo: se recorta");
        assert_eq!(r(Some("HLS"), Some("h"), "HLS", Some("h"), Some(6_999)), Reanudar::DesdeCero, "más corto: corte de luz");
        assert_eq!(r(Some("HLS"), Some("h"), "HLS", Some("h"), None), Reanudar::DesdeCero, "sin .part");
        assert_eq!(r(Some("HLS"), Some("h"), "MP4Upload", None, Some(7_000)), Reanudar::DesdeCero);
        assert_eq!(r(Some("HLS"), Some("h"), "HLS", Some("otra"), Some(7_000)), Reanudar::DesdeCero);
        assert_eq!(r(None, None, "HLS", Some("h"), None), Reanudar::DesdeCero);
        assert_eq!(reanudar(Some("MP4Upload"), None, 0, 5_000, "MP4Upload", None, Some(5_000)), Reanudar::DesdeCero, "MP4Upload no se reanuda");
        assert_eq!(reanudar(Some("HLS"), Some("h"), 0, 0, "HLS", Some("h"), Some(0)), Reanudar::DesdeCero);
    }
}
