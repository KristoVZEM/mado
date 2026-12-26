# app — la aplicación de Mado

Tauri 2 + Svelte 5 + TypeScript. El núcleo de fuentes es `../core` (se importa por ruta
relativa, sin build). La reproducción usa libmpv en Windows y Linux, y Media3 en Android.

## Requisitos

- Node 24 y Rust. En Windows, además, las herramientas de compilación de C++ de Visual Studio. En Linux, los paquetes
  de desarrollo que instala el trabajo «Rust (Linux)» de `.github/workflows/ci.yml`.
- libmpv en `src-tauri/lib/` (no se versiona): `libmpv-2.dll` en Windows y `libmpv.so.2` en Linux. Para obtener la que
  usa el proyecto, fijada por hash, ejecuta desde la raíz del repo `node scripts/descargar-libmpv.ts`. El hash y la
  versión están en `deps/libmpv.json`; la de Linux se compila con `deps/libmpv-linux/`.
- Para Android: Java 21, el SDK y el NDK 28.2, con `ANDROID_HOME`, `NDK_HOME` y el destino `aarch64-linux-android` de Rust.

## Comandos

- `npm install`, luego `npm run tauri dev` para ejecutar la aplicación.
- `npm test`: pruebas de la lógica pura de `src/lib` (sin ventana ni red).
- `npm run check`: tipos de TypeScript y Svelte. `npm run build`: construye el frontend.
- `cd src-tauri && cargo test`: pruebas de la capa de datos (SQLite, migraciones, importación y copias) y de `resolver.rs` (reglas de confianza del WebView). `cargo clippy` debe quedar limpio.
- `npm run tauri build`: genera el instalador NSIS o el AppImage en `src-tauri/target/release/bundle/`.
- `npx tauri android dev` y `npx tauri android build --apk --target aarch64`: lo mismo en Android.

## Controles del reproductor

Espacio o clic en la imagen: pausa. ← →: −10 s / +10 s. S: +85 s (saltar el opening).
↑ ↓: volumen. M: silencio. 0-9: saltar a esa décima del episodio (5 = la mitad).
N / P: episodio siguiente / anterior. F o doble clic: pantalla completa.
Esc: volver a la ficha. Los controles se ocultan a los 3 s sin mover el ratón.

## Seguridad

La URL de stream que captura el WebView oculto la escribe una página de terceros: se valida
en Rust (`resolver.rs`) antes de dársela a mpv. `plugin-http` solo puede llamar a los hosts
listados en `src-tauri/capabilities/` (la fuente, Zilla, AniList y TMDB). El token
de AniList y la clave de TMDB se guardan en el almacén de credenciales de cada sistema, no en la base.
