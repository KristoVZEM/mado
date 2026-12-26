#!/bin/bash
# Comprueba que el APK es el que se quiere publicar: versión, procesador, permisos y alineación.
# Uso: scripts/comprobar-apk.sh <archivo.apk> <versión>
set -euo pipefail
apk=$1 version=$2
herramientas=$(ls -d "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -1)
datos=$("${herramientas}aapt2" dump badging "$apk")
fallos=0
fallo() { echo "::error::APK: $1"; fallos=1; }

grep -q "^package: name='dev.kristovzem.mado' .*versionName='$version'" <<<"$datos" || fallo "no es dev.kristovzem.mado $version"
grep -q "^native-code: 'arm64-v8a'$" <<<"$datos" || fallo 'debe llevar arm64-v8a y nada más'
if grep -q '^application-debuggable' <<<"$datos"; then fallo 'es de depuración'; fi

# Una dependencia puede añadir permisos por su cuenta: cualquiera nuevo se revisa antes de publicar.
esperados='android.permission.ACCESS_NETWORK_STATE
android.permission.INTERNET
android.permission.REQUEST_INSTALL_PACKAGES
android.permission.WAKE_LOCK
dev.kristovzem.mado.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'
permisos=$(sed -n "s/^uses-permission[^:]*: name='\([^']*\)'.*/\1/p" <<<"$datos" | LC_ALL=C sort)
[ "$permisos" = "$esperados" ] || fallo "los permisos han cambiado: $(tr '\n' ' ' <<<"$permisos")"

# Los móviles con páginas de memoria de 16 KB no cargan una biblioteca mal alineada.
"${herramientas}zipalign" -c -P 16 4 "$apk" || fallo 'no está alineado a 16 KB'

[ $fallos = 0 ] && echo "APK correcto: $(du -h "$apk" | cut -f1)"
exit $fallos
