#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Läuft in der abgeschlossenen Bauumgebung (werkzeug/kapsel-bauen): übersetzt alle Teile der Reihe nach P. Ordner: /k (arbeit/kapsel), /q (quellen), /bau (Zwischenstände)
set -euo pipefail; . /q/kwin/versionen; F=$PLASMA-$AUSGABE; P=/opt/suissetux-kwin/$F; NUR=${1:-}
export CCACHE_DIR=/k/ccache CCACHE_MAXSIZE=8G CCACHE_BASEDIR=/bau CCACHE_NOHASHDIR=1 PATH=$P/bin:$PATH PKG_CONFIG_PATH=$P/lib/pkgconfig:$P/share/pkgconfig LC_ALL=C.UTF-8 SOURCE_DATE_EPOCH=1798588800
# Dieselbe Härtung wie bei Debian
H="-O2 -fstack-protector-strong -fstack-clash-protection -fcf-protection -Wformat -Werror=format-security -D_FORTIFY_SOURCE=3 -ffile-prefix-map=/bau=."; L="-Wl,-z,relro -Wl,-z,now -Wl,--as-needed"
mkdir -p /bau "$P" /k/protokoll; [ -n "$NUR" ] || rm -f /k/protokoll/*; AB=; case $NUR in ab:*) AB=${NUR#ab:}; NUR=;; esac
gemeinsam=(-G Ninja -DCMAKE_BUILD_TYPE=Release "-DCMAKE_INSTALL_PREFIX=$P" "-DCMAKE_PREFIX_PATH=$P" -DCMAKE_C_COMPILER_LAUNCHER=ccache -DCMAKE_CXX_COMPILER_LAUNCHER=ccache "-DCMAKE_INSTALL_RPATH=$P/lib" "-DCMAKE_EXE_LINKER_FLAGS=$L" "-DCMAKE_SHARED_LINKER_FLAGS=$L" "-DCMAKE_MODULE_LINKER_FLAGS=$L")
kde=(-DBUILD_TESTING=OFF -DBUILD_QCH=OFF -DBUILD_PYTHON_BINDINGS=OFF -DBUILD_DESIGNERPLUGIN=OFF -DKDE_INSTALL_LIBDIR=lib -DKDE_INSTALL_USE_QT_SYS_PATHS=ON "-DKDE_INSTALL_SYSCONFDIR=$P/etc" -DKDE_INSTALL_LIBEXECDIR=libexec -DWITH_ICON_GENERATION=OFF)
bau() { # name flags …
  local n=$1 g="$H"; shift; case $n in kwin|kscreenlocker|kdecoration|libkscreen) g="$H -g1";; qtbase) g="$H -DSUISSETUX_KAPSEL_DATEN=\\\"$P/share\\\"";; esac
  rm -rf "/bau/b-$n"; cmake -S "/k/src/$n" -B "/bau/b-$n" "${gemeinsam[@]}" "-DCMAKE_C_FLAGS=$g" "-DCMAKE_CXX_FLAGS=$g" "-DCMAKE_C_FLAGS_RELEASE=-DNDEBUG" "-DCMAKE_CXX_FLAGS_RELEASE=-DNDEBUG" "$@" && cmake --build "/bau/b-$n" && cmake --install "/bau/b-$n" > /dev/null && rm -rf "/bau/b-$n"
}
mes() { local n=$1; shift; rm -rf "/bau/b-$n"; CC="ccache gcc" CFLAGS="$H" LDFLAGS="$L" meson setup "/bau/b-$n" "/k/src/$n" --prefix="$P" --libdir=lib --buildtype=plain -Dtests="${TESTS:-false}" "$@" && ninja -C "/bau/b-$n" install; }
# Unser Fensterrahmen, die runden Ecken und der Bildeffekt, aus denselben Dateien wie für das KWin von Debian
eigen() {
  local R=${PLASMA%.*} w=/bau/eigen f=(); rm -rf $w; mkdir -p $w "$P/plugins/org.kde.kdecoration3" "$P/plugins/kwin/effects/plugins" "$P/plugins/styles" "$P/lib/suissetux"
  for m in Core Gui DBus Widgets Qml Quick Network OpenGL QmlIntegration; do f+=(-isystem "$P/include/Qt$m"); done; f+=(-isystem "$P/include" -isystem "$P/include/kwin" -isystem "$P/include/KDecoration3" -isystem "$P/include/kdecoration3" -isystem /usr/include/libdrm)
  for m in KCoreAddons KConfig KConfigCore KConfigGui KWindowSystem; do f+=(-isystem "$P/include/KF6/$m"); done; f+=(-isystem "$P/include/KF6")
  local g=(ccache g++ -std=c++23 $H -fPIC -shared -Wall -Wextra -fvisibility=hidden -DQT_NO_DEBUG -DQT_PLUGIN "-DSUI_KWIN=$((10#${R%.*} * 100 + 10#${R#*.}))" "-DKWIN_REIHE=\"$R\"" "-DECKEN_DATEI=\"$P/lib/suissetux/ecken.so\"" "${f[@]}" -I$w) e=($L -L"$P/lib" "-Wl,-rpath,$P/lib")
  cp /q/rahmen/kwin/*.json /q/einstellungen/daten/effekt/metadata.json /q/dolphin/qt/stil.json $w/
  for m in rahmen:/q/rahmen/kwin/rahmen.cpp ecken:/q/rahmen/kwin/ecken.cpp bild:/q/einstellungen/daten/effekt/bild.cpp stil:/q/dolphin/qt/stil.cpp; do "$P/libexec/moc" -I$w $(printf '%s\n' "${f[@]}" | grep -v isystem | sed 's/^/-I/') "${m#*:}" -o "$w/${m%%:*}.moc" || return 1; done
  "${g[@]}" /q/rahmen/kwin/rahmen.cpp -o "$P/plugins/org.kde.kdecoration3/org.suissetux.rahmen.so" "${e[@]}" -lkdecorations3 -lKF6CoreAddons -lQt6DBus -lQt6Gui -lQt6Core || return 1
  "${g[@]}" /q/rahmen/kwin/ecken.cpp -o "$P/lib/suissetux/ecken.so" "${e[@]}" -lkwin -lkdecorations3 -lwayland-server -lxcb -lQt6Gui -lQt6Core || return 1
  # Menüs von KWin (Alt+F3, Rechtsklick auf die Titelleiste) im Stil von SuisseTux
  "${g[@]}" -Wno-misleading-indentation -Wno-attributes -I/q/dolphin/qt /q/dolphin/qt/stil.cpp -o "$P/plugins/styles/suissetux6.so" "${e[@]}" -lKF6WindowSystem -lQt6DBus -lQt6Widgets -lQt6Gui -lQt6Core || return 1
  "${g[@]}" -DQT_NO_KEYWORDS /q/einstellungen/daten/effekt/bild.cpp -o "$P/plugins/kwin/effects/plugins/suissetux_bild.so" "${e[@]}" -lkwin -lKF6ConfigCore -lKF6CoreAddons -lQt6Gui -lQt6Core
}
teil() {
  local a=$1 n=$2; case $n in
    eigen) eigen;;
    kscreen) :;; # nur die HDR-Kalibrierung, gegen das Qt von Debian: system.sh
    wayland) mes wayland -Ddocumentation=false;; wayland-protocols) mes wayland-protocols;;
    # Nur der gemeinsame Kern; die Teile je Grafikkarte kommen weiter von Debian
    libdrm) mes libdrm -Dintel=disabled -Dradeon=disabled -Damdgpu=disabled -Dnouveau=disabled -Dvmwgfx=disabled -Dman-pages=disabled -Dvalgrind=disabled -Dcairo-tests=disabled -Dudev=false;;
    libei) TESTS=disabled mes libei -Dliboeffis=disabled;;
    vulkan-loader) cp -r /k/src/vulkan-loader/vulkan-headers/include/{vulkan,vk_video} "$P/include/";;
    qtbase) bau qtbase -DQT_BUILD_TESTS=OFF -DQT_BUILD_EXAMPLES=OFF -DINSTALL_LIBDIR=lib -DINSTALL_PLUGINSDIR=plugins -DINSTALL_QMLDIR=qml -DINSTALL_LIBEXECDIR=libexec -DINSTALL_TRANSLATIONSDIR=translations -DINPUT_opengl=desktop -DFEATURE_gtk3=OFF -DFEATURE_sql=OFF -DFEATURE_cups=OFF -DFEATURE_system_sqlite=OFF -DFEATURE_eglfs=OFF -DFEATURE_linuxfb=OFF -DFEATURE_vnc=OFF -DFEATURE_androiddeployqt=OFF -DFEATURE_journald=ON -DFEATURE_vulkan=ON -DQT_FEATURE_reduce_relocations=ON;;
    qt*) bau "$n" -DQT_BUILD_TESTS=OFF -DQT_BUILD_EXAMPLES=OFF $([ "$n" = qttools ] && echo "-DFEATURE_assistant=OFF -DFEATURE_designer=ON -DFEATURE_qdoc=OFF -DFEATURE_clang=OFF -DFEATURE_distancefieldgenerator=OFF -DFEATURE_pixeltool=OFF -DFEATURE_qtdiag=OFF -DFEATURE_qtplugininfo=OFF");;
    plasma-activities) bau "$n" "${kde[@]}" -DPLASMA_ACTIVITIES_LIBRARY_ONLY=ON;; # das QML-Modul braucht eine Datenbank, die KWin nicht benutzt
    frameworkintegration) bau "$n" "${kde[@]}" -DBUILD_KPACKAGE_INSTALL_HANDLERS=OFF;;
    # Aussehen in KWin selbst (Fenstermenü, Sperrbildschirm). Ohne plasma-integration nimmt Qt 6.12.1 seine eingebaute KDE-Vorgabe und stürzt dabei ab
    breeze) bau "$n" "${kde[@]}" -DBUILD_QT5=OFF -DBUILD_CURSOR=OFF -DWITH_DECORATIONS=OFF -DWITH_WALLPAPERS=OFF;; plasma-integration) bau "$n" "${kde[@]}" -DBUILD_QT5=OFF;;
    kiconthemes) bau "$n" "${kde[@]}" -DUSE_BreezeIcons=OFF;;
    kwin) bau kwin "${kde[@]}" "-DVulkan_INCLUDE_DIR=$P/include" -DKWIN_BUILD_KCMS=OFF -DKWIN_BUILD_RUNNERS=OFF -DKWIN_BUILD_DECORATIONS=OFF;;
    *) bau "$n" "${kde[@]}";;
  esac
}
export -f teil bau mes 2> /dev/null || true
{ grep -v '^#' /q/kwin/teile; echo 'eigen eigen'; } | while read -r a n; do
  [ -z "$AB" ] || { [ "$n" = "$AB" ] || continue; AB=; }
  [ -z "$NUR" ] || [[ " $NUR " = *" $n "* ]] || continue
  t=$(date +%s); if teil "$a" "$n" > "/k/protokoll/$n.log" 2>&1 < /dev/null; then echo "gut $n $(( $(date +%s) - t )) s"; else echo "FEHLER $n"; grep -nE "error:|Error|FAILED|Could not|not found|CMake Error" "/k/protokoll/$n.log" | head -20; exit 1; fi
done
