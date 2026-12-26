//! Lo que cambia según el sistema. Fuera de aquí y de `mpv/` no hay `cfg` de sistema, salvo el de `datos/copia`.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "android")]
pub(crate) use android::*;
#[cfg(target_os = "linux")]
pub(crate) use linux::*;
#[cfg(unix)]
pub(crate) use unix::*;
#[cfg(windows)]
pub(crate) use windows::*;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hay_espacio_en_la_carpeta_temporal() {
        assert!(espacio_libre(&std::env::temp_dir()).unwrap() > 0);
    }

    #[test]
    fn abrir_una_carpeta_que_no_existe_da_error() {
        let ruta = std::env::temp_dir().join("mado-no-existe-seguro");
        assert_eq!(abrir_carpeta(&ruta).unwrap_err(), "la carpeta no existe");
    }

    #[test]
    fn preparar_el_proceso_no_falla() {
        preparar_proceso().unwrap();
    }
}
