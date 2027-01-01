//! Comandos de Tauri: envoltorios finos sobre las funciones de `datos`. La interfaz nunca escribe
//! SQL; aquí solo se toma la conexión, se llama a la función y se traduce el error a `String`.

use super::anilist;
use super::avisos;
use super::episodios;
use super::fuente_obra;
use super::importacion;
use super::intro;
use super::partes;
use super::tmdb;
use super::copia::{self, AplicadoCopia, Modo, ResumenCopia};
use super::progreso::{self, EntradaContinuar, EntradaHistorial, Serie};
use super::{ajustes, Error, Resultado};
use super::biblioteca::{self, Biblioteca};
use super::respaldo;
use super::sync;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

/// Estado de Tauri: la conexión, o el motivo por el que no se pudo abrir (p. ej. base más nueva).
pub struct Datos(pub Mutex<Result<Connection, String>>);

pub(crate) fn ahora_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Mensaje para la pantalla. Los errores de validación y de base más nueva ya son legibles y se muestran
/// tal cual; los de SQLite y de disco llevan SQL, nombres de tablas o rutas, así que la pantalla recibe un
/// texto genérico y el detalle va al registro de la aplicación.
fn para_interfaz(e: &Error) -> String {
    match e {
        Error::Invalido(_) | Error::BaseMasNueva { .. } => e.to_string(),
        Error::Sqlite(_) => {
            log::error!("[datos] {e}");
            "No se pudo acceder a los datos locales. El detalle está en el registro (Ajustes > Datos y red).".to_string()
        }
        Error::Io(causa) => {
            log::error!("[datos] {e}");
            format!("Error de disco ({}). El detalle está en el registro (Ajustes > Datos y red).", causa.kind())
        }
    }
}

/// Toma la conexión y ejecuta `f`. Si la base no está disponible, devuelve ese mensaje.
pub(crate) fn con<T>(datos: &State<'_, Datos>, f: impl FnOnce(&Connection) -> Resultado<T>) -> Result<T, String> {
    let guardia = datos.0.lock().map_err(|_| "la base de datos quedó en un estado inconsistente".to_string())?;
    match &*guardia {
        Ok(conn) => f(conn).map_err(|e| para_interfaz(&e)),
        Err(motivo) => Err(motivo.clone()),
    }
}

/// `None` si la base funciona; si no, el mensaje para mostrar un aviso fijo en la interfaz.
#[tauri::command]
pub fn estado_datos(datos: State<'_, Datos>) -> Option<String> {
    match datos.0.lock() {
        Ok(g) => g.as_ref().err().cloned(),
        Err(_) => Some("la base de datos quedó en un estado inconsistente".to_string()),
    }
}

#[tauri::command(async)]
pub fn guardar_progreso(
    datos: State<'_, Datos>,
    aid: i64,
    slug: String,
    titulo: String,
    numero: f64,
    posicion_s: f64,
    duracion_s: f64,
) -> Result<(), String> {
    con(&datos, |c| {
        let serie = Serie { aid, slug: &slug, titulo: &titulo };
        progreso::guardar_progreso(c, ahora_ms(), &serie, numero, posicion_s, duracion_s)
    })
}

#[tauri::command(async)]
pub fn marcar_visto(
    datos: State<'_, Datos>,
    aid: i64,
    slug: String,
    titulo: String,
    numero: f64,
    siguiente: Option<f64>,
    anteriores: Option<Vec<f64>>,
) -> Result<(), String> {
    con(&datos, |c| {
        let serie = Serie { aid, slug: &slug, titulo: &titulo };
        progreso::marcar_visto(c, ahora_ms(), &serie, numero, siguiente, &anteriores.unwrap_or_default())
    })
}

#[tauri::command(async)]
pub fn episodios_vistos(datos: State<'_, Datos>, aid: i64) -> Result<Vec<f64>, String> {
    con(&datos, |c| progreso::episodios_vistos(c, aid))
}

#[tauri::command(async)]
pub fn progreso_de(datos: State<'_, Datos>, aid: i64, numero: f64) -> Result<Option<f64>, String> {
    con(&datos, |c| progreso::progreso_de(c, aid, numero))
}

/// El límite se acota a 1–50: es una lista de tarjetas, no una consulta abierta.
#[tauri::command(async)]
pub fn continuar_viendo(datos: State<'_, Datos>, limite: u32) -> Result<Vec<EntradaContinuar>, String> {
    con(&datos, |c| progreso::continuar_viendo(c, limite.clamp(1, 50)))
}

#[tauri::command(async)]
pub fn guardar_media(datos: State<'_, Datos>, media: anilist::MediaAnilist) -> Result<(), String> {
    con(&datos, |c| anilist::guardar_media(c, ahora_ms(), &media))
}

#[tauri::command(async)]
pub fn leer_media(datos: State<'_, Datos>, anilist_id: i64) -> Result<Option<anilist::MediaAnilist>, String> {
    con(&datos, |c| anilist::leer_media(c, anilist_id))
}

#[tauri::command(async)]
pub fn fijar_vinculo(
    datos: State<'_, Datos>,
    aid: i64,
    slug: String,
    titulo: String,
    anilist_id: Option<i64>,
    confianza: f64,
    origen: String,
) -> Result<bool, String> {
    con(&datos, |c| {
        let serie = Serie { aid, slug: &slug, titulo: &titulo };
        anilist::fijar_vinculo(c, ahora_ms(), &serie, anilist_id, confianza, &origen)
    })
}

#[tauri::command(async)]
pub fn vinculo_con_media(datos: State<'_, Datos>, aid: i64) -> Result<Option<anilist::VinculoConMedia>, String> {
    con(&datos, |c| anilist::vinculo_con_media(c, aid))
}

#[tauri::command(async)]
pub fn vinculos_auto(datos: State<'_, Datos>) -> Result<Vec<anilist::VinculoAuto>, String> {
    con(&datos, anilist::vinculos_auto)
}

#[tauri::command(async)]
pub fn vinculos_firmes(datos: State<'_, Datos>) -> Result<Vec<anilist::VinculoAuto>, String> {
    con(&datos, anilist::vinculos_firmes)
}

/// Guarda qué episodios de la página son de cada obra (vacío = una sola obra). Devuelve si cambió.
#[tauri::command(async)]
pub fn guardar_partes(datos: State<'_, Datos>, aid: i64, primera: i64, partes: Vec<partes::Parte>) -> Result<bool, String> {
    con(&datos, |c| partes::guardar(c, aid, primera, &partes))
}

/// De las obras de la lista de AniList, las que hay que buscar en animeav1.
#[tauri::command(async)]
pub fn importacion_pendientes(datos: State<'_, Datos>, ids: Vec<i64>) -> Result<Vec<i64>, String> {
    con(&datos, |c| importacion::pendientes(c, ahora_ms(), &ids))
}

#[tauri::command(async)]
pub fn importacion_descartar(datos: State<'_, Datos>, anilist_id: i64, titulo: String, motivo: String) -> Result<(), String> {
    con(&datos, |c| importacion::descartar(c, ahora_ms(), anilist_id, &titulo, &motivo))
}

/// Las obras de la lista de AniList que no se pudieron añadir.
#[tauri::command(async)]
pub fn importacion_no_anadidas(datos: State<'_, Datos>) -> Result<Vec<importacion::NoAnadida>, String> {
    con(&datos, importacion::no_anadidas)
}

#[tauri::command(async)]
pub fn importar_serie(
    datos: State<'_, Datos>,
    importacion: importacion::Importacion,
) -> Result<importacion::ResultadoImportar, String> {
    con(&datos, |c| importacion::importar(c, ahora_ms(), &importacion))
}

/// El límite se acota a 1–100.
#[tauri::command(async)]
pub fn pendientes_emparejar(datos: State<'_, Datos>, limite: u32) -> Result<Vec<anilist::PendienteEmparejar>, String> {
    con(&datos, |c| anilist::pendientes_emparejar(c, ahora_ms(), limite.clamp(1, 100)))
}

/// Devuelve cuántos vínculos `ninguno` quedaron pendientes de reintento.
#[tauri::command(async)]
pub fn reintentar_ningunos(datos: State<'_, Datos>) -> Result<usize, String> {
    con(&datos, anilist::reintentar_ningunos)
}

#[tauri::command(async)]
pub fn guardar_emision(
    datos: State<'_, Datos>,
    desde: i64,
    hasta: i64,
    medias: Vec<anilist::MediaAnilist>,
    items: Vec<anilist::ItemEmision>,
) -> Result<(), String> {
    con(&datos, |c| anilist::guardar_emision(c, ahora_ms(), desde, hasta, &medias, &items))
}

#[tauri::command(async)]
pub fn emision_entre(datos: State<'_, Datos>, desde: i64, hasta: i64) -> Result<Vec<anilist::EntradaEmision>, String> {
    con(&datos, |c| anilist::emision_entre(c, desde, hasta))
}

#[tauri::command(async)]
pub fn resumenes_vinculados(datos: State<'_, Datos>) -> Result<Vec<anilist::ResumenSerie>, String> {
    con(&datos, anilist::resumenes_vinculados)
}

/// Dónde se abre en animeav1 una obra de AniList, si ya se comprobó.
#[tauri::command(async)]
pub fn fuente_obra_leer(datos: State<'_, Datos>, anilist_id: i64) -> Result<Option<fuente_obra::FilaFuenteObra>, String> {
    con(&datos, |c| fuente_obra::leer(c, anilist_id))
}

/// Anota dónde está una obra de AniList (`serie = None`: animeav1 no la tiene).
#[tauri::command(async)]
pub fn fuente_obra_guardar(
    datos: State<'_, Datos>,
    anilist_id: i64,
    serie: Option<fuente_obra::SerieFuente>,
) -> Result<(), String> {
    con(&datos, |c| fuente_obra::guardar(c, ahora_ms(), anilist_id, serie.as_ref()))
}

/// El límite se acota a 1–100: el historial puede tener miles de filas y se pide por páginas.
#[tauri::command(async)]
pub fn listar_historial(
    datos: State<'_, Datos>,
    limite: u32,
    desplazamiento: u32,
) -> Result<Vec<EntradaHistorial>, String> {
    con(&datos, |c| progreso::listar_historial(c, limite.clamp(1, 100), desplazamiento))
}

#[tauri::command(async)]
pub fn descartar_progreso(datos: State<'_, Datos>, aid: i64) -> Result<(), String> {
    con(&datos, |c| progreso::descartar_progreso(c, aid))
}

#[tauri::command(async)]
pub fn progreso_de_serie(datos: State<'_, Datos>, aid: i64) -> Result<Vec<progreso::ProgresoEpisodio>, String> {
    con(&datos, |c| progreso::progreso_de_serie(c, aid))
}

#[tauri::command(async)]
pub fn desmarcar_visto(datos: State<'_, Datos>, aid: i64, numero: f64) -> Result<(), String> {
    con(&datos, |c| progreso::desmarcar_visto(c, aid, numero))
}

#[tauri::command(async)]
pub fn leer_ajuste(datos: State<'_, Datos>, clave: String) -> Result<Option<String>, String> {
    con(&datos, |c| ajustes::leer(c, &clave))
}

#[tauri::command(async)]
pub fn guardar_ajuste(datos: State<'_, Datos>, clave: String, valor: String) -> Result<(), String> {
    con(&datos, |c| ajustes::guardar(c, &clave, &valor))
}

#[tauri::command(async)]
pub fn estado_serie(datos: State<'_, Datos>, aid: i64) -> Result<Option<u8>, String> {
    con(&datos, |c| biblioteca::estado_serie(c, aid))
}

/// `estado`: 0 deja de seguir la serie; 1 Viendo, 2 Considerando, 3 Completado, 4 Dropeado, 5 Pausado.
#[tauri::command(async)]
pub fn fijar_estado(
    datos: State<'_, Datos>,
    aid: i64,
    slug: String,
    titulo: String,
    estado: u8,
) -> Result<(), String> {
    con(&datos, |c| biblioteca::fijar_estado(c, &Serie { aid, slug: &slug, titulo: &titulo }, estado))
}

#[tauri::command(async)]
pub fn es_favorito(datos: State<'_, Datos>, aid: i64) -> Result<bool, String> {
    con(&datos, |c| biblioteca::es_favorito(c, aid))
}

/// Devuelve si la serie queda marcada como favorita.
#[tauri::command(async)]
pub fn alternar_favorito(datos: State<'_, Datos>, aid: i64, slug: String, titulo: String) -> Result<bool, String> {
    con(&datos, |c| biblioteca::alternar_favorito(c, &Serie { aid, slug: &slug, titulo: &titulo }))
}

#[tauri::command(async)]
pub fn listar_biblioteca(datos: State<'_, Datos>) -> Result<Biblioteca, String> {
    con(&datos, biblioteca::listar_biblioteca)
}

/// Lee y valida la carpeta de la copia de Ukiku sin escribir nada. La interfaz solo manda la ruta
/// de la carpeta del diálogo; los archivos se leen antes de tomar la base.
#[tauri::command(async)]
pub fn previsualizar_copia(datos: State<'_, Datos>, carpeta: String) -> Result<ResumenCopia, String> {
    let leida = copia::leer_carpeta(Path::new(&carpeta)).map_err(|e| para_interfaz(&e))?;
    con(&datos, |c| copia::previsualizar(c, &leida))
}

/// Importa la carpeta de la copia de Ukiku. `modo` es "mezclar" o "reemplazar".
#[tauri::command(async)]
pub fn importar_copia(datos: State<'_, Datos>, carpeta: String, modo: String) -> Result<AplicadoCopia, String> {
    let modo = Modo::desde_texto(&modo).map_err(|e| para_interfaz(&e))?;
    let leida = copia::leer_carpeta(Path::new(&carpeta)).map_err(|e| para_interfaz(&e))?;
    con(&datos, |c| copia::aplicar(c, &leida, modo))
}

/// Con `aid` solo esa serie; sin él, todas las vinculadas con firmeza.
#[tauri::command(async)]
pub fn series_para_sync(datos: State<'_, Datos>, aid: Option<i64>) -> Result<Vec<sync::SerieLocalSync>, String> {
    con(&datos, |c| sync::series_para_sync(c, aid))
}

/// Devuelve cuántas bajadas se aplicaron; todo o nada.
#[tauri::command(async)]
pub fn aplicar_bajadas(datos: State<'_, Datos>, bajadas: Vec<sync::Bajada>) -> Result<u32, String> {
    con(&datos, |c| sync::aplicar_bajadas(c, ahora_ms(), &bajadas))
}

/// Series en Viendo (y, si se pide, favoritas) con vínculo firme y obra en emisión, para mirar si salió un episodio nuevo.
#[tauri::command(async)]
pub fn avisos_candidatas(datos: State<'_, Datos>, incluir_favoritas: bool) -> Result<Vec<avisos::Candidata>, String> {
    con(&datos, |c| avisos::candidatas(c, incluir_favoritas))
}

/// Anota hasta qué episodio se avisó de cada serie; todo o nada.
#[tauri::command(async)]
pub fn avisos_guardar(datos: State<'_, Datos>, items: Vec<avisos::Avisado>) -> Result<(), String> {
    con(&datos, |c| avisos::guardar_avisados(c, ahora_ms(), &items))
}

/// Lo que se guardó de TMDB para una obra de AniList, o `None` si nunca se consultó.
#[tauri::command(async)]
pub fn tmdb_leer(datos: State<'_, Datos>, anilist_id: i64) -> Result<Option<tmdb::FilaTmdb>, String> {
    con(&datos, |c| tmdb::leer(c, anilist_id))
}

/// Guarda el resultado de una búsqueda en TMDB (también el de «no encontrada»).
#[tauri::command(async)]
pub fn tmdb_guardar(datos: State<'_, Datos>, fila: tmdb::FilaTmdb) -> Result<(), String> {
    con(&datos, |c| tmdb::guardar(c, &fila))
}

/// La última lista de episodios guardada de una serie (o `None` si nunca se pidió).
#[tauri::command(async)]
pub fn episodios_leer(datos: State<'_, Datos>, slug: String) -> Result<Option<episodios::FilaEpisodios>, String> {
    con(&datos, |c| episodios::leer(c, &slug))
}

/// Guarda la lista de episodios de una serie (la `Ficha` como JSON), tras acotarla.
#[tauri::command(async)]
pub fn episodios_guardar(datos: State<'_, Datos>, slug: String, datos_json: String) -> Result<(), String> {
    con(&datos, |c| episodios::guardar(c, &slug, &datos_json, ahora_ms()))
}

/// Lo guardado del intro de un episodio (o `None` si no hay nada vigente).
#[tauri::command(async)]
pub fn intro_leer(datos: State<'_, Datos>, mal_id: i64, episodio: i64, duracion_s: i64) -> Result<Option<intro::FilaIntro>, String> {
    con(&datos, |c| intro::leer(c, mal_id, episodio, duracion_s, ahora_ms()))
}

/// Guarda el resultado de una consulta a AniSkip (también el de «no hay»), tras revalidarlo.
#[tauri::command(async)]
pub fn intro_guardar(datos: State<'_, Datos>, fila: intro::FilaIntro) -> Result<(), String> {
    con(&datos, |c| intro::guardar(c, &fila, ahora_ms()))
}

#[tauri::command(async)]
pub fn guardar_cuenta(datos: State<'_, Datos>, usuario_id: i64, nombre: String) -> Result<(), String> {
    con(&datos, |c| sync::guardar_cuenta(c, usuario_id, &nombre))
}

#[tauri::command(async)]
pub fn leer_cuenta(datos: State<'_, Datos>) -> Result<Option<sync::Cuenta>, String> {
    con(&datos, sync::leer_cuenta)
}

#[tauri::command(async)]
pub fn borrar_cuenta(datos: State<'_, Datos>) -> Result<(), String> {
    con(&datos, sync::borrar_cuenta)
}

#[tauri::command(async)]
pub fn marcar_sincronizada(datos: State<'_, Datos>) -> Result<(), String> {
    con(&datos, |c| sync::marcar_sincronizada(c, ahora_ms()))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use super::super::Error;

    #[test]
    fn los_errores_de_validacion_y_de_base_nueva_se_muestran_tal_cual() {
        assert_eq!(para_interfaz(&Error::Invalido("estado inválido: 9".into())), "estado inválido: 9");
        let nueva = Error::BaseMasNueva { encontrada: 9, conocida: 5 };
        assert_eq!(para_interfaz(&nueva), nueva.to_string());
    }

    #[test]
    fn la_carpeta_de_respaldos_de_otro_sistema_no_se_usa() {
        let (propia, ajena) = if cfg!(windows) { (r"D:\Copias", "/home/ana/Copias") } else { ("/home/ana/Copias", r"D:\Copias") };
        let conn = super::super::abrir_en_memoria().unwrap();
        let defecto = Path::new("copias");
        assert_eq!(carpeta_de_respaldos(&conn, defecto).unwrap(), defecto);
        for (guardada, esperada) in [(propia, Path::new(propia)), (ajena, defecto), ("", defecto)] {
            conn.execute("INSERT OR REPLACE INTO ajustes (clave, valor) VALUES ('carpeta_respaldos', ?1)", [guardada]).unwrap();
            assert_eq!(carpeta_de_respaldos(&conn, defecto).unwrap(), esperada, "{guardada:?}");
        }
    }

    #[test]
    fn esperar_a_la_cola_no_le_quita_el_hilo_en_el_que_contesta() {
        use std::time::Duration;
        use tauri::async_runtime::{block_on, spawn};
        let (tx_orden, mut rx_orden) = tokio::sync::mpsc::unbounded_channel::<tokio::sync::oneshot::Sender<()>>();
        spawn(async move {
            while let Some(resp) = rx_orden.recv().await {
                let _ = resp.send(());
            }
        });
        let contesto = block_on(spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let (tx, rx) = tokio::sync::oneshot::channel();
            tx_orden.send(tx).unwrap();
            esperar_parada(rx, Duration::from_secs(2)).await
        }));
        assert!(contesto.unwrap(), "la cola no pudo contestar mientras se la esperaba");
    }

    #[test]
    fn un_error_de_sqlite_no_deja_pasar_el_sql_ni_los_nombres_de_tablas() {
        let conn = Connection::open_in_memory().unwrap();
        let crudo = conn.execute("SELECT secreto FROM tabla_que_no_existe", []).unwrap_err();
        let texto = para_interfaz(&Error::Sqlite(crudo));
        assert!(!texto.contains("tabla_que_no_existe") && !texto.contains("SELECT"), "{texto}");
        assert!(texto.contains("datos locales"), "{texto}");
    }

    #[test]
    fn un_error_de_disco_dice_el_tipo_pero_no_la_ruta() {
        let crudo = std::io::Error::new(std::io::ErrorKind::PermissionDenied, r"C:\Users\alguien\privado\mado.db");
        let texto = para_interfaz(&Error::Io(crudo));
        assert!(!texto.contains("alguien") && !texto.contains("mado.db"), "{texto}");
        assert!(texto.contains("disco"), "{texto}");
    }
}

/// Carpeta de datos locales de la app, donde viven la base y los respaldos.
pub(crate) fn carpeta_de_datos(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_local_data_dir().map_err(|e| {
        log::error!("[datos] {e}");
        "No se encontró la carpeta de datos de la app.".to_string()
    })
}

/// Exporta la base al archivo elegido por el usuario (ruta absoluta terminada en `.db`).
#[tauri::command(async)]
pub fn exportar_copia(app: AppHandle, datos: State<'_, Datos>, ruta: String) -> Result<(), String> {
    let base = carpeta_de_datos(&app)?.join(super::NOMBRE_BASE);
    con(&datos, |c| respaldo::exportar(c, Path::new(&ruta), &base))
}

/// Carpeta de los respaldos automáticos: la que eligió el usuario o, si no hay, `copias` junto a la base. La elegida puede
/// venir de una copia hecha en otro sistema: `D:\Copias` no es una ruta absoluta en Linux, ni `/home/ana` en Windows. En
/// Android siempre es la de por defecto: no se elige, y `/home/ana` sí sería absoluta.
fn carpeta_de_respaldos(conn: &Connection, por_defecto: &Path) -> Resultado<PathBuf> {
    Ok(match ajustes::leer(conn, "carpeta_respaldos")? {
        Some(ruta) if cfg!(desktop) && Path::new(&ruta).is_absolute() => PathBuf::from(ruta),
        _ => por_defecto.to_path_buf(),
    })
}

/// Crea el respaldo automático del día `etiqueta` (`AAAA-MM-DD`) y poda los antiguos. Devuelve la ruta del archivo.
#[tauri::command(async)]
pub fn crear_respaldo(app: AppHandle, datos: State<'_, Datos>, etiqueta: String) -> Result<String, String> {
    let por_defecto = carpeta_de_datos(&app)?.join("copias");
    con(&datos, |c| {
        let carpeta = carpeta_de_respaldos(c, &por_defecto)?;
        respaldo::crear_respaldo(c, &carpeta, &etiqueta)
    })
    .map(|p| p.to_string_lossy().into_owned())
}

/// Carpeta donde se guardan los respaldos automáticos (la elegida o la de por defecto).
#[tauri::command(async)]
pub fn carpeta_respaldos(app: AppHandle, datos: State<'_, Datos>) -> Result<String, String> {
    let por_defecto = carpeta_de_datos(&app)?.join("copias");
    con(&datos, |c| carpeta_de_respaldos(c, &por_defecto)).map(|p| p.to_string_lossy().into_owned())
}

/// Sustituye todos los datos por los de la copia `ruta`. Antes guarda los actuales en `antes-de-restaurar.db`
/// (carpeta `copias` junto a la base). Devuelve la ruta de esa copia previa.
#[tauri::command]
pub async fn restaurar_copia(app: AppHandle, datos: State<'_, Datos>, ruta: String) -> Result<String, String> {
    use crate::descargas::{avisar, servicio::Orden};
    let dir = carpeta_de_datos(&app)?;
    // El servicio suelta la base y la cola mientras dura la restauración.
    // Se espera (con plazo) a que la tarea activa pare y suelte la fila antes de tomar el cerrojo de la base.
    let (tx, rx) = tokio::sync::oneshot::channel();
    avisar(&app, Orden::Restaurando { activo: true, resp: Some(tx) });
    if !esperar_parada(rx, std::time::Duration::from_secs(10)).await {
        log::warn!("[datos] la cola no confirmó su parada a tiempo; se restaura igualmente");
    }
    let resultado = restaurar_y_conservar_locales(&datos, &ruta, &dir);
    avisar(&app, Orden::Restaurando { activo: false, resp: None });
    match resultado {
        Ok(previa) => {
            avisar(&app, Orden::CarpetaCambiada);
            Ok(previa)
        }
        Err(FalloRestaurar::Restaurar(m)) => Err(m),
        Err(FalloRestaurar::Locales(m)) => {
            // La base quedó con la carpeta y la pausa de la copia: la cola se detiene (y queda pausada) en vez de
            // bajar a una carpeta que no eligió esta máquina. No se avisa de cambio de carpeta.
            avisar(&app, Orden::PausarTodo(true));
            Err(m)
        }
    }
}

/// Espera a que la cola confirme que paró. `false` si se agota el plazo; si el servicio ya no existe, no hay que esperar.
/// Con `await` y no parando el hilo: el servicio puede estar en la cola de este mismo hilo, y entonces nunca contestaría.
async fn esperar_parada(rx: tokio::sync::oneshot::Receiver<()>, plazo: std::time::Duration) -> bool {
    tokio::time::timeout(plazo, rx).await.is_ok()
}

enum FalloRestaurar {
    /// No se restauró (o se deshizo): los datos siguen como estaban.
    Restaurar(String),
    /// Se restauró, pero no se pudo devolver la carpeta y la pausa de esta máquina.
    Locales(String),
}

/// La carpeta de descargas y la pausa de la cola son de esta máquina: la copia no las trae ni las pisa. Se leen de la
/// base actual antes de restaurar y se devuelven después (las que no estaban, se quitan).
fn restaurar_y_conservar_locales(datos: &State<'_, Datos>, ruta: &str, dir: &Path) -> Result<String, FalloRestaurar> {
    let mut guardia = datos
        .0
        .lock()
        .map_err(|_| FalloRestaurar::Restaurar("la base de datos quedó en un estado inconsistente".to_string()))?;
    let conn = match guardia.as_mut() {
        Ok(conn) => conn,
        Err(motivo) => return Err(FalloRestaurar::Restaurar(motivo.clone())),
    };
    let locales = ajustes::leer_locales(conn).map_err(|e| FalloRestaurar::Restaurar(para_interfaz(&e)))?;
    let previa = respaldo::restaurar(conn, Path::new(ruta), &dir.join(super::NOMBRE_BASE), &dir.join("copias"))
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| FalloRestaurar::Restaurar(para_interfaz(&e)))?;
    if let Err(e) = ajustes::reaplicar_locales(conn, &locales) {
        log::error!("[datos] no se pudo conservar la carpeta y la pausa de descargas tras restaurar: {e}");
        return Err(FalloRestaurar::Locales(
            "Copia restaurada, pero no se pudo conservar la carpeta de descargas; revisa Ajustes.".to_string(),
        ));
    }
    Ok(previa)
}

/// Borra la caché de logos y fondos de TMDB. Devuelve cuántas obras había guardadas.
#[tauri::command(async)]
pub fn limpiar_cache_tmdb(datos: State<'_, Datos>) -> Result<usize, String> {
    con(&datos, tmdb::limpiar)
}
