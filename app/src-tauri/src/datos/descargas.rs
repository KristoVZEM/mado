//! Cola y registro de descargas. Solo SQL: las rutas se componen y comprueban en `descargas::nombres`.

use super::{Error, Resultado};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

const ESTADOS: [&str; 5] = ["pendiente", "descargando", "pausada", "error", "completa"];
const MOTIVOS: [&str; 7] = ["sin_red", "bloqueo", "fuente_cambio", "servidor", "disco", "sin_carpeta", "sin_servidor"];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilaDescarga {
    pub aid: i64,
    pub numero: f64,
    pub idioma: String,
    pub slug: String,
    pub titulo: String,
    pub raiz: String,
    pub carpeta: String,
    pub archivo: String,
    pub estado: String,
    pub motivo: Option<String>,
    pub orden: i64,
    pub servidor: Option<String>,
    pub huella: Option<String>,
    pub hechos: i64,
    pub total: Option<i64>,
    pub bytes: i64,
    pub creada_en: i64,
    pub completada_en: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct NuevaDescarga {
    pub aid: i64,
    pub numero: f64,
    pub idioma: String,
    pub slug: String,
    pub titulo: String,
    pub raiz: String,
    pub carpeta: String,
    pub archivo: String,
}

const COLUMNAS: &str = "aid, numero, idioma, slug, titulo, raiz, carpeta, archivo, estado, motivo, orden, servidor,
    huella, hechos, total, bytes, creada_en, completada_en";

fn de_fila(f: &Row<'_>) -> rusqlite::Result<FilaDescarga> {
    Ok(FilaDescarga {
        aid: f.get(0)?, numero: f.get(1)?, idioma: f.get(2)?, slug: f.get(3)?, titulo: f.get(4)?, raiz: f.get(5)?,
        carpeta: f.get(6)?, archivo: f.get(7)?, estado: f.get(8)?, motivo: f.get(9)?, orden: f.get(10)?,
        servidor: f.get(11)?, huella: f.get(12)?, hechos: f.get(13)?, total: f.get(14)?, bytes: f.get(15)?,
        creada_en: f.get(16)?, completada_en: f.get(17)?,
    })
}

fn invalido<T>(m: &str) -> Resultado<T> {
    Err(Error::Invalido(m.into()))
}

/// Encola las que no existan ya (clave `aid, numero`). Devuelve cuántas entraron.
pub fn encolar(conn: &Connection, nuevas: &[NuevaDescarga], ahora_ms: i64) -> Resultado<usize> {
    // `+ 0.0` convierte -0.0 en 0.0, para que no haya dos claves distintas para el mismo episodio.
    let numeros: Vec<f64> = nuevas.iter().map(|n| n.numero + 0.0).collect();
    for (n, numero) in nuevas.iter().zip(&numeros) {
        if n.idioma != "SUB" && n.idioma != "DUB" {
            return invalido("idioma: debe ser SUB o DUB");
        }
        if !numero.is_finite() || *numero < 0.0 {
            return invalido("número de episodio inválido");
        }
    }
    // Todo o nada: si una fila falla (CHECK, NOT NULL…) no se queda ninguna.
    let tx = conn.unchecked_transaction()?;
    let mut orden: i64 = tx.query_row("SELECT COALESCE(MAX(orden), 0) FROM descargas", [], |f| f.get(0))?;
    let mut entraron = 0;
    for (n, numero) in nuevas.iter().zip(&numeros) {
        orden += 1;
        entraron += tx.execute(
            "INSERT INTO descargas (aid, numero, idioma, slug, titulo, raiz, carpeta, archivo, estado, orden, creada_en)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pendiente', ?9, ?10)
             ON CONFLICT(aid, numero) DO NOTHING",
            params![n.aid, numero, n.idioma, n.slug, n.titulo, n.raiz, n.carpeta, n.archivo, orden, ahora_ms],
        )?;
    }
    tx.commit()?;
    Ok(entraron)
}

pub fn leer(conn: &Connection, aid: i64, numero: f64) -> Resultado<Option<FilaDescarga>> {
    Ok(conn
        .query_row(&format!("SELECT {COLUMNAS} FROM descargas WHERE aid = ?1 AND numero = ?2"), params![aid, numero], de_fila)
        .optional()?)
}

pub fn listar(conn: &Connection) -> Resultado<Vec<FilaDescarga>> {
    let mut st = conn.prepare(&format!("SELECT {COLUMNAS} FROM descargas ORDER BY orden"))?;
    let filas = st.query_map([], de_fila)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(filas)
}

/// La que toca: la que esté `descargando` y, si no hay, la pendiente más antigua. Tras reiniciar la app no queda
/// ninguna `descargando` (`reanudar_al_arrancar`). Dentro de una sesión, la activa que el servicio para por el
/// streaming o por «pausar todo» vuelve a `pendiente` con su `orden`: sigue siendo la primera salvo que se reanude una
/// más antigua.
pub fn siguiente(conn: &Connection) -> Resultado<Option<FilaDescarga>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLUMNAS} FROM descargas WHERE estado IN ('descargando','pendiente')
                 ORDER BY estado = 'descargando' DESC, orden LIMIT 1"
            ),
            [],
            de_fila,
        )
        .optional()?)
}

pub fn empezar(conn: &Connection, aid: i64, numero: f64, servidor: &str, huella: Option<&str>, total: Option<i64>) -> Resultado<()> {
    conn.execute(
        "UPDATE descargas SET estado = 'descargando', motivo = NULL, servidor = ?3, huella = ?4, total = ?5
         WHERE aid = ?1 AND numero = ?2",
        params![aid, numero, servidor, huella, total],
    )?;
    Ok(())
}

pub fn avanzar(conn: &Connection, aid: i64, numero: f64, hechos: i64, bytes: i64) -> Resultado<()> {
    conn.execute("UPDATE descargas SET hechos = ?3, bytes = ?4 WHERE aid = ?1 AND numero = ?2", params![aid, numero, hechos, bytes])?;
    Ok(())
}

/// Vuelve a empezar de cero (otro servidor, otra lista o `.part` más corto de lo anotado).
pub fn reiniciar(conn: &Connection, aid: i64, numero: f64) -> Resultado<()> {
    conn.execute(
        "UPDATE descargas SET hechos = 0, bytes = 0, huella = NULL, total = NULL WHERE aid = ?1 AND numero = ?2",
        params![aid, numero],
    )?;
    Ok(())
}

pub fn fijar_estado(conn: &Connection, aid: i64, numero: f64, estado: &str, motivo: Option<&str>) -> Resultado<()> {
    if !ESTADOS.contains(&estado) {
        return invalido("estado de descarga desconocido");
    }
    if motivo.is_some_and(|m| !MOTIVOS.contains(&m)) {
        return invalido("motivo de descarga desconocido");
    }
    conn.execute("UPDATE descargas SET estado = ?3, motivo = ?4 WHERE aid = ?1 AND numero = ?2", params![aid, numero, estado, motivo])?;
    Ok(())
}

pub fn completar(conn: &Connection, aid: i64, numero: f64, bytes: i64, ahora_ms: i64) -> Resultado<()> {
    conn.execute(
        "UPDATE descargas SET estado = 'completa', motivo = NULL, bytes = ?3, completada_en = ?4 WHERE aid = ?1 AND numero = ?2",
        params![aid, numero, bytes, ahora_ms],
    )?;
    Ok(())
}

pub fn borrar(conn: &Connection, aid: i64, numero: f64) -> Resultado<bool> {
    Ok(conn.execute("DELETE FROM descargas WHERE aid = ?1 AND numero = ?2", params![aid, numero])? > 0)
}

/// La carpeta que ya usa esa serie en esa raíz (fija desde su primera descarga).
pub fn carpeta_de_aid(conn: &Connection, aid: i64, raiz: &str) -> Resultado<Option<String>> {
    Ok(conn
        .query_row("SELECT carpeta FROM descargas WHERE aid = ?1 AND raiz = ?2 LIMIT 1", params![aid, raiz], |f| f.get(0))
        .optional()?)
}

/// Carpetas de otras series en esa raíz (para no chocar con ellas).
pub fn carpetas_ajenas(conn: &Connection, aid: i64, raiz: &str) -> Resultado<Vec<String>> {
    let mut st = conn.prepare("SELECT DISTINCT carpeta FROM descargas WHERE aid <> ?1 AND raiz = ?2 ORDER BY carpeta")?;
    let v = st.query_map(params![aid, raiz], |f| f.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    Ok(v)
}

/// Al abrir la app (o tras restaurar una copia) nada está bajando todavía: lo que quedó `descargando` vuelve a
/// `pendiente`, conservando lo hecho, y la cola lo retoma en su orden.
pub fn reanudar_al_arrancar(conn: &Connection) -> Resultado<()> {
    conn.execute("UPDATE descargas SET estado = 'pendiente' WHERE estado = 'descargando'", [])?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;

    fn nueva(aid: i64, numero: f64) -> NuevaDescarga {
        NuevaDescarga {
            aid, numero, idioma: "SUB".into(), slug: format!("serie-{aid}"), titulo: format!("Serie {aid}"),
            raiz: "C:\\Videos\\Mado".into(), carpeta: format!("Serie {aid}"),
            archivo: format!("Serie {aid} - {:02}.mp4", numero as i64),
        }
    }

    #[test]
    fn encolar_respeta_el_orden_y_no_duplica() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(encolar(&conn, &[nueva(1, 1.0), nueva(1, 2.0)], 10).unwrap(), 2);
        assert_eq!(encolar(&conn, &[nueva(1, 2.0), nueva(1, 3.0)], 20).unwrap(), 1, "el 2 ya estaba");
        let l = listar(&conn).unwrap();
        assert_eq!(l.iter().map(|f| f.numero).collect::<Vec<_>>(), vec![1.0, 2.0, 3.0]);
        assert!(l.iter().all(|f| f.estado == "pendiente" && f.bytes == 0 && f.hechos == 0));
        assert!(l[0].orden < l[1].orden && l[1].orden < l[2].orden);
    }

    #[test]
    fn encolar_es_atomico_y_valida_todo_antes_de_insertar() {
        let conn = abrir_en_memoria().unwrap();
        let mut mala = nueva(1, 2.0);
        mala.idioma = "XX".into();
        assert!(encolar(&conn, &[nueva(1, 1.0), mala], 10).is_err());
        assert!(listar(&conn).unwrap().is_empty());
        let mut sin_slug = nueva(1, 2.0);
        sin_slug.slug = String::new();
        assert!(encolar(&conn, &[nueva(1, 1.0), sin_slug], 10).is_err(), "un CHECK violado no se ignora");
        assert!(listar(&conn).unwrap().is_empty(), "el fallo no deja filas a medias");
    }

    #[test]
    fn encolar_admite_slugs_de_hasta_300_bytes() {
        let conn = abrir_en_memoria().unwrap();
        let mut larga = nueva(1, 1.0);
        larga.slug = "a".repeat(300);
        assert_eq!(encolar(&conn, &[larga], 10).unwrap(), 1, "la fuente tiene slugs de más de 200");
        let mut demasiado = nueva(2, 1.0);
        demasiado.slug = "a".repeat(301);
        assert!(encolar(&conn, &[demasiado], 10).is_err());
    }

    #[test]
    fn encolar_guarda_el_cero_negativo_como_cero() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(encolar(&conn, &[nueva(1, -0.0)], 10).unwrap(), 1);
        let f = leer(&conn, 1, 0.0).unwrap().unwrap();
        assert!(f.numero.is_sign_positive());
    }

    #[test]
    fn los_motivos_de_politica_coinciden_con_los_de_la_tabla() {
        use crate::descargas::politica::Motivo;
        let todos = [
            Motivo::SinRed, Motivo::Bloqueo, Motivo::FuenteCambio, Motivo::Servidor,
            Motivo::Disco, Motivo::SinCarpeta, Motivo::SinServidor,
        ];
        assert_eq!(MOTIVOS.len(), todos.len());
        assert!(todos.iter().all(|m| MOTIVOS.contains(&m.como_texto())));
    }

    #[test]
    fn siguiente_da_primero_la_que_estaba_descargando_y_salta_pausadas_errores_y_completas() {
        let conn = abrir_en_memoria().unwrap();
        encolar(&conn, &[nueva(1, 1.0), nueva(1, 2.0), nueva(1, 3.0), nueva(1, 4.0)], 0).unwrap();
        fijar_estado(&conn, 1, 1.0, "error", Some("servidor")).unwrap();
        fijar_estado(&conn, 1, 2.0, "pausada", None).unwrap();
        empezar(&conn, 1, 4.0, "HLS", Some("abc"), Some(10)).unwrap();
        assert_eq!(siguiente(&conn).unwrap().unwrap().numero, 4.0);
        completar(&conn, 1, 4.0, 100, 50).unwrap();
        assert_eq!(siguiente(&conn).unwrap().unwrap().numero, 3.0);
    }

    #[test]
    fn avanzar_reiniciar_y_completar() {
        let conn = abrir_en_memoria().unwrap();
        encolar(&conn, &[nueva(1, 1.0)], 0).unwrap();
        empezar(&conn, 1, 1.0, "HLS", Some("h"), Some(290)).unwrap();
        avanzar(&conn, 1, 1.0, 10, 7_000_000).unwrap();
        let f = leer(&conn, 1, 1.0).unwrap().unwrap();
        assert_eq!((f.estado.as_str(), f.hechos, f.bytes, f.total), ("descargando", 10, 7_000_000, Some(290)));
        reiniciar(&conn, 1, 1.0).unwrap();
        let f = leer(&conn, 1, 1.0).unwrap().unwrap();
        assert_eq!((f.hechos, f.bytes, f.huella), (0, 0, None));
        completar(&conn, 1, 1.0, 99, 123).unwrap();
        let f = leer(&conn, 1, 1.0).unwrap().unwrap();
        assert_eq!((f.estado.as_str(), f.bytes, f.completada_en, f.motivo), ("completa", 99, Some(123), None));
    }

    #[test]
    fn estados_y_motivos_desconocidos_se_rechazan() {
        let conn = abrir_en_memoria().unwrap();
        encolar(&conn, &[nueva(1, 1.0)], 0).unwrap();
        assert!(fijar_estado(&conn, 1, 1.0, "rara", None).is_err());
        assert!(fijar_estado(&conn, 1, 1.0, "error", Some("rara")).is_err());
        let mut mala = nueva(2, 1.0);
        mala.idioma = "ES".into();
        assert!(encolar(&conn, &[mala], 0).is_err());
    }

    #[test]
    fn carpeta_de_aid_y_carpetas_ajenas_por_raiz() {
        let conn = abrir_en_memoria().unwrap();
        encolar(&conn, &[nueva(1, 1.0), nueva(2, 1.0)], 0).unwrap();
        assert_eq!(carpeta_de_aid(&conn, 1, "C:\\Videos\\Mado").unwrap().as_deref(), Some("Serie 1"));
        assert_eq!(carpeta_de_aid(&conn, 1, "D:\\Otra").unwrap(), None);
        assert_eq!(carpetas_ajenas(&conn, 1, "C:\\Videos\\Mado").unwrap(), vec!["Serie 2".to_string()]);
    }

    #[test]
    fn al_arrancar_lo_que_estaba_descargando_vuelve_a_pendiente() {
        let conn = abrir_en_memoria().unwrap();
        encolar(&conn, &[nueva(1, 1.0)], 0).unwrap();
        empezar(&conn, 1, 1.0, "HLS", None, None).unwrap();
        reanudar_al_arrancar(&conn).unwrap();
        assert_eq!(leer(&conn, 1, 1.0).unwrap().unwrap().estado, "pendiente");
    }

    #[test]
    fn borrar_dice_si_habia_fila() {
        let conn = abrir_en_memoria().unwrap();
        encolar(&conn, &[nueva(1, 1.0)], 0).unwrap();
        assert!(borrar(&conn, 1, 1.0).unwrap());
        assert!(!borrar(&conn, 1, 1.0).unwrap());
    }
}
