//! Comandos de Tauri de las descargas. Envoltorios finos: envían una `Orden` al servicio (y esperan su respuesta
//! cuando la hay) o leen la base. Las rutas salen siempre de la base o del ajuste, nunca de la ventana.

use super::Idioma;
use super::disco::raiz_accesible;
use super::nombres::ruta_en_raiz;
use super::servicio::{self, Descargas, Orden, Resolucion};
use crate::datos::comandos::Datos;
use crate::datos::descargas::{self as filas, FilaDescarga};
use crate::datos::ajustes;
use crate::plataforma::{abrir_carpeta, espacio_libre, normalizar_raiz};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::oneshot;

/// Lo que se espera a que una raíz responda al listar (un NAS apagado no debe colgar la pantalla).
const PLAZO_RAIZ: Duration = Duration::from_secs(3);
/// Lo que se espera a la comprobación de archivos de las raíces que sí respondieron.
const PLAZO_ARCHIVOS: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilaDescargaUi {
    #[serde(flatten)]
    pub fila: FilaDescarga,
    /// `Some(true)`: era completa y su `.mp4` ya no está. `None`: no se pudo saber (raíz sin respuesta).
    /// Se calcula al leer; nunca se escribe en la base.
    pub falta: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CarpetaUi {
    pub ruta: String,
    pub libre: Option<u64>,
}

const SERVICIO_NO_DISPONIBLE: &str = "el servicio de descargas no está disponible";

fn enviar(servicio: &State<'_, Descargas>, orden: Orden) -> Result<(), String> {
    servicio.0.send(orden).map_err(|_| SERVICIO_NO_DISPONIBLE.to_string())
}

async fn esperar<T>(rx: oneshot::Receiver<Result<T, String>>) -> Result<T, String> {
    rx.await.map_err(|_| SERVICIO_NO_DISPONIBLE.to_string())?
}

/// `falta` de una fila según el estado de su raíz y de su archivo. Pura: no toca el disco.
/// Raíz sin respuesta (o no comprobada) → `None`; raíz accesible → solo las completas pueden faltar.
pub(crate) fn calcular_falta(estado: &str, raiz_accesible: Option<bool>, existe: Option<bool>) -> Option<bool> {
    if raiz_accesible != Some(true) {
        return None;
    }
    if estado == "completa" { existe.map(|e| !e) } else { Some(false) }
}

/// El resultado de una resolución entregada por la ventana. `error` manda; si no, hacen falta los tres datos.
/// La validez de la URL la decide el servicio.
pub(crate) fn resolucion_entregada(
    url: Option<String>,
    servidor: Option<String>,
    user_agent: Option<String>,
    error: Option<String>,
) -> Result<Resolucion, String> {
    if let Some(m) = error {
        return Err(m);
    }
    match (url, servidor, user_agent) {
        (Some(url), Some(servidor), Some(user_agent)) => Ok(Resolucion { url, servidor, user_agent }),
        _ => Err("fuente_cambio".to_string()),
    }
}

#[tauri::command(async)]
pub async fn descargas_listar(datos: State<'_, Datos>) -> Result<Vec<FilaDescargaUi>, String> {
    // Se lee y se suelta la guardia antes de cualquier espera.
    let filas_leidas = {
        let guardia = datos.0.lock().map_err(|_| "la base de datos quedó en un estado inconsistente".to_string())?;
        match &*guardia {
            Ok(conn) => filas::listar(conn).map_err(|e| e.to_string())?,
            Err(motivo) => return Err(motivo.clone()),
        }
    };
    let mut raices: Vec<String> = filas_leidas.iter().map(|f| f.raiz.clone()).collect();
    raices.sort();
    raices.dedup();
    // Todas las raíces a la vez: con un NAS colgado, la espera total es un plazo, no uno por raíz.
    let comprobaciones: Vec<_> = raices
        .into_iter()
        .map(|r| (r.clone(), tokio::spawn(raiz_accesible(PathBuf::from(r), PLAZO_RAIZ))))
        .collect();
    let mut estado_raiz: HashMap<String, Option<bool>> = HashMap::new();
    for (r, tarea) in comprobaciones {
        estado_raiz.insert(r, tarea.await.ok().flatten());
    }
    // Qué archivos de las completas comprobar (solo en raíces accesibles), todo en un único hilo de bloqueo.
    let a_comprobar: Vec<(usize, PathBuf)> = filas_leidas
        .iter()
        .enumerate()
        .filter(|(_, f)| f.estado == "completa" && estado_raiz.get(&f.raiz) == Some(&Some(true)))
        .filter_map(|(i, f)| ruta_en_raiz(Path::new(&f.raiz), &f.carpeta, &f.archivo).ok().map(|p| (i, p)))
        .collect();
    let tarea = tokio::task::spawn_blocking(move || {
        a_comprobar.into_iter().map(|(i, p)| (i, p.exists())).collect::<HashMap<usize, bool>>()
    });
    let existen = tokio::time::timeout(PLAZO_ARCHIVOS, tarea).await.ok().and_then(Result::ok);
    Ok(filas_leidas
        .into_iter()
        .enumerate()
        .map(|(i, fila)| {
            let existe = existen.as_ref().and_then(|m| m.get(&i).copied());
            let falta = calcular_falta(&fila.estado, estado_raiz.get(&fila.raiz).copied().flatten(), existe);
            FilaDescargaUi { fila, falta }
        })
        .collect())
}

#[tauri::command(async)]
pub async fn descargas_encolar(
    servicio: State<'_, Descargas>,
    aid: i64,
    numeros: Vec<f64>,
    idioma: String,
    slug: String,
    titulo: String,
    reemplazar: bool,
) -> Result<usize, String> {
    let idioma = Idioma::de_texto(&idioma).ok_or_else(|| "idioma no válido".to_string())?;
    let (resp, rx) = oneshot::channel();
    enviar(&servicio, Orden::Encolar { aid, numeros, idioma, slug, titulo, reemplazar, resp })?;
    esperar(rx).await
}

#[tauri::command(async)]
pub fn descargas_pausar_todo(servicio: State<'_, Descargas>, pausar: bool) -> Result<(), String> {
    enviar(&servicio, Orden::PausarTodo(pausar))
}

#[tauri::command(async)]
pub fn descargas_pausar(servicio: State<'_, Descargas>, aid: i64, numero: f64) -> Result<(), String> {
    enviar(&servicio, Orden::Pausar { aid, numero })
}

#[tauri::command(async)]
pub fn descargas_reanudar(servicio: State<'_, Descargas>, aid: i64, numero: f64) -> Result<(), String> {
    enviar(&servicio, Orden::Reanudar { aid, numero })
}

#[tauri::command(async)]
pub async fn descargas_cancelar(servicio: State<'_, Descargas>, aid: i64, numero: f64) -> Result<(), String> {
    let (resp, rx) = oneshot::channel();
    enviar(&servicio, Orden::Cancelar { aid, numero, resp })?;
    esperar(rx).await
}

#[tauri::command(async)]
pub async fn descargas_borrar(
    servicio: State<'_, Descargas>,
    aid: i64,
    numeros: Option<Vec<f64>>,
) -> Result<usize, String> {
    let (resp, rx) = oneshot::channel();
    enviar(&servicio, Orden::Borrar { aid, numeros, resp })?;
    esperar(rx).await
}

#[tauri::command(async)]
pub fn descargas_resolutor_listo(servicio: State<'_, Descargas>) -> Result<(), String> {
    enviar(&servicio, Orden::ResolutorListo)
}

#[tauri::command(async)]
pub fn descargas_entregar(
    servicio: State<'_, Descargas>,
    id: u64,
    url: Option<String>,
    servidor: Option<String>,
    user_agent: Option<String>,
    error: Option<String>,
) -> Result<(), String> {
    let resultado = resolucion_entregada(url, servidor, user_agent, error);
    enviar(&servicio, Orden::Resuelto { id, resultado })
}

/// Espacio libre de la carpeta, o del primer ancestro que exista (la carpeta puede no estar creada todavía).
fn libre_en(ruta: &Path) -> Option<u64> {
    ruta.ancestors().find_map(espacio_libre)
}

async fn carpeta_ui(ruta: PathBuf) -> CarpetaUi {
    let texto = ruta.to_string_lossy().into_owned();
    let tarea = tokio::task::spawn_blocking(move || libre_en(&ruta));
    let libre = tokio::time::timeout(PLAZO_RAIZ, tarea).await.ok().and_then(Result::ok).flatten();
    CarpetaUi { ruta: texto, libre }
}

#[tauri::command(async)]
pub async fn descargas_carpeta(app: AppHandle) -> Result<CarpetaUi, String> {
    Ok(carpeta_ui(servicio::raiz_actual(&app)?).await)
}

#[tauri::command(async)]
pub async fn elegir_carpeta_descargas(
    app: AppHandle,
    servicio: State<'_, Descargas>,
) -> Result<Option<CarpetaUi>, String> {
    let dialogo = app.clone();
    let elegida = tokio::task::spawn_blocking(move || dialogo.dialog().file().blocking_pick_folder())
        .await
        .map_err(|_| "no se pudo abrir el selector de carpetas".to_string())?;
    let Some(elegida) = elegida else { return Ok(None) };
    let ruta = elegida.into_path().map_err(|_| "la carpeta elegida no es una ruta válida".to_string())?;
    let texto = ruta.to_str().ok_or("la carpeta elegida no es una ruta válida")?;
    if texto.is_empty() || !ajustes::carpeta_valida(texto) {
        return Err("la carpeta elegida no es válida".into());
    }
    let normalizada = normalizar_raiz(texto);
    servicio::con_base(&app, |c| ajustes::guardar_interna(c, ajustes::CLAVE_CARPETA_DESCARGAS, &normalizada))?;
    enviar(&servicio, Orden::CarpetaCambiada)?;
    Ok(Some(carpeta_ui(PathBuf::from(normalizada)).await))
}

#[tauri::command(async)]
pub async fn abrir_carpeta_descargas(
    app: AppHandle,
    datos: State<'_, Datos>,
    aid: Option<i64>,
) -> Result<(), String> {
    let carpeta = match aid {
        None => servicio::raiz_actual(&app)?,
        Some(aid) => {
            let fila = {
                let guardia =
                    datos.0.lock().map_err(|_| "la base de datos quedó en un estado inconsistente".to_string())?;
                match &*guardia {
                    Ok(conn) => filas::listar(conn).map_err(|e| e.to_string())?.into_iter().find(|f| f.aid == aid),
                    Err(motivo) => return Err(motivo.clone()),
                }
            };
            let fila = fila.ok_or("esa serie no tiene descargas")?;
            // Se valida como cualquier ruta de la base y se queda con la carpeta de la serie.
            let archivo = ruta_en_raiz(Path::new(&fila.raiz), &fila.carpeta, &fila.archivo)?;
            archivo.parent().map(Path::to_path_buf).ok_or("ruta de descarga no válida")?
        }
    };
    tokio::task::spawn_blocking(move || abrir_carpeta(&carpeta))
        .await
        .map_err(|_| "no se pudo abrir la carpeta".to_string())?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn falta_solo_en_completas_de_raiz_accesible() {
        assert_eq!(calcular_falta("completa", Some(true), Some(false)), Some(true));
        assert_eq!(calcular_falta("completa", Some(true), Some(true)), Some(false));
        assert_eq!(calcular_falta("completa", Some(true), None), None);
        assert_eq!(calcular_falta("pendiente", Some(true), None), Some(false));
        assert_eq!(calcular_falta("error", Some(true), Some(false)), Some(false));
    }

    #[test]
    fn falta_es_desconocida_si_la_raiz_no_responde() {
        assert_eq!(calcular_falta("completa", Some(false), Some(false)), None);
        assert_eq!(calcular_falta("completa", None, None), None);
        assert_eq!(calcular_falta("pendiente", Some(false), None), None);
    }

    #[test]
    fn entrega_con_error_manda() {
        let r = resolucion_entregada(Some("u".into()), Some("s".into()), Some("a".into()), Some("bloqueo".into()));
        assert_eq!(r, Err("bloqueo".to_string()));
    }

    #[test]
    fn entrega_completa_pasa_tal_cual() {
        let r = resolucion_entregada(Some("https://x/y".into()), Some("s".into()), Some("ua".into()), None);
        assert_eq!(r, Ok(Resolucion { url: "https://x/y".into(), servidor: "s".into(), user_agent: "ua".into() }));
    }

    #[test]
    fn entrega_incompleta_es_fuente_cambio() {
        for (u, s, a) in [(None, Some("s"), Some("a")), (Some("u"), None, Some("a")), (Some("u"), Some("s"), None)] {
            let r = resolucion_entregada(u.map(Into::into), s.map(Into::into), a.map(Into::into), None);
            assert_eq!(r, Err("fuente_cambio".to_string()));
        }
    }

    #[test]
    fn fila_ui_aplana_la_fila_y_anade_falta() {
        let fila = FilaDescarga {
            aid: 1, numero: 2.0, idioma: "SUB".into(), slug: "s".into(), titulo: "T".into(), raiz: "C:\\r".into(),
            carpeta: "T".into(), archivo: "a.mp4".into(), estado: "completa".into(), motivo: None, orden: 1,
            servidor: None, huella: None, hechos: 0, total: None, bytes: 0, creada_en: 0, completada_en: None,
        };
        let v = serde_json::to_value(FilaDescargaUi { fila, falta: Some(true) }).unwrap();
        assert_eq!(v["aid"], 1);
        assert_eq!(v["creadaEn"], 0);
        assert_eq!(v["falta"], true);
    }
}
