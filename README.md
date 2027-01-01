<div align="center">
  <img src="app/src-tauri/icons/128x128.png" alt="Icono de Mado" width="96">
  <h1>Mado</h1>
  <p><strong>Tu biblioteca de anime, tu historial y tu lista de AniList en una app para Windows, Linux y Android.</strong></p>
  <p>
    <a href="https://github.com/KristoVZEM/mado/actions/workflows/ci.yml"><img src="https://github.com/KristoVZEM/mado/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
    <a href="CHANGELOG.md"><img src="https://img.shields.io/github/v/tag/KristoVZEM/mado?label=versi%C3%B3n&sort=semver&filter=v*" alt="Versión"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-blue.svg" alt="Licencia: MIT"></a>
    <img src="https://img.shields.io/badge/plataforma-Windows%20%C2%B7%20Linux%20(beta)%20%C2%B7%20Android%20(beta)-0078d4" alt="Plataformas: Windows, Linux (beta) y Android (beta)">
  </p>
  <p><a href="#instalar">Instalar</a> · <a href="#funciones">Funciones</a> · <a href="#diseño-de-seguridad">Seguridad</a> · <a href="#arquitectura">Arquitectura</a> · <a href="#compilar-y-probar">Compilar</a></p>
</div>

<sub>🇬🇧 Anime library client for Windows, Linux (beta) and Android (beta): local history, AniList sync, built-in playback and offline downloads on desktop. Built with Tauri 2, Svelte 5, Rust and Kotlin. Docs are in Spanish.</sub>

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/capturas/inicio.webp">
  <img src="docs/capturas/video.webp" alt="Animación de presentación: se abre una ventana japonesa, aparece el nombre Mado, se busca una serie en el catálogo y su ficha ofrece continuar por el episodio 4">
</picture>

Cliente para Windows, Linux y Android que reúne tu biblioteca de anime, el historial de episodios y tu lista de
[AniList](https://anilist.co), con reproductor propio.

Busca series, lleva el progreso de cada episodio en una base de datos local, sincroniza la lista con AniList en
ambos sentidos y reproduce el vídeo con [libmpv](https://mpv.io) en el escritorio y con
[Media3](https://developer.android.com/media/media3) en Android. En Windows y Linux también descarga episodios para verlos sin
conexión.

![Inicio de Mado, con la serie destacada y la fila de series que sigues](docs/capturas/inicio.webp)

<table>
  <tr>
    <td><img src="docs/capturas/catalogo.webp" alt="Catálogo con las series populares"></td>
    <td><img src="docs/capturas/ficha.webp" alt="Ficha de una serie con sinopsis, géneros y episodios"></td>
  </tr>
  <tr>
    <td><img src="docs/capturas/biblioteca.webp" alt="Biblioteca con pestañas por estado, búsqueda, filtros y orden"></td>
    <td><img src="docs/capturas/descargas.webp" alt="Episodios descargados, agrupados por serie, con el espacio ocupado y el libre"></td>
  </tr>
  <tr>
    <td><img src="docs/capturas/emision.webp" alt="Agenda semanal de emisión"></td>
    <td><img src="docs/capturas/ajustes-claro.webp" alt="Ajustes de apariencia con el tema claro"></td>
  </tr>
</table>

En Android la interfaz se adapta al móvil y a la tablet:

<table>
  <tr>
    <td><img src="docs/capturas/android-inicio.webp" alt="Inicio de Mado en un móvil Android, con la serie destacada y Continuar viendo"></td>
    <td><img src="docs/capturas/android-ficha.webp" alt="Ficha de una serie en Android, con el botón para continuar y la lista de episodios"></td>
    <td><img src="docs/capturas/android-biblioteca.webp" alt="Biblioteca en Android, con pestañas por estado, búsqueda y filtros"></td>
  </tr>
</table>

<sub>Capturas con una biblioteca de ejemplo. Los pósteres y fondos son de sus respectivos titulares y llegan de AniList y TMDB.</sub>

## Por qué existe

Mado nació para seguir en el PC lo que ya se veía con [Ukiku](https://github.com/jordyamc/UKIKU), una app Android:
el mismo historial, las mismas series seguidas y los mismos favoritos, importados desde su copia de seguridad. Con el
tiempo se volvió un cliente completo. No es un fork de Ukiku: está escrito desde cero en TypeScript, Rust, Svelte y Kotlin
(detalle en [NOTICE.md](NOTICE.md)).

Está en desarrollo (versión 0.x). Se prueba en Windows 11. Las versiones de Linux y Android son **betas**: qué se ha probado y qué no
está en [Instalar en Linux](#linux-beta) y [Instalar en Android](#android-beta).

## Aviso

- Mado es un proyecto no oficial, sin relación con Ukiku, AniList, TMDB, mpv ni
  con ningún sitio de streaming.
- El vídeo se obtiene de una fuente de streaming no oficial de terceros. Este
  repositorio no aloja ni distribuye contenido audiovisual.
- Úsalo bajo tu propia responsabilidad y respeta las leyes y los derechos de
  autor de tu país.
- Los instaladores de Windows y Linux de las [releases](https://github.com/KristoVZEM/mado/releases) llevan la biblioteca libmpv, con
  licencia LGPL (ver [NOTICE.md](NOTICE.md)). También puedes compilar la app tú mismo
  (ver [Compilar](#compilar-y-probar)).

## Funciones

**Ver**

- Catálogo con búsqueda, ficha de cada serie (sinopsis, episodios, series
  relacionadas) y agenda semanal de emisión.
- Reproductor con controles flotantes (atajos más abajo). En Android se maneja con toques y tiene ventana flotante.
- Selector de audio SUB/DUB y de servidor. Si un vídeo falla, la app prueba el
  siguiente servidor desde el mismo segundo.
- Botón «Saltar intro» con los tiempos de [AniSkip](https://github.com/aniskip/aniskip-api). Es opcional y viene apagado.
- Al volver a una ficha o a una sección (Alt+←, botón atrás del ratón o
  «Volver») la página queda donde la dejaste.

<details>
<summary><strong>Atajos del reproductor</strong></summary>

| Tecla | Acción |
|---|---|
| Espacio | Pausa |
| ← → | Salto corto (10 s por defecto) |
| ↑ ↓ | Volumen |
| `S` | Salto largo (85 s por defecto) |
| `M` | Silencio |
| `N` / `P` | Episodio siguiente / anterior |
| `0`-`9` | Saltar a esa décima del episodio |
| `F` o doble clic | Pantalla completa |

</details>

**Descargas (Windows y Linux)**

- Descarga un episodio, los que faltan o los que van desde uno concreto, en SUB o DUB. Bajan de uno en uno y se pausan mientras
  ves algo en streaming.
- Se guardan como vídeos normales (`Serie - 03.mp4`) en la carpeta que elijas, y Mado los reproduce sin conexión.
- La pestaña Descargas muestra la cola y lo ya descargado, con el espacio que ocupa. Nada se borra solo.

**Datos locales**

- Progreso, historial, biblioteca con estados (viendo, considerando,
  completado, dropeado, pausado) y favoritos, en una base SQLite en tu equipo.
- Importación de la copia de seguridad de Ukiku (historial, series seguidas y
  favoritos), mezclando con lo existente o reemplazándolo.
- Copia de seguridad propia: exportar, restaurar y copia automática.
- Sin conexión con la fuente, la biblioteca, el historial, las fichas ya guardadas y los episodios descargados siguen
  funcionando. Si parece un bloqueo de tu proveedor de internet, Mado lo dice.

**AniList y TMDB**

- Datos de AniList: banner, puntuación, próximo episodio y emparejado
  automático de las series con su entrada.
- Sincronización de la lista (estado y episodios vistos) con una cuenta de
  AniList, en ambos sentidos y con vista previa la primera vez. Se conecta con
  un botón: autorizas en el navegador y vuelves a Mado. Las series de tu lista
  que no están en el equipo se buscan y se añaden solas.
- Avisos de episodios nuevos con notificación del sistema. Funcionan mientras la
  app esté abierta; opcionalmente puede quedarse en la bandeja del sistema al
  cerrar y abrirse al iniciar sesión. En Android todavía no hay avisos.
- Fondo y logo de [TMDB](https://www.themoviedb.org) usando tu propia clave de
  la API.

**Ajustes**

- Reproducción (saltos, idioma por defecto, siguiente episodio automático,
  recordar el servidor, aceleración por hardware), apariencia (tema claro,
  oscuro o del sistema, y color de acento), avisos, datos y cuentas.
- Registro de errores en un archivo, accesible desde Ajustes.

## Privacidad

- Todo lo personal queda en tu equipo: historial, progreso y ajustes en una
  base SQLite dentro de la carpeta de datos locales de la app.
- El token de AniList y la clave de TMDB se guardan solo en el Administrador de
  credenciales de Windows, en el llavero del sistema en Linux o cifrados con el almacén de claves de Android. No van a la
  base de datos ni a los registros.
- No hay telemetría ni cuentas propias. Las únicas conexiones son a las fuentes
  de vídeo, a AniList, a TMDB y a GitHub para comprobar si hay una versión nueva
  (se puede apagar en Ajustes).

## Diseño de seguridad

- **Red acotada.** La app solo puede hablar con una lista cerrada de cinco hosts (la fuente de vídeo, el servidor
  de vídeo, AniList, TMDB y AniSkip), declarada en `app/src-tauri/capabilities/`. AniSkip es opcional: está
  apagado por defecto y, si se activa, solo recibe el id de la serie, el episodio y la duración del vídeo.
- **CSP estricta.** Sin fuentes ni scripts externos; las imágenes solo se cargan de tres dominios y `object-src` está
  desactivado (`app/src-tauri/tauri.conf.json`).
- **Lo que llega de un tercero se valida antes de llegar al reproductor.** La URL del vídeo debe ser `https` y no puede llevar
  espacios ni caracteres de control (`app/src/lib/url.ts`); las cabeceras con comas, dos puntos en el nombre, barras
  invertidas o saltos de línea se rechazan en lugar de corromper la petición (`app/src/lib/cabeceras.ts`). mpv corre
  con `ytdl` desactivado.
- **Credenciales protegidas por el sistema.** El token de AniList y la clave de TMDB viven en el Administrador de credenciales
  de Windows o en el llavero de Linux (GNOME Keyring o KWallet). En Android se guardan cifrados con una clave que no sale de su
  almacén de claves, y quedan fuera de la copia de seguridad de Google. Los errores y el registro nunca los muestran: el registro descarta la causa de los errores y quita el
  query y el fragmento de toda URL (`app/src/lib/registro.ts`).
- **SQLite solo desde Rust.** La interfaz no puede ejecutar SQL: solo llama a comandos acotados de Tauri, sin el plugin
  SQL genérico.
- **Datos a salvo de las migraciones.** Antes de migrar se guarda una copia de la base, y una base creada por una
  versión más nueva no se toca.
- **Actualizaciones firmadas.** Cada instalador se firma en el flujo de publicación con una clave guardada como secreto
  protegido (exige aprobación para usarla), y la app solo instala una actualización cuya firma coincide con la clave
  pública que lleva incorporada. Nunca se instala sola ni durante un episodio.
- **Sin telemetría.** Mado no envía nada por su cuenta; lo único opcional es la consulta a AniSkip, que se activa en Ajustes.

Para avisar de un fallo de seguridad, ver [SECURITY.md](SECURITY.md).

## Arquitectura

El repositorio tiene dos piezas:

- `core/`: núcleo de fuentes en TypeScript, sin dependencias. Busca series,
  lista episodios, resuelve un episodio a un vídeo reproducible y habla con las
  API de AniList y TMDB. Los fallos son errores tipados (`SinRed`, `Desafio`,
  `FuenteCambio`, `SinServidor`).
- `app/`: la aplicación, con Tauri 2 y Svelte 5; libmpv reproduce en el escritorio y Media3 en Android. Rust guarda
  los datos en SQLite y gestiona las credenciales; la interfaz orquesta. Importa
  `core/` por ruta relativa, sin paso de compilación aparte.

Así se resuelve un episodio a algo que se pueda reproducir:

```mermaid
flowchart LR
    A[Ficha: serie, episodio, SUB o DUB] --> B[core: lista de servidores del episodio]
    B --> C{Resolutores en orden}
    C -->|1| D[Resolutor 1: HLS 1080p]
    C -->|2| E[Resolutor 2: 1080p vía WebView oculto]
    D --> F[Playable: URL, cabeceras, user-agent]
    E --> F
    F --> G[app: valida la URL]
    G --> H[libmpv o Media3 reproduce]
    C -->|ninguno sirve| X[SinServidor con las causas]
```

Cada resolutor devuelve un `Playable` o falla; la cadena (`core/src/cadena.ts`)
usa el primero válido y, si uno falla por red, desafío o cambio de formato,
pasa al siguiente.
La URL que captura el WebView la escribe una página de terceros, así que la
interfaz la valida (solo `https`) antes de dársela al reproductor.

Más detalle en [core/README.md](core/README.md) y [app/README.md](app/README.md).

## Instalar

### Windows

1. Descarga `Mado_X.Y.Z_x64-setup.exe` de la última [release](https://github.com/KristoVZEM/mado/releases).
2. Ejecútalo. El instalador no está firmado con un certificado de Windows, así que SmartScreen puede avisar con
   «Windows protegió su PC»: pulsa «Más información» y «Ejecutar de todas formas».
3. Abre Mado desde el menú Inicio. Los datos se guardan en tu equipo y no se borran al desinstalar.

### Linux (beta)

Un solo archivo para cualquier distribución x86_64 con glibc 2.39 o posterior: Ubuntu 24.04, Debian 13, Fedora 40 y las que salieron
después.

1. Descarga `Mado_X.Y.Z_amd64.AppImage` de la última [release](https://github.com/KristoVZEM/mado/releases) y déjalo en una carpeta
   tuya, por ejemplo `~/Aplicaciones`. Si no puedes escribir en ella, Mado no podrá actualizarse.
2. Dale permiso de ejecución: en las propiedades del archivo, o con `chmod +x Mado_*.AppImage`.
3. Ábrelo. Los datos se guardan en `~/.local/share/dev.kristovzem.mado`, fuera del AppImage.

Se ha probado en máquinas virtuales con Ubuntu 26.04 y Fedora 45 (GNOME, en Wayland y en X11). **No se ha probado** en equipos físicos,
con gráficas NVIDIA, AMD o Intel, ni en KDE Plasma. Si algo falla, abre una [incidencia](https://github.com/KristoVZEM/mado/issues) con tu
distribución, tu escritorio y tu gráfica.

- **Icono de la bandeja:** GNOME no lo muestra sin la extensión
  [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/), que Ubuntu ya trae. Si Mado se queda en la bandeja y no
  ves el icono, vuelve a abrirlo y la ventana reaparece.
- **AniList y TMDB:** el token y la clave se guardan en el llavero del sistema. Hace falta GNOME Keyring o KWallet.

### Android (beta)

Necesita Android 10 o posterior y un procesador ARM de 64 bits, como casi todos los móviles y tablets actuales.

1. Descarga `Mado_X.Y.Z_android-arm64.apk` de la última [release](https://github.com/KristoVZEM/mado/releases) desde el propio móvil.
2. Ábrelo. La primera vez, Android pide permiso para instalar apps desde tu navegador o gestor de archivos: actívalo y vuelve atrás.
3. Pulsa «Instalar». Play Protect puede avisar de que no conoce la app.

**Si Android no te deja instalarla.** Google está limitando las apps de desarrolladores que no se han registrado con su identidad, y Mado
no está registrado. Empezó en septiembre de 2026 en Brasil, Indonesia, Singapur y Tailandia, y llegará al resto de países en 2027. Donde se
aplique, hay que activar una vez el [modo avanzado de Google](https://developer.android.com/developer-verification/guides/faq): opciones de
desarrollador, reiniciar y esperar un día. También hace falta para actualizar.

Se ha probado en emuladores con Android 16, en tamaño móvil y tablet. En Android 10 solo se han probado partes. **No se ha probado** a fondo en
móviles reales. Si algo falla, abre una [incidencia](https://github.com/KristoVZEM/mado/issues) con tu modelo y tu versión de Android.

- **Qué falta:** las descargas y los avisos de episodios nuevos.
- **Tus datos se borran si desinstalas Mado**, también las copias automáticas. Antes, exporta una copia en Ajustes → Copias e importar.
- **Desde otro dispositivo o desde Ukiku:** en ese mismo apartado se restaura una copia de Mado de Windows o Linux, o se importa la de Ukiku.

### Comprobar la descarga

Si prefieres no ejecutar un binario ajeno, compílalo tú mismo como se explica a continuación.

La página de cada release muestra la suma SHA-256 de cada archivo, calculada por GitHub. Además, los instaladores llevan
una atestación de procedencia de GitHub, que permite comprobar que salió de este repositorio:

```
gh attestation verify Mado_X.Y.Z_x64-setup.exe --repo KristoVZEM/mado
gh attestation verify Mado_X.Y.Z_amd64.AppImage --repo KristoVZEM/mado
gh attestation verify Mado_X.Y.Z_android-arm64.apk --repo KristoVZEM/mado
```

El APK lleva siempre la misma clave de Android. Su huella SHA-256 está en [`deps/huella-android.txt`](deps/huella-android.txt) y se compara con
`apksigner verify --print-certs Mado_X.Y.Z_android-arm64.apk`.

### Actualizaciones

Mado comprueba si hay una versión nueva poco después de abrir, como mucho una vez al día. Si la hay, lo avisa y
espera a que pulses «Actualizar»: nunca se instala sola ni durante un episodio. Cada actualización está firmada y la
app la rechaza si la firma no coincide con la clave pública que lleva incorporada. Se puede apagar en Ajustes →
Datos y red → «Comprobar al abrir» (en Android, Más ajustes → «Buscar actualizaciones al abrir»). La única conexión que hace para esto es a `github.com`.

En Android, además, el sistema pregunta antes de instalar y cierra Mado al terminar: hay que volver a abrirlo. La primera vez pide
permiso para que Mado instale apps.

La primera versión con actualizador (la 0.12.0) se instala a mano; las siguientes se actualizan desde la propia app.

## Compilar y probar

Requisitos: Node 24 y Rust. Además:

- **Windows 11:** la toolchain MSVC y las herramientas de compilación de C++ de Visual Studio.
- **Linux:** los paquetes de desarrollo de WebKitGTK 4.1 y los demás que instala
  [`appimage.yml`](.github/workflows/appimage.yml) (los nombres son los de Ubuntu 24.04).
- **Android:** el SDK, el NDK 28.2 y Java 21, como en [`apk.yml`](.github/workflows/apk.yml). No hace falta libmpv.

```
node scripts/descargar-libmpv.ts   # libmpv en app/src-tauri/lib/ (no se versiona)
cd app
npm ci
npm run tauri dev                  # ejecutar en desarrollo
npm run tauri build                # instalador NSIS o AppImage
npx tauri android build --apk --target aarch64   # APK sin firmar
```

El script baja la misma biblioteca que llevan los instaladores, fijada por SHA-256 en `deps/libmpv.json`, y se niega a
dejarla si el hash no coincide. Si ya está y coincide, no descarga nada.

El resultado queda en `app/src-tauri/target/release/bundle/`, en `nsis/` o en `appimage/`. El APK, en
`app/src-tauri/gen/android/app/build/outputs/apk/`; para instalarlo hay que firmarlo con una clave propia.

Si Cloudflare bloquea tu conexión, la app avisa y sigue funcionando con lo local; prueba con otra red.

Pruebas:

- `npm test` en la raíz: pruebas de `core/`, de la lógica de `app/src/lib` y de
  componentes Svelte (vitest) montando cada pantalla. Requiere haber hecho
  `npm ci` en `app/`.
- `cd app/src-tauri && cargo test`: capa de datos (SQLite, migraciones,
  importación, copias) y validación de URL. `cargo clippy` debe quedar limpio.
- `npm run check` en `app/`: tipos de TypeScript y Svelte.
- La integración continua (GitHub Actions) ejecuta todo lo anterior en cada
  pull request.

## Estructura del repositorio

```
core/                   Núcleo de fuentes, AniList y TMDB (TypeScript, sin dependencias)
app/                    La aplicación
  src/                  Interfaz Svelte y lógica en src/lib
  src-tauri/            Backend en Rust: SQLite, mpv, credenciales, bandeja
  src-tauri/gen/android Parte de Android en Kotlin: reproductor, archivos, credenciales
.github/workflows/      Integración continua
CHANGELOG.md            Cambios por versión y regla de numeración
LICENSE  NOTICE.md  SECURITY.md  CONTRIBUTING.md
```

## Estado

Mado cubre el uso diario, pero sigue en versión 0.x. Los cambios de cada versión están en
[CHANGELOG.md](CHANGELOG.md).

## Créditos y licencia

Mado se publica con licencia [MIT](LICENSE). La inspiración en Ukiku (de Jordy
Mendoza, también MIT), el software de terceros que usa y lo que no se
distribuye con el repositorio están en [NOTICE.md](NOTICE.md).
