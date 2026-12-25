#!/bin/bash
# comprobar.sh <carpeta-de-salida>: prueba libmpv.so.2 en uso, dentro de un contenedor limpio de Ubuntu, Debian o Fedora (instala
# paquetes: no ejecutar fuera de un contenedor). Necesita red.
set -euo pipefail
RECETA=$(cd "$(dirname "$0")" && pwd)
SALIDA=$(realpath "${1:?falta la carpeta de salida}")
L=$SALIDA/libmpv.so.2

. /etc/os-release
echo "== $PRETTY_NAME"
case $ID in
  ubuntu | debian)
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends ca-certificates libasound2t64 libdrm2 libegl1 \
      libfontconfig1 libfreetype6 libfribidi0 libharfbuzz0b libpulse0 libva2 libva-drm2 libva-wayland2 libwayland-client0 \
      libwayland-cursor0 libxkbcommon0 zlib1g > /dev/null ;;
  fedora)
    dnf install -y -q --setopt=install_weak_deps=False alsa-lib ca-certificates fontconfig freetype fribidi harfbuzz libdrm \
      libglvnd-egl libva libwayland-client libwayland-cursor libxkbcommon pulseaudio-libs zlib-ng-compat > /dev/null 2>&1 ;;
  *) echo "distribución sin preparar: $ID"; exit 1 ;;
esac

if ldd "$L" | grep "not found"; then echo "MAL: faltan bibliotecas del sistema"; exit 1; fi

fallos=0
probar() { "$SALIDA/comprobar" "$L" "$@" || fallos=1; }

M=$RECETA/muestras
probar "$M/h264-aac.mp4" h264+aac
probar "$M/hevc-aac.mp4" hevc+aac
probar "$M/av1-opus.mp4" av1+opus
# Troceado y cifrado con AES-128. La opción solo hace falta porque la clave es un archivo local: FFmpeg les limita la extensión.
probar "$M/hls/lista.m3u8" h264+aac demuxer-lavf-o=allowed_extensions=ALL

# mpv 0.41 no verifica los certificados si no se le pide. -17 es «conectó, pero no es un vídeo»; -13, «no se pudo abrir».
probar https://github.com/ error:-17 tls-verify=yes
for sitio in expired wrong.host self-signed untrusted-root; do
  # Primero sin verificar: si el sitio no responde, el rechazo de después no probaría nada.
  probar "https://$sitio.badssl.com/" error:-17 tls-verify=no
  probar "https://$sitio.badssl.com/" error:-13 tls-verify=yes
done
exit $fallos
