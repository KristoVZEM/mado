//! HTTP y archivo. No decide reintentos (eso es `politica` + `servicio`): devuelve el fallo y deja anotado lo escrito.

use super::destino::Destino;
use super::m3u8::{ListaHls, analizar};
use super::politica::Fallo;
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;
use tauri::Url;
use tauri_plugin_http::reqwest;

pub const MAX_SEGMENTO: u64 = 50 * 1024 * 1024;
pub const MAX_EPISODIO: u64 = 4 * 1024 * 1024 * 1024;
pub const MAX_LISTA: u64 = 1024 * 1024;
pub const PAUSA_SEGMENTOS: Duration = Duration::from_millis(250);
pub const CADA_SYNC: usize = 10;
const CONEXION: Duration = Duration::from_secs(5);
const LECTURA: Duration = Duration::from_secs(30);

#[derive(Clone, Default)]
pub struct Control(Arc<AtomicU8>);

impl Control {
    pub fn pausar(&self) { self.0.store(1, Ordering::SeqCst) }
    pub fn cancelar(&self) { self.0.store(2, Ordering::SeqCst) }
    fn comprobar(&self) -> Result<(), Fallo> {
        match self.0.load(Ordering::SeqCst) {
            0 => Ok(()),
            1 => Err(Fallo::Pausada),
            _ => Err(Fallo::Cancelada),
        }
    }
}

pub struct Motor {
    cliente: reqwest::Client,
    destino: Arc<dyn Destino>,
    user_agent: String,
    pausa: Duration,
}

fn disco(e: std::io::Error) -> Fallo {
    Fallo::Disco(e.kind().to_string())
}

impl Motor {
    pub fn nuevo(destino: Arc<dyn Destino>, user_agent: String) -> Result<Motor, String> {
        Self::nuevo_con_plazos(destino, user_agent, LECTURA, PAUSA_SEGMENTOS)
    }

    pub fn nuevo_con_plazos(destino: Arc<dyn Destino>, user_agent: String, lectura: Duration, pausa: Duration) -> Result<Motor, String> {
        let cliente = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONEXION)
            .read_timeout(lectura)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Motor { cliente, destino, user_agent, pausa })
    }

    /// GET con las cabeceras del destino; devuelve la respuesta ya comprobada (admitida y 2xx).
    async fn pedir(&self, url: &Url) -> Result<reqwest::Response, Fallo> {
        if !self.destino.admite(url) {
            return Err(Fallo::Formato("destino no admitido".into()));
        }
        let mut p = self.cliente.get(url.clone()).header("user-agent", &self.user_agent);
        for (n, v) in self.destino.cabeceras(url) {
            p = p.header(n, v);
        }
        let r = p.send().await.map_err(|_| Fallo::SinRespuesta)?;
        let codigo = r.status().as_u16();
        if !(200..300).contains(&codigo) {
            return Err(Fallo::Http(codigo));
        }
        Ok(r)
    }

    /// GET que lee como mucho `tope` bytes.
    async fn obtener(&self, url: &Url, tope: u64, control: &Control) -> Result<Vec<u8>, Fallo> {
        let mut r = self.pedir(url).await?;
        // Se guarda antes de leer: tras consumir el cuerpo, `content_length()` ya no devuelve el valor de la cabecera.
        let esperado = r.content_length();
        if esperado.is_some_and(|l| l > tope) {
            return Err(Fallo::Formato("respuesta demasiado grande".into()));
        }
        let mut cuerpo = Vec::with_capacity(esperado.unwrap_or(0) as usize);
        while let Some(trozo) = r.chunk().await.map_err(|_| Fallo::SinRespuesta)? {
            control.comprobar()?;
            cuerpo.extend_from_slice(&trozo);
            if cuerpo.len() as u64 > tope {
                return Err(Fallo::Formato("respuesta demasiado grande".into()));
            }
        }
        if esperado.is_some_and(|l| l != cuerpo.len() as u64) {
            return Err(Fallo::SinRespuesta);
        }
        Ok(cuerpo)
    }

    pub async fn pedir_lista(&self, url: &Url) -> Result<ListaHls, Fallo> {
        let cuerpo = self.obtener(url, MAX_LISTA, &Control::default()).await?;
        let texto = String::from_utf8(cuerpo).map_err(|_| Fallo::Formato("lista HLS no es texto".into()))?;
        analizar(&texto, url).map_err(Fallo::Formato)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn bajar_hls(
        &self,
        lista: &ListaHls,
        parcial: &Path,
        desde_hechos: usize,
        desde_bytes: u64,
        control: &Control,
        progreso: &mut (dyn FnMut(usize, u64) + Send),
        anotar: &mut (dyn FnMut(usize, u64) + Send),
    ) -> Result<u64, Fallo> {
        let mut archivo = abrir_parcial(parcial, desde_hechos, desde_bytes)?;
        // Con `desde_hechos == 0` el archivo se recrea vacío y se vuelve a bajar el init: `desde_bytes` se ignora.
        let mut bytes = if desde_hechos == 0 { 0 } else { desde_bytes };
        if desde_hechos == 0 {
            let init = self.obtener(&lista.init, MAX_SEGMENTO, control).await?;
            if init.get(4..8) != Some(b"ftyp") {
                return Err(Fallo::Formato("el init no es MP4".into()));
            }
            archivo.write_all(&init).map_err(disco)?;
            bytes += init.len() as u64;
        }
        let mut sin_sync = 0usize;
        for (i, url) in lista.segmentos.iter().enumerate().skip(desde_hechos) {
            let r = async {
                control.comprobar()?;
                let s = self.obtener(url, MAX_SEGMENTO, control).await?;
                if !matches!(s.get(4..8), Some(b"styp") | Some(b"moof")) {
                    return Err(Fallo::Formato("el segmento no es fMP4".into()));
                }
                if bytes + s.len() as u64 > MAX_EPISODIO {
                    return Err(Fallo::Formato("el episodio supera el tope".into()));
                }
                Ok(s)
            }
            .await;
            let s = match r {
                Ok(s) => s,
                Err(f) => {
                    // Lo escrito hasta aquí queda en disco y anotado: el reintento sigue por el segmento `i`.
                    archivo.sync_data().map_err(disco)?;
                    anotar(i, bytes);
                    return Err(f);
                }
            };
            archivo.write_all(&s).map_err(disco)?;
            bytes += s.len() as u64;
            sin_sync += 1;
            progreso(i + 1, bytes);
            if sin_sync >= CADA_SYNC {
                archivo.sync_data().map_err(disco)?;
                anotar(i + 1, bytes);
                sin_sync = 0;
            }
            tokio::time::sleep(self.pausa).await;
        }
        archivo.sync_all().map_err(disco)?;
        anotar(lista.segmentos.len(), bytes);
        Ok(bytes)
    }

    /// MP4Upload: siempre desde 0 (sin `Range`).
    pub async fn bajar_mp4(&self, url: &Url, parcial: &Path, control: &Control, progreso: &mut (dyn FnMut(usize, u64) + Send)) -> Result<u64, Fallo> {
        let mut r = self.pedir(url).await?;
        let esperado = r.content_length();
        if esperado.is_some_and(|l| l > MAX_EPISODIO) {
            return Err(Fallo::Formato("el episodio supera el tope".into()));
        }
        // Los primeros 8 bytes se acumulan hasta poder comprobar `ftyp` sin depender de cómo llegue el cuerpo en
        // trozos; el `.part` solo se crea cuando la firma es válida.
        let mut prefijo: Vec<u8> = Vec::with_capacity(8);
        let mut archivo: Option<File> = None;
        let mut bytes = 0u64;
        while let Some(trozo) = r.chunk().await.map_err(|_| Fallo::SinRespuesta)? {
            control.comprobar()?;
            let mut resto: &[u8] = &trozo;
            if archivo.is_none() {
                let falta = 8 - prefijo.len();
                let toma = falta.min(resto.len());
                prefijo.extend_from_slice(&resto[..toma]);
                resto = &resto[toma..];
                if prefijo.len() < 8 {
                    continue;
                }
                if &prefijo[4..8] != b"ftyp" {
                    return Err(Fallo::Formato("no es un MP4".into()));
                }
                let mut f = File::create(parcial).map_err(disco)?;
                f.write_all(&prefijo).map_err(disco)?;
                bytes = 8;
                archivo = Some(f);
            }
            if let Some(f) = archivo.as_mut() {
                f.write_all(resto).map_err(disco)?;
            }
            bytes += resto.len() as u64;
            if bytes > MAX_EPISODIO {
                return Err(Fallo::Formato("el episodio supera el tope".into()));
            }
            progreso(0, bytes);
        }
        // Cuerpo vacío: corte. Cuerpo no vacío de menos de 8 bytes que terminó limpio: no es un MP4.
        let Some(archivo) = archivo else {
            return Err(if prefijo.is_empty() || esperado.is_some_and(|l| l != prefijo.len() as u64) {
                Fallo::SinRespuesta
            } else {
                Fallo::Formato("no es un MP4".into())
            });
        };
        if esperado.is_some_and(|l| l != bytes) {
            return Err(Fallo::SinRespuesta);
        }
        archivo.sync_all().map_err(disco)?;
        Ok(bytes)
    }
}

/// Desde 0: crea (trunca). Si no: abre, comprueba que mide al menos `bytes`, recorta y se pone al final.
fn abrir_parcial(parcial: &Path, hechos: usize, bytes: u64) -> Result<File, Fallo> {
    if hechos == 0 {
        return File::create(parcial).map_err(disco);
    }
    let mut f = OpenOptions::new().write(true).open(parcial).map_err(disco)?;
    let tam = f.metadata().map_err(disco)?.len();
    if tam < bytes {
        return Err(Fallo::Formato("el .part es más corto que lo anotado".into()));
    }
    f.set_len(bytes).map_err(disco)?;
    f.seek(SeekFrom::End(0)).map_err(disco)?;
    Ok(f)
}

const INTENTOS_RENOMBRAR: u32 = 3;
const ESPERA_RENOMBRAR: Duration = Duration::from_millis(200);

/// Renombra `.part` → `.mp4` sin sobrescribir (en Windows `fs::rename` reemplazaría el destino).
pub async fn terminar(parcial: &Path, final_: &Path) -> Result<(), Fallo> {
    terminar_con(parcial, final_, |a, b| std::fs::rename(a, b), ESPERA_RENOMBRAR).await
}

/// Un antivirus o el indexador pueden retener el archivo un instante en Windows (`PermissionDenied` o violación de
/// uso compartido): se reintenta hasta `INTENTOS_RENOMBRAR` veces. Si el destino existe no se reintenta nunca.
async fn terminar_con(
    parcial: &Path,
    final_: &Path,
    mut renombrar: impl FnMut(&Path, &Path) -> std::io::Result<()>,
    espera: Duration,
) -> Result<(), Fallo> {
    let mut intento = 1;
    loop {
        if final_.exists() {
            return Err(Fallo::Disco("el archivo final ya existe".into()));
        }
        match renombrar(parcial, final_) {
            Ok(()) => return Ok(()),
            Err(e) if intento < INTENTOS_RENOMBRAR && es_transitorio(&e) => {
                log::info!("[descargas] renombrado retenido ({e}); intento {intento}");
                intento += 1;
                tokio::time::sleep(espera).await;
            }
            Err(e) => return Err(disco(e)),
        }
    }
}

fn es_transitorio(e: &std::io::Error) -> bool {
    // 32 = ERROR_SHARING_VIOLATION, 5 = ERROR_ACCESS_DENIED.
    e.kind() == std::io::ErrorKind::PermissionDenied || matches!(e.raw_os_error(), Some(32 | 5))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::descargas::destino::DestinoPrueba;
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    #[derive(Clone)]
    enum Respuesta { Ok(Vec<u8>), Codigo(u16), Redirige(String), Corta, Lenta(Vec<u8>), Trozos(Vec<Vec<u8>>) }

    struct Servidor { puerto: u16, rutas: Arc<Mutex<HashMap<String, Respuesta>>>, vistas: Arc<Mutex<Vec<(String, String)>>> }

    fn servidor(rutas: HashMap<String, Respuesta>) -> Servidor {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let puerto = l.local_addr().unwrap().port();
        let rutas = Arc::new(Mutex::new(rutas));
        let vistas = Arc::new(Mutex::new(Vec::new()));
        let (r2, v2) = (rutas.clone(), vistas.clone());
        std::thread::spawn(move || {
            for c in l.incoming() {
                let Ok(mut c) = c else { continue };
                let mut buf = [0u8; 8192];
                let n = c.read(&mut buf).unwrap_or(0);
                let peticion = String::from_utf8_lossy(&buf[..n]).to_string();
                let ruta = peticion.split_whitespace().nth(1).unwrap_or("/").to_string();
                let referer = peticion.lines().find_map(|l| l.strip_prefix("referer: ")).unwrap_or("").to_string();
                v2.lock().unwrap().push((ruta.clone(), referer));
                let r = r2.lock().unwrap().get(&ruta).cloned().unwrap_or(Respuesta::Codigo(404));
                let cab = |codigo: u16, largo: usize| format!("HTTP/1.1 {codigo} X\r\ncontent-length: {largo}\r\nconnection: close\r\n\r\n");
                match r {
                    Respuesta::Ok(b) => { let _ = c.write_all(cab(200, b.len()).as_bytes()); let _ = c.write_all(&b); }
                    Respuesta::Codigo(k) => { let _ = c.write_all(cab(k, 0).as_bytes()); }
                    Respuesta::Redirige(a) => { let _ = c.write_all(format!("HTTP/1.1 302 X\r\nlocation: {a}\r\ncontent-length: 0\r\n\r\n").as_bytes()); }
                    Respuesta::Corta => { let _ = c.write_all(cab(200, 1000).as_bytes()); let _ = c.write_all(&[0u8; 10]); }
                    Respuesta::Trozos(ts) => {
                        let total: usize = ts.iter().map(Vec::len).sum();
                        let _ = c.write_all(cab(200, total).as_bytes());
                        for t in ts { let _ = c.write_all(&t); let _ = c.flush(); std::thread::sleep(Duration::from_millis(100)); }
                    }
                    Respuesta::Lenta(b) => { let _ = c.write_all(cab(200, b.len()).as_bytes()); std::thread::sleep(Duration::from_secs(3)); let _ = c.write_all(&b); }
                }
            }
        });
        Servidor { puerto, rutas, vistas }
    }

    fn init() -> Vec<u8> { let mut v = b"\0\0\0\x20ftypiso5".to_vec(); v.resize(40, 1); v }
    fn seg(i: u8) -> Vec<u8> { let mut v = b"\0\0\0\x18styp".to_vec(); v.resize(100, i); v }

    fn lista(puerto: u16, n: u8) -> String {
        let base = format!("http://127.0.0.1:{puerto}");
        let mut t = format!("#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-MAP:URI=\"{base}/init\"\n");
        for i in 0..n { t.push_str(&format!("#EXTINF:10,\n{base}/s{i}\n")); }
        t + "#EXT-X-ENDLIST\n"
    }

    fn montar(n: u8) -> (Servidor, Motor, tempdir::Carpeta) {
        let mut rutas = HashMap::new();
        rutas.insert("/init".into(), Respuesta::Ok(init()));
        for i in 0..n { rutas.insert(format!("/s{i}"), Respuesta::Ok(seg(i))); }
        let s = servidor(rutas);
        rutas_lista(&s, n);
        let m = Motor::nuevo_con_plazos(Arc::new(DestinoPrueba { puerto: s.puerto }), "UA".into(), Duration::from_secs(1), Duration::ZERO).unwrap();
        (s, m, tempdir::Carpeta::nueva())
    }
    fn rutas_lista(s: &Servidor, n: u8) {
        s.rutas.lock().unwrap().insert("/lista".into(), Respuesta::Ok(lista(s.puerto, n).into_bytes()));
    }
    fn url(s: &Servidor, r: &str) -> Url { Url::parse(&format!("http://127.0.0.1:{}{r}", s.puerto)).unwrap() }

    /// Carpeta temporal propia que se borra al soltarse (sin crates).
    mod tempdir {
        pub struct Carpeta(pub std::path::PathBuf);
        impl Carpeta {
            pub fn nueva() -> Self {
                let p = std::env::temp_dir().join(format!("mado-motor-{}-{}", std::process::id(),
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
                std::fs::create_dir_all(&p).unwrap();
                Carpeta(p)
            }
        }
        impl Drop for Carpeta { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    }

    fn rt() -> tokio::runtime::Runtime { tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap() }

    #[test]
    fn baja_una_lista_entera_concatenando_init_y_segmentos_con_las_cabeceras() {
        let (s, m, dir) = montar(3);
        let parcial = dir.0.join("x.mp4.part");
        let mut anotados = Vec::new();
        let total = rt().block_on(async {
            let l = m.pedir_lista(&url(&s, "/lista")).await.unwrap();
            m.bajar_hls(&l, &parcial, 0, 0, &Control::default(), &mut |_, _| {}, &mut |h, b| anotados.push((h, b))).await
        }).unwrap();
        let mut esperado = init();
        for i in 0..3 { esperado.extend(seg(i)); }
        assert_eq!(std::fs::read(&parcial).unwrap(), esperado);
        assert_eq!(total, esperado.len() as u64);
        assert_eq!(anotados.last(), Some(&(3, esperado.len() as u64)));
        assert!(s.vistas.lock().unwrap().iter().all(|(_, r)| r == "https://prueba/"), "todas con referer");
    }

    /// `C:\x` → `\\localhost\C$\x` (recurso administrativo: hace falta una cuenta con permiso).
    fn a_unc(p: &Path) -> std::path::PathBuf {
        let t = p.to_str().unwrap();
        let (unidad, resto) = t.split_once(':').unwrap();
        std::path::PathBuf::from(format!("\\\\localhost\\{unidad}${resto}"))
    }

    #[test]
    #[ignore = "escribe por \\\\localhost\\C$ (recurso administrativo); cargo test -- --ignored"]
    fn baja_y_termina_en_una_ruta_unc_con_espacios_y_coma() {
        let (s, m, dir) = montar(3);
        let carpeta = a_unc(&dir.0).join("mado unc, prueba");
        std::fs::create_dir_all(&carpeta).unwrap();
        let (parcial, final_) = (carpeta.join("X - 01.mp4.part"), carpeta.join("X - 01.mp4"));
        rt().block_on(async {
            let l = m.pedir_lista(&url(&s, "/lista")).await.unwrap();
            m.bajar_hls(&l, &parcial, 0, 0, &Control::default(), &mut |_, _| {}, &mut |_, _| {}).await.unwrap();
            terminar(&parcial, &final_).await.unwrap();
        });
        let mut esperado = init();
        for i in 0..3 { esperado.extend(seg(i)); }
        assert_eq!(std::fs::read(&final_).unwrap(), esperado);
        assert!(!parcial.exists());
    }

    #[test]
    fn reanuda_desde_lo_anotado_recortando_lo_que_sobra() {
        let (s, m, dir) = montar(3);
        let parcial = dir.0.join("x.mp4.part");
        let mut bien = init(); bien.extend(seg(0));
        let mut con_basura = bien.clone(); con_basura.extend([9u8; 37]);
        std::fs::write(&parcial, &con_basura).unwrap();
        rt().block_on(async {
            let l = m.pedir_lista(&url(&s, "/lista")).await.unwrap();
            m.bajar_hls(&l, &parcial, 1, bien.len() as u64, &Control::default(), &mut |_, _| {}, &mut |_, _| {}).await
        }).unwrap();
        let mut esperado = bien; esperado.extend(seg(1)); esperado.extend(seg(2));
        assert_eq!(std::fs::read(&parcial).unwrap(), esperado);
        assert!(!s.vistas.lock().unwrap().iter().any(|(r, _)| r == "/s0" || r == "/init"), "no repite lo hecho");
    }

    #[test]
    fn un_403_a_mitad_se_devuelve_con_lo_hecho_anotado() {
        let (s, m, dir) = montar(12);
        s.rutas.lock().unwrap().insert("/s11".into(), Respuesta::Codigo(403));
        let parcial = dir.0.join("x.mp4.part");
        let mut anotados = Vec::new();
        let r = rt().block_on(async {
            let l = m.pedir_lista(&url(&s, "/lista")).await.unwrap();
            m.bajar_hls(&l, &parcial, 0, 0, &Control::default(), &mut |_, _| {}, &mut |h, b| anotados.push((h, b))).await
        });
        assert_eq!(r, Err(Fallo::Http(403)));
        let (h, b) = *anotados.last().unwrap();
        assert_eq!(h, 11, "se anota (con sync) antes de devolver el fallo");
        assert_eq!(std::fs::metadata(&parcial).unwrap().len(), b);
    }

    #[test]
    fn html_con_200_o_segmento_sin_styp_es_formato() {
        let (s, m, dir) = montar(2);
        s.rutas.lock().unwrap().insert("/s1".into(), Respuesta::Ok(b"<html>error</html>".to_vec()));
        let r = rt().block_on(async {
            let l = m.pedir_lista(&url(&s, "/lista")).await.unwrap();
            m.bajar_hls(&l, &dir.0.join("x.part"), 0, 0, &Control::default(), &mut |_, _| {}, &mut |_, _| {}).await
        });
        assert!(matches!(r, Err(Fallo::Formato(_))));
    }

    #[test]
    fn no_sigue_redirecciones() {
        let (s, m, _dir) = montar(1);
        s.rutas.lock().unwrap().insert("/lista".into(), Respuesta::Redirige("http://evil.example/x".into()));
        let r = rt().block_on(m.pedir_lista(&url(&s, "/lista")));
        assert_eq!(r, Err(Fallo::Http(302)));
    }

    #[test]
    fn host_no_admitido_ni_se_pide() {
        let (s, m, _dir) = montar(1);
        let r = rt().block_on(m.pedir_lista(&Url::parse("http://127.0.0.1:1/lista").unwrap()));
        assert!(matches!(r, Err(Fallo::Formato(_))));
        assert!(s.vistas.lock().unwrap().is_empty());
    }

    #[test]
    fn corte_a_mitad_y_lentitud_son_sin_respuesta() {
        let (s, m, dir) = montar(2);
        s.rutas.lock().unwrap().insert("/s0".into(), Respuesta::Corta);
        let l = rt().block_on(m.pedir_lista(&url(&s, "/lista"))).unwrap();
        let r = rt().block_on(m.bajar_hls(&l, &dir.0.join("a.part"), 0, 0, &Control::default(), &mut |_, _| {}, &mut |_, _| {}));
        assert_eq!(r, Err(Fallo::SinRespuesta));
        s.rutas.lock().unwrap().insert("/s0".into(), Respuesta::Lenta(seg(0)));
        let r = rt().block_on(m.bajar_hls(&l, &dir.0.join("b.part"), 0, 0, &Control::default(), &mut |_, _| {}, &mut |_, _| {}));
        assert_eq!(r, Err(Fallo::SinRespuesta), "plazo de lectura de 1 s en la prueba");
    }

    #[test]
    fn cancelar_y_pausar_paran_entre_segmentos() {
        let (s, m, dir) = montar(3);
        let c = Control::default();
        c.cancelar();
        let l = rt().block_on(m.pedir_lista(&url(&s, "/lista"))).unwrap();
        assert_eq!(rt().block_on(m.bajar_hls(&l, &dir.0.join("c.part"), 0, 0, &c, &mut |_, _| {}, &mut |_, _| {})), Err(Fallo::Cancelada));
        c.pausar();
        assert_eq!(rt().block_on(m.bajar_hls(&l, &dir.0.join("d.part"), 0, 0, &c, &mut |_, _| {}, &mut |_, _| {})), Err(Fallo::Pausada));
    }

    #[test]
    fn mp4_directo_exige_ftyp() {
        let (s, m, dir) = montar(1);
        s.rutas.lock().unwrap().insert("/v.mp4".into(), Respuesta::Ok(init()));
        let p = dir.0.join("m.part");
        assert_eq!(rt().block_on(m.bajar_mp4(&url(&s, "/v.mp4"), &p, &Control::default(), &mut |_, _| {})), Ok(40));
        s.rutas.lock().unwrap().insert("/v.mp4".into(), Respuesta::Ok(b"<html>".to_vec()));
        assert!(matches!(rt().block_on(m.bajar_mp4(&url(&s, "/v.mp4"), &p, &Control::default(), &mut |_, _| {})), Err(Fallo::Formato(_))));
    }

    #[test]
    fn reintentar_desde_cero_ignora_desde_bytes_y_el_contador_cuadra_con_el_disco() {
        let (s, m, dir) = montar(2);
        s.rutas.lock().unwrap().insert("/s0".into(), Respuesta::Codigo(403));
        let p = dir.0.join("x.part");
        let l = rt().block_on(m.pedir_lista(&url(&s, "/lista"))).unwrap();
        let mut anotados = Vec::new();
        let r = rt().block_on(m.bajar_hls(&l, &p, 0, 0, &Control::default(), &mut |_, _| {}, &mut |h, b| anotados.push((h, b))));
        assert_eq!(r, Err(Fallo::Http(403)));
        assert_eq!(anotados.last(), Some(&(0, 40)));
        s.rutas.lock().unwrap().insert("/s0".into(), Respuesta::Ok(seg(0)));
        let mut anotados = Vec::new();
        let total = rt().block_on(m.bajar_hls(&l, &p, 0, 40, &Control::default(), &mut |_, _| {}, &mut |h, b| anotados.push((h, b)))).unwrap();
        let mut esperado = init();
        for i in 0..2 { esperado.extend(seg(i)); }
        assert_eq!(std::fs::read(&p).unwrap(), esperado);
        assert_eq!(total, esperado.len() as u64);
        assert_eq!(anotados.last(), Some(&(2, std::fs::metadata(&p).unwrap().len())));
    }

    #[test]
    fn mp4_con_primer_trozo_de_menos_de_8_bytes_vale() {
        let (s, m, dir) = montar(1);
        let todo = init();
        s.rutas.lock().unwrap().insert("/v.mp4".into(), Respuesta::Trozos(vec![todo[..3].to_vec(), todo[3..].to_vec()]));
        let p = dir.0.join("m.part");
        assert_eq!(rt().block_on(m.bajar_mp4(&url(&s, "/v.mp4"), &p, &Control::default(), &mut |_, _| {})), Ok(40));
        assert_eq!(std::fs::read(&p).unwrap(), todo);
    }

    #[test]
    fn mp4_que_no_es_mp4_no_deja_part() {
        let (s, m, dir) = montar(1);
        s.rutas.lock().unwrap().insert("/v.mp4".into(), Respuesta::Ok(b"<html>no es un mp4</html>".to_vec()));
        let p = dir.0.join("m.part");
        assert!(matches!(rt().block_on(m.bajar_mp4(&url(&s, "/v.mp4"), &p, &Control::default(), &mut |_, _| {})), Err(Fallo::Formato(_))));
        assert!(!p.exists());
    }

    #[test]
    fn terminar_no_sobrescribe() {
        let dir = tempdir::Carpeta::nueva();
        let (p, f) = (dir.0.join("a.mp4.part"), dir.0.join("a.mp4"));
        std::fs::write(&p, b"nuevo").unwrap();
        std::fs::write(&f, b"viejo").unwrap();
        assert!(matches!(rt().block_on(terminar(&p, &f)), Err(Fallo::Disco(_))));
        assert_eq!(std::fs::read(&f).unwrap(), b"viejo");
        std::fs::remove_file(&f).unwrap();
        rt().block_on(terminar(&p, &f)).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"nuevo");
        assert!(!p.exists());
    }

    #[test]
    fn terminar_reintenta_si_el_renombrado_esta_retenido_y_no_si_el_destino_existe() {
        use std::io::{Error, ErrorKind};
        let dir = tempdir::Carpeta::nueva();
        let (p, f) = (dir.0.join("a.mp4.part"), dir.0.join("a.mp4"));
        std::fs::write(&p, b"nuevo").unwrap();
        let ms = Duration::from_millis(1);
        // Dos fallos transitorios y luego éxito.
        let mut llamadas = 0;
        let r = rt().block_on(terminar_con(&p, &f, |a, b| {
            llamadas += 1;
            if llamadas < 3 { Err(Error::from(ErrorKind::PermissionDenied)) } else { std::fs::rename(a, b) }
        }, ms));
        assert_eq!((r, llamadas), (Ok(()), 3));
        assert_eq!(std::fs::read(&f).unwrap(), b"nuevo");
        // Siempre retenido: se rinde al tercer intento.
        std::fs::remove_file(&f).unwrap();
        std::fs::write(&p, b"nuevo").unwrap();
        let mut llamadas = 0;
        let r = rt().block_on(terminar_con(&p, &f, |_, _| { llamadas += 1; Err(Error::from(ErrorKind::PermissionDenied)) }, ms));
        assert!(matches!(r, Err(Fallo::Disco(_))));
        assert_eq!(llamadas, 3);
        // Un error que no es transitorio no se reintenta.
        let mut llamadas = 0;
        let r = rt().block_on(terminar_con(&p, &f, |_, _| { llamadas += 1; Err(Error::from(ErrorKind::NotFound)) }, ms));
        assert!(matches!(r, Err(Fallo::Disco(_))));
        assert_eq!(llamadas, 1);
        // Destino existente: falla sin llamar a renombrar.
        std::fs::write(&f, b"viejo").unwrap();
        let mut llamadas = 0;
        let r = rt().block_on(terminar_con(&p, &f, |_, _| { llamadas += 1; Ok(()) }, ms));
        assert!(matches!(r, Err(Fallo::Disco(_))));
        assert_eq!(llamadas, 0);
    }

    #[test]
    fn la_anotacion_intermedia_coincide_con_el_disco() {
        let (s, m, dir) = montar(12);
        let parcial = dir.0.join("x.mp4.part");
        let mut anotados: Vec<(usize, u64, u64)> = Vec::new();
        rt().block_on(async {
            let l = m.pedir_lista(&url(&s, "/lista")).await.unwrap();
            m.bajar_hls(&l, &parcial, 0, 0, &Control::default(), &mut |_, _| {}, &mut |h, b| {
                anotados.push((h, b, std::fs::metadata(&parcial).unwrap().len()));
            })
            .await
        })
        .unwrap();
        assert!(anotados.iter().any(|(h, _, _)| *h == 10), "{anotados:?}");
        assert!(anotados.iter().all(|(_, b, disco)| b == disco), "los bytes anotados son los del disco: {anotados:?}");
    }

    #[test]
    fn pausar_a_mitad_deja_anotado_lo_que_hay_en_disco() {
        let (s, m, dir) = montar(12);
        let parcial = dir.0.join("x.mp4.part");
        let c = Control::default();
        let c2 = c.clone();
        let mut anotados = Vec::new();
        let r = rt().block_on(async {
            let l = m.pedir_lista(&url(&s, "/lista")).await.unwrap();
            m.bajar_hls(&l, &parcial, 0, 0, &c, &mut |h, _| if h == 5 { c2.pausar() }, &mut |h, b| anotados.push((h, b))).await
        });
        assert_eq!(r, Err(Fallo::Pausada));
        let (h, b) = *anotados.last().unwrap();
        assert_eq!(h, 5);
        assert_eq!(b, std::fs::metadata(&parcial).unwrap().len());
    }
}
