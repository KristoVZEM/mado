#!/bin/bash
# comprobar-licencia.sh <libmpv.so.2>: falla si no se compiló como LGPL, si exporta algo más que la API de mpv o si depende de una
# biblioteca del sistema que no está en la lista.
set -euo pipefail
L=${1:?falta la biblioteca}
fallos=0
mal() { echo "MAL: $*"; fallos=1; }

textos=$(strings -n 8 "$L")
hay() { grep -qE -- "$1" <<< "$textos"; }
hay '-Dgpl=false' || mal "mpv no se compiló con -Dgpl=false"
hay '--enable-version3 ' || mal "no aparecen las opciones de FFmpeg"
! hay '--enable-(gpl|nonfree)' || mal "FFmpeg se compiló con --enable-gpl o --enable-nonfree"
hay '^LGPL version 3 or later$|libavutil license: LGPL version 3' || mal "FFmpeg no dice ser LGPL 3"
# /tmp/%sXXXXXX es la plantilla con la que FFmpeg crea archivos temporales, no una ruta de búsqueda.
rutas=$(grep -oE '^/(tmp|home)/[^ ]+' <<< "$textos" | grep -vxF '/tmp/%sXXXXXX' || true)
[[ -z $rutas ]] || mal "lleva rutas donde puede escribir cualquiera: $(head -5 <<< "$rutas" | tr '\n' ' ')"

sobran=$(nm -D --defined-only "$L" | awk '{print $3}' | grep -v '^mpv_' || true)
[[ -z $sobran ]] || mal "exporta otros símbolos: $(head -5 <<< "$sobran" | tr '\n' ' ')"

# Todas permisivas o LGPL, y presentes en cualquier escritorio con GTK.
permitidas='libc|libm|libstdc\+\+|libgcc_s|libz|libfontconfig|libfreetype|libharfbuzz|libfribidi|libasound|libpulse|libEGL|libdrm|libva|libva-drm|libva-wayland|libwayland-client|libwayland-cursor|libxkbcommon'
while read -r n; do
  grep -qE "^($permitidas)\.so\.[0-9]+$" <<< "$n" || mal "depende de $n"
done < <(objdump -p "$L" | awk '$1 == "NEEDED" {print $2}')

((fallos)) && exit 1
echo "Licencia, símbolos y dependencias: bien"
