# libmpv para Linux

Receta de la `libmpv.so.2` que usa Mado en Linux x86_64: mpv compilado con licencia LGPL y FFmpeg dentro, sobre Ubuntu 24.04.

| Archivo | Para qué |
|---|---|
| `fuentes.txt` | versión, SHA-256 y dirección de cada código fuente |
| `parches/` | arreglos oficiales de versiones posteriores, con su commit de origen |
| `Dockerfile` | entorno de compilación, con la imagen base fijada |
| `construir.sh` | compila y deja `libmpv.so.2`, `libmpv.so.2.gz` y `fuentes.tar` |
| `comprobar-licencia.sh` | falla si algo se compiló con GPL, si se exportan símbolos de más o si depende de una biblioteca no prevista |
| `comprobar.sh`, `comprobar.c`, `muestras/` | reproduce H.264, HEVC, AV1, AAC, Opus y HLS cifrado, y verifica certificados HTTPS, en un contenedor limpio |

## Compilar en local

Hace falta Docker. Desde esta carpeta:

```
docker build -t libmpv-linux .
mkdir -p salida
docker run --rm --user "$(id -u)" -v "$PWD:/receta:ro" -v "$PWD/salida:/salida" libmpv-linux bash /receta/construir.sh /salida
docker run --rm -v "$PWD:/receta:ro" -v "$PWD/salida:/salida:ro" fedora:45 bash /receta/comprobar.sh /salida
```

## Cambiar de versión

1. Actualiza `fuentes.txt`. Contrasta cada SHA-256 con el que publica el proyecto o con su firma.
2. Abre un PR: el flujo «libmpv para Linux» compila y comprueba.
3. Tras el merge, lanza el flujo a mano sobre `main` y sube `libmpv.so.2.gz` y `fuentes.tar` a una release
   `deps-libmpv-linux-AAAA-MM-DD`.
4. En otro PR, actualiza la sección `linux` de `deps/libmpv.json`.

Mado pinta con la API de render de libmpv: antes de pasar a otra versión de mpv hay que repetir la prueba de vídeo en Linux.

## Parches

`mpv-1-vallas-opengl.patch` es el commit `f74adc424` de mpv, incluido desde la 0.42. Sin él, mpv 0.41 pierde una valla de OpenGL por
fotograma cuando lo usa otra aplicación; con algunos controladores cada una es un descriptor de archivo, y al agotarse el vídeo se
congela (incidencia 17217 de mpv).

## Certificados

OpenSSL va dentro y busca los certificados en `/etc/ssl`, que existe en Debian, Ubuntu y Fedora. mpv 0.41 no los verifica si no se le
pide con `tls-verify=yes`.
