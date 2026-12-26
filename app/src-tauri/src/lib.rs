#[cfg(target_os = "android")]
mod actualizacion;
#[cfg(target_os = "android")]
mod archivos;
#[cfg(desktop)]
mod bandeja;
mod credenciales;
mod datos;
// En Android aún no hay descargas: el módulo se compila (lo usan `datos` y el resolutor) pero no se arranca.
#[cfg_attr(mobile, allow(dead_code))]
mod descargas;
mod enlace;
#[cfg(desktop)]
mod escritorio;
#[cfg(desktop)]
mod migracion;
#[cfg(desktop)]
mod mpv;
mod plataforma;
#[cfg(test)]
mod pruebas_comunes;
// Parte de las reglas es solo de mpv, que en Android no existe.
#[cfg_attr(mobile, allow(dead_code))]
mod reglas_video;
mod resolver;
mod token;
#[cfg(target_os = "android")]
mod video;

use std::sync::Mutex;
use tauri::Manager;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(desktop)]
    escritorio::antes_de_empezar();
    let app = tauri::Builder::default().manage(enlace::Pendiente::default());
    #[cfg(desktop)]
    let app = escritorio::complementos(app);
    #[cfg(target_os = "android")]
    let app = app
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(actualizacion::complemento())
        .plugin(archivos::complemento())
        .plugin(credenciales::complemento())
        .plugin(plataforma::complemento())
        .plugin(video::complemento());
    app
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
        .setup(|app| {
            #[cfg(desktop)]
            escritorio::preparar_ventana(app.handle());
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
            app.manage(datos::comandos::Datos(Mutex::new(conexion)));
            #[cfg(desktop)]
            escritorio::arrancar(app);
            #[cfg(target_os = "android")]
            enlace::escuchar(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(desktop)]
            escritorio::resolve_webview,
            #[cfg(desktop)]
            escritorio::abrir_registros,
            #[cfg(desktop)]
            escritorio::reiniciar,
            #[cfg(desktop)]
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
            enlace::anilist_autorizar,
            enlace::anilist_retorno,
            token::guardar_token_anilist,
            token::leer_token_anilist,
            token::borrar_token_anilist,
            token::guardar_clave_tmdb,
            token::leer_clave_tmdb,
            token::borrar_clave_tmdb,
            #[cfg(desktop)]
            descargas::comandos::descargas_listar,
            #[cfg(desktop)]
            descargas::comandos::descargas_encolar,
            #[cfg(desktop)]
            descargas::comandos::descargas_pausar_todo,
            #[cfg(desktop)]
            descargas::comandos::descargas_pausar,
            #[cfg(desktop)]
            descargas::comandos::descargas_reanudar,
            #[cfg(desktop)]
            descargas::comandos::descargas_cancelar,
            #[cfg(desktop)]
            descargas::comandos::descargas_borrar,
            #[cfg(desktop)]
            descargas::comandos::descargas_resolutor_listo,
            #[cfg(desktop)]
            descargas::comandos::descargas_entregar,
            #[cfg(desktop)]
            descargas::comandos::descargas_carpeta,
            #[cfg(desktop)]
            descargas::comandos::elegir_carpeta_descargas,
            #[cfg(desktop)]
            descargas::comandos::abrir_carpeta_descargas,
            #[cfg(desktop)]
            mpv::comandos::mpv_iniciar,
            #[cfg(desktop)]
            mpv::comandos::mpv_fijar,
            #[cfg(desktop)]
            mpv::comandos::mpv_cargar,
            #[cfg(desktop)]
            mpv::comandos::mpv_saltar,
            #[cfg(desktop)]
            mpv::comandos::cargar_descarga,
            #[cfg(desktop)]
            mpv::comandos::mpv_detener,
            #[cfg(desktop)]
            mpv::comandos::mpv_cerrar,
            #[cfg(target_os = "android")]
            video::resolve_webview,
            #[cfg(target_os = "android")]
            video::mpv_iniciar,
            #[cfg(target_os = "android")]
            video::mpv_fijar,
            #[cfg(target_os = "android")]
            video::mpv_cargar,
            #[cfg(target_os = "android")]
            video::mpv_saltar,
            #[cfg(target_os = "android")]
            video::mpv_detener,
            #[cfg(target_os = "android")]
            video::mpv_cerrar,
            #[cfg(target_os = "android")]
            video::pantalla_video,
            #[cfg(target_os = "android")]
            video::pantalla_bordes,
            #[cfg(target_os = "android")]
            video::pantalla_iconos,
            #[cfg(target_os = "android")]
            actualizacion::actualizacion_buscar,
            #[cfg(target_os = "android")]
            actualizacion::actualizacion_descargar,
            #[cfg(target_os = "android")]
            actualizacion::actualizacion_instalar,
            #[cfg(target_os = "android")]
            archivos::archivos_elegir_copia,
            #[cfg(target_os = "android")]
            archivos::archivos_elegir_ukiku,
            #[cfg(target_os = "android")]
            archivos::archivos_soltar,
            #[cfg(target_os = "android")]
            archivos::archivos_exportar,
            #[cfg(target_os = "android")]
            archivos::archivos_guardar_registro,
            #[cfg(target_os = "android")]
            archivos::listar_respaldos,
        ])
        .build(tauri::generate_context!())
        .expect("error al construir la aplicación de Tauri")
        .run(|_app, _evento| {
            #[cfg(desktop)]
            escritorio::al_evento(_app, &_evento);
        });
}
