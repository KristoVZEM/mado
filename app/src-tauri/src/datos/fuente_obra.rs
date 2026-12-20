//! Dónde se abre en animeav1 cada obra de AniList (Emisión, Relacionadas, recomendaciones). Va aparte de
//! `anilist_vinculo` a propósito: resolver una obra nunca cambia a qué obra sincroniza una serie del usuario.
//! `serie = None` es «se comprobó y animeav1 no la tiene». `comprobado_en` va en milisegundos.

use super::{Error, Resultado};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const MAX_SLUG: usize = 300;
const MAX_TITULO: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerieFuente {
    pub aid: i64,
    pub slug: String,
    pub titulo: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilaFuenteObra {
    pub anilist_id: i64,
    pub serie: Option<SerieFuente>,
    pub comprobado_en: i64,
}

fn validar(anilist_id: i64, serie: Option<&SerieFuente>) -> Resultado<()> {
    if anilist_id <= 0 {
        return Err(Error::Invalido("anilist_id debe ser positivo".into()));
    }
    if let Some(s) = serie {
        if s.aid <= 0 {
            return Err(Error::Invalido("aid debe ser positivo".into()));
        }
        if s.slug.is_empty() || s.slug.len() > MAX_SLUG {
            return Err(Error::Invalido(format!("slug vacío o de más de {MAX_SLUG} bytes")));
        }
        if s.titulo.trim().is_empty() || s.titulo.chars().count() > MAX_TITULO {
            return Err(Error::Invalido(format!("título vacío o de más de {MAX_TITULO} caracteres")));
        }
    }
    Ok(())
}

/// Anota (o sustituye) dónde está una obra. `ahora` en milisegundos.
pub fn guardar(conn: &Connection, ahora: i64, anilist_id: i64, serie: Option<&SerieFuente>) -> Resultado<()> {
    validar(anilist_id, serie)?;
    conn.execute(
        "INSERT INTO fuente_obra (anilist_id, aid, slug, titulo, comprobado_en) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(anilist_id) DO UPDATE SET aid = excluded.aid, slug = excluded.slug, titulo = excluded.titulo,
             comprobado_en = excluded.comprobado_en",
        params![anilist_id, serie.map(|s| s.aid), serie.map(|s| s.slug.as_str()), serie.map(|s| s.titulo.as_str()), ahora],
    )?;
    Ok(())
}

pub fn leer(conn: &Connection, anilist_id: i64) -> Resultado<Option<FilaFuenteObra>> {
    Ok(conn
        .query_row(
            "SELECT aid, slug, titulo, comprobado_en FROM fuente_obra WHERE anilist_id = ?1",
            params![anilist_id],
            |f| {
                let aid: Option<i64> = f.get(0)?;
                let serie = match aid {
                    Some(aid) => Some(SerieFuente { aid, slug: f.get(1)?, titulo: f.get(2)? }),
                    None => None,
                };
                Ok(FilaFuenteObra { anilist_id, serie, comprobado_en: f.get(3)? })
            },
        )
        .optional()?)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;

    fn sbr() -> SerieFuente {
        SerieFuente { aid: 3833, slug: "steel-ball-run-jojo-no-kimyou-na-bouken".into(), titulo: "Steel Ball Run".into() }
    }

    #[test]
    fn guarda_y_lee_una_obra_encontrada_y_otra_que_no_esta() {
        let conn = abrir_en_memoria().unwrap();
        guardar(&conn, 100, 210482, Some(&sbr())).unwrap();
        guardar(&conn, 200, 56566, None).unwrap();
        assert_eq!(leer(&conn, 210482).unwrap(), Some(FilaFuenteObra { anilist_id: 210482, serie: Some(sbr()), comprobado_en: 100 }));
        assert_eq!(leer(&conn, 56566).unwrap(), Some(FilaFuenteObra { anilist_id: 56566, serie: None, comprobado_en: 200 }));
        assert_eq!(leer(&conn, 1).unwrap(), None);
    }

    #[test]
    fn guardar_otra_vez_sustituye_la_fila() {
        let conn = abrir_en_memoria().unwrap();
        guardar(&conn, 100, 7, None).unwrap();
        guardar(&conn, 300, 7, Some(&sbr())).unwrap();
        assert_eq!(leer(&conn, 7).unwrap().unwrap().comprobado_en, 300);
        assert_eq!(leer(&conn, 7).unwrap().unwrap().serie, Some(sbr()));
    }

    #[test]
    fn rechaza_ids_y_textos_invalidos() {
        let conn = abrir_en_memoria().unwrap();
        assert!(guardar(&conn, 1, 0, None).is_err());
        assert!(guardar(&conn, 1, 5, Some(&SerieFuente { aid: 0, ..sbr() })).is_err());
        assert!(guardar(&conn, 1, 5, Some(&SerieFuente { slug: String::new(), ..sbr() })).is_err());
        assert!(guardar(&conn, 1, 5, Some(&SerieFuente { slug: "x".repeat(301), ..sbr() })).is_err());
        assert!(guardar(&conn, 1, 5, Some(&SerieFuente { titulo: "  ".into(), ..sbr() })).is_err());
        assert!(guardar(&conn, 1, 5, Some(&SerieFuente { titulo: "t".repeat(501), ..sbr() })).is_err());
        assert_eq!(leer(&conn, 5).unwrap(), None);
    }

    #[test]
    fn la_tabla_no_admite_una_serie_a_medias() {
        let conn = abrir_en_memoria().unwrap();
        let r = conn.execute("INSERT INTO fuente_obra (anilist_id, aid, slug, titulo, comprobado_en) VALUES (1, 2, NULL, 't', 0)", []);
        assert!(r.is_err());
    }
}
