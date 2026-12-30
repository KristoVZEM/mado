//! Ajustes clave/valor con lista fija de claves y rangos validados.

use super::{Error, Resultado};
use rusqlite::{Connection, params};

/// Claves numéricas: (clave, mínimo, máximo).
const NUMERICOS: &[(&str, f64, f64)] = &[
    ("volumen", 0.0, 100.0),
    ("salto_corto", 5.0, 60.0),
    ("salto_largo", 30.0, 180.0),
    ("velocidad", 0.5, 3.0),
    // Cuándo se cargó por última vez la agenda de emisión de AniList (milisegundos desde 1970).
    ("anilist_agenda_cargada", 0.0, 9.0e15),
    // Client ID de la app registrada en el portal de desarrolladores de AniList (no es secreto).
    ("anilist_client_id", 1.0, 2.0e9),
    // Versión de las reglas con que se repasaron los vínculos automáticos (0 = nunca).
    ("anilist_repaso_version", 0.0, 1000.0),
    // Versión de las reglas de emparejado con que se reintentaron los vínculos `ninguno` (0 = nunca).
    ("anilist_reglas_emparejado", 0.0, 1000.0),
    // Versión del repaso de vínculos automáticos por id de MyAnimeList (0 = nunca).
    ("anilist_repaso_mal", 0.0, 1000.0),
    // Versión del repaso que busca las series que animeav1 junta (0 = nunca).
    ("anilist_repaso_partes", 0.0, 1000.0),
    // Avisos de episodios nuevos: 1 o ausente = activos; 0 = desactivados.
    ("avisos_activos", 0.0, 1.0),
    // Cada cuánto se miran los avisos: posición en la lista de la app (15 min, 30 min, 1 h, 2 h, 6 h); ausente = 30 min.
    ("avisos_intervalo", 0.0, 4.0),
    // Qué series vigilan los avisos: 0 = las que estoy viendo, 1 = también mis favoritas.
    ("avisos_alcance", 0.0, 1.0),
    // Idioma con el que arranca una serie sin idioma guardado: 0 = SUB, 1 = DUB.
    ("idioma_defecto", 0.0, 1.0),
    // Orden de la lista de episodios en la Ficha: 0 = ascendente, 1 = descendente.
    ("orden_episodios", 0.0, 1.0),
    // Tema de la interfaz: 0 = como el sistema, 1 = claro, 2 = oscuro (ausente = oscuro).
    ("tema", 0.0, 2.0),
    // Color de acento: índice en la lista de la app (0 = el rosa de siempre).
    ("acento", 0.0, 5.0),
    // Tamaño de los pósters: 0 = pequeño, 1 = normal, 2 = grande.
    ("tamano_posters", 0.0, 2.0),
    // Partes de Inicio ocultas: máscara de bits (1 destacados, 2 continuar viendo, 4 nuevos episodios, 8 siguiendo, 16 pendientes).
    ("inicio_ocultas", 0.0, 31.0),
    // Difuminar las miniaturas de los episodios sin ver en la Ficha (evita destripar): 1 o ausente = sí, 0 = no.
    ("difuminar_miniaturas", 0.0, 1.0),
    // Ajuste del vídeo a la ventana: 0 = ajustar (barras), 1 = llenar (recorta), 2 = estirar.
    ("redimension", 0.0, 2.0),
    // Pasar solo al siguiente episodio al acabar: 1 o ausente = sí; 0 = solo con el botón.
    ("siguiente_auto", 0.0, 1.0),
    // Probar primero el servidor del último episodio que se vio: 0 o ausente = no.
    ("recordar_servidor", 0.0, 1.0),
    // Decodificación por hardware: 0 = automática, 1 = automática con copia (más compatible), 2 = desactivada.
    ("hwdec", 0.0, 2.0),
    // Respaldo automático de la base: 0 = nunca, 1 = cada día, 2 = cada 7 días, 3 = cada 30 días.
    ("auto_respaldo", 0.0, 3.0),
    // Cuándo se hizo el último respaldo automático (milisegundos desde 1970; 0 = nunca).
    ("respaldo_ultimo", 0.0, 9.0e15),
    // Espera máxima de una petición a la fuente: posición en la lista de la app (10, 15, 30 o 60 s); ausente = 15 s.
    ("espera_conexion", 0.0, 3.0),
    // Al cerrar la ventana, seguir en la bandeja del sistema (para los avisos): 0 o ausente = no.
    ("cerrar_a_bandeja", 0.0, 1.0),
    // Comprobar si hay una versión nueva al abrir la app: 1 o ausente = sí, 0 = no.
    ("actualizar_al_abrir", 0.0, 1.0),
    // Cuándo contestó por última vez la comprobación de versión (milisegundos desde 1970; 0 = nunca).
    ("actualizacion_ultima", 0.0, 9.0e15),
    // Pedir a AniSkip el tramo del opening para el botón «Saltar intro»: 1 = sí; 0 o ausente = no. Apagado por defecto
    // porque cada consulta cuenta a ese servicio qué serie y episodio se ve.
    ("aniskip_activo", 0.0, 1.0),
    // Orden de la Biblioteca: 0 último visto, 1 progreso, 2 puntuación, 3 título.
    ("biblioteca_orden", 0.0, 3.0),
];

/// Último servidor con el que se reprodujo un episodio (`HLS`, `MP4Upload`…); texto corto sin símbolos raros.
const CLAVE_SERVIDOR: &str = "servidor_ultimo";

/// Carpeta elegida para las copias automáticas; vacía = la de por defecto.
const CLAVE_CARPETA_RESPALDOS: &str = "carpeta_respaldos";

/// Vacía, o una ruta absoluta de hasta 1024 caracteres sin caracteres de control.
pub(crate) fn carpeta_valida(valor: &str) -> bool {
    valor.is_empty()
        || (valor.chars().count() <= 1024 && !valor.chars().any(char::is_control) && std::path::Path::new(valor).is_absolute())
}

/// Carpeta de descargas: solo la escribe Rust (`elegir_carpeta_descargas`); la ventana la lee. Vacía = Vídeos\Mado.
pub const CLAVE_CARPETA_DESCARGAS: &str = "descargas_carpeta";
/// «Pausar todo» de la cola de descargas: 1 = pausada. Solo la escribe el motor.
pub const CLAVE_DESCARGAS_PAUSADAS: &str = "descargas_pausadas";
/// Desde cuándo se espera la respuesta de AniList (milisegundos desde 1970). Solo la escribe `enlace.rs`.
pub const CLAVE_ESPERA_ANILIST: &str = "anilist_espera";
const RESERVADAS: [&str; 3] = [CLAVE_CARPETA_DESCARGAS, CLAVE_DESCARGAS_PAUSADAS, CLAVE_ESPERA_ANILIST];

fn validar_reservada(clave: &str, valor: &str) -> Resultado<()> {
    match clave {
        CLAVE_CARPETA_DESCARGAS if carpeta_valida(valor) => Ok(()),
        CLAVE_CARPETA_DESCARGAS => invalido("descargas_carpeta: debe ser una ruta absoluta"),
        CLAVE_DESCARGAS_PAUSADAS if valor == "0" || valor == "1" => Ok(()),
        CLAVE_DESCARGAS_PAUSADAS => invalido("descargas_pausadas: 0 o 1"),
        CLAVE_ESPERA_ANILIST if valor.parse::<i64>().is_ok_and(|v| v > 0) => Ok(()),
        CLAVE_ESPERA_ANILIST => invalido("anilist_espera: debe ser una fecha en milisegundos"),
        _ => invalido(format!("ajuste reservado desconocido: {clave}")),
    }
}

fn servidor_valido(valor: &str) -> bool {
    !valor.is_empty()
        && valor.len() <= 32
        && valor.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-'))
}

/// Lista de series populares de la cabecera de Inicio, con lo recordado de la fuente: un objeto JSON que escribe la app.
const CLAVE_POPULARES: &str = "inicio_populares";
/// Ocupa unos 25 KB; el tope deja margen para lo recordado sin dejar que crezca sin límite.
const MAX_POPULARES: usize = 256 * 1024;

/// Primera página de cada fila del Catálogo, para enseñarla antes de que conteste la fuente: un objeto JSON que escribe la app.
const CLAVE_FILAS_CATALOGO: &str = "catalogo_filas";
/// Son 40 series con su título y su slug (de hasta 300 bytes cada uno).
const MAX_FILAS_CATALOGO: usize = 64 * 1024;

fn objeto_json_de_hasta(valor: &str, tope: usize) -> bool {
    valor.len() <= tope && serde_json::from_str::<serde_json::Value>(valor).is_ok_and(|v| v.is_object())
}

const PREFIJO_IDIOMA: &str = "idioma:";

fn invalido<T>(mensaje: impl Into<String>) -> Resultado<T> {
    Err(Error::Invalido(mensaje.into()))
}

/// `idioma:<aid>` con `aid` entero positivo (solo dígitos, sin ceros a la izquierda).
fn aid_de_idioma(clave: &str) -> Option<&str> {
    let aid = clave.strip_prefix(PREFIJO_IDIOMA)?;
    let valido = !aid.is_empty()
        && aid.len() <= 18
        && aid.bytes().all(|b| b.is_ascii_digit())
        && !aid.starts_with('0');
    valido.then_some(aid)
}

/// Comprueba que la clave exista en la lista permitida y que el valor esté en su rango.
pub fn validar(clave: &str, valor: &str) -> Resultado<()> {
    if let Some(&(_, min, max)) = NUMERICOS.iter().find(|(c, _, _)| *c == clave) {
        let n: f64 = valor.trim().parse().map_err(|_| Error::Invalido(format!("{clave}: no es un número")))?;
        if !n.is_finite() || n < min || n > max {
            return invalido(format!("{clave}: debe estar entre {min} y {max}"));
        }
        return Ok(());
    }
    if clave == CLAVE_SERVIDOR {
        return if servidor_valido(valor) {
            Ok(())
        } else {
            invalido("servidor_ultimo: de 1 a 32 letras, cifras, espacios, guiones o puntos")
        };
    }
    if clave == CLAVE_CARPETA_RESPALDOS {
        return if carpeta_valida(valor) {
            Ok(())
        } else {
            invalido("carpeta_respaldos: debe ser una ruta absoluta")
        };
    }
    if clave == CLAVE_POPULARES {
        return if objeto_json_de_hasta(valor, MAX_POPULARES) {
            Ok(())
        } else {
            invalido(format!("inicio_populares: debe ser un objeto JSON de hasta {MAX_POPULARES} bytes"))
        };
    }
    if clave == CLAVE_FILAS_CATALOGO {
        return if objeto_json_de_hasta(valor, MAX_FILAS_CATALOGO) {
            Ok(())
        } else {
            invalido(format!("catalogo_filas: debe ser un objeto JSON de hasta {MAX_FILAS_CATALOGO} bytes"))
        };
    }
    if aid_de_idioma(clave).is_some() {
        return if valor == "SUB" || valor == "DUB" {
            Ok(())
        } else {
            invalido("idioma: debe ser SUB o DUB")
        };
    }
    invalido(format!("ajuste desconocido: {clave}"))
}

/// Valida solo la clave (para leer): acepta lo mismo que `validar` con un valor correcto.
fn validar_clave(clave: &str) -> Resultado<()> {
    if NUMERICOS.iter().any(|(c, _, _)| *c == clave) || clave == CLAVE_SERVIDOR
        || clave == CLAVE_CARPETA_RESPALDOS
        || clave == CLAVE_POPULARES
        || clave == CLAVE_FILAS_CATALOGO
        || RESERVADAS.contains(&clave)
        || aid_de_idioma(clave).is_some()
    {
        Ok(())
    } else {
        invalido(format!("ajuste desconocido: {clave}"))
    }
}

pub fn leer(conn: &Connection, clave: &str) -> Resultado<Option<String>> {
    validar_clave(clave)?;
    let mut st = conn.prepare("SELECT valor FROM ajustes WHERE clave = ?1")?;
    let mut filas = st.query(params![clave])?;
    match filas.next()? {
        Some(f) => Ok(Some(f.get(0)?)),
        None => Ok(None),
    }
}

pub fn guardar(conn: &Connection, clave: &str, valor: &str) -> Resultado<()> {
    validar(clave, valor)?;
    conn.execute(
        "INSERT INTO ajustes (clave, valor) VALUES (?1, ?2)
         ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
        params![clave, valor],
    )?;
    Ok(())
}

/// Para Rust: escribe una clave reservada (`guardar`, la de la ventana, no la acepta).
pub fn guardar_interna(conn: &Connection, clave: &str, valor: &str) -> Resultado<()> {
    validar_reservada(clave, valor)?;
    conn.execute(
        "INSERT INTO ajustes (clave, valor) VALUES (?1, ?2)
         ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
        params![clave, valor],
    )?;
    Ok(())
}

/// Quita una clave reservada (para Rust): la que una copia restaurada trae pero esta máquina no tenía.
pub fn borrar_interna(conn: &Connection, clave: &str) -> Resultado<()> {
    if !RESERVADAS.contains(&clave) {
        return invalido(format!("ajuste reservado desconocido: {clave}"));
    }
    conn.execute("DELETE FROM ajustes WHERE clave = ?1", params![clave])?;
    Ok(())
}

/// Los valores de las claves reservadas de esta máquina (`None` = no estaba). Falla si no se pueden leer: restaurar
/// sin saberlos dejaría que la copia se los lleve.
pub fn leer_locales(conn: &Connection) -> Resultado<Vec<(&'static str, Option<String>)>> {
    RESERVADAS.iter().map(|&clave| Ok((clave, leer(conn, clave)?))).collect()
}

/// Devuelve las claves reservadas a lo que valían en esta máquina: las que estaban se reescriben y las que no, se
/// quitan (la copia restaurada no decide la carpeta ni la pausa de este equipo).
pub fn reaplicar_locales(conn: &Connection, locales: &[(&'static str, Option<String>)]) -> Resultado<()> {
    for (clave, valor) in locales {
        match valor {
            Some(v) => guardar_interna(conn, clave, v)?,
            None => borrar_interna(conn, clave)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::abrir_en_memoria;
    use crate::pruebas_comunes::{OTRA_RAIZ, RAIZ};

    #[test]
    fn la_ventana_no_puede_escribir_las_claves_de_descargas() {
        let conn = abrir_en_memoria().unwrap();
        assert!(guardar(&conn, "descargas_carpeta", RAIZ).is_err());
        assert!(guardar(&conn, "descargas_pausadas", "1").is_err());
        guardar_interna(&conn, "descargas_carpeta", RAIZ).unwrap();
        guardar_interna(&conn, "descargas_pausadas", "1").unwrap();
        assert_eq!(leer(&conn, "descargas_carpeta").unwrap().as_deref(), Some(RAIZ));
        assert_eq!(leer(&conn, "descargas_pausadas").unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn la_espera_de_anilist_solo_la_escribe_rust_y_no_viaja_en_las_copias() {
        let conn = abrir_en_memoria().unwrap();
        assert!(guardar(&conn, CLAVE_ESPERA_ANILIST, "1800000000000").is_err());
        for malo in ["", "0", "-1", "1.5", "ayer"] {
            assert!(guardar_interna(&conn, CLAVE_ESPERA_ANILIST, malo).is_err(), "{malo}");
        }
        let locales = leer_locales(&conn).unwrap();
        guardar_interna(&conn, CLAVE_ESPERA_ANILIST, "1800000000000").unwrap(); // la que traería una copia
        reaplicar_locales(&conn, &locales).unwrap();
        assert_eq!(leer(&conn, CLAVE_ESPERA_ANILIST).unwrap(), None);
    }

    #[test]
    fn guardar_interna_tambien_valida() {
        let conn = abrir_en_memoria().unwrap();
        assert!(guardar_interna(&conn, "descargas_carpeta", "relativa").is_err());
        assert!(guardar_interna(&conn, "descargas_pausadas", "2").is_err());
        assert!(guardar_interna(&conn, "volumen", "50").is_err(), "solo para claves reservadas");
    }

    #[test]
    fn el_client_id_de_anilist_es_un_entero_positivo() {
        let conn = abrir_en_memoria().unwrap();
        guardar(&conn, "anilist_client_id", "12345").unwrap();
        assert_eq!(leer(&conn, "anilist_client_id").unwrap(), Some("12345".to_string()));
        assert!(guardar(&conn, "anilist_client_id", "0").is_err());
        assert!(guardar(&conn, "anilist_client_id", "abc").is_err());
    }

    #[test]
    fn las_filas_del_catalogo_son_un_objeto_json_con_tope() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(leer(&conn, "catalogo_filas").unwrap(), None);
        guardar(&conn, "catalogo_filas", r#"{"populares":[]}"#).unwrap();
        assert_eq!(leer(&conn, "catalogo_filas").unwrap().as_deref(), Some(r#"{"populares":[]}"#));
        let enorme = format!(r#"{{"x":"{}"}}"#, "a".repeat(MAX_FILAS_CATALOGO));
        for malo in ["", "[]", "{roto", enorme.as_str()] {
            assert!(guardar(&conn, "catalogo_filas", malo).is_err());
        }
    }

    #[test]
    fn el_orden_de_la_biblioteca_va_de_0_a_3() {
        let conn = abrir_en_memoria().unwrap();
        guardar(&conn, "biblioteca_orden", "3").unwrap();
        assert_eq!(leer(&conn, "biblioteca_orden").unwrap(), Some("3".to_string()));
        assert!(guardar(&conn, "biblioteca_orden", "4").is_err());
    }

    #[test]
    fn la_version_del_repaso_por_mal_es_un_numero_acotado() {
        let conn = abrir_en_memoria().unwrap();
        guardar(&conn, "anilist_repaso_mal", "1").unwrap();
        assert_eq!(leer(&conn, "anilist_repaso_mal").unwrap(), Some("1".to_string()));
        assert!(guardar(&conn, "anilist_repaso_mal", "-1").is_err());
        assert!(guardar(&conn, "anilist_repaso_mal", "x").is_err());
    }

    #[test]
    fn la_lista_de_populares_de_inicio_se_guarda_si_es_un_objeto_json_acotado() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(leer(&conn, "inicio_populares").unwrap(), None);
        let lista = r#"{"en":1,"items":[],"recordadas":{"1":{"aid":null,"en":1}}}"#;
        guardar(&conn, "inicio_populares", lista).unwrap();
        assert_eq!(leer(&conn, "inicio_populares").unwrap(), Some(lista.to_string()));
        assert!(guardar(&conn, "inicio_populares", "[]").is_err());
        assert!(guardar(&conn, "inicio_populares", "{roto").is_err());
        assert!(guardar(&conn, "inicio_populares", "").is_err());
        let enorme = format!(r#"{{"x":"{}"}}"#, "a".repeat(MAX_POPULARES));
        assert!(guardar(&conn, "inicio_populares", &enorme).is_err());
    }

    #[test]
    fn guardar_y_leer_un_ajuste() {
        let conn = abrir_en_memoria().unwrap();
        assert_eq!(leer(&conn, "volumen").unwrap(), None);
        guardar(&conn, "volumen", "35").unwrap();
        assert_eq!(leer(&conn, "volumen").unwrap(), Some("35".to_string()));
        guardar(&conn, "volumen", "80").unwrap();
        assert_eq!(leer(&conn, "volumen").unwrap(), Some("80".to_string()));
    }

    #[test]
    fn los_limites_de_cada_clave_numerica_se_respetan() {
        let casos = [
            ("volumen", "0", "100", "-1", "101"),
            ("salto_corto", "5", "60", "4", "61"),
            ("salto_largo", "30", "180", "29", "181"),
            ("velocidad", "0.5", "3", "0.4", "3.1"),
            ("anilist_agenda_cargada", "0", "9000000000000000", "-1", "9000000000000001"),
            ("avisos_activos", "0", "1", "-1", "2"),
            ("avisos_intervalo", "0", "4", "-1", "5"),
            ("avisos_alcance", "0", "1", "-1", "2"),
            ("idioma_defecto", "0", "1", "-1", "2"),
            ("orden_episodios", "0", "1", "-1", "2"),
            ("tema", "0", "2", "-1", "3"),
            ("acento", "0", "5", "-1", "6"),
            ("tamano_posters", "0", "2", "-1", "3"),
            ("inicio_ocultas", "0", "31", "-1", "32"),
            ("difuminar_miniaturas", "0", "1", "-1", "2"),
            ("redimension", "0", "2", "-1", "3"),
            ("siguiente_auto", "0", "1", "-1", "2"),
            ("recordar_servidor", "0", "1", "-1", "2"),
            ("hwdec", "0", "2", "-1", "3"),
            ("auto_respaldo", "0", "3", "-1", "4"),
            ("respaldo_ultimo", "0", "9000000000000000", "-1", "9000000000000001"),
            ("espera_conexion", "0", "3", "-1", "4"),
            ("actualizar_al_abrir", "0", "1", "-1", "2"),
            ("actualizacion_ultima", "0", "9000000000000000", "-1", "9000000000000001"),
            ("aniskip_activo", "0", "1", "-1", "2"),
        ];
        for (clave, min, max, bajo, alto) in casos {
            assert!(validar(clave, min).is_ok(), "{clave} acepta {min}");
            assert!(validar(clave, max).is_ok(), "{clave} acepta {max}");
            assert!(validar(clave, bajo).is_err(), "{clave} rechaza {bajo}");
            assert!(validar(clave, alto).is_err(), "{clave} rechaza {alto}");
        }
    }

    fn base_de_ajustes() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE ajustes (clave TEXT PRIMARY KEY, valor TEXT NOT NULL);").unwrap();
        conn
    }

    #[test]
    fn borrar_interna_solo_acepta_claves_reservadas() {
        let conn = base_de_ajustes();
        conn.execute("INSERT INTO ajustes VALUES ('tema', 'oscuro')", []).unwrap();
        guardar_interna(&conn, CLAVE_DESCARGAS_PAUSADAS, "1").unwrap();
        assert!(borrar_interna(&conn, "tema").is_err());
        assert_eq!(leer(&conn, "tema").unwrap(), Some("oscuro".to_string()));
        borrar_interna(&conn, CLAVE_DESCARGAS_PAUSADAS).unwrap();
        assert_eq!(leer(&conn, CLAVE_DESCARGAS_PAUSADAS).unwrap(), None);
    }

    #[test]
    fn restaurar_no_cambia_lo_local_si_no_habia_valor() {
        // Esta máquina no tenía ni carpeta ni pausa; la copia restaurada trae las dos.
        let conn = base_de_ajustes();
        let locales = leer_locales(&conn).unwrap();
        guardar_interna(&conn, CLAVE_CARPETA_DESCARGAS, RAIZ).unwrap();
        guardar_interna(&conn, CLAVE_DESCARGAS_PAUSADAS, "1").unwrap();
        conn.execute("INSERT INTO ajustes VALUES ('tema', 'oscuro')", []).unwrap();
        reaplicar_locales(&conn, &locales).unwrap();
        assert_eq!(leer(&conn, CLAVE_CARPETA_DESCARGAS).unwrap(), None);
        assert_eq!(leer(&conn, CLAVE_DESCARGAS_PAUSADAS).unwrap(), None);
        assert_eq!(leer(&conn, "tema").unwrap(), Some("oscuro".to_string()), "lo demás de la copia se queda");
    }

    #[test]
    fn restaurar_conserva_el_valor_local_aunque_la_copia_traiga_otro() {
        let conn = base_de_ajustes();
        guardar_interna(&conn, CLAVE_CARPETA_DESCARGAS, OTRA_RAIZ).unwrap();
        let locales = leer_locales(&conn).unwrap();
        guardar_interna(&conn, CLAVE_CARPETA_DESCARGAS, RAIZ).unwrap();
        guardar_interna(&conn, CLAVE_DESCARGAS_PAUSADAS, "1").unwrap();
        reaplicar_locales(&conn, &locales).unwrap();
        assert_eq!(leer(&conn, CLAVE_CARPETA_DESCARGAS).unwrap(), Some(OTRA_RAIZ.to_string()));
        assert_eq!(leer(&conn, CLAVE_DESCARGAS_PAUSADAS).unwrap(), None);
    }

    #[test]
    fn la_carpeta_de_respaldos_es_una_ruta_absoluta_o_vacia() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE ajustes (clave TEXT PRIMARY KEY, valor TEXT NOT NULL);").unwrap();
        let buenas = if cfg!(windows) {
            ["", r"C:\Copias", "D:/Mis copias/ukiku", r"\\servidor\recurso\copias"]
        } else {
            ["", "/copias", "/mnt/Mis copias/ukiku", "/run/media/ana/disco/copias"]
        };
        for buena in buenas {
            assert!(guardar(&conn, "carpeta_respaldos", buena).is_ok(), "acepta {buena:?}");
        }
        let larga = format!("{RAIZ}{}", "a".repeat(1100));
        let con_salto = format!("{RAIZ}\nb");
        let con_nul = format!("{RAIZ}\0b");
        for mala in ["copias", "../copias", con_salto.as_str(), con_nul.as_str(), larga.as_str()] {
            assert!(guardar(&conn, "carpeta_respaldos", mala).is_err(), "rechaza {mala:?}");
        }
        assert_eq!(leer(&conn, "carpeta_respaldos").unwrap(), Some(buenas[3].to_string()));
    }

    #[test]
    fn el_ultimo_servidor_es_texto_corto_y_sin_simbolos() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE ajustes (clave TEXT PRIMARY KEY, valor TEXT NOT NULL);").unwrap();
        for bueno in ["HLS", "MP4Upload", "Otro", "Mi servidor 2", "a.b-c_d"] {
            assert!(guardar(&conn, "servidor_ultimo", bueno).is_ok(), "acepta {bueno:?}");
        }
        assert_eq!(leer(&conn, "servidor_ultimo").unwrap(), Some("a.b-c_d".to_string()));
        let largo = "x".repeat(33);
        for malo in ["", "   x
", "a/b", "<b>", "'; DROP TABLE ajustes;--", largo.as_str()] {
            assert!(guardar(&conn, "servidor_ultimo", malo).is_err(), "rechaza {malo:?}");
        }
        assert_eq!(leer(&conn, "servidor_ultimo").unwrap(), Some("a.b-c_d".to_string()), "lo rechazado no se guarda");
    }

    #[test]
    fn los_valores_no_numericos_o_no_finitos_se_rechazan() {
        for malo in ["", "abc", "NaN", "inf", "-inf", "1e999"] {
            assert!(validar("volumen", malo).is_err(), "volumen rechaza {malo:?}");
        }
    }

    #[test]
    fn el_idioma_es_por_serie_y_solo_sub_o_dub() {
        assert!(validar("idioma:123", "SUB").is_ok());
        assert!(validar("idioma:123", "DUB").is_ok());
        assert!(validar("idioma:123", "sub").is_err());
        assert!(validar("idioma:123", "ES").is_err());
    }

    #[test]
    fn la_clave_de_idioma_exige_un_aid_numerico_positivo() {
        for mala in ["idioma:", "idioma:0", "idioma:012", "idioma:-1", "idioma:1a", "idioma:1.5", "idioma:1234567890123456789"] {
            assert!(validar(mala, "SUB").is_err(), "{mala} debe rechazarse");
        }
    }

    #[test]
    fn las_claves_fuera_de_la_lista_se_rechazan_al_leer_y_al_guardar() {
        let conn = abrir_en_memoria().unwrap();
        for mala in ["x", "Volumen", "volumen ", "idioma", "sqlite_master", "'; DROP TABLE ajustes;--"] {
            assert!(guardar(&conn, mala, "1").is_err(), "guardar {mala:?}");
            assert!(leer(&conn, mala).is_err(), "leer {mala:?}");
        }
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM ajustes", [], |f| f.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn el_idioma_se_guarda_por_serie() {
        let conn = abrir_en_memoria().unwrap();
        guardar(&conn, "idioma:10", "DUB").unwrap();
        guardar(&conn, "idioma:20", "SUB").unwrap();
        assert_eq!(leer(&conn, "idioma:10").unwrap(), Some("DUB".to_string()));
        assert_eq!(leer(&conn, "idioma:20").unwrap(), Some("SUB".to_string()));
        assert_eq!(leer(&conn, "idioma:30").unwrap(), None);
    }
}
