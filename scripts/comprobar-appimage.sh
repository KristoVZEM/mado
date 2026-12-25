#!/bin/bash
# Comprueba que el AppImage lleva lo que necesita para funcionar en otra distribución, y nada de lo que lo rompe.
# Uso: scripts/comprobar-appimage.sh <archivo.AppImage>
set -euo pipefail
app=$(realpath "$1")
carpeta=$(mktemp -d)
trap 'rm -rf "$carpeta"' EXIT
cd "$carpeta"
"$app" --appimage-extract >/dev/null
raiz=$carpeta/squashfs-root
fallos=0
fallo() { echo "::error::AppImage: $1"; fallos=1; }

# Sin la biblioteca de la bandeja, Mado se cierra al arrancar. Sin los procesos de WebKit, la ventana sale en blanco.
for f in usr/bin/mado usr/lib/Mado/lib/libmpv.so.2 usr/lib/Mado/licencias/LEEME.txt usr/lib/libayatana-appindicator3.so.1; do
  [ -e "$raiz/$f" ] || fallo "falta $f"
done
for p in WebKitWebProcess WebKitNetworkProcess; do
  [ -n "$(find "$raiz" -name "$p")" ] || fallo "falta $p"
done

# Una página con un <video> tumba a WebKit si no encuentra estos, y MP4Upload deja de funcionar.
for c in coreelements app playback typefindfunctions autodetect audioconvert audioresample videoconvertscale volume; do
  [ -e "$raiz/usr/lib/gstreamer-1.0/libgst$c.so" ] || fallo "falta el complemento de GStreamer $c"
done

# Estas deben ser las del sistema: una más vieja no funciona con sus controladores gráficos.
for b in libwayland-client.so.0 libEGL.so.1 libGL.so.1 libgbm.so.1 libdrm.so.2; do
  [ -z "$(find "$raiz" -name "$b")" ] || fallo "no debe llevar $b"
done
if grep -rqE '^[^#]*GDK_BACKEND=' "$raiz/apprun-hooks"; then fallo 'fuerza GDK_BACKEND: en Wayland usaría X11'; fi

faltan=$(LD_LIBRARY_PATH=$raiz/usr/lib ldd "$raiz/usr/bin/mado" "$raiz/usr/lib/Mado/lib/libmpv.so.2" "$raiz"/usr/lib/gstreamer-1.0/*.so | grep 'not found' || true)
[ -z "$faltan" ] || fallo "bibliotecas sin resolver: $faltan"

[ $fallos = 0 ] && echo "AppImage correcto: $(du -h "$app" | cut -f1)"
exit $fallos
