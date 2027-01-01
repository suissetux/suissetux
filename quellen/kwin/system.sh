#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Läuft in der zweiten Bauumgebung (werkzeug/kapsel-bauen system) mit Qt und KDE von Debian: Ab KWin 6.8 melden sich Bildschirme über ein neues Protokoll.
# Powerdevil, kded und unsere Einstellungen benutzen libkscreen von Debian und sähen sonst keinen Bildschirm. Darum dieselbe Bibliothek in der neuen Fassung,
# gegen das Qt von Debian übersetzt; gebraucht wird sie nur in der neuen Sitzung. Ordner wie in bauen.sh
set -euo pipefail; . /q/kwin/versionen; P=/opt/suissetux-kwin/$PLASMA-$AUSGABE/system; Z=/bau/zutaten; export LC_ALL=C.UTF-8 SOURCE_DATE_EPOCH=1798588800
H="-O2 -fstack-protector-strong -fstack-clash-protection -fcf-protection -Wformat -Werror=format-security -D_FORTIFY_SOURCE=3 -ffile-prefix-map=/bau=."; L="-Wl,-z,relro -Wl,-z,now -Wl,--as-needed"
rm -rf /bau/* "${P:?}"; mkdir -p "$P" "$Z"
cmake -S /k/src/plasma-wayland-protocols -B /bau/p -G Ninja "-DCMAKE_INSTALL_PREFIX=$Z" > /dev/null; cmake --install /bau/p > /dev/null
cp -r /k/src/libkscreen /bau/q; sed -i -e 's/set(QT_MIN_VERSION "[0-9.]*")/set(QT_MIN_VERSION "6.8.0")/' -e 's/set(KF6_MIN_VERSION "[0-9.]*")/set(KF6_MIN_VERSION "6.13.0")/' /bau/q/CMakeLists.txt
# Qt von Debian (6.8) hat die inneren Kopfdateien noch bei Qt6Gui selbst; libwayland 1.23 genügt der Bibliothek
sed -i -e '/find_package(Qt6GuiPrivate/d' -e 's/find_package(Wayland 1\.24/find_package(Wayland 1.23/' /bau/q/CMakeLists.txt; sed -i '0,/^#include/s//#include <QVariant>\n#include/' /bau/q/src/backendmanager.cpp
printf '\ntarget_sources(KF6Screen PRIVATE /q/kwin/ergaenzung/alt.cpp)\nset_source_files_properties(/q/kwin/ergaenzung/alt.cpp PROPERTIES COMPILE_DEFINITIONS FAEHIGKEITEN=255)\n' >> /bau/q/src/CMakeLists.txt
cmake -S /bau/q -B /bau/b -G Ninja -DCMAKE_BUILD_TYPE=Release "-DCMAKE_INSTALL_PREFIX=$P" "-DCMAKE_PREFIX_PATH=$Z" -DBUILD_TESTING=OFF -DBUILD_QCH=OFF -DKDE_INSTALL_LIBDIR=lib -DKDE_INSTALL_USE_QT_SYS_PATHS=OFF -DKDE_INSTALL_QTPLUGINDIR=plugins "-DCMAKE_INSTALL_RPATH=$P/lib" "-DCMAKE_CXX_FLAGS=$H" "-DCMAKE_SHARED_LINKER_FLAGS=$L" "-DCMAKE_EXE_LINKER_FLAGS=$L" "-DCMAKE_MODULE_LINKER_FLAGS=$L"
cmake --build /bau/b; cmake --install /bau/b > /dev/null; find "$P" -type f | head -80
# Die HDR-Kalibrierung von KDE in derselben Fassung wie KWin: Die von Debian findet in der neuen Sitzung keinen Bildschirm und geht ohne ein Wort wieder zu.
# Aus kscreen nur dieses eine Programm; der Rest gehört zum Desktop von KDE
K=/bau/k; mkdir -p "$K"; cp -r /k/src/kscreen/hdrcalibrator "$K/"; cp /q/kwin/ergaenzung/kalibrierung.cmake "$K/CMakeLists.txt"; cp /q/kwin/ergaenzung/texte.cpp "$K/"
cmake -S "$K" -B /bau/kb -G Ninja -DCMAKE_BUILD_TYPE=Release "-DFASSUNG=$PLASMA" "-DCMAKE_INSTALL_PREFIX=$P" "-DCMAKE_PREFIX_PATH=$P;$Z" -DBUILD_TESTING=OFF -DKDE_INSTALL_LIBDIR=lib -DKDE_INSTALL_USE_QT_SYS_PATHS=OFF "-DCMAKE_INSTALL_RPATH=$P/lib" "-DCMAKE_CXX_FLAGS=$H" "-DCMAKE_EXE_LINKER_FLAGS=$L"
cmake --build /bau/kb; cmake --install /bau/kb > /dev/null; [ -x "$P/bin/hdrcalibrator" ]
ldd "$P/bin/hdrcalibrator" | grep -q "libKF6Screen.so.8 => $P/lib/" || { echo "hdrcalibrator nimmt die falsche Bildschirm-Bibliothek" >&2; exit 1; }
for s in de fr it; do mkdir -p "$P/share/locale/$s/LC_MESSAGES"; msgfmt --check-format -o "$P/share/locale/$s/LC_MESSAGES/hdrcalibrator.mo" /k/src/kscreen/po/$s/hdrcalibrator.po; done
# Passt die neue Bibliothek zu allem, was Debian gegen die alte übersetzt hat? Fehlt eine Funktion, bricht der Bau ab: Ein Dienst stürzte sonst erst beim Benutzer ab
nm -D --defined-only "$P"/lib/libKF6Screen*.so.8 | awk '{print $3}' | LC_ALL=C sort -u > /bau/da; fehl=0
for d in /k/nutzer/*.deb; do rm -rf /bau/x; dpkg-deb -x "$d" /bau/x; while read -r f; do
  objdump -p "$f" 2> /dev/null | grep -q 'NEEDED.*libKF6Screen' || continue
  w=$(LC_ALL=C comm -23 <(nm -D --undefined-only "$f" | awk '{print $2}' | grep 7KScreen | LC_ALL=C sort -u) /bau/da); [ -z "$w" ] || { echo "FEHLT für ${f#/bau/x}:"; c++filt <<< "$w"; case $f in *kcm_kscreen.so|*/plasma/applets/*) ;; *) fehl=1;; esac; }
done < <(find /bau/x -type f); done; [ $fehl = 0 ] && echo "Bildschirm-Bibliothek passt zu Debians Programmen"
