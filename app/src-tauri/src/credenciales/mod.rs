//! Dónde se guardan el token de AniList y la clave de TMDB en cada sistema. Ningún mensaje de error incluye el valor.

#[cfg(target_os = "android")]
mod keystore;
#[cfg(desktop)]
mod llavero;

#[cfg(target_os = "android")]
pub(crate) use keystore::*;
#[cfg(desktop)]
pub(crate) use llavero::*;
