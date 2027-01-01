//! Series que animeav1 junta en una página y AniList parte en varias obras: qué episodios son de cada una. Una serie sin
//! filas aquí tiene una sola obra, la de `anilist_vinculo`, que es siempre la primera parte.

use super::{Error, Resultado};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const MAX_PARTES: usize = 6;

/// `desde` y `hasta` son números de episodio de la página. `hasta = None`: en emisión y sin total conocido.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parte {
    pub anilist_id: i64,
    pub desde: i64,
    pub hasta: Option<i64>,
}

fn validar(primera: i64, partes: &[Parte]) -> Resultado<()> {
    let malo = |m: &str| Err(Error::Invalido(format!("partes: {m}")));
    if partes.is_empty() {
        return Ok(());
    }
    if !(2..=MAX_PARTES).contains(&partes.len()) {
        return malo("se esperan de 2 a 6");
    }
    if partes[0].anilist_id != primera || !(0..=1).contains(&partes[0].desde) {
        return malo("la primera debe ser la obra vinculada y empezar en 0 o 1");
    }
    for (i, p) in partes.iter().enumerate() {
        let ultima = i == partes.len() - 1;
        match p.hasta {
            Some(h) if h < p.desde || h > super::sync::MAX_PROGRESO => return malo("un tramo no es válido"),
            None if !ultima => return malo("solo la última puede no tener final"),
            _ => {}
        }
        if i > 0 && partes[i - 1].hasta != Some(p.desde - 1) {
            return malo("los tramos no son seguidos");
        }
    }
    Ok(())
}

pub fn leer(conn: &Connection, aid: i64) -> Resultado<Vec<Parte>> {
    let mut st = conn.prepare("SELECT anilist_id, desde, hasta FROM anilist_parte WHERE aid = ?1 ORDER BY orden")?;
    let filas = st.query_map(params![aid], |f| Ok(Parte { anilist_id: f.get(0)?, desde: f.get(1)?, hasta: f.get(2)? }))?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Sustituye el reparto de una serie (vacío = quitarlo) y devuelve si cambió. No hace nada si la serie ya no tiene un vínculo
/// firme con `primera`, o si otra serie lo tiene con una de las demás partes: esa ya la sincroniza ella.
pub fn guardar(conn: &Connection, aid: i64, primera: i64, partes: &[Parte]) -> Resultado<bool> {
    let tx = conn.unchecked_transaction()?;
    let cambio = guardar_en(&tx, aid, primera, partes)?;
    tx.commit()?;
    Ok(cambio)
}

/// Lo mismo que `guardar`, dentro de la transacción de quien llama.
pub(super) fn guardar_en(conn: &Connection, aid: i64, primera: i64, partes: &[Parte]) -> Resultado<bool> {
    validar(primera, partes)?;
    let vinculada: Option<i64> = conn
        .query_row(
            "SELECT anilist_id FROM anilist_vinculo
             WHERE aid = ?1 AND (origen = 'manual' OR (origen = 'auto' AND confianza >= 0.85))",
            params![aid],
            |f| f.get(0),
        )
        .optional()?;
    if vinculada != Some(primera) || leer(conn, aid)? == partes {
        return Ok(false);
    }
    for p in partes {
        let de_otra: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM anilist_vinculo WHERE aid <> ?1 AND anilist_id = ?2
                           AND (origen = 'manual' OR (origen = 'auto' AND confianza >= 0.85)))",
            params![aid, p.anilist_id],
            |f| f.get(0),
        )?;
        if de_otra {
            return Ok(false);
        }
    }
    conn.execute("DELETE FROM anilist_parte WHERE aid = ?1", params![aid])?;
    for (i, p) in partes.iter().enumerate() {
        conn.execute(
            "INSERT INTO anilist_parte (aid, anilist_id, orden, desde, hasta) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![aid, p.anilist_id, i as i64, p.desde, p.hasta],
        )?;
    }
    Ok(true)
}

#[cfg(test)]
pub(super) mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;
    use crate::datos::anilist::{fijar_vinculo, guardar_media, MediaAnilist};
    use crate::datos::progreso::Serie;

    pub const SPY: Serie<'static> = Serie { aid: 1, slug: "spy", titulo: "Spy x Family" };

    pub fn spy_partes() -> Vec<Parte> {
        vec![Parte { anilist_id: 100, desde: 1, hasta: Some(12) }, Parte { anilist_id: 200, desde: 13, hasta: Some(25) }]
    }

    /// Spy x Family vinculada a la obra 100 (12 episodios), con la 200 (13) guardada y sin repartir.
    pub fn spy(conn: &Connection) {
        for (id, n) in [(100, 12), (200, 13)] {
            let m = MediaAnilist {
                anilist_id: id,
                titulo_romaji: format!("Obra {id}"),
                episodios: Some(n),
                estado: Some("FINISHED".into()),
                ..Default::default()
            };
            guardar_media(conn, 1, &m).unwrap();
        }
        fijar_vinculo(conn, 1, &SPY, Some(100), 1.0, "auto").unwrap();
    }

    #[test]
    fn guarda_lee_y_dice_si_cambio() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        assert!(guardar(&conn, 1, 100, &spy_partes()).unwrap());
        assert_eq!(leer(&conn, 1).unwrap(), spy_partes());
        assert!(!guardar(&conn, 1, 100, &spy_partes()).unwrap(), "lo mismo otra vez no es un cambio");
        assert!(guardar(&conn, 1, 100, &[]).unwrap());
        assert!(leer(&conn, 1).unwrap().is_empty());
    }

    #[test]
    fn no_reparte_si_la_obra_ya_no_es_la_vinculada_o_si_otra_serie_tiene_una_parte() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        let desde_200 = [Parte { anilist_id: 200, desde: 1, hasta: Some(13) }, Parte { anilist_id: 100, desde: 14, hasta: Some(25) }];
        assert!(!guardar(&conn, 1, 200, &desde_200).unwrap());
        fijar_vinculo(&conn, 1, &Serie { aid: 2, slug: "spy-2", titulo: "Spy 2" }, Some(200), 1.0, "auto").unwrap();
        assert!(!guardar(&conn, 1, 100, &spy_partes()).unwrap());
        assert!(leer(&conn, 1).unwrap().is_empty());
    }

    #[test]
    fn cambiar_de_obra_borra_el_reparto_y_confirmar_la_misma_no() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        guardar(&conn, 1, 100, &spy_partes()).unwrap();
        fijar_vinculo(&conn, 2, &SPY, Some(100), 0.9, "auto").unwrap();
        assert_eq!(leer(&conn, 1).unwrap().len(), 2);
        fijar_vinculo(&conn, 3, &SPY, Some(200), 1.0, "manual").unwrap();
        assert!(leer(&conn, 1).unwrap().is_empty());
    }

    #[test]
    fn rechaza_repartos_mal_formados() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        let p = |anilist_id, desde, hasta| Parte { anilist_id, desde, hasta };
        for malo in [
            vec![p(100, 1, Some(12))],
            vec![p(200, 1, Some(12)), p(100, 13, Some(25))],
            vec![p(100, 1, Some(12)), p(200, 14, Some(25))],
            vec![p(100, 1, None), p(200, 13, Some(25))],
            vec![p(100, 1, Some(12)), p(200, 13, Some(12))],
            vec![p(100, 5, Some(12)), p(200, 13, Some(25))],
        ] {
            assert!(guardar(&conn, 1, 100, &malo).is_err(), "{malo:?}");
        }
        assert!(leer(&conn, 1).unwrap().is_empty());
    }
}
