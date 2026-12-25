//! El dueño único de la cola: una tarea con canal de órdenes que decide qué se baja, cuándo y qué pasa con cada fila.
//!
//! - El bucle (`bucle`) es el único que cambia el estado de la cola, lanza la tarea del episodio y la para. Cancelar o
//!   borrar la descarga activa se resuelve aquí: se avisa a la tarea, se espera a que termine (suelta el archivo) y
//!   solo entonces se borra.
//! - La tarea del episodio (`bajar_episodio`) pide la URL a la ventana, baja y anota lo escrito. Los reintentos los
//!   decide `politica`; lo que hay que hacer con la fila al terminar lo aplica el bucle (`tras_episodio`).
//! - Ningún `MutexGuard` de la base cruza un `.await`: se toma, se hace el SQL y se suelta (`con_base`).

use super::Idioma;
use super::destino::{DestinoReal, Servidor, validar_resuelta};
use super::disco::{MIN_LIBRE, espacio_libre, raiz_accesible};
use super::m3u8::huella;
use super::motor::{Control, Motor, terminar};
use super::nombres::{elegir_carpeta, nombre_archivo, ruta_en_raiz, ruta_parcial};
use super::politica::{Accion, Fallo, Motivo, Reanudar, reanudar, tras_fallo, tras_sonda};
use super::sonda::Sonda;
use crate::datos::comandos::Datos;
use crate::datos::descargas::{self as filas, FilaDescarga, NuevaDescarga};
use crate::datos::{Resultado, ajustes};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, Url};
use tauri_plugin_http::reqwest;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

const EVENTO_ESTADO: &str = "descargas://estado";
const EVENTO_RESOLVER: &str = "descargas://resolver";
const EVENTO_TERMINADAS: &str = "descargas://terminadas";

/// Lo que tiene la ventana para resolver un episodio (la prueba A del SPEC: en la bandeja no se frena).
const PLAZO_RESOLUCION: Duration = Duration::from_secs(120);
/// Tope para saber si una raíz responde (un NAS apagado puede colgar la llamada).
const PLAZO_RAIZ: Duration = Duration::from_secs(5);
/// Tope para borrar archivos de una raíz que respondió pero puede dejar de hacerlo.
const PLAZO_BORRAR: Duration = Duration::from_secs(5);
const SIN_CARPETA: &str = "No se encuentra la carpeta";
const ENTRE_EPISODIOS: Duration = Duration::from_secs(5);
const CADA_PROGRESO: Duration = Duration::from_millis(500);
/// Cuánto se deja al motor para parar por su cuenta (anota lo escrito) antes de soltar su futuro.
const GRACIA_PARADA: Duration = Duration::from_secs(3);

// ---------------------------------------------------------------------------------------------------------------
// Interfaz pública
// ---------------------------------------------------------------------------------------------------------------

pub enum Orden {
    /// Encola en la raíz actual; responde cuántos entraron. Por número (ver `al_encolar`):
    /// - sin fila → entra;
    /// - fila de la otra versión → `Err("otro_idioma")` sin cambiar nada si `reemplazar` es `false`; con `true`, se
    ///   quitan antes esa fila y sus archivos (si es la activa, por el camino de `Cancelar`);
    /// - fila de la misma versión `completa` → con `reemplazar` y su `.mp4` ausente («Volver a descargar»), se quita y
    ///   entra de nuevo; si el `.mp4` está (o no se puede saber), se salta;
    /// - fila de la misma versión sin completar → se salta (ya está en la cola).
    ///
    /// Los saltados no cuentan. Si la serie aún no tiene carpeta en la raíz y la raíz no responde, `Err("sin_carpeta")`
    /// sin encolar nada (la carpeta se elige mirando el disco y queda fija).
    Encolar {
        aid: i64,
        numeros: Vec<f64>,
        idioma: Idioma,
        slug: String,
        titulo: String,
        reemplazar: bool,
        resp: oneshot::Sender<Result<usize, String>>,
    },
    PausarTodo(bool),
    Pausar { aid: i64, numero: f64 },
    Reanudar { aid: i64, numero: f64 },
    Cancelar { aid: i64, numero: f64, resp: oneshot::Sender<Result<(), String>> },
    /// `numeros: None` = toda la serie.
    Borrar { aid: i64, numeros: Option<Vec<f64>>, resp: oneshot::Sender<Result<usize, String>> },
    Streaming(bool),
    ResolutorListo,
    /// `Err(motivo)` en snake_case, ya clasificado por la ventana.
    Resuelto { id: u64, resultado: Result<Resolucion, String> },
    /// `resp` se contesta cuando la tarea activa ya paró y la fila quedó suelta (solo al empezar a restaurar).
    Restaurando { activo: bool, resp: Option<oneshot::Sender<()>> },
    CarpetaCambiada,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolucion {
    pub url: String,
    pub servidor: String,
    pub user_agent: String,
}

/// Estado de Tauri: el extremo del canal de órdenes.
#[derive(Clone)]
pub struct Descargas(pub mpsc::UnboundedSender<Orden>);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activa {
    pub aid: i64,
    pub numero: f64,
    pub hechos: usize,
    pub total: Option<usize>,
    pub bytes: u64,
    /// Bytes por segundo.
    pub velocidad: u64,
}

/// Payload de `descargas://estado`. `cambio` solo avanza cuando cambia algo de la cola (la pantalla relee la lista al
/// verlo cambiar); el progreso de la activa se emite con el mismo `cambio`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoCola {
    pub activa: Option<Activa>,
    pub pausada: bool,
    pub motivo_cola: Option<Motivo>,
    /// La cola espera porque se está viendo algo en streaming.
    pub streaming: bool,
    pub cambio: u64,
}

/// Payload de `descargas://resolver`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeticionResolver {
    pub id: u64,
    pub aid: i64,
    pub numero: f64,
    pub idioma: &'static str,
    pub slug: String,
    pub preferido: Option<String>,
}

pub fn arrancar(app: AppHandle) -> Descargas {
    let (tx, rx) = mpsc::unbounded_channel();
    let pausada = con_base(&app, |c| {
        filas::reanudar_al_arrancar(c)?;
        ajustes::leer(c, ajustes::CLAVE_DESCARGAS_PAUSADAS)
    })
    .unwrap_or_else(|e| {
        log::error!("[descargas] no se pudo preparar la cola: {e}");
        None
    })
    .as_deref()
        == Some("1");
    let (tx_pedidos, rx_pedidos) = mpsc::unbounded_channel();
    let comun = Arc::new(Comun {
        app,
        pantalla: Mutex::new(EstadoCola::default()),
        sonda: Sonda::nueva(),
        cliente: reqwest::Client::new(),
    });
    let servicio = Servicio {
        comun,
        tx_pedidos,
        pausada_global: pausada,
        streaming: false,
        restaurando: false,
        resolutor_listo: false,
        motivo_cola: None,
        revisar_en: None,
        pendiente: None,
        siguiente_id: 1,
        completadas_en_racha: 0,
        en_curso: None,
        descanso_hasta: None,
    };
    tauri::async_runtime::spawn(bucle(servicio, rx, rx_pedidos));
    Descargas(tx)
}

/// La raíz para lo que se encole ahora: el ajuste `descargas_carpeta` (revalidado) o `Vídeos\Mado`. Siempre
/// normalizada (ver `normalizar_raiz`), porque ese texto se guarda en cada fila y se compara en las consultas.
pub fn raiz_actual(app: &AppHandle) -> Result<PathBuf, String> {
    let ajuste = con_base(app, |c| ajustes::leer(c, ajustes::CLAVE_CARPETA_DESCARGAS)).unwrap_or_else(|e| {
        log::warn!("[descargas] no se pudo leer la carpeta de descargas: {e}");
        None
    });
    if let Some(valor) = ajuste.filter(|v| !v.is_empty()) {
        match raiz_de_ajuste(&valor) {
            Some(r) => return Ok(PathBuf::from(r)),
            None => log::warn!("[descargas] la carpeta de descargas guardada no es válida; se usa la de por defecto"),
        }
    }
    let defecto = app.path().video_dir().map_err(|e| e.to_string())?.join("Mado");
    let texto = defecto.to_str().ok_or("la carpeta de vídeos no es una ruta válida")?;
    Ok(PathBuf::from(normalizar_raiz(texto)))
}

// ---------------------------------------------------------------------------------------------------------------
// Piezas puras
// ---------------------------------------------------------------------------------------------------------------

/// Mismo texto para la misma carpeta: `/` pasa a `\` y sin separador final, salvo la raíz de una unidad (`C:\`).
/// Las rutas literales (`\\?\…`) no cambian sus `/`, que ahí son parte del nombre.
pub(crate) fn normalizar_raiz(texto: &str) -> String {
    let mut s = if texto.starts_with(r"\\?\") { texto.to_string() } else { texto.replace('/', "\\") };
    while s.ends_with('\\') && !es_raiz_de_unidad(&s) {
        s.pop();
    }
    s
}

fn es_raiz_de_unidad(s: &str) -> bool {
    let b = s.strip_prefix(r"\\?\").unwrap_or(s).as_bytes();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// El valor del ajuste, revalidado al leerlo (absoluta, sin controles, ≤ 1024) y normalizado. `None` si no sirve.
pub(crate) fn raiz_de_ajuste(valor: &str) -> Option<String> {
    if valor.is_empty() || !ajustes::carpeta_valida(valor) {
        return None;
    }
    let n = normalizar_raiz(valor);
    Path::new(&n).is_absolute().then_some(n)
}

pub(crate) fn carpeta_nueva(titulo: &str, ajenas: &[String], existe_en_disco: impl Fn(&str) -> bool) -> String {
    elegir_carpeta(titulo, |c| ajenas.iter().any(|a| a.eq_ignore_ascii_case(c)) || existe_en_disco(c))
}

pub(crate) fn accion_de_resolucion(motivo: &str) -> Accion {
    match motivo {
        "bloqueo" => Accion::PausarCola(Motivo::Bloqueo),
        "sin_red" => Accion::PausarCola(Motivo::SinRed),
        "sin_servidor" => Accion::ErrorEpisodio(Motivo::SinServidor),
        "servidor" => Accion::ErrorEpisodio(Motivo::Servidor),
        _ => Accion::ErrorEpisodio(Motivo::FuenteCambio),
    }
}

/// Qué hacer con un número al encolar, según la fila que ya tenga.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlEncolar {
    Insertar,
    /// Ya está (en la cola o completo con su archivo): no se toca y no cuenta como encolado.
    Saltar,
    /// Se borran la fila y sus archivos (por el camino de `Cancelar`) y se encola de nuevo.
    Reemplazar,
    /// Hay fila de la otra versión y no se pidió reemplazar: la ventana pregunta.
    OtroIdioma,
}

/// `existente = (idioma, estado, el .mp4 final existe)`. Si no se sabe si existe, quien llama pasa `true` (no se borra
/// lo que podría estar).
pub(crate) fn al_encolar(existente: Option<(&str, &str, bool)>, idioma: &str, reemplazar: bool) -> AlEncolar {
    match existente {
        None => AlEncolar::Insertar,
        Some((otro, _, _)) if otro != idioma => {
            if reemplazar { AlEncolar::Reemplazar } else { AlEncolar::OtroIdioma }
        }
        // La misma versión completa solo se vuelve a bajar si falta su archivo («Volver a descargar»).
        Some((_, "completa", false)) if reemplazar => AlEncolar::Reemplazar,
        Some(_) => AlEncolar::Saltar,
    }
}

/// Lo que se sabe de una raíz para tocar archivos en ella.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EstadoRaiz {
    Accesible,
    /// No existe, pero su carpeta madre responde: no hay nada dentro (y se creará al bajar).
    SinCrear,
    /// Ni ella ni su madre existen, y lo dicen enseguida (unidad desconectada para siempre, raíz de otro equipo).
    Desaparecida,
    /// No contestó a tiempo (NAS lento o caído): puede volver.
    SinRespuesta,
}

impl EstadoRaiz {
    /// No se puede escribir ni elegir carpeta en ella.
    fn inalcanzable(self) -> bool {
        matches!(self, EstadoRaiz::Desaparecida | EstadoRaiz::SinRespuesta)
    }
}

/// A partir de `raiz_accesible` de la raíz y, si respondió que no existe, de su carpeta madre (`None` = no respondió a
/// tiempo; una raíz sin madre que no existe se pasa como madre `Some(false)`).
pub(crate) fn estado_de_raiz(raiz: Option<bool>, madre: Option<bool>) -> EstadoRaiz {
    match (raiz, madre) {
        (Some(true), _) => EstadoRaiz::Accesible,
        (Some(false), Some(true)) => EstadoRaiz::SinCrear,
        (Some(false), Some(false)) => EstadoRaiz::Desaparecida,
        _ => EstadoRaiz::SinRespuesta,
    }
}

/// Qué hace con los archivos quitar un episodio (cancelar, borrar o reemplazar, siempre a petición de quien usa la app).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlQuitar {
    /// Borrar `.part` (y el `.mp4` si está completa) y después la fila.
    BorrarArchivos,
    /// No hay nada alcanzable que borrar: solo la fila (si no, una fila de una unidad que ya no existe atascaría la
    /// cola para siempre).
    SoloFila,
    /// No contestó a tiempo: la fila se queda (borrarla dejaría sus archivos huérfanos si el NAS vuelve).
    Fallar,
}

pub(crate) fn al_quitar(raiz: EstadoRaiz) -> AlQuitar {
    match raiz {
        EstadoRaiz::Accesible => AlQuitar::BorrarArchivos,
        EstadoRaiz::SinCrear | EstadoRaiz::Desaparecida => AlQuitar::SoloFila,
        EstadoRaiz::SinRespuesta => AlQuitar::Fallar,
    }
}

/// Cada cuánto se mira si la causa de una pausa automática de la cola ya pasó (§7 del SPEC).
pub(crate) fn periodo_revision(m: Motivo) -> Duration {
    match m {
        Motivo::SinRed | Motivo::SinCarpeta => Duration::from_secs(60),
        _ => Duration::from_secs(5 * 60),
    }
}

/// Por qué el bucle paró la tarea del episodio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Causa {
    /// Pausar todo, streaming o restaurar: la fila vuelve a `pendiente`.
    PausaCola,
    /// Pausar ese episodio: la fila queda `pausada`.
    PausaEpisodio,
    /// Cancelar, borrar o reemplazar: quien lo pidió borra archivos y fila cuando la tarea ya terminó.
    Quitar,
}

/// Cómo terminó la tarea del episodio. `Accion` es siempre definitiva (`ErrorEpisodio`, `PausarCola` o `Parar`): los
/// reintentos y la sonda se resuelven dentro de la tarea.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Fin {
    Completa,
    Accion(Accion),
}

/// Qué hace el bucle con la fila cuando la tarea termina.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrasEpisodio {
    /// La tarea ya renombró y marcó `completa`: solo se cuenta.
    Completa,
    Error(Motivo),
    Pendiente,
    Pausada,
    /// Fila a `pendiente` y la cola entera en pausa automática con ese motivo.
    PausarCola(Motivo),
    /// No se toca: quien paró la tarea para quitar el episodio borra archivos y fila.
    Quitar,
}

pub(crate) fn tras_episodio(fin: &Fin, causa: Option<Causa>) -> TrasEpisodio {
    match (fin, causa) {
        (_, Some(Causa::Quitar)) => TrasEpisodio::Quitar,
        (Fin::Completa, _) => TrasEpisodio::Completa,
        (Fin::Accion(Accion::ErrorEpisodio(m)), _) => TrasEpisodio::Error(*m),
        // Lo pidió quien usa la app: manda sobre una pausa automática de la cola que llegase a la vez.
        (_, Some(Causa::PausaEpisodio)) => TrasEpisodio::Pausada,
        (Fin::Accion(Accion::PausarCola(m)), _) => TrasEpisodio::PausarCola(*m),
        // `Parar` por la pausa de la cola (o una acción que no debería llegar hasta aquí).
        _ => TrasEpisodio::Pendiente,
    }
}

/// Velocidad para la pantalla, como mucho cada `CADA_PROGRESO`.
pub(crate) struct Medidor {
    desde: std::time::Instant,
    bytes: u64,
}

impl Medidor {
    pub(crate) fn nuevo(ahora: std::time::Instant, bytes: u64) -> Medidor {
        Medidor { desde: ahora, bytes }
    }

    /// `Some(bytes/s)` si ya pasó el intervalo desde la última medida; `None` si aún no toca emitir.
    pub(crate) fn medir(&mut self, ahora: std::time::Instant, bytes: u64) -> Option<u64> {
        let dt = ahora.saturating_duration_since(self.desde);
        if dt < CADA_PROGRESO {
            return None;
        }
        let v = (bytes.saturating_sub(self.bytes) as f64 / dt.as_secs_f64()) as u64;
        self.desde = ahora;
        self.bytes = bytes;
        Some(v)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Compartido entre el bucle y la tarea
// ---------------------------------------------------------------------------------------------------------------

struct Comun {
    app: AppHandle,
    /// Último estado emitido: el bucle cambia la cola, la tarea solo `activa`.
    pantalla: Mutex<EstadoCola>,
    sonda: Sonda,
    cliente: reqwest::Client,
}

impl Comun {
    fn emitir(&self, cambiar: impl FnOnce(&mut EstadoCola), cambio: bool) {
        let copia = {
            let mut e = self.pantalla.lock().unwrap_or_else(PoisonError::into_inner);
            cambiar(&mut e);
            if cambio {
                e.cambio += 1;
            }
            e.clone()
        };
        if let Err(e) = self.app.emit(EVENTO_ESTADO, copia) {
            log::warn!("[descargas] no se pudo emitir el estado: {e}");
        }
    }

    fn base<T>(&self, f: impl FnOnce(&Connection) -> Resultado<T>) -> Result<T, String> {
        con_base(&self.app, f)
    }
}

/// Toma la conexión solo para `f` (nunca a través de un `.await`).
pub(crate) fn con_base<T>(app: &AppHandle, f: impl FnOnce(&Connection) -> Resultado<T>) -> Result<T, String> {
    let datos = app.try_state::<Datos>().ok_or_else(|| "la base de datos no está disponible".to_string())?;
    let guardia = datos.0.lock().map_err(|_| "la base de datos quedó en un estado inconsistente".to_string())?;
    match &*guardia {
        Ok(conn) => f(conn).map_err(|e| e.to_string()),
        Err(motivo) => Err(motivo.clone()),
    }
}

fn ahora_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// La señal de parada de la tarea: `Control` para el motor (lo mira entre trozos) y un aviso que despierta cualquier
/// espera de la tarea (resolución, reintentos, sonda).
#[derive(Clone)]
struct Parada {
    control: Control,
    aviso: Arc<watch::Sender<Option<Fallo>>>,
}

impl Parada {
    fn nueva() -> Parada {
        Parada { control: Control::default(), aviso: Arc::new(watch::channel(None).0) }
    }
    fn pausar(&self) {
        self.control.pausar();
        self.aviso.send_replace(Some(Fallo::Pausada));
    }
    fn cancelar(&self) {
        self.control.cancelar();
        self.aviso.send_replace(Some(Fallo::Cancelada));
    }
    fn pedida(&self) -> bool {
        self.aviso.borrow().is_some()
    }
    async fn avisada(&self) -> Fallo {
        let mut rx = self.aviso.subscribe();
        let fallo = match rx.wait_for(Option::is_some).await {
            Ok(v) => v.clone(),
            Err(_) => None,
        };
        match fallo {
            Some(f) => f,
            // El emisor vive en `self`: no se cierra mientras se espera.
            None => std::future::pending().await,
        }
    }
}

/// Espera `fut` salvo que llegue la parada, que lo suelta en el acto.
async fn parable<T>(parada: &Parada, fut: impl Future<Output = Result<T, Fallo>>) -> Result<T, Fallo> {
    tokio::select! {
        r = fut => r,
        f = parada.avisada() => Err(f),
    }
}

/// Para el motor: con la parada se le deja `GRACIA_PARADA` para salir por su cuenta (anota lo escrito); si no sale
/// (lectura atascada), se suelta el futuro, lo que cierra el archivo. Lo no anotado se recorta al reanudar.
async fn con_gracia<T>(parada: &Parada, fut: impl Future<Output = Result<T, Fallo>>) -> Result<T, Fallo> {
    tokio::pin!(fut);
    let f = tokio::select! {
        r = fut.as_mut() => return r,
        f = parada.avisada() => f,
    };
    tokio::time::timeout(GRACIA_PARADA, fut).await.unwrap_or(Err(f))
}

// ---------------------------------------------------------------------------------------------------------------
// El bucle
// ---------------------------------------------------------------------------------------------------------------

type RespuestaResolucion = oneshot::Sender<Result<Resolucion, String>>;

/// Lo que la tarea pide al bucle: que la ventana resuelva el episodio. El bucle pone el `id`.
struct PedidoResolucion {
    peticion: PeticionResolver,
    resp: RespuestaResolucion,
}

struct EnCurso {
    aid: i64,
    numero: f64,
    parada: Parada,
    tarea: JoinHandle<Fin>,
    causa: Option<Causa>,
}

struct Servicio {
    comun: Arc<Comun>,
    tx_pedidos: mpsc::UnboundedSender<PedidoResolucion>,
    pausada_global: bool,
    streaming: bool,
    restaurando: bool,
    resolutor_listo: bool,
    /// Pausa automática de la cola (bloqueo, sin red, disco, sin carpeta); se revisa en `revisar_en`.
    motivo_cola: Option<Motivo>,
    revisar_en: Option<Instant>,
    /// La petición de resolución en curso: `id`, a quién entregar la respuesta y qué se pidió (para repetirla).
    pendiente: Option<(u64, RespuestaResolucion, PeticionResolver)>,
    siguiente_id: u64,
    completadas_en_racha: u32,
    en_curso: Option<EnCurso>,
    /// Los 5 s entre episodios.
    descanso_hasta: Option<Instant>,
}

enum Evento {
    Orden(Orden),
    Pedido(PedidoResolucion),
    FinTarea(tauri::Result<Fin>),
    Revisar,
    FinDescanso,
    Cerrar,
}

async fn bucle(
    mut s: Servicio,
    mut ordenes: mpsc::UnboundedReceiver<Orden>,
    mut pedidos: mpsc::UnboundedReceiver<PedidoResolucion>,
) {
    s.cambio();
    loop {
        s.intentar_lanzar();
        let revisar_en = s.revisar_en.filter(|_| s.motivo_cola.is_some());
        let descanso = s.descanso_hasta.filter(|_| s.en_curso.is_none());
        let evento = tokio::select! {
            o = ordenes.recv() => o.map_or(Evento::Cerrar, Evento::Orden),
            Some(p) = pedidos.recv() => Evento::Pedido(p),
            r = async {
                match s.en_curso.as_mut() {
                    Some(ec) => (&mut ec.tarea).await,
                    None => std::future::pending().await,
                }
            } => Evento::FinTarea(r),
            _ = async { tokio::time::sleep_until(revisar_en.unwrap_or_else(Instant::now)).await }, if revisar_en.is_some() => Evento::Revisar,
            _ = async { tokio::time::sleep_until(descanso.unwrap_or_else(Instant::now)).await }, if descanso.is_some() => Evento::FinDescanso,
        };
        match evento {
            Evento::Orden(o) => s.atender(o).await,
            Evento::Pedido(p) => s.registrar_pedido(p),
            Evento::FinTarea(r) => {
                if let Some(ec) = s.en_curso.take() {
                    s.cerrar_tarea(ec, r).await;
                }
            }
            Evento::Revisar => s.revisar_motivo().await,
            Evento::FinDescanso => s.descanso_hasta = None,
            Evento::Cerrar => {
                // Se cerró el canal (la app sale): se para la activa para que anote lo escrito.
                s.parar(Causa::PausaCola).await;
                break;
            }
        }
    }
}

impl Servicio {
    fn puede_bajar(&self) -> bool {
        !self.pausada_global && !self.streaming && !self.restaurando && self.resolutor_listo && self.motivo_cola.is_none()
    }

    fn es_activa(&self, aid: i64, numero: f64) -> bool {
        self.en_curso.as_ref().is_some_and(|ec| ec.aid == aid && ec.numero == numero)
    }

    /// Emite un cambio de la cola (avanza `cambio`).
    fn cambio(&self) {
        let (pausada, motivo, streaming) = (self.pausada_global, self.motivo_cola, self.streaming);
        self.comun.emitir(
            |e| {
                e.pausada = pausada;
                e.motivo_cola = motivo;
                e.streaming = streaming;
            },
            true,
        );
    }

    fn emitir_resolver(&self, p: &PeticionResolver) {
        if let Err(e) = self.comun.app.emit(EVENTO_RESOLVER, p) {
            log::warn!("[descargas] no se pudo pedir la resolución: {e}");
        }
    }

    fn poner_motivo(&mut self, m: Motivo) {
        log::info!("[descargas] cola en pausa automática: {}", m.como_texto());
        self.motivo_cola = Some(m);
        self.revisar_en = Some(Instant::now() + periodo_revision(m));
    }

    fn quitar_motivo(&mut self) {
        self.motivo_cola = None;
        self.revisar_en = None;
    }

    /// La cola se quedó sin nada que bajar: aviso con los completados de la racha.
    fn cola_vacia(&mut self) {
        if self.completadas_en_racha > 0 {
            if let Err(e) = self.comun.app.emit(EVENTO_TERMINADAS, self.completadas_en_racha) {
                log::warn!("[descargas] no se pudo avisar de las terminadas: {e}");
            }
            self.completadas_en_racha = 0;
        }
    }

    fn intentar_lanzar(&mut self) {
        if self.en_curso.is_some() || self.descanso_hasta.is_some() || !self.puede_bajar() {
            return;
        }
        let fila = match self.comun.base(filas::siguiente) {
            Ok(Some(f)) => f,
            Ok(None) => return self.cola_vacia(),
            Err(e) => {
                log::error!("[descargas] no se pudo leer la cola: {e}");
                return;
            }
        };
        let parada = Parada::nueva();
        let activa = Activa {
            aid: fila.aid,
            numero: fila.numero,
            hechos: fila.hechos.max(0) as usize,
            total: fila.total.map(|t| t.max(0) as usize),
            bytes: fila.bytes.max(0) as u64,
            velocidad: 0,
        };
        let (aid, numero) = (fila.aid, fila.numero);
        let tarea = tauri::async_runtime::spawn(bajar_episodio(self.comun.clone(), fila, parada.clone(), self.tx_pedidos.clone()));
        self.en_curso = Some(EnCurso { aid, numero, parada, tarea, causa: None });
        let (pausada, motivo, streaming) = (self.pausada_global, self.motivo_cola, self.streaming);
        self.comun.emitir(
            |e| {
                e.activa = Some(activa);
                e.pausada = pausada;
                e.motivo_cola = motivo;
                e.streaming = streaming;
            },
            true,
        );
    }

    fn registrar_pedido(&mut self, p: PedidoResolucion) {
        // Un pedido de una tarea que ya terminó (su receptor se soltó) se descarta.
        if p.resp.is_closed() || self.en_curso.is_none() {
            return;
        }
        let mut peticion = p.peticion;
        peticion.id = self.siguiente_id;
        self.siguiente_id += 1;
        if self.resolutor_listo {
            self.emitir_resolver(&peticion);
        }
        self.pendiente = Some((peticion.id, p.resp, peticion));
    }

    /// Para la tarea activa (si la hay) y espera a que termine: así nunca se borra un archivo abierto.
    async fn parar(&mut self, causa: Causa) {
        let Some(mut ec) = self.en_curso.take() else { return };
        match causa {
            Causa::Quitar => ec.parada.cancelar(),
            Causa::PausaCola | Causa::PausaEpisodio => ec.parada.pausar(),
        }
        ec.causa = Some(causa);
        // Si esperaba la resolución, soltar el canal la despierta sin esperar el plazo.
        self.pendiente = None;
        let r = (&mut ec.tarea).await;
        self.cerrar_tarea(ec, r).await;
    }

    async fn cerrar_tarea(&mut self, ec: EnCurso, r: tauri::Result<Fin>) {
        self.pendiente = None;
        let tras = match r {
            Ok(fin) => tras_episodio(&fin, ec.causa),
            Err(e) => {
                // Un pánico en la tarea: se deja en pausa (sin bucle de reintentos) y queda en el registro.
                log::error!("[descargas] la tarea del episodio terminó mal: {e}");
                if ec.causa == Some(Causa::Quitar) { TrasEpisodio::Quitar } else { TrasEpisodio::Pausada }
            }
        };
        let (aid, numero) = (ec.aid, ec.numero);
        let comun = self.comun.clone();
        let fijar = |estado: &str, motivo: Option<Motivo>| {
            if let Err(e) = comun.base(|c| filas::fijar_estado(c, aid, numero, estado, motivo.map(Motivo::como_texto))) {
                log::error!("[descargas] no se pudo guardar el estado del episodio: {e}");
            }
        };
        let mut episodio_cerrado = false;
        match tras {
            TrasEpisodio::Completa => {
                self.completadas_en_racha += 1;
                episodio_cerrado = true;
            }
            TrasEpisodio::Error(m) => {
                log::warn!("[descargas] episodio con error: {}", m.como_texto());
                fijar("error", Some(m));
                episodio_cerrado = true;
            }
            TrasEpisodio::Pendiente => fijar("pendiente", None),
            TrasEpisodio::Pausada => fijar("pausada", None),
            TrasEpisodio::PausarCola(m) => {
                fijar("pendiente", None);
                self.poner_motivo(m);
            }
            TrasEpisodio::Quitar => {}
        }
        self.comun.emitir(|e| e.activa = None, false);
        if episodio_cerrado {
            match self.comun.base(filas::siguiente) {
                Ok(None) => self.cola_vacia(),
                _ => self.descanso_hasta = Some(Instant::now() + ENTRE_EPISODIOS),
            }
        }
        self.cambio();
    }

    async fn atender(&mut self, orden: Orden) {
        match orden {
            Orden::Encolar { aid, numeros, idioma, slug, titulo, reemplazar, resp } => {
                let r = self.encolar(aid, numeros, idioma, slug, titulo, reemplazar).await;
                let _ = resp.send(r);
            }
            Orden::PausarTodo(p) => {
                self.pausada_global = p;
                let valor = if p { "1" } else { "0" };
                if let Err(e) = self.comun.base(|c| ajustes::guardar_interna(c, ajustes::CLAVE_DESCARGAS_PAUSADAS, valor)) {
                    log::error!("[descargas] no se pudo guardar «pausar todo»: {e}");
                }
                if p {
                    self.parar(Causa::PausaCola).await;
                } else {
                    // Reanudar a mano también reintenta una pausa automática: si la causa sigue, vuelve a ponerse.
                    self.quitar_motivo();
                }
                self.cambio();
            }
            Orden::Pausar { aid, numero } => {
                let numero = numero + 0.0;
                if self.es_activa(aid, numero) {
                    self.parar(Causa::PausaEpisodio).await;
                } else {
                    self.cambiar_estado(aid, numero, &["pendiente", "descargando"], "pausada");
                }
                self.cambio();
            }
            Orden::Reanudar { aid, numero } => {
                self.cambiar_estado(aid, numero + 0.0, &["pausada", "error"], "pendiente");
                self.cambio();
            }
            Orden::Cancelar { aid, numero, resp } => {
                let r = self.cancelar(aid, numero + 0.0).await;
                let _ = resp.send(r);
            }
            Orden::Borrar { aid, numeros, resp } => {
                let r = self.borrar(aid, numeros).await;
                let _ = resp.send(r);
            }
            Orden::Streaming(b) => {
                let cambia = self.streaming != b;
                self.streaming = b;
                if b {
                    self.parar(Causa::PausaCola).await;
                }
                if cambia {
                    self.cambio();
                }
            }
            Orden::ResolutorListo => {
                self.resolutor_listo = true;
                // Una ventana recién montada nunca es el Reproductor: una recarga no deja la cola pausada.
                self.streaming = false;
                // Tras recargar la ventana: se repite la petición pendiente con el mismo `id`.
                // Si la tarea ya dejó de esperarla (plazo agotado), no se repite.
                if let Some((_, resp, p)) = &self.pendiente
                    && !resp.is_closed()
                {
                    self.emitir_resolver(p);
                }
                // La ventana recibe el estado actual al arrancar.
                self.cambio();
            }
            Orden::Resuelto { id, resultado } => {
                if self.pendiente.as_ref().is_some_and(|(p, _, _)| *p == id) {
                    if let Some((_, resp, _)) = self.pendiente.take() {
                        let _ = resp.send(resultado);
                    }
                } else {
                    log::info!("[descargas] respuesta de resolución descartada (id {id} sin petición)");
                }
            }
            Orden::Restaurando { activo: b, resp } => {
                self.restaurando = b;
                if b {
                    self.parar(Causa::PausaCola).await;
                } else if let Err(e) = self.comun.base(filas::reanudar_al_arrancar) {
                    log::error!("[descargas] no se pudo preparar la cola restaurada: {e}");
                }
                self.cambio();
                if let Some(r) = resp {
                    let _ = r.send(());
                }
            }
            Orden::CarpetaCambiada => self.cambio(),
        }
    }

    /// Cambia el estado de una fila que no es la activa, solo si está en uno de `desde`.
    fn cambiar_estado(&self, aid: i64, numero: f64, desde: &[&str], a: &str) {
        let r = self.comun.base(|c| match filas::leer(c, aid, numero)? {
            Some(f) if desde.contains(&f.estado.as_str()) => filas::fijar_estado(c, aid, numero, a, None),
            _ => Ok(()),
        });
        if let Err(e) = r {
            log::error!("[descargas] no se pudo cambiar el estado del episodio: {e}");
        }
    }

    async fn encolar(
        &mut self,
        aid: i64,
        numeros: Vec<f64>,
        idioma: Idioma,
        slug: String,
        titulo: String,
        reemplazar: bool,
    ) -> Result<usize, String> {
        let numeros = validar_numeros(numeros)?;
        if numeros.is_empty() {
            return Ok(0);
        }
        let raiz = raiz_actual(&self.comun.app)?;
        let raiz_texto = raiz.to_str().ok_or("la carpeta de descargas no es una ruta válida")?.to_string();
        let mut raices = Raices::new();
        let existentes: Vec<(f64, Option<FilaDescarga>)> = self.comun.base(|c| {
            numeros.iter().map(|n| Ok((*n, filas::leer(c, aid, *n)?))).collect::<Resultado<Vec<_>>>()
        })?;
        let texto_idioma = idioma.como_texto();
        // Primero se decide todo (solo lectura): si un número es de la otra versión y no se pidió reemplazar, no se
        // cambia nada.
        let mut decididos = Vec::with_capacity(existentes.len());
        for (n, fila) in &existentes {
            let archivo_existe = match fila {
                Some(f) if reemplazar && f.idioma == texto_idioma && f.estado == "completa" => final_existe(f, &mut raices).await,
                _ => true,
            };
            let d = al_encolar(fila.as_ref().map(|f| (f.idioma.as_str(), f.estado.as_str(), archivo_existe)), texto_idioma, reemplazar);
            if d == AlEncolar::OtroIdioma {
                return Err("otro_idioma".into());
            }
            decididos.push((*n, d));
        }
        let a_encolar: Vec<f64> = decididos
            .iter()
            .filter(|(_, d)| matches!(d, AlEncolar::Insertar | AlEncolar::Reemplazar))
            .map(|(n, _)| *n)
            .collect();
        if a_encolar.is_empty() {
            return Ok(0);
        }
        // La carpeta, antes de borrar nada: si no se puede elegir (`sin_carpeta`), la orden no cambia nada.
        let (fija, ajenas) = self
            .comun
            .base(|c| Ok((filas::carpeta_de_aid(c, aid, &raiz_texto)?, filas::carpetas_ajenas(c, aid, &raiz_texto)?)))?;
        let carpeta = match fija {
            Some(c) => c,
            None => carpeta_en_disco(&raiz_texto, &titulo, ajenas, &mut raices).await?,
        };
        // Si quitar uno falla, se para ahí pero se encola igual: lo ya quitado vuelve a la cola y lo que conserva su fila
        // vieja se salta solo (`ON CONFLICT DO NOTHING`). El error se devuelve al final; no se pierde ningún episodio.
        let mut quitadas = false;
        let mut fallo = None;
        for (n, _) in decididos.iter().filter(|(_, d)| *d == AlEncolar::Reemplazar) {
            match self.quitar_episodio(aid, *n, &mut raices).await {
                Ok(q) => quitadas |= q,
                Err(e) => {
                    fallo = Some(e);
                    break;
                }
            }
        }
        let mut nuevas = Vec::with_capacity(a_encolar.len());
        for n in a_encolar {
            let archivo = nombre_archivo(&carpeta, n, idioma);
            ruta_en_raiz(&raiz, &carpeta, &archivo)?;
            nuevas.push(NuevaDescarga {
                aid,
                numero: n,
                idioma: texto_idioma.to_string(),
                slug: slug.clone(),
                titulo: titulo.clone(),
                raiz: raiz_texto.clone(),
                carpeta: carpeta.clone(),
                archivo,
            });
        }
        let entraron = self.comun.base(|c| filas::encolar(c, &nuevas, ahora_ms()));
        if quitadas || entraron.as_ref().is_ok_and(|n| *n > 0) {
            self.cambio();
        }
        match fallo {
            Some(e) => Err(e),
            None => entraron,
        }
    }

    async fn cancelar(&mut self, aid: i64, numero: f64) -> Result<(), String> {
        if !self.es_activa(aid, numero) {
            let fila = self.comun.base(|c| filas::leer(c, aid, numero))?;
            if fila.is_some_and(|f| f.estado == "completa") {
                return Err("La descarga ya terminó".into());
            }
        }
        if self.quitar_episodio(aid, numero, &mut Raices::new()).await? {
            self.cambio();
        }
        Ok(())
    }

    async fn borrar(&mut self, aid: i64, numeros: Option<Vec<f64>>) -> Result<usize, String> {
        let numeros: Option<Vec<f64>> = numeros.map(|v| v.into_iter().map(|n| n + 0.0).collect());
        let elegidas: Vec<f64> = self
            .comun
            .base(filas::listar)?
            .into_iter()
            .filter(|f| f.aid == aid && numeros.as_ref().is_none_or(|ns| ns.contains(&f.numero)))
            .map(|f| f.numero)
            .collect();
        let mut borradas = 0;
        let mut fallo = None;
        // Una sola espera por raíz: con un NAS apagado, el primer episodio falla tras el plazo y el resto en el acto.
        let mut raices = Raices::new();
        for n in elegidas {
            match self.quitar_episodio(aid, n, &mut raices).await {
                Ok(true) => borradas += 1,
                Ok(false) => {}
                Err(e) => {
                    fallo.get_or_insert(e);
                }
            }
        }
        if borradas > 0 || fallo.is_some() {
            self.cambio();
        }
        match fallo {
            Some(e) => Err(e),
            None => Ok(borradas),
        }
    }

    /// Mismo camino para cancelar, borrar y reemplazar: si es la activa, se para y se espera a la tarea; después se
    /// borran sus archivos y la fila. `Ok(false)` si no había fila. `raices` es lo ya mirado en esta orden.
    async fn quitar_episodio(&mut self, aid: i64, numero: f64, raices: &mut Raices) -> Result<bool, String> {
        let era_activa = self.es_activa(aid, numero);
        if era_activa {
            self.parar(Causa::Quitar).await;
        }
        // Se relee: la activa pudo terminar (y quedar `completa`) justo antes de pararse.
        let Some(fila) = self.comun.base(|c| filas::leer(c, aid, numero))? else { return Ok(false) };
        // La carpeta de la serie no se intenta borrar si la activa es de esa serie (puede estar a punto de escribir).
        let carpeta_en_uso = self.en_curso.as_ref().is_some_and(|ec| ec.aid == aid);
        if let Err(e) = quitar_archivos(&fila, !carpeta_en_uso, raices).await {
            // La activa parada para quitarla quedó `descargando` (`cerrar_tarea` no toca la fila con `Quitar`): si no se
            // pudo quitar, vuelve a la cola en vez de quedarse así.
            if era_activa && fila.estado == "descargando" {
                if let Err(e2) = self.comun.base(|c| filas::fijar_estado(c, aid, numero, "pendiente", None)) {
                    log::error!("[descargas] no se pudo devolver el episodio a la cola: {e2}");
                }
                self.cambio();
            }
            return Err(e);
        }
        self.comun.base(|c| filas::borrar(c, aid, numero))?;
        Ok(true)
    }

    async fn revisar_motivo(&mut self) {
        let Some(m) = self.motivo_cola else {
            self.revisar_en = None;
            return;
        };
        let raiz = || -> Option<PathBuf> { self.comun.base(filas::siguiente).ok().flatten().map(|f| PathBuf::from(f.raiz)) };
        // `None` = la causa pasó; `Some(m)` = la cola sigue en pausa con ese motivo (puede cambiar).
        let sigue = match m {
            Motivo::SinRed => (!self.comun.sonda.responde(&self.comun.cliente).await).then_some(Motivo::SinRed),
            Motivo::Disco => match raiz() {
                Some(r) => match medir_espacio(r).await {
                    Espacio::Libre(libre) if libre < MIN_LIBRE => Some(Motivo::Disco),
                    Espacio::Libre(_) | Espacio::Desconocido => None,
                    // La raíz dejó de responder (NAS caído): pasa a revisarse como carpeta, cada minuto.
                    Espacio::SinRespuesta => Some(Motivo::SinCarpeta),
                },
                None => None,
            },
            Motivo::SinCarpeta => match raiz() {
                Some(r) => mirar_raiz(&r).await.inalcanzable().then_some(Motivo::SinCarpeta),
                None => None,
            },
            // Bloqueo: se quita y se reintenta; si sigue bloqueado volverá a ponerse.
            _ => None,
        };
        match sigue {
            None => {
                log::info!("[descargas] se reanuda la cola ({} ya no aplica)", m.como_texto());
                self.quitar_motivo();
                self.cambio();
            }
            Some(nuevo) if nuevo != m => {
                self.poner_motivo(nuevo);
                self.cambio();
            }
            Some(_) => self.revisar_en = Some(Instant::now() + periodo_revision(m)),
        }
    }
}

/// Lo que una orden ya sabe de cada raíz (clave: el texto de `raiz` tal como está guardado en la fila, o el de
/// `raiz_actual` al encolar): así una orden espera como mucho un plazo por raíz, aunque toque muchos episodios de un NAS
/// apagado.
type Raices = HashMap<String, EstadoRaiz>;

async fn mirar_raiz(raiz: &Path) -> EstadoRaiz {
    let propia = raiz_accesible(raiz.to_path_buf(), PLAZO_RAIZ).await;
    let madre = match (propia, raiz.parent()) {
        (Some(false), Some(m)) => raiz_accesible(m.to_path_buf(), PLAZO_RAIZ).await,
        // Sin madre (`Z:\`, `\\nas\share`): su «no» rápido vale también para la madre.
        (Some(false), None) => Some(false),
        _ => None,
    };
    estado_de_raiz(propia, madre)
}

async fn estado_en(raices: &mut Raices, raiz: &str) -> EstadoRaiz {
    if let Some(e) = raices.get(raiz) {
        return *e;
    }
    let e = mirar_raiz(Path::new(raiz)).await;
    raices.insert(raiz.to_string(), e);
    e
}

/// Carpeta para una serie que aún no tiene en esa raíz: sin chocar con las de otras series ni con lo que ya haya en
/// disco. Si no se puede mirar el disco (la raíz no responde), `Err("sin_carpeta")`: la carpeta queda fija para la
/// serie, y elegirla a ciegas podría caer en una carpeta ajena a Mado.
async fn carpeta_en_disco(raiz: &str, titulo: &str, ajenas: Vec<String>, raices: &mut Raices) -> Result<String, String> {
    match estado_en(raices, raiz).await {
        EstadoRaiz::Desaparecida | EstadoRaiz::SinRespuesta => Err("sin_carpeta".into()),
        // La raíz aún no existe: no hay nada en disco con qué chocar.
        EstadoRaiz::SinCrear => Ok(carpeta_nueva(titulo, &ajenas, |_| false)),
        EstadoRaiz::Accesible => {
            let (r, t) = (PathBuf::from(raiz), titulo.to_string());
            let en_disco = tauri::async_runtime::spawn_blocking(move || carpeta_nueva(&t, &ajenas, |c| r.join(c).exists()));
            match tokio::time::timeout(PLAZO_RAIZ, en_disco).await {
                Ok(Ok(c)) => Ok(c),
                _ => {
                    raices.insert(raiz.to_string(), EstadoRaiz::SinRespuesta);
                    Err("sin_carpeta".into())
                }
            }
        }
    }
}

/// ¿Existe el `.mp4` final de la fila? Ante la duda (ruta no válida, raíz que no responde), `true`: no se borra lo que
/// podría estar.
async fn final_existe(fila: &FilaDescarga, raices: &mut Raices) -> bool {
    let Ok(final_) = ruta_en_raiz(Path::new(&fila.raiz), &fila.carpeta, &fila.archivo) else { return true };
    match estado_en(raices, &fila.raiz).await {
        EstadoRaiz::SinCrear => false,
        // Desaparecida: el episodio irá a la raíz actual, pero la fila vieja no se toca a ciegas.
        EstadoRaiz::Desaparecida | EstadoRaiz::SinRespuesta => true,
        EstadoRaiz::Accesible => {
            match tokio::time::timeout(PLAZO_RAIZ, tauri::async_runtime::spawn_blocking(move || final_.exists())).await {
                Ok(Ok(existe)) => existe,
                _ => {
                    raices.insert(fila.raiz.clone(), EstadoRaiz::SinRespuesta);
                    true
                }
            }
        }
    }
}

/// Borra el `.part` y, si la fila está `completa`, el `.mp4` (uno ajeno que ocupara su nombre nunca se toca). Después,
/// la carpeta de la serie si quedó vacía (`remove_dir` no es recursivo). Lo que hace según la raíz, en `al_quitar`:
/// `Ok` = la fila ya se puede borrar.
async fn quitar_archivos(fila: &FilaDescarga, quitar_carpeta: bool, raices: &mut Raices) -> Result<(), String> {
    let final_ = match ruta_en_raiz(Path::new(&fila.raiz), &fila.carpeta, &fila.archivo) {
        Ok(r) => r,
        Err(e) => {
            log::warn!("[descargas] fila con ruta no válida ({e}): se quita sin tocar archivos");
            return Ok(());
        }
    };
    let estado = estado_en(raices, &fila.raiz).await;
    match al_quitar(estado) {
        AlQuitar::Fallar => return Err(SIN_CARPETA.into()),
        AlQuitar::SoloFila => {
            if estado == EstadoRaiz::Desaparecida {
                log::info!("[descargas] la carpeta de la fila ya no existe: se quita la fila sin tocar archivos");
            }
            return Ok(());
        }
        AlQuitar::BorrarArchivos => {}
    }
    let con_final = fila.estado == "completa";
    let trabajo = tauri::async_runtime::spawn_blocking(move || {
        let borrar = |p: &Path| match std::fs::remove_file(p) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("No se pudo borrar el archivo ({})", e.kind())),
        };
        borrar(&ruta_parcial(&final_))?;
        if con_final {
            borrar(&final_)?;
        }
        if quitar_carpeta && let Some(carpeta) = final_.parent() {
            let _ = std::fs::remove_dir(carpeta);
        }
        Ok(())
    });
    match tokio::time::timeout(PLAZO_BORRAR, trabajo).await {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => Err(format!("No se pudo borrar el archivo ({e})")),
        Err(_) => {
            // El resto de episodios de esta raíz falla ya, sin otra espera.
            raices.insert(fila.raiz.clone(), EstadoRaiz::SinRespuesta);
            Err(SIN_CARPETA.into())
        }
    }
}

enum Espacio {
    Libre(u64),
    /// La API no lo dio (se sigue: no es motivo para parar).
    Desconocido,
    /// No respondió a tiempo: la raíz no está (NAS caído).
    SinRespuesta,
}

async fn medir_espacio(raiz: PathBuf) -> Espacio {
    let medida = tauri::async_runtime::spawn_blocking(move || espacio_libre(&raiz));
    match tokio::time::timeout(PLAZO_RAIZ, medida).await {
        Ok(Ok(Some(libre))) => Espacio::Libre(libre),
        Ok(_) => Espacio::Desconocido,
        Err(_) => Espacio::SinRespuesta,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// La tarea del episodio
// ---------------------------------------------------------------------------------------------------------------

async fn bajar_episodio(
    comun: Arc<Comun>,
    fila: FilaDescarga,
    parada: Parada,
    pedidos: mpsc::UnboundedSender<PedidoResolucion>,
) -> Fin {
    match episodio(&comun, &fila, &parada, &pedidos).await {
        Ok(()) => Fin::Completa,
        Err(accion) => Fin::Accion(accion),
    }
}

/// `Ok` = renombrado y `completa`. `Err` = acción definitiva para el bucle.
async fn episodio(
    c: &Comun,
    fila: &FilaDescarga,
    parada: &Parada,
    pedidos: &mpsc::UnboundedSender<PedidoResolucion>,
) -> Result<(), Accion> {
    let raiz = PathBuf::from(&fila.raiz);
    let final_ = ruta_en_raiz(&raiz, &fila.carpeta, &fila.archivo).map_err(|e| {
        log::warn!("[descargas] fila con ruta no válida: {e}");
        Accion::ErrorEpisodio(Motivo::Disco)
    })?;
    let parcial = ruta_parcial(&final_);
    let definitiva = |f: Fallo| match tras_fallo(&f, 0) {
        a @ (Accion::ErrorEpisodio(_) | Accion::PausarCola(_) | Accion::Parar) => a,
        // Las comprobaciones previas solo dan fallos de disco, de carpeta o de parada.
        _ => Accion::PausarCola(Motivo::Disco),
    };
    // 1-2. Raíz y espacio, antes de pedir nada.
    parable(parada, preparar_raiz(&raiz)).await.map_err(definitiva)?;
    parable(parada, async {
        match medir_espacio(raiz.clone()).await {
            Espacio::Libre(libre) if libre < MIN_LIBRE => Err(Fallo::Disco("sin espacio".into())),
            Espacio::Libre(_) => Ok(()),
            Espacio::Desconocido => {
                log::warn!("[descargas] no se pudo medir el espacio libre; se sigue");
                Ok(())
            }
            Espacio::SinRespuesta => Err(Fallo::SinCarpeta),
        }
    })
    .await
    .map_err(definitiva)?;
    // `terminar` nunca sobrescribe: si el destino ya existe, ese episodio queda en error antes de bajar nada y la cola
    // sigue con el siguiente.
    if final_.exists() {
        log::warn!("[descargas] el archivo final ya existe; no se sobrescribe");
        return Err(accion_al_renombrar(true));
    }

    let mut intentos = 0u32;
    loop {
        // 3. Resolución en la ventana.
        let res = match pedir_resolucion(c, fila, parada, pedidos).await {
            Ok(r) => r,
            Err(ErrorResolucion::Parada) => return Err(Accion::Parar),
            Err(ErrorResolucion::Motivo(m)) => return Err(accion_de_resolucion(&m)),
            Err(ErrorResolucion::Plazo) => {
                log::warn!("[descargas] la ventana no resolvió a tiempo");
                decidir(c, parada, &Fallo::SinRespuesta, &mut intentos).await?;
                continue;
            }
        };
        // 4. La URL que entrega la ventana no se cree: se valida por host y el tipo se decide por la URL.
        let (url, servidor) = validar_resuelta(&res.servidor, &res.url, &res.user_agent).map_err(|e| {
            log::warn!("[descargas] resolución rechazada: {e}");
            Accion::ErrorEpisodio(Motivo::FuenteCambio)
        })?;
        let motor = Motor::nuevo(Arc::new(DestinoReal), res.user_agent).map_err(|e| {
            log::error!("[descargas] no se pudo crear el cliente HTTP: {e}");
            Accion::ErrorEpisodio(Motivo::Servidor)
        })?;
        // 5-6. Bajada con reintentos sobre la misma URL, siempre desde lo anotado en la fila.
        loop {
            let (r, avanzo) = match servidor {
                Servidor::Hls => intento_hls(c, fila, &motor, &url, &parcial, parada).await,
                Servidor::Mp4Upload => (intento_mp4(c, fila, &motor, &url, &parcial, parada).await, false),
            };
            match r {
                Ok(bytes) => return completar(c, fila, &parcial, &final_, bytes).await,
                Err(f) => {
                    if avanzo {
                        intentos = 0;
                    }
                    log::info!("[descargas] fallo al bajar ({f:?}), intento {intentos}");
                    decidir(c, parada, &f, &mut intentos).await?;
                }
            }
        }
    }
}

/// `Ok` = reintentar (ya esperó). `Err` = acción definitiva (tras la sonda si hace falta).
async fn decidir(c: &Comun, parada: &Parada, fallo: &Fallo, intentos: &mut u32) -> Result<(), Accion> {
    match tras_fallo(fallo, *intentos) {
        Accion::Reintentar(espera) => {
            parable(parada, async {
                tokio::time::sleep(espera).await;
                Ok(())
            })
            .await
            .map_err(|_| Accion::Parar)?;
            *intentos += 1;
            Ok(())
        }
        Accion::Sondear { si_hay_red } => {
            let responde = parable(parada, async { Ok(c.sonda.responde(&c.cliente).await) }).await.map_err(|_| Accion::Parar)?;
            Err(tras_sonda(si_hay_red, responde))
        }
        otra => Err(otra),
    }
}

enum ErrorResolucion {
    Parada,
    Plazo,
    Motivo(String),
}

async fn pedir_resolucion(
    c: &Comun,
    fila: &FilaDescarga,
    parada: &Parada,
    pedidos: &mpsc::UnboundedSender<PedidoResolucion>,
) -> Result<Resolucion, ErrorResolucion> {
    // Al reanudar, la ventana prueba primero el servidor con el que se empezó (se relee: un intento previo lo fija).
    let preferido = c
        .base(|cn| filas::leer(cn, fila.aid, fila.numero))
        .ok()
        .flatten()
        .and_then(|f| f.servidor)
        .or_else(|| fila.servidor.clone());
    let peticion = PeticionResolver {
        id: 0,
        aid: fila.aid,
        numero: fila.numero,
        idioma: Idioma::de_texto(&fila.idioma).unwrap_or(Idioma::Sub).como_texto(),
        slug: fila.slug.clone(),
        preferido,
    };
    let (tx, rx) = oneshot::channel();
    if pedidos.send(PedidoResolucion { peticion, resp: tx }).is_err() {
        return Err(ErrorResolucion::Parada);
    }
    tokio::select! {
        r = tokio::time::timeout(PLAZO_RESOLUCION, rx) => match r {
            Err(_) => Err(ErrorResolucion::Plazo),
            // El bucle soltó la petición: la paró, o (sin parada) se perdió; se trata como sin respuesta.
            Ok(Err(_)) if parada.pedida() => Err(ErrorResolucion::Parada),
            Ok(Err(_)) => Err(ErrorResolucion::Plazo),
            Ok(Ok(Ok(res))) => Ok(res),
            Ok(Ok(Err(motivo))) => Err(ErrorResolucion::Motivo(motivo)),
        },
        _ = parada.avisada() => Err(ErrorResolucion::Parada),
    }
}

/// Raíz lista para escribir. Si no existe pero su carpeta madre sí (la de por defecto, `Vídeos\Mado`, la primera
/// vez), se crea ese único nivel; si tampoco responde la madre (NAS, unidad sin conectar), `SinCarpeta`.
async fn preparar_raiz(raiz: &Path) -> Result<(), Fallo> {
    match mirar_raiz(raiz).await {
        EstadoRaiz::Accesible => Ok(()),
        EstadoRaiz::Desaparecida | EstadoRaiz::SinRespuesta => Err(Fallo::SinCarpeta),
        EstadoRaiz::SinCrear => match std::fs::create_dir(raiz) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(e) => Err(Fallo::Disco(e.kind().to_string())),
        },
    }
}

/// La carpeta de la serie se crea al empezar a bajar, nunca al encolar.
fn crear_carpeta(parcial: &Path) -> Result<(), Fallo> {
    match parcial.parent() {
        Some(carpeta) => std::fs::create_dir_all(carpeta).map_err(|e| Fallo::Disco(e.kind().to_string())),
        None => Err(Fallo::Disco("ruta sin carpeta".into())),
    }
}

fn base_o_disco<T>(c: &Comun, f: impl FnOnce(&Connection) -> Resultado<T>) -> Result<T, Fallo> {
    c.base(f).map_err(|e| {
        log::error!("[descargas] base de datos: {e}");
        Fallo::Disco("base de datos".into())
    })
}

fn emitir_activa(c: &Comun, fila: &FilaDescarga, hechos: usize, total: Option<usize>, bytes: u64, velocidad: u64, cambio: bool) {
    let activa = Activa { aid: fila.aid, numero: fila.numero, hechos, total, bytes, velocidad };
    c.emitir(|e| e.activa = Some(activa), cambio);
}

/// Un intento HLS desde lo anotado en la fila (se relee siempre, nunca contadores en memoria). Devuelve también si
/// `anotar` avanzó respecto al punto de partida (para reiniciar los intentos).
async fn intento_hls(
    c: &Comun,
    fila: &FilaDescarga,
    motor: &Motor,
    url: &Url,
    parcial: &Path,
    parada: &Parada,
) -> (Result<u64, Fallo>, bool) {
    let (aid, numero) = (fila.aid, fila.numero);
    let mut avanzo = false;
    let r = async {
        let lista = con_gracia(parada, motor.pedir_lista(url)).await?;
        let h = huella(&lista);
        let total = lista.segmentos.len();
        let actual = base_o_disco(c, |cn| filas::leer(cn, aid, numero))?.ok_or(Fallo::Cancelada)?;
        let tam_part = std::fs::metadata(parcial).ok().map(|m| m.len());
        let desde = reanudar(actual.servidor.as_deref(), actual.huella.as_deref(), actual.hechos, actual.bytes, "HLS", Some(&h), tam_part);
        let (desde_hechos, desde_bytes) = match desde {
            Reanudar::DesdeCero => {
                base_o_disco(c, |cn| filas::reiniciar(cn, aid, numero))?;
                (0, 0)
            }
            Reanudar::Desde { hechos, bytes } => (hechos as usize, bytes as u64),
        };
        base_o_disco(c, |cn| filas::empezar(cn, aid, numero, "HLS", Some(&h), Some(total as i64)))?;
        crear_carpeta(parcial)?;
        emitir_activa(c, fila, desde_hechos, Some(total), desde_bytes, 0, true);
        let mut medidor = Medidor::nuevo(std::time::Instant::now(), desde_bytes);
        let mut progreso = |hechos: usize, bytes: u64| {
            if let Some(v) = medidor.medir(std::time::Instant::now(), bytes) {
                emitir_activa(c, fila, hechos, Some(total), bytes, v, false);
            }
        };
        let mut anotar = |hechos: usize, bytes: u64| {
            if hechos > desde_hechos {
                avanzo = true;
            }
            // La fila va detrás de lo escrito (el motor anota tras `sync_data`); si falla, se rehará lo no anotado.
            if let Err(e) = c.base(|cn| filas::avanzar(cn, aid, numero, hechos as i64, bytes as i64)) {
                log::warn!("[descargas] no se pudo anotar el avance: {e}");
            }
        };
        con_gracia(
            parada,
            motor.bajar_hls(&lista, parcial, desde_hechos, desde_bytes, &parada.control, &mut progreso, &mut anotar),
        )
        .await
    }
    .await;
    (r, avanzo)
}

/// MP4Upload no se reanuda: siempre desde 0.
async fn intento_mp4(c: &Comun, fila: &FilaDescarga, motor: &Motor, url: &Url, parcial: &Path, parada: &Parada) -> Result<u64, Fallo> {
    let (aid, numero) = (fila.aid, fila.numero);
    base_o_disco(c, |cn| filas::reiniciar(cn, aid, numero))?;
    base_o_disco(c, |cn| filas::empezar(cn, aid, numero, "MP4Upload", None, None))?;
    crear_carpeta(parcial)?;
    emitir_activa(c, fila, 0, None, 0, 0, true);
    let mut medidor = Medidor::nuevo(std::time::Instant::now(), 0);
    let mut progreso = |_: usize, bytes: u64| {
        if let Some(v) = medidor.medir(std::time::Instant::now(), bytes) {
            emitir_activa(c, fila, 0, None, bytes, v, false);
        }
    };
    con_gracia(parada, motor.bajar_mp4(url, parcial, &parada.control, &mut progreso)).await
}

/// Qué hacer si no se puede renombrar el `.part`. Un archivo ajeno con el mismo nombre es cosa de ese episodio: la cola
/// sigue (pausarla entera la reintentaría cada 5 min para siempre, bajando el episodio cada vez). Otro fallo de disco
/// sí para la cola.
pub(crate) fn accion_al_renombrar(destino_existe: bool) -> Accion {
    if destino_existe { Accion::ErrorEpisodio(Motivo::Disco) } else { Accion::PausarCola(Motivo::Disco) }
}

/// Renombra sin sobrescribir y marca `completa`.
async fn completar(c: &Comun, fila: &FilaDescarga, parcial: &Path, final_: &Path, bytes: u64) -> Result<(), Accion> {
    terminar(parcial, final_).await.map_err(|f| {
        log::warn!("[descargas] no se pudo renombrar el .part: {f:?}");
        accion_al_renombrar(final_.exists())
    })?;
    c.base(|cn| filas::completar(cn, fila.aid, fila.numero, bytes as i64, ahora_ms())).map_err(|e| {
        log::error!("[descargas] no se pudo marcar como completa: {e}");
        Accion::ErrorEpisodio(Motivo::Disco)
    })
}

/// Número de episodio pedido por la ventana: finito, no negativo y acotado. Normaliza -0.0 a 0.0. Se valida antes de
/// nombrar archivos (`nombre_archivo` asume números válidos) para que un valor raro no tumbe el servicio.
pub(crate) fn validar_numeros(numeros: Vec<f64>) -> Result<Vec<f64>, String> {
    numeros
        .into_iter()
        .map(|n| if n.is_finite() && (0.0..=100_000.0).contains(&n) { Ok(n + 0.0) } else { Err("número de episodio inválido".to_string()) })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas_comunes::RAIZ;

    #[test]
    fn la_carpeta_no_choca_con_otras_series_ni_con_carpetas_ajenas() {
        let ajenas = vec!["Frieren".to_string()];
        let en_disco = |c: &str| c.eq_ignore_ascii_case("Dandadan");
        assert_eq!(carpeta_nueva("Frieren", &ajenas, en_disco), "Frieren (2)");
        assert_eq!(carpeta_nueva("DANDADAN", &ajenas, en_disco), "DANDADAN (2)");
        assert_eq!(carpeta_nueva("Kaiju", &ajenas, en_disco), "Kaiju");
    }

    #[test]
    fn un_motivo_de_la_ventana_se_traduce_a_accion() {
        assert_eq!(accion_de_resolucion("bloqueo"), Accion::PausarCola(Motivo::Bloqueo));
        assert_eq!(accion_de_resolucion("sin_red"), Accion::PausarCola(Motivo::SinRed));
        assert_eq!(accion_de_resolucion("sin_servidor"), Accion::ErrorEpisodio(Motivo::SinServidor));
        assert_eq!(accion_de_resolucion("servidor"), Accion::ErrorEpisodio(Motivo::Servidor));
        assert_eq!(accion_de_resolucion("fuente_cambio"), Accion::ErrorEpisodio(Motivo::FuenteCambio));
        assert_eq!(accion_de_resolucion("cualquier cosa"), Accion::ErrorEpisodio(Motivo::FuenteCambio));
    }

    #[test]
    fn la_raiz_se_guarda_siempre_con_el_mismo_texto() {
        assert_eq!(normalizar_raiz(r"C:\Videos\Mado\"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz(r"C:\Videos\Mado"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz(r"C:\Videos\Mado\\\"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz("C:/Videos/Mado/"), r"C:\Videos\Mado");
        assert_eq!(normalizar_raiz(r"C:\"), r"C:\", "la raíz de una unidad conserva su separador");
        assert_eq!(normalizar_raiz(r"C:\\"), r"C:\");
        assert_eq!(normalizar_raiz("d:/"), r"d:\");
        assert_eq!(normalizar_raiz(r"\\nas\anime\"), r"\\nas\anime");
        assert_eq!(normalizar_raiz(r"\\?\C:\"), r"\\?\C:\");
        assert_eq!(normalizar_raiz(r"\\?\C:\Mado\"), r"\\?\C:\Mado");
    }

    #[test]
    fn el_ajuste_de_carpeta_se_revalida_al_leerlo() {
        assert_eq!(raiz_de_ajuste(&format!("{RAIZ}/")).as_deref(), Some(RAIZ));
        #[cfg(windows)]
        assert_eq!(raiz_de_ajuste(r"\\nas\anime").as_deref(), Some(r"\\nas\anime"));
        assert_eq!(raiz_de_ajuste(""), None);
        assert_eq!(raiz_de_ajuste("relativa"), None);
        assert_eq!(raiz_de_ajuste("C:"), None, "sin separador no es absoluta");
        assert_eq!(raiz_de_ajuste(&format!("{RAIZ}\u{7}b")), None);
        assert_eq!(raiz_de_ajuste(&format!("{RAIZ}{}", "x".repeat(1100))), None);
    }

    #[test]
    fn la_fila_tras_el_episodio_depende_del_fin_y_de_quien_lo_paro() {
        use TrasEpisodio as T;
        let parar = Fin::Accion(Accion::Parar);
        let error = Fin::Accion(Accion::ErrorEpisodio(Motivo::Servidor));
        let cola = Fin::Accion(Accion::PausarCola(Motivo::SinRed));
        assert_eq!(tras_episodio(&Fin::Completa, None), T::Completa);
        assert_eq!(tras_episodio(&error, None), T::Error(Motivo::Servidor));
        assert_eq!(tras_episodio(&cola, None), T::PausarCola(Motivo::SinRed));
        assert_eq!(tras_episodio(&parar, Some(Causa::PausaCola)), T::Pendiente);
        assert_eq!(tras_episodio(&parar, Some(Causa::PausaEpisodio)), T::Pausada);
        assert_eq!(tras_episodio(&parar, Some(Causa::Quitar)), T::Quitar);
        assert_eq!(tras_episodio(&parar, None), T::Pendiente);
        // Carreras: la tarea terminó por su cuenta justo cuando se la paraba.
        assert_eq!(tras_episodio(&Fin::Completa, Some(Causa::Quitar)), T::Quitar, "cancelar manda: se borra");
        assert_eq!(tras_episodio(&Fin::Completa, Some(Causa::PausaCola)), T::Completa);
        assert_eq!(tras_episodio(&error, Some(Causa::PausaEpisodio)), T::Error(Motivo::Servidor));
        assert_eq!(tras_episodio(&cola, Some(Causa::PausaEpisodio)), T::Pausada);
        assert_eq!(tras_episodio(&cola, Some(Causa::PausaCola)), T::PausarCola(Motivo::SinRed));
    }

    #[test]
    fn validar_numeros_rechaza_lo_raro_y_normaliza_el_cero_negativo() {
        for malo in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 100_000.5, 1e300] {
            assert_eq!(validar_numeros(vec![1.0, malo]), Err("número de episodio inválido".to_string()), "{malo}");
        }
        let v = validar_numeros(vec![-0.0, 1.5, 100_000.0]).unwrap();
        assert!(v[0].is_sign_positive() && v[0] == 0.0);
        assert_eq!(&v[1..], [1.5, 100_000.0]);
        assert_eq!(validar_numeros(vec![]), Ok(vec![]));
    }

    #[test]
    fn encolar_decide_por_episodio_sin_pisar_un_archivo_completo() {
        use AlEncolar as A;
        // Sin fila: entra.
        assert_eq!(al_encolar(None, "SUB", false), A::Insertar);
        assert_eq!(al_encolar(None, "SUB", true), A::Insertar);
        // La otra versión: pregunta, y con `reemplazar` se borra (fila y archivos) antes de encolar.
        for estado in ["pendiente", "descargando", "pausada", "error", "completa"] {
            assert_eq!(al_encolar(Some(("DUB", estado, true)), "SUB", false), A::OtroIdioma);
            assert_eq!(al_encolar(Some(("DUB", estado, true)), "SUB", true), A::Reemplazar);
        }
        // Misma versión completa: solo se reemplaza si falta el archivo («Volver a descargar»).
        assert_eq!(al_encolar(Some(("SUB", "completa", false)), "SUB", true), A::Reemplazar);
        assert_eq!(al_encolar(Some(("SUB", "completa", true)), "SUB", true), A::Saltar, "el .mp4 está: no se toca");
        assert_eq!(al_encolar(Some(("SUB", "completa", false)), "SUB", false), A::Saltar);
        // Misma versión sin completar: ya está en la cola.
        for estado in ["pendiente", "descargando", "pausada", "error"] {
            assert_eq!(al_encolar(Some(("SUB", estado, false)), "SUB", true), A::Saltar);
            assert_eq!(al_encolar(Some(("SUB", estado, false)), "SUB", false), A::Saltar);
        }
    }

    #[test]
    fn el_estado_de_una_raiz_sale_de_ella_y_de_su_carpeta_madre() {
        use EstadoRaiz as E;
        assert_eq!(estado_de_raiz(Some(true), None), E::Accesible);
        assert_eq!(estado_de_raiz(Some(false), Some(true)), E::SinCrear, "no existe aún pero se puede crear");
        assert_eq!(estado_de_raiz(Some(false), Some(false)), E::Desaparecida, "unidad que ya no está: dice que no enseguida");
        assert_eq!(estado_de_raiz(Some(false), None), E::SinRespuesta, "la madre no responde a tiempo");
        assert_eq!(estado_de_raiz(None, Some(true)), E::SinRespuesta, "la raíz no responde a tiempo");
        assert_eq!(estado_de_raiz(None, None), E::SinRespuesta);
    }

    #[test]
    fn quitar_un_episodio_segun_su_raiz() {
        use AlQuitar as Q;
        assert_eq!(al_quitar(EstadoRaiz::Accesible), Q::BorrarArchivos);
        assert_eq!(al_quitar(EstadoRaiz::SinCrear), Q::SoloFila, "no hay nada en disco");
        assert_eq!(al_quitar(EstadoRaiz::Desaparecida), Q::SoloFila, "no queda nada alcanzable: la fila no puede atascar la cola");
        assert_eq!(al_quitar(EstadoRaiz::SinRespuesta), Q::Fallar, "un NAS lento puede volver: no se dejan archivos huérfanos");
    }

    #[test]
    fn las_pausas_automaticas_se_revisan_cada_minuto_o_cada_cinco() {
        assert_eq!(periodo_revision(Motivo::SinRed), Duration::from_secs(60));
        assert_eq!(periodo_revision(Motivo::SinCarpeta), Duration::from_secs(60));
        assert_eq!(periodo_revision(Motivo::Bloqueo), Duration::from_secs(300));
        assert_eq!(periodo_revision(Motivo::Disco), Duration::from_secs(300));
    }

    #[test]
    fn la_velocidad_se_mide_como_mucho_cada_medio_segundo() {
        let t0 = std::time::Instant::now();
        let mut m = Medidor::nuevo(t0, 1_000);
        assert_eq!(m.medir(t0 + Duration::from_millis(200), 5_000), None);
        assert_eq!(m.medir(t0 + Duration::from_millis(500), 2_000_000), Some(3_998_000));
        assert_eq!(m.medir(t0 + Duration::from_millis(1500), 3_000_000), Some(1_000_000));
        assert_eq!(m.medir(t0 + Duration::from_millis(2500), 2_500_000), Some(0), "un reinicio desde cero no da negativos");
    }

    #[test]
    fn un_destino_ajeno_es_error_del_episodio_y_otro_fallo_de_disco_para_la_cola() {
        assert_eq!(accion_al_renombrar(true), Accion::ErrorEpisodio(Motivo::Disco));
        assert_eq!(accion_al_renombrar(false), Accion::PausarCola(Motivo::Disco));
    }

    #[test]
    fn los_payloads_van_en_camel_case() {
        let estado = EstadoCola {
            activa: Some(Activa { aid: 1, numero: 3.0, hechos: 2, total: Some(10), bytes: 99, velocidad: 7 }),
            pausada: true,
            motivo_cola: Some(Motivo::SinRed),
            streaming: true,
            cambio: 4,
        };
        let v = serde_json::to_value(&estado).unwrap();
        assert_eq!(v["motivoCola"], "sin_red");
        assert_eq!(v["activa"]["velocidad"], 7);
        assert_eq!(v["cambio"], 4);
        let p = PeticionResolver { id: 5, aid: 1, numero: 3.0, idioma: "DUB", slug: "s".into(), preferido: Some("HLS".into()) };
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!((v["id"].as_u64(), v["idioma"].as_str(), v["preferido"].as_str()), (Some(5), Some("DUB"), Some("HLS")));
    }
}
