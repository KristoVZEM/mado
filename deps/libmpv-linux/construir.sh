#!/bin/bash
# Compila libmpv.so.2 para Linux x86_64 con licencia LGPL. Se ejecuta dentro del contenedor del Dockerfile de esta carpeta:
#   construir.sh <carpeta-de-salida>
# Deja ahí libmpv.so.2, su .gz (con la misma suma en cada compilación) y fuentes.tar con el código fuente exacto.
set -euo pipefail

RECETA=$(cd "$(dirname "$0")" && pwd)
SALIDA=$(realpath "${1:?falta la carpeta de salida}")
# Estas rutas quedan escritas dentro de la biblioteca: deben ser siempre las mismas y, en el equipo del usuario, estar donde solo
# escribe el administrador (nunca en /tmp).
TRABAJO=/opt/libmpv
P=$TRABAJO/prefijo
export PKG_CONFIG_PATH=$P/lib/pkgconfig SOURCE_DATE_EPOCH=1766275200 LC_ALL=C.UTF-8
export CFLAGS="-O2 -fPIC -ffile-prefix-map=$TRABAJO=." CXXFLAGS="-O2 -fPIC -ffile-prefix-map=$TRABAJO=."

# REUSAR=1 aprovecha las dependencias ya compiladas en $TRABAJO, para probar cambios en la receta de mpv.
[[ ${REUSAR:-} ]] || rm -rf "$P"
rm -rf "$TRABAJO/src"
mkdir -p "$TRABAJO/src" "$TRABAJO/descargas" "$TRABAJO/registros" "$P/hecho" "$SALIDA"

echo "== fuentes"
archivos=()
while read -r nombre version suma url; do
  [[ -z $nombre || $nombre == \#* ]] && continue
  archivo=$nombre-$version.tar.${url##*.}
  destino=$TRABAJO/descargas/$archivo
  if ! echo "$suma  $destino" | sha256sum -c --status 2>/dev/null; then
    curl -fsSL --retry 3 -o "$destino" "$url"
    echo "$suma  $destino" | sha256sum -c --quiet
  fi
  mkdir "$TRABAJO/src/$nombre"
  tar xf "$destino" -C "$TRABAJO/src/$nombre" --strip-components=1
  archivos+=("$archivo")
  for parche in "$RECETA/parches/$nombre"-*.patch; do
    [[ -e $parche ]] || continue
    echo "$(basename "$parche")"
    patch -d "$TRABAJO/src/$nombre" -p1 --fuzz=0 < "$parche"
  done
done < "$RECETA/fuentes.txt"

con_meson() {
  meson setup build --prefix="$P" --libdir=lib --buildtype=release --default-library=static --wrap-mode=nofallback "$@"
  ninja -C build install
}

hacer_openssl() {
  # --openssldir: ahí están los certificados del sistema tanto en Debian y Ubuntu como en Fedora. no-autoload-config: no leer
  # el openssl.cnf de cada distribución, escrito para su propia versión.
  ./Configure linux-x86_64 --prefix="$P" --libdir=lib --openssldir=/etc/ssl \
    no-shared no-tests no-apps no-docs no-module no-legacy no-autoload-config $CFLAGS
  make -s -j"$(nproc)" build_libs
  make -s install_dev
}

hacer_dav1d() { con_meson -Denable_tools=false -Denable_tests=false; }

hacer_ffmpeg() {
  # Ni --enable-gpl ni --enable-nonfree. --enable-version3 (LGPL 3) es compatible con la licencia Apache 2.0 de OpenSSL.
  ./configure --prefix="$P" --enable-static --disable-shared --enable-pic --disable-debug --disable-programs --disable-doc \
    --disable-autodetect --disable-avdevice --disable-encoders --disable-muxers --enable-version3 \
    --enable-openssl --enable-zlib --enable-libdav1d --enable-libdrm --enable-vaapi \
    --pkg-config-flags=--static --extra-cflags="$CFLAGS"
  make -s -j"$(nproc)"
  make -s install
}

hacer_libplacebo() { con_meson -Dauto_features=disabled -Ddemos=false -Dtests=false; }

hacer_libass() { con_meson -Dauto_features=disabled -Dasm=enabled -Dfontconfig=enabled; }

hacer_libdisplay-info() { con_meson; }

# hacer <proyecto>...: los compila a la vez, cada uno con su registro. Si uno falla, enseña el final del suyo y termina.
hacer() {
  local nombre fallo='' ; declare -A procesos=()
  for nombre in "$@"; do
    [[ -e $P/hecho/$nombre ]] && continue
    echo "== $nombre"
    (set -e; cd "$TRABAJO/src/$nombre"; "hacer_$nombre"; touch "$P/hecho/$nombre") \
      > "$TRABAJO/registros/$nombre.txt" 2>&1 &
    procesos[$nombre]=$!
  done
  for nombre in "${!procesos[@]}"; do
    wait "${procesos[$nombre]}" || { fallo=1; echo "== falló $nombre"; tail -30 "$TRABAJO/registros/$nombre.txt"; }
  done
  [[ -z $fallo ]]
}

hacer openssl dav1d libplacebo libass libdisplay-info
hacer ffmpeg

echo "== mpv"
cd "$TRABAJO/src/mpv"
# --exclude-libs: lo que va dentro no se exporta, así no choca con otra copia que cargue WebKitGTK. libstdc++ la necesita
# libplacebo, y b_lundef hace fallar el enlace si falta cualquier otra.
meson setup build --prefix="$P" --libdir=lib --buildtype=release --default-library=shared --wrap-mode=nofallback \
  -Dauto_features=disabled -Dgpl=false -Dlibmpv=true -Dcplayer=false -Dbuild-date=false -Dlua=disabled \
  -Dgl=enabled -Dplain-gl=enabled -Degl=enabled -Dwayland=enabled -Ddrm=enabled \
  -Dvaapi=enabled -Dvaapi-wayland=enabled -Dvaapi-drm=enabled \
  -Dpulse=enabled -Dalsa=enabled -Diconv=enabled -Dzlib=enabled -Dvector=enabled -Db_lundef=true \
  -Dc_link_args="-Wl,--exclude-libs,ALL -Wl,-z,relro,-z,now -lstdc++"
ninja -C build install

echo "== salida"
install -m 644 "$(realpath "$P/lib/libmpv.so.2")" "$SALIDA/libmpv.so.2"
strip --strip-unneeded "$SALIDA/libmpv.so.2"
gzip -9nkf "$SALIDA/libmpv.so.2"
tar cf "$SALIDA/fuentes.tar" --sort=name --owner=0 --group=0 --mtime="@$SOURCE_DATE_EPOCH" \
  -C "$TRABAJO/descargas" "${archivos[@]}" -C "$RECETA" fuentes.txt construir.sh comprobar-licencia.sh comprobar.c Dockerfile parches
gcc -O2 -Wall -Wextra -Werror -o "$SALIDA/comprobar" "$RECETA/comprobar.c" -I"$P/include" -ldl

echo "== comprobaciones"
bash "$RECETA/comprobar-licencia.sh" "$SALIDA/libmpv.so.2"
cd "$SALIDA" && sha256sum libmpv.so.2 libmpv.so.2.gz fuentes.tar && ls -l
