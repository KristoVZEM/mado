//! Datos para sincronizar la lista con la cuenta de AniList.

use super::{Error, Resultado};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// Tope de episodios que una bajada marca como vistos (el mismo que `anteriores` en `marcar_visto`).
pub const MAX_PROGRESO: i64 = 5000;
const MAX_BAJADAS: usize = 5000;
const MAX_NOMBRE: usize = 100;

/// Una parte de una serie que animeav1 junta. `episodios = None`: en emisión y sin total conocido.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParteLocal {
    pub anilist_id: i64,
    pub desde: i64,
    pub progreso: i64,
    pub episodios: Option<i64>,
    /// Si se vio el último episodio de la parte, aunque haya huecos.
    pub ultimo_visto: bool,
}

/// Una serie vinculada con lo que hace falta para sincronizarla. `progreso` es el episodio entero más
/// alto del historial (AniList no guarda decimales).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerieLocalSync {
    pub aid: i64,
    pub anilist_id: i64,
    pub estado: Option<u8>,
    /// Milisegundos; 0 si el estado no tiene hora o no hay estado.
    pub actualizado: i64,
    pub progreso: i64,
    pub episodios: Option<i64>,
    /// Vacío si la serie es una sola obra. Con partes, `progreso` y `episodios` son los de la página entera.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub partes: Vec<ParteLocal>,
}

/// Cuántos episodios vistos hay seguidos a partir de `desde`. Un hueco corta la cuenta y los decimales (especiales) se
/// ignoran. Es la regla de Mihon («solo cuenta la lectura continua»): ver el 12 sin el resto no son 12 episodios vistos. Si
/// se empieza a contar en el 0, haber visto el 1 lo da por visto: es un prólogo que muchos se saltan. `numeros` va en orden.
fn racha_desde(numeros: &[f64], desde: i64) -> i64 {
    let mut siguiente = desde;
    for &n in numeros {
        if n < siguiente as f64 || n.fract() != 0.0 {
            continue;
        }
        if n == siguiente as f64 {
            siguiente += 1;
        } else if desde == 0 && siguiente == 0 && n == 1.0 {
            siguiente = 2;
        } else {
            break;
        }
    }
    siguiente - desde
}

/// Series con vínculo `manual`, o `auto` con confianza >= 0,85 (las dudosas no se sincronizan).
/// Omite las series que el usuario quitó en este equipo. Con `solo_aid` devuelve únicamente esa serie. `progreso` es la
/// racha continua del historial.
pub fn series_para_sync(conn: &Connection, solo_aid: Option<i64>) -> Resultado<Vec<SerieLocalSync>> {
    let mut vistos = conn.prepare("SELECT numero FROM historial WHERE aid = ?1 ORDER BY numero")?;
    let mut st = conn.prepare(
        "SELECT v.aid, v.anilist_id, s.estado, COALESCE(s.actualizado, 0), 0,
                m.episodios
         FROM anilist_vinculo v
         LEFT JOIN anilist_media m ON m.anilist_id = v.anilist_id
         LEFT JOIN siguiendo s ON s.aid = v.aid
         WHERE v.anilist_id IS NOT NULL
           AND (v.origen = 'manual' OR (v.origen = 'auto' AND v.confianza >= 0.85))
           AND NOT EXISTS (SELECT 1 FROM siguiendo_quitada q WHERE q.aid = v.aid)
           AND (?1 IS NULL OR v.aid = ?1)
         ORDER BY v.aid",
    )?;
    let filas = st.query_map(params![solo_aid], |f| {
        Ok(SerieLocalSync {
            aid: f.get(0)?,
            anilist_id: f.get(1)?,
            estado: f.get(2)?,
            actualizado: f.get(3)?,
            progreso: f.get(4)?,
            episodios: f.get(5)?,
            partes: Vec::new(),
        })
    })?;
    let mut series = filas.collect::<Result<Vec<_>, _>>()?;
    for s in &mut series {
        let numeros = vistos.query_map(params![s.aid], |f| f.get::<_, f64>(0))?.collect::<Result<Vec<_>, _>>()?;
        let partes = super::partes::leer(conn, s.aid)?;
        let (Some(primera), Some(ultima)) = (partes.first(), partes.last()) else {
            s.progreso = racha_desde(&numeros, 1);
            continue;
        };
        s.progreso = racha_desde(&numeros, primera.desde);
        s.episodios = ultima.hasta.map(|h| h - primera.desde + 1);
        s.partes = partes
            .iter()
            .map(|p| {
                let episodios = p.hasta.map(|h| h - p.desde + 1);
                let racha = racha_desde(&numeros, p.desde);
                ParteLocal {
                    anilist_id: p.anilist_id,
                    desde: p.desde,
                    progreso: episodios.map_or(racha, |n| racha.min(n)),
                    episodios,
                    ultimo_visto: p.hasta.is_some_and(|h| numeros.contains(&(h as f64))),
                }
            })
            .collect();
    }
    Ok(series)
}

/// Marca vistos `progreso` episodios de la página a partir de `desde`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Tramo {
    pub desde: i64,
    pub progreso: i64,
}

/// Lo que AniList manda a local para una serie. `estado_en` (ms) es la hora remota del estado.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bajada {
    pub aid: i64,
    pub estado: Option<u8>,
    pub estado_en: Option<i64>,
    pub progreso: Option<i64>,
    /// En lugar de `progreso`, para una serie con partes.
    #[serde(default)]
    pub tramos: Vec<Tramo>,
}

fn validar_bajada(b: &Bajada) -> Resultado<()> {
    if b.aid <= 0 {
        return Err(Error::Invalido("aid inválido".into()));
    }
    if let Some(e) = b.estado
        && !(1..=5).contains(&e)
    {
        return Err(Error::Invalido(format!("estado inválido: {e} (se espera de 1 a 5)")));
    }
    if let Some(t) = b.estado_en
        && t < 0
    {
        return Err(Error::Invalido("la hora del estado no puede ser negativa".into()));
    }
    if let Some(p) = b.progreso
        && !(1..=MAX_PROGRESO).contains(&p)
    {
        return Err(Error::Invalido(format!("progreso inválido: {p} (se espera de 1 a {MAX_PROGRESO})")));
    }
    if let Some(t) = b.tramos.iter().find(|t| !(0..=MAX_PROGRESO).contains(&t.desde) || !(1..=MAX_PROGRESO).contains(&t.progreso)) {
        return Err(Error::Invalido(format!("tramo inválido: {} episodios desde el {}", t.progreso, t.desde)));
    }
    Ok(())
}

/// Marca vistos `desde..=hasta` sin pisar los que ya lo estaban y borra lo pendiente de `limpiar_desde` a `hasta`.
fn marcar_tramo(conn: &Connection, ahora: i64, aid: i64, desde: i64, hasta: i64, limpiar_desde: f64) -> Resultado<()> {
    conn.execute(
        "DELETE FROM progreso WHERE aid = ?1 AND numero >= ?2 AND numero <= ?3",
        params![aid, limpiar_desde, hasta as f64],
    )?;
    for numero in desde..=hasta {
        conn.execute(
            "INSERT INTO historial (aid, numero, visto_en) VALUES (?1, ?2, ?3) ON CONFLICT(aid, numero) DO NOTHING",
            params![aid, numero as f64, ahora],
        )?;
    }
    Ok(())
}

/// Aplica las bajadas en una sola transacción (si una falla no cambia nada) y devuelve cuántas se
/// aplicaron. Omite las series que el usuario quitó en este equipo. El estado sin hora remota se fecha con `ahora`. El
/// progreso `n` marca vistos los episodios `1..=n` sin pisar los que ya lo estaban y borra su progreso pendiente.
pub fn aplicar_bajadas(conn: &Connection, ahora: i64, bajadas: &[Bajada]) -> Resultado<u32> {
    let tx = conn.unchecked_transaction()?;
    let aplicadas = aplicar_bajadas_en(&tx, ahora, bajadas)?;
    tx.commit()?;
    Ok(aplicadas)
}

/// Lo mismo que `aplicar_bajadas`, dentro de la transacción de quien llama.
pub(super) fn aplicar_bajadas_en(conn: &Connection, ahora: i64, bajadas: &[Bajada]) -> Resultado<u32> {
    if bajadas.len() > MAX_BAJADAS {
        return Err(Error::Invalido(format!("demasiadas bajadas (máximo {MAX_BAJADAS})")));
    }
    bajadas.iter().try_for_each(validar_bajada)?;
    let mut aplicadas = 0u32;
    for b in bajadas {
        // El usuario pudo quitarla mientras se bajaba la lista: su decisión manda.
        if conn.query_row("SELECT EXISTS(SELECT 1 FROM siguiendo_quitada WHERE aid = ?1)", params![b.aid], |f| f.get(0))? {
            continue;
        }
        aplicadas += 1;
        if let Some(estado) = b.estado {
            conn.execute(
                "INSERT INTO siguiendo (aid, estado, actualizado) VALUES (?1, ?2, ?3)
                 ON CONFLICT(aid) DO UPDATE SET estado = excluded.estado, actualizado = excluded.actualizado",
                params![b.aid, estado, b.estado_en.unwrap_or(ahora)],
            )?;
        }
        if let Some(n) = b.progreso {
            // Desde el principio: se limpia también lo pendiente de un episodio 0 o un especial anterior al 1.
            marcar_tramo(conn, ahora, b.aid, 1, n, 0.0)?;
        }
        for t in &b.tramos {
            marcar_tramo(conn, ahora, b.aid, t.desde, t.desde + t.progreso - 1, t.desde as f64)?;
        }
    }
    Ok(aplicadas)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cuenta {
    pub usuario_id: i64,
    pub nombre: String,
    /// Milisegundos de la última sincronización completa; `None` = aún no hubo (pide vista previa).
    pub ultima_sync: Option<i64>,
}

pub fn leer_cuenta(conn: &Connection) -> Resultado<Option<Cuenta>> {
    Ok(conn
        .query_row("SELECT usuario_id, nombre, ultima_sync FROM anilist_cuenta WHERE id = 1", [], |f| {
            Ok(Cuenta { usuario_id: f.get(0)?, nombre: f.get(1)?, ultima_sync: f.get(2)? })
        })
        .optional()?)
}

/// Guarda la cuenta conectada. Si es la misma, conserva `ultima_sync`; si cambia, la borra.
pub fn guardar_cuenta(conn: &Connection, usuario_id: i64, nombre: &str) -> Resultado<()> {
    if usuario_id <= 0 {
        return Err(Error::Invalido("usuario_id inválido".into()));
    }
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.chars().count() > MAX_NOMBRE {
        return Err(Error::Invalido(format!("el nombre debe tener de 1 a {MAX_NOMBRE} caracteres")));
    }
    // Los descartes del importador son de la lista de la cuenta anterior.
    conn.execute(
        "DELETE FROM anilist_no_importada WHERE EXISTS (SELECT 1 FROM anilist_cuenta WHERE usuario_id <> ?1)",
        params![usuario_id],
    )?;
    conn.execute(
        "INSERT INTO anilist_cuenta (id, usuario_id, nombre, ultima_sync) VALUES (1, ?1, ?2, NULL)
         ON CONFLICT(id) DO UPDATE SET
             ultima_sync = CASE WHEN anilist_cuenta.usuario_id = excluded.usuario_id
                                THEN anilist_cuenta.ultima_sync ELSE NULL END,
             usuario_id = excluded.usuario_id, nombre = excluded.nombre",
        params![usuario_id, nombre],
    )?;
    Ok(())
}

pub fn borrar_cuenta(conn: &Connection) -> Resultado<()> {
    conn.execute_batch("DELETE FROM anilist_cuenta; DELETE FROM anilist_no_importada;")?;
    Ok(())
}

/// Anota la hora de la última sincronización completa. Falla si no hay cuenta conectada.
pub fn marcar_sincronizada(conn: &Connection, ahora: i64) -> Resultado<()> {
    let n = conn.execute("UPDATE anilist_cuenta SET ultima_sync = ?1 WHERE id = 1", params![ahora])?;
    if n == 0 {
        return Err(Error::Invalido("no hay una cuenta de AniList conectada".into()));
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;
    use crate::datos::anilist::{fijar_vinculo, guardar_media, MediaAnilist};
    use crate::datos::progreso::Serie;

    fn obra(id: i64, episodios: Option<i64>) -> MediaAnilist {
        MediaAnilist { anilist_id: id, titulo_romaji: format!("Obra {id}"), episodios, ..Default::default() }
    }

    fn serie(aid: i64) -> (i64, String) {
        (aid, format!("serie-{aid}"))
    }

    fn vincular(conn: &Connection, aid: i64, anilist_id: i64, confianza: f64, origen: &str, episodios: Option<i64>) {
        guardar_media(conn, 1, &obra(anilist_id, episodios)).unwrap();
        let (a, slug) = serie(aid);
        let s = Serie { aid: a, slug: &slug, titulo: &slug };
        fijar_vinculo(conn, 1, &s, Some(anilist_id), confianza, origen).unwrap();
    }

    #[test]
    fn solo_entran_las_series_con_vinculo_firme() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", Some(12));
        vincular(&conn, 2, 200, 0.70, "auto", None); // dudoso
        vincular(&conn, 3, 300, 0.70, "manual", None); // manual vale siempre
        let s = Serie { aid: 4, slug: "s4", titulo: "s4" };
        fijar_vinculo(&conn, 1, &s, None, 0.1, "ninguno").unwrap();
        let aids: Vec<i64> = series_para_sync(&conn, None).unwrap().iter().map(|x| x.aid).collect();
        assert_eq!(aids, vec![1, 3]);
    }

    #[test]
    fn trae_estado_hora_progreso_y_episodios() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", Some(12));
        conn.execute("INSERT INTO siguiendo (aid, estado, actualizado) VALUES (1, 3, 777)", []).unwrap();
        conn.execute("INSERT INTO historial (aid, numero, visto_en) VALUES (1, 1.0, 1), (1, 2.0, 1)", []).unwrap();
        let s = &series_para_sync(&conn, None).unwrap()[0];
        assert_eq!((s.anilist_id, s.estado, s.actualizado, s.progreso, s.episodios), (100, Some(3), 777, 2, Some(12)));
    }

    fn progreso_con_historial(numeros: &[f64]) -> i64 {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", None);
        for n in numeros {
            conn.execute("INSERT INTO historial (aid, numero, visto_en) VALUES (1, ?1, 1)", params![n]).unwrap();
        }
        series_para_sync(&conn, None).unwrap()[0].progreso
    }

    #[test]
    fn el_progreso_es_la_racha_continua_desde_el_episodio_1() {
        assert_eq!(progreso_con_historial(&[]), 0);
        assert_eq!(progreso_con_historial(&[1.0, 2.0, 3.0]), 3);
        assert_eq!(progreso_con_historial(&[1.0, 2.0, 3.0, 5.0, 6.0]), 3, "un hueco corta la racha");
        assert_eq!(progreso_con_historial(&[12.0]), 0, "ver solo el 12 no son 12 episodios");
        assert_eq!(progreso_con_historial(&[14.0, 15.0, 25.0]), 0, "numeración corrida: no hay racha desde el 1");
        assert_eq!(progreso_con_historial(&[1.0, 2.0, 2.5, 3.0]), 3, "un especial 2.5 no rompe la racha");
        assert_eq!(progreso_con_historial(&[1.5, 2.0]), 0, "sin el episodio 1 entero no hay racha");
    }

    #[test]
    fn sin_estado_ni_historial_trae_none_y_cero_y_se_puede_filtrar_por_serie() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", None);
        vincular(&conn, 2, 200, 0.95, "auto", None);
        let todas = series_para_sync(&conn, None).unwrap();
        assert_eq!((todas[0].estado, todas[0].actualizado, todas[0].progreso), (None, 0, 0));
        let una = series_para_sync(&conn, Some(2)).unwrap();
        assert_eq!(una.len(), 1);
        assert_eq!(una[0].aid, 2);
    }

    fn bajada(aid: i64) -> Bajada {
        Bajada { aid, estado: None, estado_en: None, progreso: None, tramos: Vec::new() }
    }

    #[test]
    fn bajar_estado_crea_o_cambia_la_fila_con_la_hora_remota() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", None);
        let b = Bajada { estado: Some(2), estado_en: Some(5000), ..bajada(1) };
        assert_eq!(aplicar_bajadas(&conn, 9999, &[b]).unwrap(), 1);
        let f: (i64, i64) = conn
            .query_row("SELECT estado, actualizado FROM siguiendo WHERE aid = 1", [], |f| Ok((f.get(0)?, f.get(1)?)))
            .unwrap();
        assert_eq!(f, (2, 5000));
        let b2 = Bajada { estado: Some(3), ..bajada(1) }; // sin hora remota: usa «ahora»
        aplicar_bajadas(&conn, 9999, &[b2]).unwrap();
        let t: i64 = conn.query_row("SELECT actualizado FROM siguiendo WHERE aid = 1", [], |f| f.get(0)).unwrap();
        assert_eq!(t, 9999);
    }

    #[test]
    fn bajar_progreso_marca_vistos_1_a_n_sin_pisar_fechas_y_limpia_el_progreso_pendiente() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", None);
        conn.execute("INSERT INTO historial (aid, numero, visto_en) VALUES (1, 2.0, 111)", []).unwrap();
        conn.execute("INSERT INTO progreso VALUES (1, 3.0, 50.0, 1400.0, 1), (1, 9.0, 50.0, 1400.0, 1)", []).unwrap();
        aplicar_bajadas(&conn, 500, &[Bajada { progreso: Some(4), ..bajada(1) }]).unwrap();
        let vistos: Vec<(f64, i64)> = {
            let mut st = conn.prepare("SELECT numero, visto_en FROM historial WHERE aid = 1 ORDER BY numero").unwrap();
            st.query_map([], |f| Ok((f.get(0)?, f.get(1)?))).unwrap().map(|r| r.unwrap()).collect()
        };
        assert_eq!(vistos, vec![(1.0, 500), (2.0, 111), (3.0, 500), (4.0, 500)]);
        let pendientes: Vec<f64> = {
            let mut st = conn.prepare("SELECT numero FROM progreso WHERE aid = 1").unwrap();
            st.query_map([], |f| f.get(0)).unwrap().map(|r| r.unwrap()).collect()
        };
        assert_eq!(pendientes, vec![9.0], "solo se borra el progreso de lo que pasa a visto");
    }

    #[test]
    fn una_bajada_invalida_no_cambia_nada() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", None);
        let buena = Bajada { estado: Some(1), ..bajada(1) };
        for mala in [
            Bajada { estado: Some(0), ..bajada(1) },
            Bajada { estado: Some(6), ..bajada(1) },
            Bajada { progreso: Some(0), ..bajada(1) },
            Bajada { progreso: Some(MAX_PROGRESO + 1), ..bajada(1) },
            Bajada { estado: Some(1), ..bajada(0) },
            Bajada { estado: Some(1), ..bajada(99) }, // serie desconocida: viola la clave foránea
        ] {
            assert!(aplicar_bajadas(&conn, 1, &[buena.clone(), mala]).is_err());
        }
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM siguiendo", [], |f| f.get(0)).unwrap();
        assert_eq!(n, 0, "la transacción entera se deshizo");
    }

    #[test]
    fn la_cuenta_se_guarda_se_lee_y_se_borra() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(leer_cuenta(&conn).unwrap(), None);
        guardar_cuenta(&conn, 42, "kristo").unwrap();
        assert_eq!(
            leer_cuenta(&conn).unwrap(),
            Some(Cuenta { usuario_id: 42, nombre: "kristo".into(), ultima_sync: None })
        );
        marcar_sincronizada(&conn, 1234).unwrap();
        assert_eq!(leer_cuenta(&conn).unwrap().unwrap().ultima_sync, Some(1234));
        guardar_cuenta(&conn, 42, "kristo2").unwrap(); // misma cuenta: conserva la última sincronización
        assert_eq!(leer_cuenta(&conn).unwrap().unwrap().ultima_sync, Some(1234));
        guardar_cuenta(&conn, 43, "otra").unwrap(); // otra cuenta: vuelve a pedir vista previa
        assert_eq!(leer_cuenta(&conn).unwrap().unwrap().ultima_sync, None);
        borrar_cuenta(&conn).unwrap();
        assert_eq!(leer_cuenta(&conn).unwrap(), None);
    }

    #[test]
    fn la_cuenta_rechaza_datos_invalidos_y_marcar_sin_cuenta_falla() {
        let conn = abrir_en_memoria().unwrap();
        assert!(guardar_cuenta(&conn, 0, "x").is_err());
        assert!(guardar_cuenta(&conn, 1, "  ").is_err());
        assert!(guardar_cuenta(&conn, 1, &"a".repeat(101)).is_err());
        assert!(marcar_sincronizada(&conn, 1).is_err());
    }

    /// El fallo original: a los 5 s de quitar una serie, la sincronización la volvía a poner con el estado de AniList.
    #[test]
    fn una_serie_quitada_no_entra_en_la_sincronizacion_hasta_que_se_vuelve_a_poner() {
        use crate::datos::biblioteca::fijar_estado;
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", Some(12));
        let s = Serie { aid: 1, slug: "serie-1", titulo: "serie-1" };
        fijar_estado(&conn, &s, 1).unwrap();
        fijar_estado(&conn, &s, 0).unwrap();
        assert!(series_para_sync(&conn, None).unwrap().is_empty());
        assert!(series_para_sync(&conn, Some(1)).unwrap().is_empty());
        fijar_estado(&conn, &s, 5).unwrap();
        assert_eq!(series_para_sync(&conn, Some(1)).unwrap()[0].estado, Some(5));
    }

    #[test]
    fn una_bajada_que_ya_estaba_en_marcha_no_devuelve_una_serie_quitada() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", None);
        vincular(&conn, 2, 200, 0.95, "auto", None);
        conn.execute("INSERT INTO siguiendo_quitada VALUES (1, 5)", []).unwrap();
        let b = |aid| Bajada { estado: Some(1), progreso: Some(2), ..bajada(aid) };
        assert_eq!(aplicar_bajadas(&conn, 9, &[b(1), b(2)]).unwrap(), 1, "solo cuenta la aplicada");
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM historial WHERE aid = 1", [], |f| f.get(0)).unwrap();
        let siguiendo: i64 = conn.query_row("SELECT aid FROM siguiendo", [], |f| f.get(0)).unwrap();
        assert_eq!((n, siguiendo), (0, 2));
    }

    fn ver(conn: &Connection, aid: i64, numeros: impl IntoIterator<Item = i64>) {
        for n in numeros {
            conn.execute("INSERT INTO historial (aid, numero, visto_en) VALUES (?1, ?2, 1)", params![aid, n as f64]).unwrap();
        }
    }

    #[test]
    fn una_serie_con_partes_trae_el_progreso_de_cada_una_y_el_total_de_la_pagina() {
        use crate::datos::partes::{self, pruebas::{spy, spy_partes}};
        let conn = abrir_en_memoria().unwrap();
        spy(&conn);
        partes::guardar(&conn, 1, 100, &spy_partes()).unwrap();
        ver(&conn, 1, (1..=18).chain([25]));
        let s = &series_para_sync(&conn, None).unwrap()[0];
        assert_eq!((s.anilist_id, s.progreso, s.episodios), (100, 18, Some(25)));
        assert_eq!(s.partes, vec![
            ParteLocal { anilist_id: 100, desde: 1, progreso: 12, episodios: Some(12), ultimo_visto: true },
            ParteLocal { anilist_id: 200, desde: 13, progreso: 6, episodios: Some(13), ultimo_visto: true },
        ]);
    }

    #[test]
    fn con_episodio_0_sin_ver_la_cuenta_no_se_corta() {
        assert_eq!(racha_desde(&[1.0, 2.0, 3.0], 0), 4, "ver el 1 da por visto el 0");
        assert_eq!(racha_desde(&[0.0, 1.0, 2.0], 0), 3);
        assert_eq!(racha_desde(&[2.0, 3.0], 0), 0);
        assert_eq!(racha_desde(&[1.0, 13.0, 13.5, 14.0, 16.0], 13), 2);
    }

    #[test]
    fn un_tramo_marca_solo_sus_episodios() {
        let conn = abrir_en_memoria().unwrap();
        vincular(&conn, 1, 100, 0.95, "auto", None);
        conn.execute("INSERT INTO progreso VALUES (1, 5.0, 50.0, 1400.0, 1), (1, 14.0, 50.0, 1400.0, 1)", []).unwrap();
        let b = Bajada { tramos: vec![Tramo { desde: 13, progreso: 3 }], ..bajada(1) };
        aplicar_bajadas(&conn, 7, &[b]).unwrap();
        let lista = |sql: &str| -> Vec<f64> {
            conn.prepare(sql).unwrap().query_map([], |f| f.get(0)).unwrap().map(|r| r.unwrap()).collect()
        };
        assert_eq!(lista("SELECT numero FROM historial ORDER BY numero"), vec![13.0, 14.0, 15.0]);
        assert_eq!(lista("SELECT numero FROM progreso"), vec![5.0], "lo de la primera parte no se toca");
        let mala = Bajada { tramos: vec![Tramo { desde: -1, progreso: 3 }], ..bajada(1) };
        assert!(aplicar_bajadas(&conn, 7, &[mala]).is_err());
    }
}
