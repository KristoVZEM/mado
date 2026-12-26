# Avisos y créditos

El código de Mado se publica con la licencia MIT (ver [LICENSE](LICENSE)). Este archivo recoge de dónde viene
la inspiración, qué software de terceros usa y qué no se distribuye con el repositorio.

## Sin relación con terceros

Mado es un proyecto personal y no oficial. No tiene relación, aval ni afiliación con Ukiku, AniList, TMDB, AniSkip, mpv ni
con ningún sitio de streaming. Todos los nombres y marcas pertenecen a sus dueños.

## Inspiración: Ukiku

Mado nació como un cliente de escritorio para trabajar con los datos de [Ukiku](https://github.com/jordyamc/UKIKU),
la app Android de Jordy Mendoza (licencia MIT, © 2018 Jordy Alexis Mendoza Caballero). No es un fork: Ukiku está
escrito en Kotlin para Android y Mado en TypeScript, Rust, Svelte y Kotlin, y no se copió código de Ukiku. Lo que Mado toma
de Ukiku son ideas y compatibilidad:

- Importa la copia de seguridad de Ukiku (los archivos JSON `history`, `following` y `favs`) para traer el
  historial, las series seguidas y los favoritos.
- Usa los mismos números de estado de seguimiento que guarda esa copia, y el mismo salto largo de 85 segundos.
- `app/src-tauri/src/capture.js` replica en JavaScript la técnica de Ukiku de vigilar las peticiones de una página
  para encontrar la URL del vídeo.

## Software de terceros

Mado usa, entre otros, estos proyectos, cada uno con su licencia:

| Proyecto | Para qué | Licencia |
|---|---|---|
| [Tauri](https://tauri.app) y sus plugins | Contenedor de escritorio | MIT o Apache-2.0 |
| [Svelte](https://svelte.dev) y [Vite](https://vite.dev) | Interfaz | MIT |
| [SQLite](https://sqlite.org) (vía `rusqlite`) | Datos locales | Dominio público (SQLite) y MIT (`rusqlite`) |
| [mpv](https://mpv.io) (libmpv) | Reproducción | LGPL-2.1 o posterior (compilación con `-Dgpl=false`), con FFmpeg enlazado bajo LGPL 3 |
| [AndroidX y Media3](https://developer.android.com/jetpack/androidx) | Reproducción y ventanas en Android | Apache-2.0 |
| [Zen Kaku Gothic New](https://fonts.google.com/specimen/Zen+Kaku+Gothic+New) (vía `@fontsource`) | Tipografía | SIL OFL 1.1 |
| [AniList](https://anilist.co) | Datos de series y sincronización de la lista | API con sus propios términos de uso |
| [TMDB](https://www.themoviedb.org) | Imágenes de fondo y logos | API con sus propios términos de uso |
| [AniSkip](https://github.com/aniskip/aniskip-api) | Tiempos del opening para el botón «Saltar intro» (opcional) | Código de la API bajo MIT; los tiempos son aportes de su comunidad y solo se guardan en la caché local de cada usuario, nunca se empaquetan |

La lista completa está en `app/src-tauri/Cargo.lock` y `app/package-lock.json`. En el árbol de dependencias de
Rust no hay licencias GPL ni AGPL; las únicas de copyleft de archivo son MPL-2.0, y Mado no modifica esos archivos.

Este producto usa TMDB y sus API, pero no está avalado, certificado ni aprobado de ningún otro modo por TMDB.
Su logotipo (`app/src/assets/tmdb.svg`) es una marca de TMDB y se muestra solo para indicar el origen de esas imágenes: la
licencia de Mado no lo cubre.

El enlace con libmpv es código propio de Mado (`app/src-tauri/src/mpv/`), escrito a partir de la cabecera
`client.h` de mpv, que tiene licencia ISC.

## Qué lleva el instalador

Los instaladores de las releases incluyen una DLL en la carpeta `lib` de la instalación: `libmpv-2.dll`. Es una
biblioteca LGPL que Mado usa como archivo aparte, así que el usuario puede sustituirla por otra versión compatible
reemplazando el archivo. Los textos de las licencias (LGPL 2.1, LGPL 3 y GPL 3,
en la que se apoya la LGPL 3) van en la carpeta `licencias` de la instalación, junto a un `LEEME.txt`.

La compilación de libmpv viene de la variante `lgpl` de [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild),
con las opciones de mpv `-Dgpl=false` y sin `x264`, `x265`, `fdk` ni `rubberband`. Que se compilara así se puede
comprobar en la propia DLL, que lleva incrustadas sus opciones de compilación. Las versiones incluidas en cada
release son:

| Componente | Versión | Código fuente |
|---|---|---|
| mpv | `v0.41.0-1446-g858e0e508` | <https://github.com/mpv-player/mpv> |
| FFmpeg | `N-128416-g5048d707a` | <https://git.ffmpeg.org/ffmpeg.git> |
| Recetas de compilación | variante `lgpl` | <https://github.com/zhongfly/mpv-winbuild> |

El proveedor de la compilación solo conserva sus binarios 30 días. Si alguno de estos enlaces deja de funcionar, abre
una incidencia en este repositorio y se facilitará el código fuente de las versiones indicadas. El propio proveedor
avisa de que no garantiza haber desactivado todos los paquetes incompatibles con LGPL.

### Linux

El AppImage lleva `libmpv.so.2`, una biblioteca LGPL que se compila en este repositorio con la receta de [`deps/libmpv-linux`](deps/libmpv-linux/LEEME.md): mpv con `-Dgpl=false` y FFmpeg sin `--enable-gpl` ni
`--enable-nonfree`. Dentro lleva:

| Componente | Versión | Licencia |
|---|---|---|
| [mpv](https://github.com/mpv-player/mpv) | 0.41.0 | LGPL-2.1 o posterior |
| [FFmpeg](https://ffmpeg.org) | 8.1.4 | LGPL-3.0 o posterior (`--enable-version3`) |
| [libplacebo](https://github.com/haasn/libplacebo) | 7.360.1 | LGPL-2.1 o posterior |
| [OpenSSL](https://www.openssl.org) | 3.5.10 | Apache-2.0 |
| [dav1d](https://code.videolan.org/videolan/dav1d) | 1.5.5 | BSD de 2 cláusulas |
| [libass](https://github.com/libass/libass) | 0.17.5 | ISC |
| [libdisplay-info](https://gitlab.freedesktop.org/emersion/libdisplay-info) | 0.2.0 | MIT |

La biblioteca se publica en la release
[`deps-libmpv-linux-2026-12-25`](https://github.com/KristoVZEM/mado/releases/tag/deps-libmpv-linux-2026-12-25). Junto a ella, `fuentes.tar`
lleva el código fuente exacto, con las sumas SHA-256 y los scripts de compilación.

Para usar otra versión compatible, extrae el AppImage, cambia el archivo y abre Mado desde la carpeta extraída:

```
./Mado_X.Y.Z_amd64.AppImage --appimage-extract
cp mi-libmpv.so.2 squashfs-root/usr/lib/Mado/lib/libmpv.so.2
./squashfs-root/AppRun
```

El AppImage incluye además, sin cambios, las bibliotecas de Ubuntu 24.04 que necesita la ventana: WebKitGTK, GTK 3, GLib y GStreamer (LGPL),
entre otras. La licencia de cada una está dentro, en `usr/share/doc/<paquete>/copyright`, y su código fuente, en
<https://packages.ubuntu.com/source/noble/>.

### Android

El APK no lleva libmpv ni FFmpeg: el vídeo lo reproduce Media3 con los decodificadores del dispositivo. AndroidX, Media3, Material Components y
las bibliotecas de Kotlin van sin cambios, con licencia Apache-2.0. El texto de la licencia va dentro del APK, en `assets/licencias`.

### Desde el código fuente

Sin instalador, se obtiene la misma biblioteca en local con `node scripts/descargar-libmpv.ts`,
que comprueba su SHA-256 contra `deps/libmpv.json`.
