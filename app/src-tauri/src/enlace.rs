//! La vuelta de AniList: tras autorizar, el navegador abre `mado://anilist#access_token=…` y el sistema se lo pasa a Mado, como
//! argumento en Windows y Linux y como `Intent` en Android. El token se guarda aquí mismo: no va a registros ni a eventos, y a la interfaz solo se le dice cómo fue.

use crate::datos::{Resultado, ajustes, comandos};
use crate::{plataforma, token};
use rusqlite::Connection;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, Url};

/// La app «Mado» registrada en AniList, con `mado://anilist` como dirección de retorno. No es secreto.
const CLIENT_ID: u32 = 61719;
/// Cuánto se espera la respuesta desde que se pulsa el botón.
const ESPERA_MS: i64 = 10 * 60_000;
/// Avisa a la interfaz de que hay un resultado que recoger con `anilist_retorno`. No lleva datos.
const EVENTO: &str = "anilist-retorno";

/// Cómo fue la última autorización, hasta que la interfaz lo recoja: con Mado cerrado, el enlace llega antes que la página.
#[derive(Default)]
pub struct Pendiente(Mutex<Option<Retorno>>);

#[derive(Clone, serde::Serialize)]
pub struct Retorno {
    /// `None` = el token quedó guardado.
    error: Option<String>,
}

/// Si el argumento es el enlace de AniList. Los navegadores pueden añadir una `/` antes del `#`.
fn es_retorno(argumento: &str) -> Option<Url> {
    let url = Url::parse(argumento).ok().filter(|u| u.scheme() == "mado")?;
    let es_anilist = url.host_str().is_some_and(|h| h.eq_ignore_ascii_case("anilist"));
    (es_anilist && matches!(url.path(), "" | "/")).then_some(url)
}

/// El token que trae el enlace, o qué decirle al usuario. `None` = no se pidió, y se ignora: si no, cualquier web podría
/// conectar Mado a la cuenta de otro con solo abrir un enlace.
fn leer_retorno(url: &Url, esperando_desde: Option<i64>, ahora: i64) -> Option<Result<String, String>> {
    if !(0..=ESPERA_MS).contains(&(ahora - esperando_desde?)) {
        return Some(Err("La autorización tardó demasiado. Vuelve a intentarlo.".into()));
    }
    let token = url.fragment().unwrap_or("").split('&').find_map(|p| p.strip_prefix("access_token="));
    let Some(token) = token.filter(|t| !t.is_empty()) else {
        return Some(Err("AniList no autorizó la conexión.".into()));
    };
    Some(token::validar(token).map_err(|_| "La respuesta de AniList no es válida. Vuelve a intentarlo.".into()))
}

/// Mira si entre lo que recibió Mado viene el enlace. Va en otro hilo: el llavero puede pedir la contraseña, y la segunda Mado,
/// la que abrió el navegador, no se cierra hasta que esto vuelva.
pub fn recibir(app: &AppHandle, mut recibido: impl Iterator<Item = String>) {
    let Some(url) = recibido.find_map(|a| es_retorno(&a)) else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        let desde = match comandos::con(&app.state(), quitar_espera) {
            Ok(d) => d,
            Err(e) => return log::error!("[enlace] no se pudo leer la espera: {e}"),
        };
        let Some(leido) = leer_retorno(&url, desde, comandos::ahora_ms()) else {
            return log::warn!("[enlace] llegó una respuesta de AniList que no se había pedido");
        };
        let guardar = |t: String| token::guardar_anilist(&t).map_err(|e| format!("No se pudo conectar: {e}"));
        let error = leido.and_then(guardar).err();
        if let Ok(mut p) = app.state::<Pendiente>().0.lock() {
            *p = Some(Retorno { error });
        }
        if let Err(e) = app.emit(EVENTO, ()) {
            log::warn!("[enlace] no se pudo avisar a la ventana: {e}");
        }
    });
}

/// Atiende los enlaces que manda Android, también el que abrió la app. Necesita la base ya abierta.
#[cfg(target_os = "android")]
pub fn escuchar(app: &AppHandle) {
    let copia = app.clone();
    if let Err(e) = plataforma::escuchar_enlaces(move |enlace| recibir(&copia, std::iter::once(enlace))) {
        log::error!("[enlace] no se podrá conectar AniList con el botón: {e}");
    }
}

/// Desde cuándo se espera la respuesta. La quita: cada petición vale para una sola respuesta.
fn quitar_espera(conn: &Connection) -> Resultado<Option<i64>> {
    let desde = ajustes::leer(conn, ajustes::CLAVE_ESPERA_ANILIST)?.and_then(|v| v.parse().ok());
    ajustes::borrar_interna(conn, ajustes::CLAVE_ESPERA_ANILIST)?;
    Ok(desde)
}

/// Conectar pegando el token deja sin efecto una autorización a medias.
pub fn olvidar_espera(datos: &State<'_, comandos::Datos>) {
    if let Err(e) = comandos::con(datos, quitar_espera) {
        log::warn!("[enlace] no se pudo quitar la espera: {e}");
    }
}

/// Abre en el navegador la página de AniList para autorizar a Mado. La dirección se decide aquí, no en la ventana.
#[tauri::command]
pub async fn anilist_autorizar(app: AppHandle) -> Result<(), String> {
    // En otro hilo: en Linux espera a que terminen otros programas.
    tauri::async_runtime::spawn_blocking(move || {
        plataforma::registrar_enlace()?;
        comandos::con(&app.state(), |c| {
            ajustes::guardar_interna(c, ajustes::CLAVE_ESPERA_ANILIST, &comandos::ahora_ms().to_string())
        })?;
        plataforma::abrir_en_navegador(&format!(
            "https://anilist.co/api/v2/oauth/authorize?client_id={CLIENT_ID}&response_type=token"
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Cómo fue la autorización, una sola vez. `None` = no hay nada nuevo.
#[tauri::command]
pub fn anilist_retorno(pendiente: State<'_, Pendiente>) -> Option<Retorno> {
    pendiente.0.lock().ok()?.take()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AHORA: i64 = 1_800_000_000_000;
    const PEDIDO: Option<i64> = Some(AHORA - 30_000);

    fn leer(enlace: &str, desde: Option<i64>) -> Option<Result<String, String>> {
        leer_retorno(&es_retorno(enlace).expect("es el enlace de AniList"), desde, AHORA)
    }

    #[test]
    fn saca_el_token_del_enlace_que_se_pidio() {
        for enlace in [
            "mado://anilist#access_token=ey.a-b_c.d&token_type=Bearer&expires_in=31536000",
            "mado://anilist/#access_token=ey.a-b_c.d&token_type=Bearer",
            "MADO://AniList#token_type=Bearer&access_token=ey.a-b_c.d",
        ] {
            assert_eq!(leer(enlace, PEDIDO), Some(Ok("ey.a-b_c.d".into())), "{enlace}");
        }
    }

    #[test]
    fn otros_argumentos_no_son_el_enlace() {
        for otro in [
            "--oculta",
            "",
            r"C:\Mado\mado.exe",
            "https://anilist#access_token=a",
            "mado://otro#access_token=a",
            "mado:anilist#access_token=a",
            "mado://anilist/otra#access_token=a",
        ] {
            assert!(es_retorno(otro).is_none(), "{otro}");
        }
    }

    #[test]
    fn lo_que_no_se_pidio_se_ignora() {
        assert_eq!(leer("mado://anilist#access_token=ajeno", None), None);
        assert_eq!(leer("mado://anilist#error=access_denied", None), None);
    }

    #[test]
    fn cada_peticion_vale_para_una_sola_respuesta() {
        let conn = crate::datos::abrir_en_memoria().unwrap();
        assert_eq!(quitar_espera(&conn).unwrap(), None);
        ajustes::guardar_interna(&conn, ajustes::CLAVE_ESPERA_ANILIST, &AHORA.to_string()).unwrap();
        assert_eq!(quitar_espera(&conn).unwrap(), Some(AHORA));
        assert_eq!(quitar_espera(&conn).unwrap(), None);
    }

    #[test]
    fn pasados_diez_minutos_ya_no_vale() {
        let enlace = "mado://anilist#access_token=a.b";
        assert!(leer(enlace, Some(AHORA - ESPERA_MS)).unwrap().is_ok());
        let tarde = leer(enlace, Some(AHORA - ESPERA_MS - 1)).unwrap().unwrap_err();
        assert!(tarde.contains("tardó demasiado"));
        assert!(leer(enlace, Some(AHORA + 1)).unwrap().is_err(), "el reloj del equipo se atrasó");
    }

    #[test]
    fn sin_token_es_que_no_se_autorizo() {
        for enlace in [
            "mado://anilist",
            "mado://anilist#",
            "mado://anilist#access_token=",
            "mado://anilist#error=access_denied",
            "mado://anilist?error=access_denied",
            "mado://anilist?access_token=a.b",
        ] {
            assert_eq!(leer(enlace, PEDIDO), Some(Err("AniList no autorizó la conexión.".into())), "{enlace}");
        }
    }

    #[test]
    fn un_token_con_caracteres_raros_se_rechaza_sin_repetirlo() {
        for raro in ["abc%0Adef", "abc\"def", "abc<def"] {
            let e = leer(&format!("mado://anilist#access_token={raro}"), PEDIDO).unwrap().unwrap_err();
            assert!(!e.contains("abc") && !e.contains("def"), "{e}");
        }
    }
}
