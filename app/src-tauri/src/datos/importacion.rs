//! Traer a Mado las series de la lista de AniList: qué obras faltan por buscar, cuáles no se añadieron y el alta de una serie.

use super::{Error, Resultado};
use rusqlite::{params, Connection};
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

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;
    use crate::datos::anilist::fijar_vinculo;
    use crate::datos::partes::{self, pruebas::{spy, spy_partes}};
    use crate::datos::progreso::Serie;
    use crate::datos::sync::{borrar_cuenta, guardar_cuenta};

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
}
