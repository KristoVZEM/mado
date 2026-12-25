mod bandeja;
mod resolver;
mod datos;
mod descargas;
mod token;
mod migracion;
mod mpv;
mod plataforma;
#[cfg(test)]
mod pruebas_comunes;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

const CAPTURE_SCRIPT: &str = include_str!("capture.js");
const MAX_TIMEOUT_MS: u64 = 60_000;
static WINDOW_SEQ: AtomicU64 = AtomicU64::new(0);
/// Si al cerrarse hay que volver a abrir la app.
static VOLVER_A_ABRIR: AtomicBool = AtomicBool::new(false);

// Carga la página embed en un WebView oculto y devuelve la primera URL de stream
// que la página pida (misma técnica que Ukiku). Async: crear ventanas desde un
// comando síncrono se bloquea en Windows.
//
// Seguridad: el frontend solo elige el servidor por nombre; los hosts permitidos viven
// en `resolver.rs`. La ventana no admite navegar fuera del dominio ni abrir ventanas
// nuevas (la publicidad), no comparte sesión (incognito) y la URL capturada solo se
// acepta si pasa `validate_stream`.
#[tauri::command]
async fn resolve_webview(
    app: AppHandle,
    server: String,
    url: String,
    timeout_ms: u64,
    visible: bool,
) -> Result<String, String> {
    let rule = resolver::rule(&server).ok_or_else(|| format!("servidor no soportado: {server}"))?;
    let page: tauri::Url = url.parse().map_err(|e| format!("url inválida: {e}"))?;
    if !resolver::page_allowed(rule, &page) {
        return Err(format!("la página no pertenece a {}", rule.page_domain));
    }
    let timeout_ms = timeout_ms.min(MAX_TIMEOUT_MS);

    let found: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let sink = found.clone();
    let label = format!("wv-{}-{}", rule.name, WINDOW_SEQ.fetch_add(1, Ordering::Relaxed));

    let win = WebviewWindowBuilder::new(&app, &label, WebviewUrl::External(page))
        .visible(visible)
        .inner_size(480.0, 320.0)
        .incognito(true)
        .initialization_script_for_all_frames(CAPTURE_SCRIPT)
        .on_navigation(move |u| resolver::page_allowed(rule, u))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_document_title_changed(move |_w, title| {
            if let Some(raw) = title.strip_prefix("__CAPTURE__") {
                match resolver::validate_stream(rule, raw) {
                    Ok(u) => *sink.lock().unwrap() = Some(u.to_string()),
                    Err(e) => log::warn!("[resolver] URL descartada: {e}"),
                }
            }
        })
        .build()
        .map_err(|e| e.to_string())?;

    let watcher = found.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_millis(timeout_ms) {
            if let Some(u) = watcher.lock().unwrap().clone() {
                return Some(u);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        None
    })
    .await
    .map_err(|e| e.to_string())?;

    let _ = win.close();
    result.ok_or_else(|| "sin captura válida (timeout)".to_string())
}

/// Abre en el gestor de archivos la carpeta donde se escriben los registros (la crea si aún no existe).
#[tauri::command]
fn abrir_registros(app: AppHandle) -> Result<(), String> {
    let carpeta = app.path().app_log_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&carpeta).map_err(|e| format!("no se pudo crear la carpeta de registros: {}", e.kind()))?;
    plataforma::abrir_carpeta(&carpeta)
}

/// Vuelve a abrir la app después de instalar una versión nueva. En Windows no llega a usarse: el instalador la cierra y la
/// abre. En Linux instalar solo cambia el AppImage, y lo que sigue en marcha es la versión anterior.
#[tauri::command]
fn reiniciar(app: AppHandle) {
    VOLVER_A_ABRIR.store(true, Ordering::Relaxed);
    app.exit(0);
}

/// Lo último antes de terminar. No es `AppHandle::restart` porque repite los
/// argumentos: la app que arrancó oculta con la sesión volvería a abrirse oculta después de pulsar «Actualizar».
fn volver_a_abrir(app: &AppHandle) {
    // Si no se suelta ya, la que se abre encuentra esta todavía en marcha y se cierra.
    tauri_plugin_single_instance::destroy(app);
    let abierta = tauri::process::current_binary(&app.env()).and_then(|ruta| {
        let mut orden = std::process::Command::new(ruta);
        plataforma::entorno_del_sistema(&mut orden);
        orden.spawn()
    });
    if let Err(e) = abierta {
        log::error!("[actualizacion] no se pudo volver a abrir la app: {}", e.kind());
    }
}

/// Antes de que Tauri abra la ventana (que bloquea su carpeta de datos): pasa los datos de la app desde su nombre
/// anterior. Aún no hay registro, así que un fallo va a la salida de error y la app arranca igual.
fn migrar_nombre_anterior() {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
    match migracion::migrar_carpeta(std::path::Path::new(&local)) {
        Ok(true) => eprintln!("[migracion] datos movidos a la carpeta nueva"),
        Ok(false) => {}
        Err(e) => eprintln!("[migracion] no se pudo mover la carpeta de datos (¿sigue abierta la app anterior?): {e}"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    plataforma::preparar_memoria();
    plataforma::preparar_entorno();
    if plataforma::HUBO_NOMBRE_ANTERIOR {
        migrar_nombre_anterior();
    }
    tauri::Builder::default()
        .manage(mpv::EstadoMpv::default())
        // Una sola instancia (debe registrarse el primero): abrir la app otra vez trae al frente la que ya
        // está. Dos a la vez duplicarían la sincronización y los avisos, y escribirían la misma base.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| bandeja::mostrar_principal(app)))
        // Inicio con Windows (lo activa el usuario en Ajustes): arranca escondida en la bandeja.
        .plugin(tauri_plugin_autostart::Builder::new().arg(bandeja::ARG_OCULTA).build())
        // Recuerda tamaño, posición y maximizado de la ventana principal. La pantalla completa no se guarda
        // (es del Reproductor) y las ventanas ocultas del resolutor quedan fuera.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(plataforma::ESTADO_DE_VENTANA)
                .with_filter(|etiqueta| etiqueta == "main")
                .build(),
        )
        // Registro a archivo: la app instalada no tiene consola, así que sin esto el detalle de cualquier
        // fallo se pierde. Va a la carpeta de registros de la app, con un archivo anterior de reserva.
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: Some("mado".into()) }),
                ])
                .level(log::LevelFilter::Info)
                .max_file_size(1024 * 1024)
                .rotation_strategy(RotationStrategy::KeepSome(2))
                .timezone_strategy(TimezoneStrategy::UseLocal)
                .build(),
        )
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        // Actualizaciones firmadas: la clave pública y el endpoint están en `tauri.conf.json`. La comprobación y la
        // instalación las pide la interfaz (nunca durante una reproducción) y la firma se verifica antes de instalar.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            if let Err(e) = plataforma::preparar_proceso() {
                log::warn!("[plataforma] límite de archivos abiertos: {e}");
            }
            mpv::preparar_ventana(app.handle());
            if let Err(e) = plataforma::recordar_tamano(app.handle()) {
                log::warn!("[plataforma] no se recordará el tamaño de la ventana: {e}");
            }
            // La base vive en el directorio de datos locales de la app (no Roaming). Si no se puede
            // abrir (p. ej. es de una versión más nueva), la app arranca igual y cada comando de
            // datos devuelve ese motivo: los datos nunca impiden ver un episodio.
            let conexion = app
                .path()
                .app_local_data_dir()
                .map_err(|e| e.to_string())
                .and_then(|dir| {
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    datos::abrir(&dir.join(datos::NOMBRE_BASE)).map_err(|e| e.to_string())
                });
            if let Err(motivo) = &conexion {
                log::error!("[datos] no disponible: {motivo}");
            }
            if plataforma::HUBO_NOMBRE_ANTERIOR {
                for aviso in migracion::migrar_credenciales(&migracion::AlmacenReal) {
                    log::warn!("[migracion] credenciales: {aviso}");
                }
            }
            app.manage(datos::comandos::Datos(Mutex::new(conexion)));
            app.manage(descargas::servicio::arrancar(app.handle().clone()));
            // Sin icono la app sigue sirviendo (solo no podría esconderse en la bandeja): no impide arrancar.
            let oculta = std::env::args().any(|a| a == bandeja::ARG_OCULTA);
            if let Err(e) = bandeja::crear(app, oculta) {
                log::error!("[bandeja] no se pudo crear el icono: {e}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            resolve_webview,
            abrir_registros,
            reiniciar,
            bandeja::bandeja_visible,
            datos::comandos::estado_datos,
            datos::comandos::guardar_progreso,
            datos::comandos::marcar_visto,
            datos::comandos::progreso_de,
            datos::comandos::progreso_de_serie,
            datos::comandos::episodios_vistos,
            datos::comandos::continuar_viendo,
            datos::comandos::descartar_progreso,
            datos::comandos::desmarcar_visto,
            datos::comandos::leer_ajuste,
            datos::comandos::guardar_ajuste,
            datos::comandos::estado_serie,
            datos::comandos::fijar_estado,
            datos::comandos::es_favorito,
            datos::comandos::alternar_favorito,
            datos::comandos::listar_biblioteca,
            datos::comandos::listar_historial,
            datos::comandos::guardar_media,
            datos::comandos::leer_media,
            datos::comandos::fijar_vinculo,
            datos::comandos::vinculo_con_media,
            datos::comandos::pendientes_emparejar,
            datos::comandos::reintentar_ningunos,
            datos::comandos::vinculos_auto,
            datos::comandos::guardar_emision,
            datos::comandos::emision_entre,
            datos::comandos::fuente_obra_leer,
            datos::comandos::fuente_obra_guardar,
            datos::comandos::resumenes_vinculados,
            datos::comandos::previsualizar_copia,
            datos::comandos::importar_copia,
            datos::comandos::series_para_sync,
            datos::comandos::aplicar_bajadas,
            datos::comandos::avisos_candidatas,
            datos::comandos::avisos_guardar,
            datos::comandos::tmdb_leer,
            datos::comandos::tmdb_guardar,
            datos::comandos::episodios_leer,
            datos::comandos::episodios_guardar,
            datos::comandos::intro_leer,
            datos::comandos::intro_guardar,
            datos::comandos::exportar_copia,
            datos::comandos::crear_respaldo,
            datos::comandos::carpeta_respaldos,
            datos::comandos::limpiar_cache_tmdb,
            datos::comandos::restaurar_copia,
            datos::comandos::guardar_cuenta,
            datos::comandos::leer_cuenta,
            datos::comandos::borrar_cuenta,
            datos::comandos::marcar_sincronizada,
            token::guardar_token_anilist,
            token::leer_token_anilist,
            token::borrar_token_anilist,
            token::guardar_clave_tmdb,
            token::leer_clave_tmdb,
            token::borrar_clave_tmdb,
            descargas::comandos::descargas_listar,
            descargas::comandos::descargas_encolar,
            descargas::comandos::descargas_pausar_todo,
            descargas::comandos::descargas_pausar,
            descargas::comandos::descargas_reanudar,
            descargas::comandos::descargas_cancelar,
            descargas::comandos::descargas_borrar,
            descargas::comandos::descargas_resolutor_listo,
            descargas::comandos::descargas_entregar,
            descargas::comandos::descargas_carpeta,
            descargas::comandos::elegir_carpeta_descargas,
            descargas::comandos::abrir_carpeta_descargas,
            mpv::comandos::mpv_iniciar,
            mpv::comandos::mpv_fijar,
            mpv::comandos::mpv_cargar,
            mpv::comandos::mpv_saltar,
            mpv::comandos::cargar_descarga,
            mpv::comandos::mpv_detener,
            mpv::comandos::mpv_cerrar,
        ])
        .build(tauri::generate_context!())
        .expect("error al construir la aplicación de Tauri")
        .run(|app, evento| {
            mpv::al_salir(app, &evento);
            if matches!(evento, RunEvent::Exit) && VOLVER_A_ABRIR.load(Ordering::Relaxed) {
                volver_a_abrir(app);
            }
        });
}
