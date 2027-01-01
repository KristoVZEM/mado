//! Traer a Mado las series de la lista de AniList: qué obras faltan por buscar, cuáles no se añadieron y el alta de una serie.

use super::anilist::{self, MediaAnilist};
use super::partes::{self, Parte};
use super::progreso::Serie;
use super::sync::{self, Bajada};
use super::{Error, Resultado};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const DIA_MS: i64 = 24 * 60 * 60 * 1000;
/// Topes de `listaUsuario` (20 trozos de 500) y del título.
const MAX_LISTA: usize = 10_000;
const MAX_TITULO: usize = 500;

/// Cuánto vale un resultado negativo: una serie que no estaba puede aparecer pronto; lo demás cambia poco.
fn vigencia(motivo: &str) -> i64 {
    if motivo == "no_esta" { 3 * DIA_MS } else { 30 * DIA_MS }
}

/// De las obras de la lista del usuario, las que hay que buscar: sin serie con vínculo firme, sin ser parte de otra y sin un
/// descarte vigente. Borra los descartes que ya no hacen falta (la obra salió de la lista o acabó vinculada).
pub fn pendientes(conn: &Connection, ahora: i64, ids: &[i64]) -> Resultado<Vec<i64>> {
    if ids.len() > MAX_LISTA {
        return Err(Error::Invalido(format!("lista demasiado larga (máximo {MAX_LISTA})")));
    }
    let tx = conn.unchecked_transaction()?;
    let conocidas: HashSet<i64> = tx
        .prepare(
            "SELECT anilist_id FROM anilist_vinculo
             WHERE anilist_id IS NOT NULL AND (origen = 'manual' OR (origen = 'auto' AND confianza >= 0.85))
             UNION SELECT anilist_id FROM anilist_parte",
        )?
        .query_map([], |f| f.get(0))?
        .collect::<Result<_, _>>()?;
    let descartes: Vec<(i64, String, i64)> = tx
        .prepare("SELECT anilist_id, motivo, comprobado_en FROM anilist_no_importada")?
        .query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let en_lista: HashSet<i64> = ids.iter().copied().collect();
    let mut vigentes = HashSet::new();
    for (id, motivo, comprobado_en) in descartes {
        if !en_lista.contains(&id) || conocidas.contains(&id) {
            tx.execute("DELETE FROM anilist_no_importada WHERE anilist_id = ?1", params![id])?;
        } else if ahora - comprobado_en < vigencia(&motivo) {
            vigentes.insert(id);
        }
    }
    tx.commit()?;
    Ok(ids.iter().copied().filter(|id| !conocidas.contains(id) && !vigentes.contains(id)).collect())
}

/// Anota que una obra de la lista no se añadió y por qué.
pub fn descartar(conn: &Connection, ahora: i64, anilist_id: i64, titulo: &str, motivo: &str) -> Resultado<()> {
    if anilist_id <= 0 {
        return Err(Error::Invalido("anilist_id inválido".into()));
    }
    if titulo.trim().is_empty() || titulo.chars().count() > MAX_TITULO {
        return Err(Error::Invalido("título vacío o demasiado largo".into()));
    }
    if !matches!(motivo, "no_esta" | "sin_confirmar" | "otra_parte" | "quitada") {
        return Err(Error::Invalido(format!("motivo inválido: {motivo}")));
    }
    conn.execute(
        "INSERT INTO anilist_no_importada (anilist_id, titulo, motivo, comprobado_en) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(anilist_id) DO UPDATE SET titulo = excluded.titulo, motivo = excluded.motivo,
             comprobado_en = excluded.comprobado_en",
        params![anilist_id, titulo.trim(), motivo, ahora],
    )?;
    Ok(())
}

/// Una obra de la lista que no se pudo añadir.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoAnadida {
    pub anilist_id: i64,
    pub titulo: String,
}

/// Las obras de la lista que no se añadieron, por título. Sin las que el usuario quitó en este equipo ni las que ya vinculó.
pub fn no_anadidas(conn: &Connection) -> Resultado<Vec<NoAnadida>> {
    let mut st = conn.prepare(
        "SELECT n.anilist_id, n.titulo FROM anilist_no_importada n
         WHERE n.motivo <> 'quitada'
           AND NOT EXISTS (SELECT 1 FROM anilist_vinculo v WHERE v.anilist_id = n.anilist_id
                           AND (v.origen = 'manual' OR (v.origen = 'auto' AND v.confianza >= 0.85)))
           AND NOT EXISTS (SELECT 1 FROM anilist_parte p WHERE p.anilist_id = n.anilist_id)
         ORDER BY n.titulo COLLATE NOCASE, n.anilist_id",
    )?;
    let filas = st.query_map([], |f| Ok(NoAnadida { anilist_id: f.get(0)?, titulo: f.get(1)? }))?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Una serie de animeav1 que corresponde a una obra de la lista. `medias` son la obra o, con partes, todas y en orden.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Importacion {
    pub aid: i64,
    pub slug: String,
    pub titulo: String,
    pub confianza: f64,
    pub medias: Vec<MediaAnilist>,
    pub partes: Vec<Parte>,
    pub bajada: Bajada,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultadoImportar {
    Anadida,
    /// Ya tenía estado en este equipo: solo se puso el vínculo y la sincronización decide.
    ConEstado,
    /// El usuario la quitó en este equipo. No se escribió nada.
    Quitada,
    /// La serie es de otra obra, o la obra de otra serie. No se escribió nada.
    OtraParte,
}

fn validar(i: &Importacion) -> Resultado<()> {
    let malo = |m: &str| Err(Error::Invalido(format!("importación: {m}")));
    if i.medias.is_empty() {
        return malo("falta la obra");
    }
    if !(0.85..=1.0).contains(&i.confianza) {
        return malo("la confianza no llega a la de un vínculo firme");
    }
    if i.bajada.aid != i.aid || i.bajada.estado.is_none() {
        return malo("el estado no es de esta serie");
    }
    let obras = i.medias.iter().map(|m| m.anilist_id);
    if i.partes.is_empty() {
        if i.medias.len() != 1 {
            return malo("varias obras sin reparto");
        }
    } else if !obras.eq(i.partes.iter().map(|p| p.anilist_id)) {
        return malo("las obras no son las del reparto");
    }
    Ok(())
}

/// Añade una serie de la lista de AniList: serie, obras, vínculo, reparto, estado y progreso. Todo o nada.
pub fn importar(conn: &Connection, ahora: i64, i: &Importacion) -> Resultado<ResultadoImportar> {
    validar(i)?;
    let primera = i.medias[0].anilist_id;
    let tx = conn.unchecked_transaction()?;
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM siguiendo_quitada WHERE aid = ?1)", params![i.aid], |f| f.get(0))? {
        return Ok(ResultadoImportar::Quitada);
    }
    let firme: Option<i64> = tx
        .query_row(
            "SELECT anilist_id FROM anilist_vinculo
             WHERE aid = ?1 AND (origen = 'manual' OR (origen = 'auto' AND confianza >= 0.85))",
            params![i.aid],
            |f| f.get(0),
        )
        .optional()?;
    if firme.is_some_and(|id| id != primera) {
        return Ok(ResultadoImportar::OtraParte);
    }
    for m in &i.medias {
        let de_otra: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM anilist_vinculo WHERE aid <> ?1 AND anilist_id = ?2
                           AND (origen = 'manual' OR (origen = 'auto' AND confianza >= 0.85)))
                 OR EXISTS(SELECT 1 FROM anilist_parte WHERE aid <> ?1 AND anilist_id = ?2)",
            params![i.aid, m.anilist_id],
            |f| f.get(0),
        )?;
        if de_otra {
            return Ok(ResultadoImportar::OtraParte);
        }
    }
    for m in &i.medias {
        anilist::guardar_media(&tx, ahora, m)?;
    }
    let serie = Serie { aid: i.aid, slug: &i.slug, titulo: &i.titulo };
    anilist::fijar_vinculo_en(&tx, ahora, &serie, Some(primera), i.confianza, "auto")?;
    if !i.partes.is_empty() {
        partes::guardar_en(&tx, i.aid, primera, &i.partes)?;
    }
    let con_estado: bool =
        tx.query_row("SELECT EXISTS(SELECT 1 FROM siguiendo WHERE aid = ?1)", params![i.aid], |f| f.get(0))?;
    if !con_estado {
        sync::aplicar_bajadas_en(&tx, ahora, std::slice::from_ref(&i.bajada))?;
    }
    for m in &i.medias {
        tx.execute("DELETE FROM anilist_no_importada WHERE anilist_id = ?1", params![m.anilist_id])?;
    }
    tx.commit()?;
    Ok(if con_estado { ResultadoImportar::ConEstado } else { ResultadoImportar::Anadida })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;
    use crate::datos::anilist::fijar_vinculo;
    use crate::datos::biblioteca::fijar_estado;
    use crate::datos::partes::{self, pruebas::{spy, spy_partes}};
    use crate::datos::progreso::Serie;
    use crate::datos::sync::{borrar_cuenta, guardar_cuenta, series_para_sync, Tramo};

    const DIA: i64 = 24 * 60 * 60 * 1000;

    fn descartadas(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM anilist_no_importada", [], |f| f.get(0)).unwrap()
    }

    #[test]
    fn faltan_las_que_no_tienen_vinculo_firme_ni_son_una_parte() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        assert_eq!(pendientes(&conn, 1, &[300, 200, 100]).unwrap(), vec![300, 200], "conserva el orden");
        partes::guardar(&conn, 1, 100, &spy_partes()).unwrap();
        assert_eq!(pendientes(&conn, 1, &[300, 200, 100]).unwrap(), vec![300]);
        let serie = Serie { aid: 1, slug: "spy", titulo: "Spy x Family" };
        fijar_vinculo(&conn, 1, &serie, None, 0.1, "ninguno").unwrap();
        fijar_vinculo(&conn, 1, &serie, Some(100), 0.7, "auto").unwrap();
        assert_eq!(pendientes(&conn, 1, &[100]).unwrap(), vec![100], "un vínculo dudoso no cuenta");
    }

    #[test]
    fn un_descarte_vale_tres_dias_si_no_esta_y_treinta_si_es_otra_cosa() {
        let conn = abrir_en_memoria().unwrap();
        for (id, motivo) in [(1, "no_esta"), (2, "sin_confirmar"), (3, "otra_parte"), (4, "quitada")] {
            descartar(&conn, 0, id, "Obra", motivo).unwrap();
        }
        assert!(pendientes(&conn, 3 * DIA - 1, &[1, 2, 3, 4]).unwrap().is_empty());
        assert_eq!(pendientes(&conn, 3 * DIA, &[1, 2, 3, 4]).unwrap(), vec![1]);
        assert_eq!(pendientes(&conn, 30 * DIA, &[1, 2, 3, 4]).unwrap(), vec![1, 2, 3, 4]);
    }

    #[test]
    fn el_descarte_se_borra_si_la_obra_sale_de_la_lista_o_acaba_vinculada() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        descartar(&conn, 0, 100, "Vinculada", "no_esta").unwrap();
        descartar(&conn, 0, 500, "Fuera de la lista", "no_esta").unwrap();
        descartar(&conn, 0, 600, "Sigue", "no_esta").unwrap();
        assert!(pendientes(&conn, 1, &[100, 600]).unwrap().is_empty());
        assert_eq!(descartadas(&conn), 1);
    }

    #[test]
    fn descartar_valida_y_sustituye() {
        let conn = abrir_en_memoria().unwrap();
        assert!(descartar(&conn, 0, 0, "x", "no_esta").is_err());
        assert!(descartar(&conn, 0, 1, " ", "no_esta").is_err());
        assert!(descartar(&conn, 0, 1, "x", "otro").is_err());
        descartar(&conn, 0, 1, "x", "no_esta").unwrap();
        descartar(&conn, 5, 1, "x", "otra_parte").unwrap();
        assert_eq!(descartadas(&conn), 1);
    }

    #[test]
    fn otra_cuenta_o_ninguna_vacia_los_descartes() {
        let conn = abrir_en_memoria().unwrap();
        guardar_cuenta(&conn, 1, "a").unwrap();
        descartar(&conn, 0, 1, "x", "no_esta").unwrap();
        guardar_cuenta(&conn, 1, "a").unwrap();
        assert_eq!(descartadas(&conn), 1, "volver a conectar la misma no los toca");
        guardar_cuenta(&conn, 2, "b").unwrap();
        assert_eq!(descartadas(&conn), 0);
        descartar(&conn, 0, 1, "x", "no_esta").unwrap();
        borrar_cuenta(&conn).unwrap();
        assert_eq!(descartadas(&conn), 0);
    }

    fn media(id: i64, episodios: i64) -> MediaAnilist {
        MediaAnilist { anilist_id: id, titulo_romaji: format!("Obra {id}"), episodios: Some(episodios), ..Default::default() }
    }

    fn una() -> Importacion {
        Importacion {
            aid: 1,
            slug: "spy".into(),
            titulo: "Spy x Family".into(),
            confianza: 1.0,
            medias: vec![media(100, 12)],
            partes: vec![],
            bajada: Bajada { aid: 1, estado: Some(5), estado_en: Some(777), progreso: Some(3), tramos: vec![] },
        }
    }

    fn con_partes() -> Importacion {
        Importacion {
            medias: vec![media(100, 12), media(200, 13)],
            partes: spy_partes(),
            bajada: Bajada {
                aid: 1,
                estado: Some(1),
                estado_en: Some(777),
                progreso: None,
                tramos: vec![Tramo { desde: 1, progreso: 12 }, Tramo { desde: 13, progreso: 2 }],
            },
            ..una()
        }
    }

    fn filas(conn: &Connection, tabla: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {tabla}"), [], |f| f.get(0)).unwrap()
    }

    const SPY: Serie<'static> = Serie { aid: 1, slug: "spy", titulo: "Spy x Family" };

    #[test]
    fn importa_una_serie_nueva_con_la_hora_de_anilist() {
        let conn = abrir_en_memoria().unwrap();
        descartar(&conn, 0, 100, "Spy", "no_esta").unwrap();
        assert_eq!(importar(&conn, 9, &una()).unwrap(), ResultadoImportar::Anadida);
        let s = &series_para_sync(&conn, None).unwrap()[0];
        assert_eq!((s.aid, s.anilist_id, s.estado, s.actualizado, s.progreso), (1, 100, Some(5), 777, 3));
        assert_eq!(descartadas(&conn), 0);
    }

    #[test]
    fn importa_una_serie_con_partes() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(importar(&conn, 9, &con_partes()).unwrap(), ResultadoImportar::Anadida);
        let s = &series_para_sync(&conn, None).unwrap()[0];
        assert_eq!(s.partes.iter().map(|p| (p.anilist_id, p.progreso)).collect::<Vec<_>>(), vec![(100, 12), (200, 2)]);
    }

    #[test]
    fn no_escribe_nada_si_el_usuario_la_quito() {
        let conn = abrir_en_memoria().unwrap();
        fijar_estado(&conn, &SPY, 1).unwrap();
        fijar_estado(&conn, &SPY, 0).unwrap();
        assert_eq!(importar(&conn, 9, &una()).unwrap(), ResultadoImportar::Quitada);
        assert_eq!((filas(&conn, "anilist_vinculo"), filas(&conn, "siguiendo"), filas(&conn, "anilist_media")), (0, 0, 0));
    }

    #[test]
    fn no_cambia_un_vinculo_firme_y_si_uno_dudoso() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        let otra = Importacion { medias: vec![media(300, 12)], ..una() };
        assert_eq!(importar(&conn, 9, &otra).unwrap(), ResultadoImportar::OtraParte);
        assert_eq!((filas(&conn, "siguiendo"), filas(&conn, "anilist_media")), (0, 2));
        fijar_vinculo(&conn, 1, &SPY, Some(100), 0.7, "auto").unwrap();
        assert_eq!(importar(&conn, 9, &otra).unwrap(), ResultadoImportar::Anadida);
        assert_eq!(series_para_sync(&conn, None).unwrap()[0].anilist_id, 300);
    }

    #[test]
    fn no_reparte_una_obra_que_ya_es_de_otra_serie() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(importar(&conn, 9, &con_partes()).unwrap(), ResultadoImportar::Anadida);
        let otra = Importacion {
            aid: 2,
            slug: "spy-2".into(),
            medias: vec![media(200, 13)],
            bajada: Bajada { aid: 2, ..una().bajada },
            ..una()
        };
        assert_eq!(importar(&conn, 9, &otra).unwrap(), ResultadoImportar::OtraParte);
        assert_eq!(filas(&conn, "anime"), 1);
    }

    #[test]
    fn con_estado_local_solo_pone_el_vinculo() {
        let conn = abrir_en_memoria().unwrap();
        fijar_estado(&conn, &SPY, 2).unwrap();
        assert_eq!(importar(&conn, 9, &una()).unwrap(), ResultadoImportar::ConEstado);
        let s = &series_para_sync(&conn, None).unwrap()[0];
        assert_eq!((s.anilist_id, s.estado, s.progreso), (100, Some(2), 0));
    }

    #[test]
    fn si_falla_a_mitad_no_queda_nada() {
        let conn = abrir_en_memoria().unwrap();
        let mut rota = con_partes();
        rota.partes[1].desde = 14; // hueco: falla al guardar el reparto, con la serie y el vínculo ya escritos
        assert!(importar(&conn, 9, &rota).is_err());
        for t in ["anime", "anilist_media", "anilist_vinculo", "anilist_parte", "siguiendo", "historial"] {
            assert_eq!(filas(&conn, t), 0, "{t}");
        }
    }

    #[test]
    fn rechaza_importaciones_incoherentes() {
        let conn = abrir_en_memoria().unwrap();
        for mala in [
            Importacion { medias: vec![], ..una() },
            Importacion { confianza: 0.8, ..una() },
            Importacion { bajada: Bajada { aid: 2, ..una().bajada }, ..una() },
            Importacion { bajada: Bajada { estado: None, ..una().bajada }, ..una() },
            Importacion { medias: vec![media(100, 12)], ..con_partes() },
        ] {
            assert!(importar(&conn, 9, &mala).is_err());
        }
    }

    #[test]
    fn las_no_anadidas_salen_por_titulo_sin_las_quitadas_ni_las_ya_vinculadas() {
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        for (id, titulo, motivo) in [
            (500, "Trigun", "no_esta"),
            (501, "baccano", "sin_confirmar"),
            (502, "Monster", "otra_parte"),
            (503, "Gintama", "quitada"),
            (100, "Spy x Family", "no_esta"), // el usuario la vinculó después a mano
        ] {
            descartar(&conn, 0, id, titulo, motivo).unwrap();
        }
        let titulos: Vec<String> = no_anadidas(&conn).unwrap().into_iter().map(|n| n.titulo).collect();
        assert_eq!(titulos, vec!["baccano", "Monster", "Trigun"]);
    }

    /// La otra mitad está en `listaIdaYVuelta.test.ts`, que con esto mismo comprueba que no quede nada que subir.
    #[test]
    fn lo_importado_sale_hacia_la_sincronizacion_como_espera_la_app() {
        #[derive(Deserialize)]
        struct Caso {
            importacion: Importacion,
            local: serde_json::Value,
        }
        #[derive(Deserialize)]
        struct Datos {
            series: Vec<Caso>,
        }
        let datos: Datos = serde_json::from_str(include_str!("../../../src/pruebas/lista-anilist.json")).unwrap();
        let conn = abrir_en_memoria().unwrap();
        for c in &datos.series {
            assert_eq!(importar(&conn, 9, &c.importacion).unwrap(), ResultadoImportar::Anadida);
        }
        let mut salen = series_para_sync(&conn, None).unwrap();
        salen.sort_by_key(|s| s.aid);
        assert_eq!(salen.len(), datos.series.len());
        for (sale, c) in salen.iter().zip(&datos.series) {
            assert_eq!(serde_json::to_value(sale).unwrap(), c.local);
        }
    }
}
