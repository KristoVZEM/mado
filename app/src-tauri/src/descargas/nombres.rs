//! Nombres en disco: saneado para Windows, número del episodio y rutas que nunca salen de la raíz.

use super::Idioma;
use std::path::{Component, Path, PathBuf};

pub const MAX_COMPONENTE: usize = 100;
const RESERVADOS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Un componente de ruta válido en Windows: sin `<>:"/\|?*` ni controles, espacios colapsados, sin punto ni espacio
/// al final, sin nombres reservados y con longitud acotada.
pub fn sanear(texto: &str) -> String {
    let limpio: String = texto
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let mut s = limpio.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.chars().take(MAX_COMPONENTE).collect();
    let s = s.trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() {
        return "Sin título".to_string();
    }
    // Windows reserva el nombre aunque lleve extensión (`CON.2024`, `nul.txt`) y aunque haya espacios antes del punto:
    // cuenta lo que va antes del primer `.`.
    let fin_raiz = s.find('.').unwrap_or(s.len());
    if RESERVADOS.iter().any(|r| r.eq_ignore_ascii_case(s[..fin_raiz].trim_end())) {
        let con_marca = format!("{}_{}", &s[..fin_raiz], &s[fin_raiz..]);
        let acotado: String = con_marca.chars().take(MAX_COMPONENTE).collect();
        return acotado.trim_end_matches(['.', ' ']).to_string();
    }
    s
}

/// Un componente que Windows no reinterpreta: sin `\` ni `:` (separador, flujos alternativos de NTFS, unidades) ni
/// punto o espacio final (Windows los quita al abrir, y el nombre en disco dejaría de coincidir con el de la fila). Se
/// exige en todos los sistemas: así una carpeta de descargas sirve igual en un disco compartido.
fn sin_trampas_de_windows(s: &str) -> bool {
    !s.contains([':', '\\']) && !s.ends_with(['.', ' '])
}

/// `3.0` → `03`, `100.0` → `100`, `12.5` → `12.5`, `12.1` → `12.1`. Nunca se rellena a 3 cifras: así no se mezclan
/// `05` y `005`. Precondición: `numero` es finito y ≥ 0 (lo valida quien llama, p. ej. `datos::descargas::encolar`).
pub fn numero_en_nombre(numero: f64) -> String {
    // `+ 0.0` convierte -0.0 en 0.0 (si no, saldría "-0").
    let numero = numero + 0.0;
    debug_assert!(numero.is_finite() && numero >= 0.0);
    // Display de f64 da la forma más corta que vuelve a leer el mismo valor ("12.1", no "12.09999999999999964").
    let texto = format!("{numero}");
    match texto.split_once('.') {
        Some((entero, decimales)) => format!("{entero:0>2}.{decimales}"),
        None => format!("{texto:0>2}"),
    }
}

pub fn nombre_archivo(carpeta: &str, numero: f64, idioma: Idioma) -> String {
    let dub = if idioma == Idioma::Dub { " (DUB)" } else { "" };
    format!("{carpeta} - {}{dub}.mp4", numero_en_nombre(numero))
}

/// El título saneado, o con ` (2)`, ` (3)`… si `ocupada` dice que ese nombre ya es de otro.
pub fn elegir_carpeta(titulo: &str, ocupada: impl Fn(&str) -> bool) -> String {
    let base = sanear(titulo);
    if !ocupada(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|c| !ocupada(c))
        .expect("rango infinito")
}

fn es_componente_simple(s: &str) -> bool {
    let mut partes = Path::new(s).components();
    matches!((partes.next(), partes.next()), (Some(Component::Normal(_)), None))
}

/// `raiz\carpeta\archivo`, solo si `raiz` es absoluta, `carpeta` y `archivo` son un único componente normal (sin `..`,
/// unidades, separadores, `:` ni punto o espacio final) y el archivo es `.mp4` o `.mp4.part`.
pub fn ruta_en_raiz(raiz: &Path, carpeta: &str, archivo: &str) -> Result<PathBuf, String> {
    if !raiz.is_absolute() {
        return Err("la carpeta de descargas no es una ruta absoluta".into());
    }
    // Ni `..` ni `.` en la raíz: solo prefijo, raíz y componentes normales.
    if !raiz.components().all(|c| matches!(c, Component::Prefix(_) | Component::RootDir | Component::Normal(_))) {
        return Err("la carpeta de descargas contiene componentes no válidos".into());
    }
    if ![carpeta, archivo].iter().all(|c| es_componente_simple(c) && sin_trampas_de_windows(c)) {
        return Err("ruta de descarga no válida".into());
    }
    let minus = archivo.to_ascii_lowercase();
    if !(minus.ends_with(".mp4") || minus.ends_with(".mp4.part")) {
        return Err("solo se escriben archivos .mp4".into());
    }
    Ok(raiz.join(carpeta).join(archivo))
}

pub fn ruta_parcial(final_: &Path) -> PathBuf {
    let mut s = final_.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas_comunes::RAIZ;
    use std::path::Path;

    #[test]
    fn sanear_quita_lo_que_windows_no_admite() {
        assert_eq!(
            sanear("Re:Zero <kara> \"Hajimeru\" / Isekai?*|"),
            "Re Zero kara Hajimeru Isekai"
        );
        assert_eq!(sanear("  Fin con punto... "), "Fin con punto");
        assert_eq!(sanear("a\u{0007}b\tc"), "a b c");
        assert_eq!(sanear("CON"), "CON_");
        assert_eq!(sanear("lpt9"), "lpt9_");
        assert_eq!(sanear("Console"), "Console");
        assert_eq!(sanear(""), "Sin título");
        assert_eq!(sanear("...."), "Sin título");
        assert_eq!(sanear("進撃の巨人"), "進撃の巨人");
        assert_eq!(sanear(&"x".repeat(300)).chars().count(), MAX_COMPONENTE);
        assert_eq!(sanear(".."), "Sin título");
    }

    #[test]
    fn sanear_cubre_reservados_con_extension() {
        assert_eq!(sanear("CON.2024"), "CON_.2024");
        assert_eq!(sanear("nul.txt"), "nul_.txt");
        assert_eq!(sanear("Com1.a.b"), "Com1_.a.b");
        assert_eq!(sanear("CON .x"), "CON _.x", "Windows ignora el espacio antes del punto");
        assert_eq!(sanear("CONSOLE.txt"), "CONSOLE.txt");
        assert_eq!(sanear("a.CON"), "a.CON", "solo cuenta lo que va antes del primer punto");
        let largo = format!("CON.{}", "x".repeat(200));
        assert!(sanear(&largo).starts_with("CON_."));
        assert_eq!(sanear(&largo).chars().count(), MAX_COMPONENTE);
    }

    #[test]
    fn numero_con_dos_cifras_minimo_sin_relleno_a_tres() {
        assert_eq!(numero_en_nombre(3.0), "03");
        assert_eq!(numero_en_nombre(0.0), "00");
        assert_eq!(numero_en_nombre(-0.0), "00");
        assert_eq!(numero_en_nombre(99.0), "99");
        assert_eq!(numero_en_nombre(100.0), "100");
        assert_eq!(numero_en_nombre(1071.0), "1071");
        assert_eq!(numero_en_nombre(12.5), "12.5");
        assert_eq!(numero_en_nombre(7.25), "07.25");
        assert_eq!(numero_en_nombre(12.1), "12.1");
        assert_eq!(numero_en_nombre(7.1), "07.1");
        assert_eq!(numero_en_nombre(0.3), "00.3");
    }

    #[test]
    fn nombre_de_archivo_con_dub() {
        assert_eq!(nombre_archivo("Frieren", 3.0, Idioma::Sub), "Frieren - 03.mp4");
        assert_eq!(nombre_archivo("Frieren", 3.0, Idioma::Dub), "Frieren - 03 (DUB).mp4");
    }

    #[test]
    fn elegir_carpeta_salta_las_ocupadas_sin_distinguir_mayusculas() {
        let ocupadas = ["frieren", "Frieren (2)"];
        let ocupada = |c: &str| ocupadas.iter().any(|o| o.eq_ignore_ascii_case(c));
        assert_eq!(elegir_carpeta("Frieren", ocupada), "Frieren (3)");
        assert_eq!(elegir_carpeta("Dandadan", ocupada), "Dandadan");
    }

    #[test]
    fn ruta_en_raiz_acepta_lo_normal() {
        let r = ruta_en_raiz(Path::new(RAIZ), "Frieren", "Frieren - 03.mp4").unwrap();
        assert_eq!(r, Path::new(RAIZ).join("Frieren").join("Frieren - 03.mp4"));
    }

    #[cfg(windows)]
    #[test]
    fn ruta_en_raiz_acepta_una_carpeta_de_red() {
        let u = ruta_en_raiz(Path::new("\\\\nas\\anime"), "Frieren", "Frieren - 03.mp4").unwrap();
        assert_eq!(u, Path::new("\\\\nas\\anime\\Frieren\\Frieren - 03.mp4"));
    }

    #[test]
    fn ruta_en_raiz_rechaza_escapes_y_extensiones_raras() {
        let raiz = Path::new(RAIZ);
        assert!(ruta_en_raiz(raiz, "..", "x.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "a\\..\\..", "x.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "C:\\Windows", "x.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "Frieren", "x.exe").is_err());
        assert!(ruta_en_raiz(raiz, "Frieren", "..\\x.mp4").is_err());
        assert!(ruta_en_raiz(Path::new("relativa"), "Frieren", "x.mp4").is_err());
        assert!(ruta_en_raiz(&raiz.join("..").join("otra"), "Frieren", "x.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "Frieren", "x.mp4.part").is_ok());
    }

    #[test]
    fn ruta_en_raiz_rechaza_dos_puntos_y_punto_o_espacio_final() {
        let raiz = Path::new(RAIZ);
        assert!(ruta_en_raiz(raiz, "Frieren", "x.mp4:oculto").is_err(), "flujo alternativo de NTFS");
        assert!(ruta_en_raiz(raiz, "Frieren", "x:y.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "Frie:ren", "x.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "Frieren.", "x.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "Frieren ", "x.mp4").is_err());
        assert!(ruta_en_raiz(raiz, "Frieren", "x.mp4 ").is_err());
        assert!(ruta_en_raiz(raiz, "Frieren (2)", "Frieren (2) - 03 (DUB).mp4").is_ok());
    }

    #[test]
    fn ruta_parcial_anade_part() {
        assert_eq!(
            ruta_parcial(Path::new("C:\\a\\b - 03.mp4")),
            Path::new("C:\\a\\b - 03.mp4.part")
        );
    }
}
