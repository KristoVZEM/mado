//! Datos de AniList: caché de obras, vínculo con las series del usuario y agenda de emisión.
//! Las horas de emisión van en segundos (como AniList); `actualizado`, en milisegundos.

use super::progreso::{registrar_anime_sin_pisar, validar_serie, Serie};
use super::{Error, Resultado};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const MAX_TEXTO: usize = 500;
pub(super) const MAX_SINOPSIS: usize = 20_000;
const MAX_URL: usize = 2000;
pub(super) const MAX_LISTA: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Relacion {
    pub anilist_id: i64,
    pub tipo: String,
    pub titulo: String,
    #[serde(default)]
    pub portada: Option<String>,
    /// Lo guardado antes de la v13 no lo trae.
    #[serde(default)]
    pub mal_id: Option<i64>,
    #[serde(default)]
    pub episodios: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaAnilist {
    pub anilist_id: i64,
    pub mal_id: Option<i64>,
    pub titulo_romaji: String,
    pub titulo_ingles: Option<String>,
    pub titulo_nativo: Option<String>,
    pub sinopsis: Option<String>,
    pub generos: Vec<String>,
    pub formato: Option<String>,
    pub estudio: Option<String>,
    pub puntuacion: Option<i64>,
    pub episodios: Option<i64>,
    pub estado: Option<String>,
    pub portada: Option<String>,
    pub banner: Option<String>,
    pub siguiente_ep: Option<i64>,
    pub siguiente_en: Option<i64>,
    pub relaciones: Vec<Relacion>,
    pub sinonimos: Vec<String>,
    pub anio: Option<i64>,
    /// Duración típica de un episodio, en minutos.
    #[serde(default)]
    pub duracion: Option<i64>,
    /// Lo pone Rust al guardar (milisegundos); lo que llegue de fuera se ignora.
    #[serde(default)]
    pub actualizado: i64,
}

fn texto_ok(campo: &str, v: &str, max: usize) -> Resultado<()> {
    if v.chars().count() > max {
        return Err(Error::Invalido(format!("{campo} demasiado largo (máximo {max} caracteres)")));
    }
    Ok(())
}

fn opcional_ok(campo: &str, v: &Option<String>, max: usize) -> Resultado<()> {
    v.as_deref().map_or(Ok(()), |t| texto_ok(campo, t, max))
}

fn url_ok(campo: &str, v: &Option<String>) -> Resultado<()> {
    match v.as_deref() {
        Some(u) if !u.starts_with("https://") || u.len() > MAX_URL => {
            Err(Error::Invalido(format!("{campo}: se espera una URL https de hasta {MAX_URL} caracteres")))
        }
        _ => Ok(()),
    }
}

fn lista_ok(campo: &str, v: &[String]) -> Resultado<()> {
    if v.len() > MAX_LISTA {
        return Err(Error::Invalido(format!("{campo}: demasiados elementos (máximo {MAX_LISTA})")));
    }
    v.iter().try_for_each(|t| texto_ok(campo, t, MAX_TEXTO))
}

fn validar_media(m: &MediaAnilist) -> Resultado<()> {
    if m.anilist_id <= 0 {
        return Err(Error::Invalido("anilist_id debe ser positivo".into()));
    }
    if m.titulo_romaji.trim().is_empty() {
        return Err(Error::Invalido("la obra no tiene título".into()));
    }
    texto_ok("titulo_romaji", &m.titulo_romaji, MAX_TEXTO)?;
    opcional_ok("titulo_ingles", &m.titulo_ingles, MAX_TEXTO)?;
    opcional_ok("titulo_nativo", &m.titulo_nativo, MAX_TEXTO)?;
    opcional_ok("sinopsis", &m.sinopsis, MAX_SINOPSIS)?;
    opcional_ok("formato", &m.formato, MAX_TEXTO)?;
    opcional_ok("estudio", &m.estudio, MAX_TEXTO)?;
    opcional_ok("estado", &m.estado, MAX_TEXTO)?;
    url_ok("portada", &m.portada)?;
    url_ok("banner", &m.banner)?;
    lista_ok("generos", &m.generos)?;
    lista_ok("sinonimos", &m.sinonimos)?;
    if m.relaciones.len() > MAX_LISTA {
        return Err(Error::Invalido(format!("relaciones: demasiados elementos (máximo {MAX_LISTA})")));
    }
    for r in &m.relaciones {
        texto_ok("relacion.tipo", &r.tipo, MAX_TEXTO)?;
        texto_ok("relacion.titulo", &r.titulo, MAX_TEXTO)?;
    }
    Ok(())
}

fn json<T: Serialize + ?Sized>(v: &T) -> Resultado<String> {
    serde_json::to_string(v).map_err(|e| Error::Invalido(e.to_string()))
}

/// Guarda (o actualiza) una obra de AniList. `ahora` en milisegundos.
pub fn guardar_media(conn: &Connection, ahora: i64, m: &MediaAnilist) -> Resultado<()> {
    validar_media(m)?;
    conn.execute(
        "INSERT INTO anilist_media (anilist_id, mal_id, titulo_romaji, titulo_ingles, titulo_nativo, sinopsis,
             generos, formato, estudio, puntuacion, episodios, estado, portada, banner, siguiente_ep,
             siguiente_en, relaciones, sinonimos, anio, actualizado, duracion)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
         ON CONFLICT(anilist_id) DO UPDATE SET
             mal_id = excluded.mal_id, titulo_romaji = excluded.titulo_romaji,
             titulo_ingles = excluded.titulo_ingles, titulo_nativo = excluded.titulo_nativo,
             sinopsis = excluded.sinopsis, generos = excluded.generos, formato = excluded.formato,
             estudio = excluded.estudio, puntuacion = excluded.puntuacion, episodios = excluded.episodios,
             estado = excluded.estado, portada = excluded.portada, banner = excluded.banner,
             siguiente_ep = excluded.siguiente_ep, siguiente_en = excluded.siguiente_en,
             relaciones = excluded.relaciones, sinonimos = excluded.sinonimos, anio = excluded.anio,
             actualizado = excluded.actualizado, duracion = excluded.duracion",
        params![
            m.anilist_id,
            m.mal_id,
            m.titulo_romaji,
            m.titulo_ingles,
            m.titulo_nativo,
            m.sinopsis,
            json(&m.generos)?,
            m.formato,
            m.estudio,
            m.puntuacion,
            m.episodios,
            m.estado,
            m.portada,
            m.banner,
            m.siguiente_ep,
            m.siguiente_en,
            json(&m.relaciones)?,
            json(&m.sinonimos)?,
            m.anio,
            ahora,
            m.duracion,
        ],
    )?;
    Ok(())
}

/// Columnas de `anilist_media` con alias `m`, en el orden que lee `fila_media`.
pub(super) const COLS_MEDIA: &str = "m.anilist_id, m.mal_id, m.titulo_romaji, m.titulo_ingles, m.titulo_nativo,
    m.sinopsis, m.generos, m.formato, m.estudio, m.puntuacion, m.episodios, m.estado, m.portada, m.banner,
    m.siguiente_ep, m.siguiente_en, m.relaciones, m.sinonimos, m.anio, m.actualizado, m.duracion";

/// Lee una obra a partir de la columna `desde` (para consultas con `JOIN` que antepongan otras columnas).
pub(super) fn fila_media(f: &rusqlite::Row, desde: usize) -> rusqlite::Result<MediaAnilist> {
    let lista = |i: usize| -> rusqlite::Result<String> { f.get(desde + i) };
    Ok(MediaAnilist {
        anilist_id: f.get(desde)?,
        mal_id: f.get(desde + 1)?,
        titulo_romaji: f.get(desde + 2)?,
        titulo_ingles: f.get(desde + 3)?,
        titulo_nativo: f.get(desde + 4)?,
        sinopsis: f.get(desde + 5)?,
        generos: serde_json::from_str(&lista(6)?).unwrap_or_default(),
        formato: f.get(desde + 7)?,
        estudio: f.get(desde + 8)?,
        puntuacion: f.get(desde + 9)?,
        episodios: f.get(desde + 10)?,
        estado: f.get(desde + 11)?,
        portada: f.get(desde + 12)?,
        banner: f.get(desde + 13)?,
        siguiente_ep: f.get(desde + 14)?,
        siguiente_en: f.get(desde + 15)?,
        relaciones: serde_json::from_str(&lista(16)?).unwrap_or_default(),
        sinonimos: serde_json::from_str(&lista(17)?).unwrap_or_default(),
        anio: f.get(desde + 18)?,
        actualizado: f.get(desde + 19)?,
        duracion: f.get(desde + 20)?,
    })
}

pub fn leer_media(conn: &Connection, anilist_id: i64) -> Resultado<Option<MediaAnilist>> {
    let sql = format!("SELECT {COLS_MEDIA} FROM anilist_media m WHERE m.anilist_id = ?1");
    Ok(conn.query_row(&sql, params![anilist_id], |f| fila_media(f, 0)).optional()?)
}

const MES_MS: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vinculo {
    pub aid: i64,
    pub anilist_id: Option<i64>,
    pub confianza: f64,
    /// `auto`, `manual` o `ninguno`.
    pub origen: String,
    pub actualizado: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VinculoConMedia {
    pub vinculo: Vinculo,
    pub media: Option<MediaAnilist>,
}

/// Crea o cambia el vínculo de una serie. Devuelve `false` (sin escribir) si ya hay uno `manual` y el
/// nuevo no lo es: lo que el usuario corrigió a mano no se pisa.
pub fn fijar_vinculo(
    conn: &Connection,
    ahora: i64,
    serie: &Serie,
    anilist_id: Option<i64>,
    confianza: f64,
    origen: &str,
) -> Resultado<bool> {
    let tx = conn.unchecked_transaction()?;
    let escrito = fijar_vinculo_en(&tx, ahora, serie, anilist_id, confianza, origen)?;
    tx.commit()?;
    Ok(escrito)
}

/// Lo mismo que `fijar_vinculo`, dentro de la transacción de quien llama.
pub(super) fn fijar_vinculo_en(
    conn: &Connection,
    ahora: i64,
    serie: &Serie,
    anilist_id: Option<i64>,
    confianza: f64,
    origen: &str,
) -> Resultado<bool> {
    validar_serie(serie)?;
    if !matches!(origen, "auto" | "manual" | "ninguno") {
        return Err(Error::Invalido(format!("origen inválido: {origen}")));
    }
    if (origen == "ninguno") != anilist_id.is_none() {
        return Err(Error::Invalido("un vínculo 'ninguno' no lleva obra y los demás sí".into()));
    }
    if !confianza.is_finite() || !(0.0..=1.0).contains(&confianza) {
        return Err(Error::Invalido("la confianza debe estar entre 0 y 1".into()));
    }
    let actual: Option<(String, Option<i64>)> = conn
        .query_row("SELECT origen, anilist_id FROM anilist_vinculo WHERE aid = ?1", params![serie.aid], |f| {
            Ok((f.get(0)?, f.get(1)?))
        })
        .optional()?;
    if actual.as_ref().is_some_and(|(o, _)| o == "manual") && origen != "manual" {
        return Ok(false);
    }
    registrar_anime_sin_pisar(conn, serie)?;
    conn.execute(
        "INSERT INTO anilist_vinculo (aid, anilist_id, confianza, origen, actualizado)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(aid) DO UPDATE SET anilist_id = excluded.anilist_id, confianza = excluded.confianza,
             origen = excluded.origen, actualizado = excluded.actualizado",
        params![serie.aid, anilist_id, confianza, origen, ahora],
    )?;
    // El reparto en partes parte de la obra vinculada: con otra, ya no vale.
    if actual.is_some_and(|(_, id)| id != anilist_id) {
        conn.execute("DELETE FROM anilist_parte WHERE aid = ?1", params![serie.aid])?;
    }
    Ok(true)
}

pub fn vinculo_con_media(conn: &Connection, aid: i64) -> Resultado<Option<VinculoConMedia>> {
    let sql = format!(
        "SELECT v.aid, v.anilist_id, v.confianza, v.origen, v.actualizado, {COLS_MEDIA}
         FROM anilist_vinculo v LEFT JOIN anilist_media m ON m.anilist_id = v.anilist_id
         WHERE v.aid = ?1"
    );
    Ok(conn
        .query_row(&sql, params![aid], |f| {
            let vinculo = Vinculo {
                aid: f.get(0)?,
                anilist_id: f.get(1)?,
                confianza: f.get(2)?,
                origen: f.get(3)?,
                actualizado: f.get(4)?,
            };
            let media = if vinculo.anilist_id.is_some() { Some(fila_media(f, 5)?) } else { None };
            Ok(VinculoConMedia { vinculo, media })
        })
        .optional()?)
}

/// Un vínculo `auto` con el título de la serie y su obra en caché, para repasarlo con las reglas de hoy.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VinculoAuto {
    pub aid: i64,
    pub slug: String,
    pub titulo: String,
    pub confianza: f64,
    pub media: MediaAnilist,
}

fn vinculos_donde(conn: &Connection, condicion: &str) -> Resultado<Vec<VinculoAuto>> {
    let sql = format!(
        "SELECT v.aid, a.slug, a.titulo, v.confianza, {COLS_MEDIA}
         FROM anilist_vinculo v
         JOIN anime a ON a.aid = v.aid
         JOIN anilist_media m ON m.anilist_id = v.anilist_id
         WHERE {condicion}
         ORDER BY v.aid"
    );
    let mut st = conn.prepare(&sql)?;
    let filas = st.query_map([], |f| {
        Ok(VinculoAuto { aid: f.get(0)?, slug: f.get(1)?, titulo: f.get(2)?, confianza: f.get(3)?, media: fila_media(f, 4)? })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Todos los vínculos `auto` (los `manual` y `ninguno` quedan fuera), ordenados por `aid`.
pub fn vinculos_auto(conn: &Connection) -> Resultado<Vec<VinculoAuto>> {
    vinculos_donde(conn, "v.origen = 'auto'")
}

/// Los vínculos que se sincronizan: `manual`, o `auto` con confianza >= 0,85.
pub fn vinculos_firmes(conn: &Connection) -> Resultado<Vec<VinculoAuto>> {
    vinculos_donde(conn, "v.origen = 'manual' OR (v.origen = 'auto' AND v.confianza >= 0.85)")
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendienteEmparejar {
    pub aid: i64,
    pub slug: String,
    pub titulo: String,
    /// 0 = la sigues (`siguiendo`), 1 = favorita, 2 = el resto.
    pub prioridad: u8,
}

/// Series por emparejar: sin vínculo, o con uno `ninguno` de hace más de 30 días.
pub fn pendientes_emparejar(conn: &Connection, ahora: i64, limite: u32) -> Resultado<Vec<PendienteEmparejar>> {
    let mut st = conn.prepare(
        "SELECT a.aid, a.slug, a.titulo,
                CASE WHEN s.aid IS NOT NULL THEN 0 WHEN f.aid IS NOT NULL THEN 1 ELSE 2 END AS prioridad
         FROM anime a
         LEFT JOIN anilist_vinculo v ON v.aid = a.aid
         LEFT JOIN siguiendo s ON s.aid = a.aid
         LEFT JOIN favoritos f ON f.aid = a.aid
         WHERE v.aid IS NULL OR (v.origen = 'ninguno' AND v.actualizado < ?1)
         ORDER BY prioridad, a.aid
         LIMIT ?2",
    )?;
    let filas = st.query_map(params![ahora - MES_MS, limite], |f| {
        Ok(PendienteEmparejar { aid: f.get(0)?, slug: f.get(1)?, titulo: f.get(2)?, prioridad: f.get(3)? })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Hace pendientes de inmediato todos los vínculos `ninguno`, sin esperar a los 30 días: se usa cuando cambian
/// las reglas de emparejado y lo que no se encontró antes podría encontrarse ahora. Los `auto` y `manual` no se
/// tocan. Devuelve cuántos son.
pub fn reintentar_ningunos(conn: &Connection) -> Resultado<usize> {
    Ok(conn.execute("UPDATE anilist_vinculo SET actualizado = 0 WHERE origen = 'ninguno'", [])?)
}

const MAX_ITEMS_EMISION: usize = 2000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemEmision {
    pub anilist_id: i64,
    pub episodio: i64,
    /// Segundos desde 1970 (como AniList).
    pub emite_en: i64,
}

/// Sustituye la agenda de `[desde, hasta)` (segundos) y guarda las obras que la acompañan, todo en una
/// transacción: si algo es inválido no cambia nada.
pub fn guardar_emision(
    conn: &Connection,
    ahora: i64,
    desde: i64,
    hasta: i64,
    medias: &[MediaAnilist],
    items: &[ItemEmision],
) -> Resultado<()> {
    if desde >= hasta {
        return Err(Error::Invalido("el rango de la agenda está invertido".into()));
    }
    if items.len() > MAX_ITEMS_EMISION || medias.len() > MAX_ITEMS_EMISION {
        return Err(Error::Invalido(format!("agenda demasiado grande (máximo {MAX_ITEMS_EMISION})")));
    }
    for i in items {
        if i.episodio <= 0 || i.emite_en < desde || i.emite_en >= hasta {
            return Err(Error::Invalido("un episodio de la agenda es inválido o cae fuera del rango".into()));
        }
    }
    let tx = conn.unchecked_transaction()?;
    for m in medias {
        guardar_media(&tx, ahora, m)?;
    }
    tx.execute("DELETE FROM anilist_emision WHERE emite_en >= ?1 AND emite_en < ?2", params![desde, hasta])?;
    for i in items {
        tx.execute(
            "INSERT INTO anilist_emision (anilist_id, episodio, emite_en) VALUES (?1, ?2, ?3)
             ON CONFLICT(anilist_id, episodio) DO UPDATE SET emite_en = excluded.emite_en",
            params![i.anilist_id, i.episodio, i.emite_en],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntradaEmision {
    pub anilist_id: i64,
    pub episodio: i64,
    pub emite_en: i64,
    pub titulo_romaji: String,
    pub titulo_ingles: Option<String>,
    pub portada: Option<String>,
    pub banner: Option<String>,
    pub formato: Option<String>,
    pub sinonimos: Vec<String>,
    /// La serie tuya vinculada a esta obra (la de menor `aid`); si no hay vínculo, la de `fuente_obra`.
    pub aid: Option<i64>,
    pub slug: Option<String>,
    pub titulo_serie: Option<String>,
    /// El menor estado de `siguiendo` entre las series vinculadas (1 = Viendo), si lo hay; sin vínculo, el de la serie
    /// de `fuente_obra` (AniList parte en obras lo que animeav1 junta, y la que se emite puede no ser la vinculada).
    pub estado: Option<u8>,
    pub mal_id: Option<i64>,
    pub relaciones: Vec<Relacion>,
    /// La serie sale de `anilist_vinculo` (si no, de `fuente_obra`).
    pub vinculada: bool,
    /// Cuándo se comprobó la obra en animeav1 (`fuente_obra`, ms); `None` si nunca.
    pub comprobado_en: Option<i64>,
}

pub fn emision_entre(conn: &Connection, desde: i64, hasta: i64) -> Resultado<Vec<EntradaEmision>> {
    let mut st = conn.prepare(
        "SELECT t.anilist_id, t.episodio, t.emite_en, t.titulo_romaji, t.titulo_ingles, t.portada, t.banner,
                t.formato, t.sinonimos, COALESCE(t.aid, fo.aid), COALESCE(a.slug, fo.slug), COALESCE(a.titulo, fo.titulo),
                CASE WHEN t.aid IS NULL THEN sf.estado ELSE t.estado END, t.mal_id, t.relaciones, t.aid IS NOT NULL,
                fo.comprobado_en
         FROM (
             SELECT e.anilist_id, e.episodio, e.emite_en, m.titulo_romaji, m.titulo_ingles, m.portada,
                    m.banner, m.formato, m.sinonimos, m.mal_id, m.relaciones, MIN(v.aid) AS aid, MIN(s.estado) AS estado
             FROM anilist_emision e
             JOIN anilist_media m ON m.anilist_id = e.anilist_id
             LEFT JOIN anilist_vinculo v ON v.anilist_id = e.anilist_id
             LEFT JOIN siguiendo s ON s.aid = v.aid
             WHERE e.emite_en >= ?1 AND e.emite_en < ?2
             GROUP BY e.anilist_id, e.episodio
         ) t
         LEFT JOIN anime a ON a.aid = t.aid
         LEFT JOIN fuente_obra fo ON fo.anilist_id = t.anilist_id
         LEFT JOIN siguiendo sf ON sf.aid = fo.aid
         ORDER BY t.emite_en, t.anilist_id",
    )?;
    let filas = st.query_map(params![desde, hasta], |f| {
        Ok(EntradaEmision {
            anilist_id: f.get(0)?,
            episodio: f.get(1)?,
            emite_en: f.get(2)?,
            titulo_romaji: f.get(3)?,
            titulo_ingles: f.get(4)?,
            portada: f.get(5)?,
            banner: f.get(6)?,
            formato: f.get(7)?,
            sinonimos: serde_json::from_str(&f.get::<_, String>(8)?).unwrap_or_default(),
            aid: f.get(9)?,
            slug: f.get(10)?,
            titulo_serie: f.get(11)?,
            estado: f.get(12)?,
            mal_id: f.get(13)?,
            relaciones: serde_json::from_str(&f.get::<_, String>(14)?).unwrap_or_default(),
            vinculada: f.get(15)?,
            comprobado_en: f.get(16)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Lo que Inicio y Biblioteca necesitan de cada serie vinculada (banner y estado de emisión).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumenSerie {
    pub aid: i64,
    pub anilist_id: i64,
    pub confianza: f64,
    pub origen: String,
    pub banner: Option<String>,
    pub portada: Option<String>,
    pub siguiente_ep: Option<i64>,
    pub siguiente_en: Option<i64>,
    pub episodios: Option<i64>,
    pub estado: Option<String>,
    /// El mayor episodio de animeav1 que se conoce sin red (avisos o caché de la lista); puede ir atrasado.
    pub disponible: Option<f64>,
}

pub fn resumenes_vinculados(conn: &Connection) -> Resultado<Vec<ResumenSerie>> {
    // La caché es JSON de la fuente: lo que no sea una lista de objetos con `number` numérico se ignora. Los `CASE`
    // evitan que las funciones JSON de SQLite reciban texto que no lo es, que sería un error de toda la consulta.
    let mut st = conn.prepare(
        "SELECT v.aid, v.anilist_id, v.confianza, v.origen, m.banner, m.portada, m.siguiente_ep,
                m.siguiente_en, m.episodios, m.estado,
                (SELECT av.ultimo_episodio FROM avisos av WHERE av.aid = v.aid),
                (SELECT MAX(CASE WHEN je.type = 'object' THEN
                                 CASE WHEN json_type(je.value, '$.number') IN ('integer', 'real')
                                      THEN CAST(json_extract(je.value, '$.number') AS REAL) END END)
                 FROM anime a JOIN episodios_cache ec ON ec.slug = a.slug,
                      json_each(CASE WHEN json_valid(ec.datos) THEN
                                    CASE WHEN json_type(ec.datos, '$.episodes') = 'array' THEN ec.datos ELSE '{}' END
                                ELSE '{}' END, '$.episodes') je
                 WHERE a.aid = v.aid)
         FROM anilist_vinculo v JOIN anilist_media m ON m.anilist_id = v.anilist_id
         ORDER BY v.aid",
    )?;
    let filas = st.query_map([], |f| {
        Ok(ResumenSerie {
            aid: f.get(0)?,
            anilist_id: f.get(1)?,
            confianza: f.get(2)?,
            origen: f.get(3)?,
            banner: f.get(4)?,
            portada: f.get(5)?,
            siguiente_ep: f.get(6)?,
            siguiente_en: f.get(7)?,
            episodios: f.get(8)?,
            estado: f.get(9)?,
            disponible: {
                let avisos: Option<f64> = f.get(10)?;
                let cache: Option<f64> = f.get(11)?;
                match (avisos, cache) {
                    (Some(a), Some(c)) => Some(a.max(c)),
                    (a, c) => a.or(c),
                }
            },
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;
    use crate::datos::fuente_obra::{self, SerieFuente};

    pub(super) fn media(id: i64, titulo: &str) -> MediaAnilist {
        MediaAnilist { anilist_id: id, titulo_romaji: titulo.into(), ..Default::default() }
    }

    #[test]
    fn guardar_y_leer_una_obra_completa() {
        let conn = abrir_en_memoria().unwrap();
        let m = MediaAnilist {
            anilist_id: 154587,
            mal_id: Some(52991),
            titulo_romaji: "Sousou no Frieren".into(),
            titulo_ingles: Some("Frieren: Beyond Journey's End".into()),
            titulo_nativo: Some("葬送のフリーレン".into()),
            sinopsis: Some("Texto".into()),
            generos: vec!["Aventura".into(), "Drama".into()],
            formato: Some("TV".into()),
            estudio: Some("Madhouse".into()),
            puntuacion: Some(91),
            episodios: Some(28),
            estado: Some("FINISHED".into()),
            portada: Some("https://s4.anilist.co/c.jpg".into()),
            banner: Some("https://s4.anilist.co/b.jpg".into()),
            siguiente_ep: Some(29),
            siguiente_en: Some(1_800_000_000),
            relaciones: vec![Relacion { anilist_id: 2, tipo: "SEQUEL".into(), titulo: "Frieren 2".into(), portada: None, mal_id: Some(99), episodios: Some(12) }],
            sinonimos: vec!["Frieren en el funeral".into()],
            anio: Some(2023),
            duracion: Some(24),
            actualizado: 0,
        };
        guardar_media(&conn, 5000, &m).unwrap();
        let leida = leer_media(&conn, 154587).unwrap().unwrap();
        assert_eq!(leida, MediaAnilist { actualizado: 5000, ..m });
        assert_eq!(leer_media(&conn, 1).unwrap(), None);
    }

    #[test]
    fn relaciones_guardadas_antes_de_mal_id_y_episodios_se_siguen_leyendo() {
        let conn = abrir_en_memoria().unwrap();
        guardar_media(&conn, 1, &media(7, "Uno")).unwrap();
        conn.execute(
            "UPDATE anilist_media SET relaciones = ?1 WHERE anilist_id = 7",
            [r#"[{"anilistId":2,"tipo":"SEQUEL","titulo":"X","portada":null}]"#],
        )
        .unwrap();
        let l = leer_media(&conn, 7).unwrap().unwrap();
        assert_eq!(
            l.relaciones,
            vec![Relacion { anilist_id: 2, tipo: "SEQUEL".into(), titulo: "X".into(), portada: None, mal_id: None, episodios: None }]
        );
    }

    #[test]
    fn guardar_de_nuevo_actualiza_en_vez_de_duplicar() {
        let conn = abrir_en_memoria().unwrap();
        guardar_media(&conn, 1, &media(7, "Uno")).unwrap();
        let mut m = media(7, "Dos");
        m.puntuacion = Some(50);
        guardar_media(&conn, 2, &m).unwrap();
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM anilist_media", [], |f| f.get(0)).unwrap();
        assert_eq!(n, 1);
        let l = leer_media(&conn, 7).unwrap().unwrap();
        assert_eq!((l.titulo_romaji.as_str(), l.puntuacion, l.actualizado), ("Dos", Some(50), 2));
    }

    #[test]
    fn rechaza_obras_invalidas_y_no_guarda_nada() {
        let conn = abrir_en_memoria().unwrap();
        assert!(guardar_media(&conn, 1, &media(0, "X")).is_err(), "id 0");
        assert!(guardar_media(&conn, 1, &media(-3, "X")).is_err(), "id negativo");
        assert!(guardar_media(&conn, 1, &media(1, "  ")).is_err(), "sin título");
        let mut largo = media(1, "X");
        largo.sinopsis = Some("a".repeat(MAX_SINOPSIS + 1));
        assert!(guardar_media(&conn, 1, &largo).is_err(), "sinopsis enorme");
        let mut url = media(1, "X");
        url.banner = Some("http://inseguro/x.jpg".into());
        assert!(guardar_media(&conn, 1, &url).is_err(), "URL que no es https");
        let mut lista = media(1, "X");
        lista.generos = vec!["g".into(); MAX_LISTA + 1];
        assert!(guardar_media(&conn, 1, &lista).is_err(), "lista enorme");
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM anilist_media", [], |f| f.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    const SERIE: Serie<'static> = Serie { aid: 1, slug: "a", titulo: "A" };
    const MES_MS: i64 = 30 * 24 * 60 * 60 * 1000;

    fn con_obra(conn: &Connection, id: i64) {
        guardar_media(conn, 1, &media(id, "Obra")).unwrap();
    }

    #[test]
    fn fijar_y_leer_un_vinculo_con_su_obra() {
        let conn = abrir_en_memoria().unwrap();
        con_obra(&conn, 10);
        assert!(fijar_vinculo(&conn, 100, &SERIE, Some(10), 0.9, "auto").unwrap());
        let v = vinculo_con_media(&conn, 1).unwrap().unwrap();
        assert_eq!(v.vinculo.anilist_id, Some(10));
        assert_eq!(v.vinculo.origen, "auto");
        assert_eq!(v.vinculo.actualizado, 100);
        assert_eq!(v.media.unwrap().titulo_romaji, "Obra");
        assert_eq!(vinculo_con_media(&conn, 2).unwrap(), None);
    }

    #[test]
    fn un_vinculo_ninguno_no_trae_obra() {
        let conn = abrir_en_memoria().unwrap();
        assert!(fijar_vinculo(&conn, 5, &SERIE, None, 0.2, "ninguno").unwrap());
        let v = vinculo_con_media(&conn, 1).unwrap().unwrap();
        assert_eq!((v.vinculo.origen.as_str(), v.vinculo.anilist_id), ("ninguno", None));
        assert!(v.media.is_none());
    }

    #[test]
    fn el_vinculo_manual_no_se_pisa_con_auto_ni_con_ninguno() {
        let conn = abrir_en_memoria().unwrap();
        con_obra(&conn, 10);
        con_obra(&conn, 11);
        assert!(fijar_vinculo(&conn, 1, &SERIE, Some(10), 1.0, "manual").unwrap());
        assert!(!fijar_vinculo(&conn, 2, &SERIE, Some(11), 0.95, "auto").unwrap());
        assert!(!fijar_vinculo(&conn, 3, &SERIE, None, 0.1, "ninguno").unwrap());
        let v = vinculo_con_media(&conn, 1).unwrap().unwrap().vinculo;
        assert_eq!((v.anilist_id, v.origen.as_str(), v.actualizado), (Some(10), "manual", 1));
        // Otro manual sí sustituye al manual.
        assert!(fijar_vinculo(&conn, 4, &SERIE, Some(11), 1.0, "manual").unwrap());
        assert_eq!(vinculo_con_media(&conn, 1).unwrap().unwrap().vinculo.anilist_id, Some(11));
    }

    #[test]
    fn fijar_vinculo_rechaza_datos_incoherentes() {
        let conn = abrir_en_memoria().unwrap();
        con_obra(&conn, 10);
        assert!(fijar_vinculo(&conn, 1, &SERIE, Some(10), 0.5, "raro").is_err(), "origen");
        assert!(fijar_vinculo(&conn, 1, &SERIE, None, 0.5, "auto").is_err(), "auto sin obra");
        assert!(fijar_vinculo(&conn, 1, &SERIE, Some(10), 0.5, "ninguno").is_err(), "ninguno con obra");
        assert!(fijar_vinculo(&conn, 1, &SERIE, Some(99), 0.5, "auto").is_err(), "obra desconocida");
        for mala in [f64::NAN, -0.1, 1.1] {
            assert!(fijar_vinculo(&conn, 1, &SERIE, Some(10), mala, "auto").is_err(), "{mala}");
        }
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM anilist_vinculo", [], |f| f.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn pendientes_ordena_por_prioridad_y_respeta_el_reintento_de_30_dias() {
        let conn = abrir_en_memoria().unwrap();
        for (aid, slug) in [(1, "uno"), (2, "dos"), (3, "tres"), (4, "cuatro"), (5, "cinco"), (6, "seis")] {
            conn.execute("INSERT INTO anime VALUES (?1, ?2, ?2)", params![aid, slug]).unwrap();
        }
        conn.execute("INSERT INTO favoritos VALUES (2, NULL)", []).unwrap();
        conn.execute("INSERT INTO siguiendo (aid, estado) VALUES (3, 1)", []).unwrap();
        con_obra(&conn, 10);
        let ahora = 100 * MES_MS;
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, ahora, &s(4, "cuatro"), Some(10), 0.9, "auto").unwrap(); // ya vinculada
        fijar_vinculo(&conn, ahora - MES_MS - 1, &s(5, "cinco"), None, 0.1, "ninguno").unwrap(); // reintento
        fijar_vinculo(&conn, ahora - 1000, &s(6, "seis"), None, 0.1, "ninguno").unwrap(); // reciente
        let p = pendientes_emparejar(&conn, ahora, 10).unwrap();
        let orden: Vec<(i64, u8)> = p.iter().map(|x| (x.aid, x.prioridad)).collect();
        assert_eq!(orden, vec![(3, 0), (2, 1), (1, 2), (5, 2)]);
        assert_eq!(pendientes_emparejar(&conn, ahora, 2).unwrap().len(), 2);
    }

    #[test]
    fn reintentar_ningunos_hace_pendientes_ya_los_ninguno_y_no_toca_el_resto() {
        let conn = abrir_en_memoria().unwrap();
        for aid in 1..=4 {
            conn.execute("INSERT INTO anime VALUES (?1, ?2, ?2)", params![aid, format!("s{aid}")]).unwrap();
        }
        con_obra(&conn, 10);
        let ahora = 100 * MES_MS;
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, ahora - 1000, &s(1, "s1"), None, 0.1, "ninguno").unwrap(); // reciente: aún no tocaba
        fijar_vinculo(&conn, ahora - 2000, &s(2, "s2"), None, 0.1, "ninguno").unwrap();
        fijar_vinculo(&conn, ahora - 3000, &s(3, "s3"), Some(10), 0.9, "auto").unwrap();
        fijar_vinculo(&conn, ahora - 4000, &s(4, "s4"), Some(10), 1.0, "manual").unwrap();
        let antes: Vec<i64> = pendientes_emparejar(&conn, ahora, 10).unwrap().iter().map(|p| p.aid).collect();
        assert!(antes.is_empty(), "con ninguno recientes no hay pendientes: {antes:?}");

        assert_eq!(reintentar_ningunos(&conn).unwrap(), 2);
        let despues: Vec<i64> = pendientes_emparejar(&conn, ahora, 10).unwrap().iter().map(|p| p.aid).collect();
        assert_eq!(despues, vec![1, 2]);
        for (aid, esperado) in [(3, ahora - 3000), (4, ahora - 4000)] {
            let v = vinculo_con_media(&conn, aid).unwrap().unwrap().vinculo;
            assert_eq!(v.actualizado, esperado, "el vínculo {aid} no se toca");
        }
        assert_eq!(reintentar_ningunos(&conn).unwrap(), 2, "repetirlo no rompe nada");
    }

    #[test]
    fn fijar_vinculo_registra_la_serie_sin_pisar_el_titulo() {
        let conn = abrir_en_memoria().unwrap();
        conn.execute("INSERT INTO anime VALUES (1, 'a', 'Título bueno')", []).unwrap();
        let otra = Serie { aid: 1, slug: "a", titulo: "Otro" };
        fijar_vinculo(&conn, 1, &otra, None, 0.1, "ninguno").unwrap();
        let t: String = conn.query_row("SELECT titulo FROM anime WHERE aid = 1", [], |f| f.get(0)).unwrap();
        assert_eq!(t, "Título bueno");
    }

    fn item(id: i64, ep: i64, cuando: i64) -> ItemEmision {
        ItemEmision { anilist_id: id, episodio: ep, emite_en: cuando }
    }

    #[test]
    fn guardar_emision_reemplaza_solo_el_rango_indicado() {
        let conn = abrir_en_memoria().unwrap();
        guardar_emision(&conn, 1, 100, 200, &[media(1, "A"), media(2, "B")], &[item(1, 5, 150), item(2, 3, 120)])
            .unwrap();
        guardar_emision(&conn, 2, 300, 400, &[media(3, "C")], &[item(3, 1, 350)]).unwrap();
        // Se vuelve a cargar la primera semana con un solo episodio.
        guardar_emision(&conn, 3, 100, 200, &[media(1, "A")], &[item(1, 5, 160)]).unwrap();
        let todo = emision_entre(&conn, 0, 1000).unwrap();
        let claves: Vec<(i64, i64, i64)> = todo.iter().map(|e| (e.anilist_id, e.episodio, e.emite_en)).collect();
        assert_eq!(claves, vec![(1, 5, 160), (3, 1, 350)]);
    }

    #[test]
    fn guardar_emision_es_atomica_si_algo_es_invalido() {
        let conn = abrir_en_memoria().unwrap();
        guardar_emision(&conn, 1, 100, 200, &[media(1, "A")], &[item(1, 5, 150)]).unwrap();
        let malos: Vec<(Vec<MediaAnilist>, Vec<ItemEmision>)> = vec![
            (vec![media(2, "B")], vec![item(9, 1, 150)]), // obra desconocida
            (vec![media(2, "B")], vec![item(2, 0, 150)]), // episodio 0
            (vec![media(2, "B")], vec![item(2, 1, 99)]),  // fuera del rango
            (vec![media(2, "B")], vec![item(2, 1, 200)]), // el límite superior es exclusivo
            (vec![media(0, "B")], vec![]),                // obra inválida
        ];
        for (medias, items) in &malos {
            assert!(guardar_emision(&conn, 2, 100, 200, medias, items).is_err());
        }
        assert!(guardar_emision(&conn, 2, 200, 100, &[], &[]).is_err(), "rango invertido");
        let todo = emision_entre(&conn, 0, 1000).unwrap();
        assert_eq!(todo.len(), 1, "la agenda previa sigue intacta");
        assert!(leer_media(&conn, 2).unwrap().is_none(), "la obra del intento fallido no se guardó");
    }

    #[test]
    fn emision_entre_marca_la_serie_vinculada_y_su_estado_sin_duplicar_filas() {
        let conn = abrir_en_memoria().unwrap();
        guardar_emision(&conn, 1, 0, 1000, &[media(10, "Obra")], &[item(10, 2, 500)]).unwrap();
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, 1, &s(7, "siete"), Some(10), 0.9, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(3, "tres"), Some(10), 0.9, "auto").unwrap();
        conn.execute("INSERT INTO siguiendo (aid, estado) VALUES (7, 1)", []).unwrap();
        conn.execute("INSERT INTO siguiendo (aid, estado) VALUES (3, 4)", []).unwrap();
        let e = emision_entre(&conn, 0, 1000).unwrap();
        assert_eq!(e.len(), 1);
        assert_eq!((e[0].aid, e[0].estado), (Some(3), Some(1)));
        assert_eq!((e[0].slug.as_deref(), e[0].titulo_serie.as_deref()), (Some("tres"), Some("tres")));
    }

    #[test]
    fn emision_de_una_obra_sin_vinculo_no_trae_serie() {
        let conn = abrir_en_memoria().unwrap();
        guardar_emision(&conn, 1, 0, 1000, &[media(10, "Obra")], &[item(10, 2, 500)]).unwrap();
        let e = emision_entre(&conn, 0, 1000).unwrap();
        assert_eq!((e[0].aid, e[0].estado, e[0].slug.clone()), (None, None, None));
        assert!(emision_entre(&conn, 501, 1000).unwrap().is_empty());
    }

    #[test]
    fn emision_entre_usa_fuente_obra_si_no_hay_vinculo_y_el_vinculo_gana() {
        let conn = abrir_en_memoria().unwrap();
        let mut m10 = media(10, "Con vínculo");
        m10.mal_id = Some(110);
        m10.relaciones = vec![Relacion { anilist_id: 11, tipo: "SEQUEL".into(), titulo: "Secuela".into(), ..Default::default() }];
        let relaciones = m10.relaciones.clone();
        guardar_emision(&conn, 1, 0, 1000, &[m10, media(20, "Solo fuente"), media(30, "No está"), media(40, "Sin comprobar")],
            &[item(10, 1, 100), item(20, 1, 200), item(30, 1, 300), item(40, 1, 400)]).unwrap();
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, 1, &s(7, "siete"), Some(10), 0.9, "auto").unwrap();
        let fuente = |aid: i64, slug: &str| SerieFuente { aid, slug: slug.into(), titulo: slug.into() };
        fuente_obra::guardar(&conn, 50, 10, Some(&fuente(99, "otra"))).unwrap();
        fuente_obra::guardar(&conn, 60, 20, Some(&fuente(8, "ocho"))).unwrap();
        fuente_obra::guardar(&conn, 70, 30, None).unwrap();
        let e = emision_entre(&conn, 0, 1000).unwrap();
        let v: Vec<_> = e.iter().map(|x| (x.anilist_id, x.aid, x.slug.as_deref(), x.vinculada, x.comprobado_en)).collect();
        assert_eq!(v, vec![
            (10, Some(7), Some("siete"), true, Some(50)),
            (20, Some(8), Some("ocho"), false, Some(60)),
            (30, None, None, false, Some(70)),
            (40, None, None, false, None),
        ]);
        assert_eq!(e[0].mal_id, Some(110));
        assert_eq!(e[0].relaciones, relaciones);
        assert_eq!(e[1].titulo_serie.as_deref(), Some("ocho"));
    }

    #[test]
    fn emision_entre_toma_el_estado_de_la_serie_de_fuente_obra_solo_sin_vinculo() {
        let conn = abrir_en_memoria().unwrap();
        guardar_emision(&conn, 1, 0, 1000, &[media(10, "Solo fuente"), media(20, "Con vínculo"), media(30, "Sin seguir")],
            &[item(10, 1, 100), item(20, 1, 200), item(30, 1, 300)]).unwrap();
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, 1, &s(7, "siete"), Some(20), 0.9, "auto").unwrap();
        let fuente = |aid: i64, slug: &str| SerieFuente { aid, slug: slug.into(), titulo: slug.into() };
        for (obra, aid, slug) in [(10, 8, "ocho"), (20, 8, "ocho"), (30, 9, "nueve")] {
            fuente_obra::guardar(&conn, 50, obra, Some(&fuente(aid, slug))).unwrap();
        }
        conn.execute("INSERT OR IGNORE INTO anime (aid, slug, titulo) VALUES (8, 'ocho', 'ocho')", []).unwrap();
        conn.execute("INSERT INTO siguiendo (aid, estado) VALUES (8, 1)", []).unwrap();
        let e = emision_entre(&conn, 0, 1000).unwrap();
        let v: Vec<_> = e.iter().map(|x| (x.anilist_id, x.aid, x.estado)).collect();
        assert_eq!(v, vec![(10, Some(8), Some(1)), (20, Some(7), None), (30, Some(9), None)]);
    }

    #[test]
    fn resumenes_vinculados_trae_solo_series_con_obra() {
        let conn = abrir_en_memoria().unwrap();
        let mut m = media(10, "Obra");
        m.banner = Some("https://s4.anilist.co/b.jpg".into());
        m.siguiente_ep = Some(8);
        m.siguiente_en = Some(1234);
        guardar_media(&conn, 1, &m).unwrap();
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, 1, &s(2, "dos"), Some(10), 0.9, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(1, "uno"), None, 0.1, "ninguno").unwrap();
        let r = resumenes_vinculados(&conn).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].aid, r[0].anilist_id, r[0].siguiente_ep, r[0].siguiente_en), (2, 10, Some(8), Some(1234)));
        assert_eq!(r[0].banner.as_deref(), Some("https://s4.anilist.co/b.jpg"));
    }

    #[test]
    fn resumenes_vinculados_trae_el_ultimo_episodio_conocido_de_animeav1() {
        let conn = abrir_en_memoria().unwrap();
        guardar_media(&conn, 1, &media(10, "Obra")).unwrap();
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, 1, &s(1, "solo-cache"), Some(10), 1.0, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(2, "solo-avisos"), Some(10), 1.0, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(3, "los-dos"), Some(10), 1.0, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(4, "nada"), Some(10), 1.0, "auto").unwrap();
        let ficha = |n: &[f64]| format!(r#"{{"title":"x","episodes":[{}]}}"#,
            n.iter().enumerate().map(|(i, x)| format!(r#"{{"id":{},"number":{x}}}"#, i + 1)).collect::<Vec<_>>().join(","));
        crate::datos::episodios::guardar(&conn, "solo-cache", &ficha(&[1.0, 2.0, 11.0]), 1).unwrap();
        crate::datos::episodios::guardar(&conn, "los-dos", &ficha(&[1.0, 5.0]), 1).unwrap();
        crate::datos::avisos::guardar_avisados(&conn, 1, &[
            crate::datos::avisos::Avisado { aid: 2, ultimo: 7.0 },
            crate::datos::avisos::Avisado { aid: 3, ultimo: 6.0 },
        ]).unwrap();
        let r = resumenes_vinculados(&conn).unwrap();
        let d: Vec<_> = r.iter().map(|x| (x.aid, x.disponible)).collect();
        assert_eq!(d, vec![(1, Some(11.0)), (2, Some(7.0)), (3, Some(6.0)), (4, None)]);
    }

    #[test]
    fn resumenes_vinculados_ignora_la_cache_corrupta_o_rara() {
        let conn = abrir_en_memoria().unwrap();
        guardar_media(&conn, 1, &media(10, "Obra")).unwrap();
        let casos: [(&'static str, &str, Option<f64>); 9] = [
            ("json-roto", "{\"episodes\":[", None),
            ("no-es-objeto", "[1,2]", None),
            ("sin-episodios", r#"{"title":"x"}"#, None),
            ("episodios-texto", r#"{"episodes":"doce"}"#, None),
            ("episodios-numero", r#"{"episodes":12}"#, None),
            ("episodios-objeto", r#"{"episodes":{"a":{"number":9}}}"#, None),
            ("elementos-sueltos", r#"{"episodes":["a",3,null,[1],{"id":1}]}"#, None),
            ("numeros-no-numericos", r#"{"episodes":[{"number":"40"},{"number":true},{"number":null},{"number":[5]}]}"#, None),
            ("mezcla", r#"{"episodes":["a",{"number":"40"},{"number":3},{"number":2.5}]}"#, Some(3.0)),
        ];
        for (i, (slug, datos, _)) in casos.iter().enumerate() {
            let s = Serie { aid: i as i64 + 1, slug, titulo: slug };
            fijar_vinculo(&conn, 1, &s, Some(10), 1.0, "auto").unwrap();
            // Directo a la tabla: `episodios::guardar` rechazaría parte de estos casos.
            conn.execute("INSERT INTO episodios_cache (slug, datos, consultado_en) VALUES (?1, ?2, 1)", [*slug, *datos]).unwrap();
        }
        let r = resumenes_vinculados(&conn).unwrap();
        let d: Vec<_> = r.iter().map(|x| (casos[x.aid as usize - 1].0, x.disponible)).collect();
        assert_eq!(d, casos.iter().map(|c| (c.0, c.2)).collect::<Vec<_>>());
    }

    #[test]
    fn vinculos_auto_trae_solo_los_auto_con_su_titulo_y_su_obra() {
        let conn = abrir_en_memoria().unwrap();
        con_obra(&conn, 10);
        con_obra(&conn, 11);
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, 1, &s(2, "dos"), Some(11), 0.9, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(1, "uno"), Some(10), 0.95, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(3, "tres"), Some(10), 1.0, "manual").unwrap();
        fijar_vinculo(&conn, 1, &s(4, "cuatro"), None, 0.1, "ninguno").unwrap();
        let v = vinculos_auto(&conn).unwrap();
        let claves: Vec<(i64, &str, f64, i64)> =
            v.iter().map(|x| (x.aid, x.titulo.as_str(), x.confianza, x.media.anilist_id)).collect();
        assert_eq!(claves, vec![(1, "uno", 0.95, 10), (2, "dos", 0.9, 11)], "ordenados por aid; sin manual ni ninguno");
    }

    #[test]
    fn vinculos_firmes_trae_los_manuales_y_los_auto_seguros() {
        let conn = abrir_en_memoria().unwrap();
        con_obra(&conn, 10);
        let s = |aid: i64, slug: &'static str| Serie { aid, slug, titulo: slug };
        fijar_vinculo(&conn, 1, &s(1, "uno"), Some(10), 0.85, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(2, "dos"), Some(10), 0.84, "auto").unwrap();
        fijar_vinculo(&conn, 1, &s(3, "tres"), Some(10), 1.0, "manual").unwrap();
        let aids: Vec<i64> = vinculos_firmes(&conn).unwrap().iter().map(|v| v.aid).collect();
        assert_eq!(aids, vec![1, 3]);
    }
}
