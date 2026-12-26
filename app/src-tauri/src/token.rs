//! Token de AniList y clave de TMDB en el almacén de credenciales del sistema (Administrador de credenciales de Windows,
//! llavero de Linux o Keystore de Android). Nunca va a SQLite ni a archivos, y ningún mensaje de error lo incluye.

use crate::credenciales;
use crate::datos::comandos::Datos;
use tauri::State;

const USUARIO: &str = "anilist-token";
const USUARIO_TMDB: &str = "tmdb-clave";
/// El Administrador de credenciales admite hasta 2560 bytes por entrada; un JWT de AniList ronda 1000-1400.
const MAX_TOKEN: usize = 2000;

/// Un JWT son letras, dígitos y `-_.`. Se quitan todos los espacios y saltos de línea (la página de AniList
/// parte el token al copiarlo y un token nunca los lleva). Cualquier otra cosa se rechaza sin repetirla
/// en el mensaje.
pub(crate) fn validar(token: &str) -> Result<String, String> {
    let t: String = token.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() {
        return Err("el token está vacío".into());
    }
    if t.chars().count() > MAX_TOKEN {
        return Err(format!("el token es demasiado largo ({} caracteres; el máximo es {MAX_TOKEN})", t.chars().count()));
    }
    // Se informa la posición y el código del primer carácter no permitido, nunca el contenido: por
    // definición no puede ser parte de un token válido.
    if let Some((i, c)) = t.chars().enumerate().find(|(_, c)| !(c.is_ascii_alphanumeric() || "-_.".contains(*c))) {
        return Err(format!(
            "el token tiene un carácter no permitido (U+{:04X}) en la posición {} de {}",
            c as u32,
            i + 1,
            t.chars().count()
        ));
    }
    Ok(t)
}

/// La clave de TMDB (v3, 32 caracteres, o token v4 de lectura) se guarda como el de AniList: solo ahí.
#[tauri::command(async)]
pub fn guardar_clave_tmdb(clave: String) -> Result<(), String> {
    credenciales::guardar(USUARIO_TMDB, &validar(&clave)?)
}

#[tauri::command(async)]
pub fn leer_clave_tmdb() -> Result<Option<String>, String> {
    credenciales::leer(USUARIO_TMDB)
}

#[tauri::command(async)]
pub fn borrar_clave_tmdb() -> Result<(), String> {
    credenciales::borrar(USUARIO_TMDB)
}

#[tauri::command(async)]
#[cfg_attr(mobile, allow(unused_variables))]
pub fn guardar_token_anilist(datos: State<'_, Datos>, token: String) -> Result<(), String> {
    #[cfg(desktop)]
    crate::enlace::olvidar_espera(&datos);
    guardar_anilist(&token)
}

pub(crate) fn guardar_anilist(token: &str) -> Result<(), String> {
    credenciales::guardar(USUARIO, &validar(token)?)
}

#[tauri::command(async)]
pub fn leer_token_anilist() -> Result<Option<String>, String> {
    credenciales::leer(USUARIO)
}

#[tauri::command(async)]
pub fn borrar_token_anilist() -> Result<(), String> {
    credenciales::borrar(USUARIO)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn acepta_un_jwt_y_recorta_espacios() {
        let t = "eyJ0eXAiOiJKV1QiLCJhbGciOiJSUzI1NiJ9.eyJhdWQiOiIxMjM0In0.firma-_x";
        assert_eq!(validar(&format!("  {t}\n")).unwrap(), t);
    }

    #[test]
    fn un_token_partido_en_lineas_o_con_espacios_se_junta() {
        assert_eq!(validar("eyJ0eXAi.eyJhdWQi\r\n  .firma-_x \n").unwrap(), "eyJ0eXAi.eyJhdWQi.firma-_x");
        assert_eq!(validar("abc def\tghi").unwrap(), "abcdefghi");
    }

    #[test]
    fn rechaza_vacio_enorme_o_con_caracteres_raros_sin_repetir_el_valor() {
        for malo in ["", "   ", &"a".repeat(MAX_TOKEN + 1), "ñandú", "\"abc.def\"", "Bearer:abc"] {
            let e = validar(malo).unwrap_err();
            assert!(!e.contains(malo.trim()) || malo.trim().is_empty(), "el error no debe incluir el token");
        }
    }
}
