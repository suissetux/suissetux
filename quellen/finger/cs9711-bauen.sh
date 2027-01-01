#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# cs9711-bauen.sh <ausgabe> [bau-baum]: baut die angepasste libfprint für den Sensor CS9711 in einem Debian-Baum (Namensraum, ohne root) und prüft sie gegen das fprintd von Debian.
# VIRTUELL=1: baut zusätzlich virt-libfprint-2.so.2 mit simuliertem Sensor, nur für die Tests.
# Ohne bau-baum entsteht ein eigener unter /tmp/sxdeb-bau und wird danach gelöscht (etwa 1 GB, zwei Minuten).
set -eu; B=$(cd "$(dirname "$0")/../.." && pwd); A=$(realpath -m "${1:?}"); mkdir -p "$A"; T=${2:-}
if [ -z "$T" ]; then
  mkdir -p -m755 /tmp/sxdeb-bau; T=$(mktemp -d /tmp/sxdeb-bau/cs9711.XXXXXX); chmod 755 "$T"; trap '"$B/werkzeug/ns" rm -rf "${T:?}"; rmdir "$T" 2>/dev/null || true' EXIT
  . "$B/werkzeug/quellen"; "$B/werkzeug/baum" "$T" "$A/baum.log" --include=build-essential,meson,ninja-build,pkgconf,libglib2.0-dev,libgusb-dev,libgudev-1.0-dev,doctest-dev,gobject-introspection,libgirepository1.0-dev,python3-gi,python3-gi-cairo,libcairo2-dev,libssl-dev,libpixman-1-dev,libtbb-dev,liblapack-dev,libblas-dev,zlib1g-dev,fprintd \
   trixie - "${DEBIAN[@]}"
fi
"$B/werkzeug/ns" bash -euc 'T=$1; rm -rf "${T:?}/bau-cs9711"; mkdir "$T/bau-cs9711"; cp -r --no-preserve=ownership "$2/quellen/cs9711/." "$T/bau-cs9711/"; exec "$2/werkzeug/chr" "$T" env VIRTUELL="$4" bash -euc "$3"' _ "$T" "$B" '
cd /bau-cs9711; o=/bau-cs9711/opencv; F="-O2 -g0 -fstack-protector-strong -fstack-clash-protection -fcf-protection -D_FORTIFY_SOURCE=3 -ffile-prefix-map=/bau-cs9711=."
# OpenCV kennt auch OpenGL; der Treiber benutzt es nie, fprintd soll es darum auch nicht laden
echo "void *glXGetProcAddressARB(const unsigned char *n) { (void) n; return 0; }" | gcc $F -fPIC -xc -c - -o keingl.o; ar rcs libkeingl.a keingl.o; mkdir pc
printf "Name: OpenCV\nDescription: statisch\nVersion: 4.10.0\nLibs: -L%s/lib -lopencv_features2d -lopencv_flann -lopencv_imgproc -lopencv_core -L%s -lkeingl -ltbb -llapack -lblas -lz -ldl -lpthread\nCflags: -I%s/include\n" $o /bau-cs9711 $o > pc/opencv4.pc
export PKG_CONFIG_PATH=/bau-cs9711/pc CFLAGS="$F" CXXFLAGS="$F" LDFLAGS="-Wl,-z,relro,-z,now -Wl,--as-needed -Wl,--gc-sections -Wl,--exclude-libs,ALL"
meson setup b libfprint --buildtype=plain --prefix=/usr -Ddrivers=cs9711 -Dudev_rules=disabled -Dudev_hwdb=disabled -Ddoc=false -Dintrospection=${INTRO:-true} -Dinstalled-tests=false -Dgtk-examples=false > setup.log 2>&1 || { tail -40 setup.log; exit 1; }
meson compile -C b > bau.log 2>&1 || { tail -40 bau.log; exit 1; }
t=$(find b -type f -name sigfm-tests -perm -u+x); [ -n "$t" ]; for i in 1 2 3; do "$t" | tail -1; done
meson test -C b --no-rebuild --print-errorlogs > test.log 2>&1 || { tail -60 test.log; exit 1; }; tail -9 test.log
L=b/libfprint/libfprint-2.so.2.0.0; strip --strip-unneeded $L; mkdir -p probe; cp $L probe/libfprint-2.so.2
# alles, was fprintd aus der Bibliothek braucht, muss vorhanden sein
fehlt=$(comm -23 <(nm -D --undefined-only /usr/libexec/fprintd | awk "/ fp_/{print \$2}" | sort -u) <(nm -D --defined-only $L | awk "{print \$3}" | sed "s/@@/@/" | sort -u)); [ -z "$fehlt" ] || { echo "fehlt: $fehlt"; exit 1; }
LD_LIBRARY_PATH=/bau-cs9711/probe LD_BIND_NOW=1 /usr/libexec/fprintd --help > /dev/null; LD_LIBRARY_PATH=/bau-cs9711/probe ldd /usr/libexec/fprintd | grep -q "/bau-cs9711/probe/libfprint-2.so.2"; echo "passt zu fprintd $(dpkg-query -W -f "\${Version}" fprintd)"
# Abhängigkeiten für das Paket aus den tatsächlich gebundenen Bibliotheken
mkdir -p dep/debian; echo "Source: x" > dep/debian/control; (cd dep; dpkg-shlibdeps -O ../probe/libfprint-2.so.2) | sed "s/^shlibs:Depends=//" > abhaengig
readelf -d $L | grep NEEDED | sed "s/.*\[//; s/\]//" | tr "\n" " "; echo; cat abhaengig; ls -la $L
if [ "$VIRTUELL" = 1 ]; then
  meson setup v libfprint --buildtype=plain --prefix=/usr -Ddrivers=virtual_image,virtual_device,virtual_device_storage -Dudev_rules=disabled -Dudev_hwdb=disabled -Ddoc=false -Dintrospection=true -Dinstalled-tests=false -Dgtk-examples=false > setup-v.log 2>&1
  ninja -C v libfprint/libfprint-2.so.2.0.0 > bau-v.log 2>&1 || { tail -40 bau-v.log; exit 1; }; strip --strip-unneeded v/libfprint/libfprint-2.so.2.0.0
fi' "${VIRTUELL:-0}"
"$B/werkzeug/ns" bash -euc 'cd "$1/bau-cs9711"; [ "$3" != 1 ] || cat v/libfprint/libfprint-2.so.2.0.0 > "$2/virt-libfprint-2.so.2"; cat probe/libfprint-2.so.2 > "$2/libfprint-2.so.2"; cat abhaengig > "$2/abhaengig"' _ "$T" "$A" "${VIRTUELL:-0}"; sha256sum "$A/libfprint-2.so.2"
