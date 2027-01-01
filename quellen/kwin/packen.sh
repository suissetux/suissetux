#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Läuft nach bauen.sh in derselben Bauumgebung (werkzeug/kapsel-bauen packen): macht aus dem Bau den Inhalt des Pakets.
# Ergebnis: /k/fertig/<fassung>/{wurzel,abhaengig,inhalt.sha256}; Fehlersuchdaten nach /k/symbole/<fassung> (bleiben hier, kommen in kein Paket)
set -euo pipefail; . /q/kwin/versionen; F=$PLASMA-$AUSGABE; P=/opt/suissetux-kwin/$F; Z=/bau/packen; E=/k/fertig/$F; S=/k/symbole/$F; export LC_ALL=C.UTF-8
# Ein früherer Lauf brach mitten in der Prüfung ab: Der Bau liegt noch daneben
if [ -d "$P.bau" ]; then rm -rf "${P:?}"; mv "$P.bau" "$P"; fi
for f in bin/kwin_wayland bin/kwin_wayland_wrapper libexec/kscreenlocker_greet lib/suissetux/ecken.so plugins/org.kde.kdecoration3/org.suissetux.rahmen.so plugins/platformthemes/KDEPlasmaPlatformTheme6.so plugins/styles/suissetux6.so plugins/styles/breeze6.so system/lib/libKF6Screen.so.8 system/bin/kscreen-doctor system/bin/hdrcalibrator system/share/locale/de/LC_MESSAGES/hdrcalibrator.mo; do [ -e "$P/$f" ] || { echo "$f fehlt" >&2; exit 1; }; done
# Den alten Inhalt zuerst weg: Scheitert das Packen, darf er nicht für den neuen gehalten werden
rm -rf "$Z" "$S" "$E"; mkdir -p "$Z$P" "$S"; D=$Z$P; cp -a "$P/." "$D/"; cd "$D"
# Nur, was zur Laufzeit gebraucht wird. bin: KWin selbst und sein Starthelfer
find bin -mindepth 1 ! -name 'kwin_wayland' ! -name 'kwin_wayland_wrapper' -delete
rm -rf include doc mkspecs metatypes modules phrasebooks sbom lib/{cmake,pkgconfig,systemd,objects-*} plugins/{designer,qmltooling,qmllint,qmlls,kcms,plasma/kcms,kstyle_config} share/{ECM,doc,man,aclocal,pkgconfig,applications,kdevappwizard,qlogging-categories6,kservices6,kservicetypes6,wayland,wayland-protocols,plasma-wayland-protocols,cmake,polkit-1,dbus-1/system-services,dbus-1/system.d,xdg/autostart} system/{include,lib/cmake,lib/pkgconfig,share/{ECM,pkgconfig}}
rm -rf qml/{Qt/test,QtTest,QmlTime,QtPositioning} plugins/position plugins/plasma/applets share/zsh; rm -f share/wayland-sessions/*.desktop libexec/{qlalr,qvkgen,qtwaylandscanner,qtattributionsscanner,qt_cyclonedx_generator.py}
# Den Dienst für die Nachtfarben (und nur er fragt nach dem Standort) stellt weiter Debian, KWin spricht ihn über D-Bus an
rm -f libexec/knighttimed share/dbus-1/services/org.kde.NightTime.service; find . \( -name '*.a' -o -name '*.prl' -o -name '*.la' -o -name '*.qmltypes' -o -name '*.debug' \) -delete
find libexec -maxdepth 1 -type f \( -name 'qt-*' -o -name 'moc' -o -name 'uic' -o -name 'rcc' -o -name 'qml*' -o -name 'syncqt*' -o -name 'tracegen' -o -name 'tracepointgen' -o -name 'cmake_automoc_parser' -o -name 'sanitizer-*' -o -name 'ensure_pro_file.cmake' -o -name 'lprodump' -o -name 'lrelease-pro' -o -name 'lupdate-pro' -o -name 'kconfig_compiler*' -o -name 'kioworker' -o -name 'kiod*' \) -delete
find lib system/lib -maxdepth 1 -type l -name '*.so' -delete
elf() { find . -type f -size +0 -print0 | sort -z | perl -0ne 'chomp; open(my $d, "<", $_) or next; read($d, my $b, 4); print "$_\n" if $b eq "\x7fELF"'; }
# Bibliotheken, die niemand mehr braucht (Reste von Werkzeugen), bis keine mehr übrig ist
while :; do
  elf | xargs objdump -p 2> /dev/null | awk '/NEEDED/ {print $2}' | sort -u > /bau/gebraucht; weg=0
  for f in lib/lib*.so.*; do [ -L "$f" ] && continue; s=$(objdump -p "$f" | awk '/SONAME/ {print $2}'); grep -qxF "$s" /bau/gebraucht || { rm -f "$f" "lib/$s"; weg=1; echo "ohne Nutzer, weg: $s"; }; done; [ $weg = 1 ] || break
done
# Fehlersuchdaten abtrennen: klein im Paket, hier trotzdem lesbare Absturzberichte
elf > /bau/elf; export S; tr '\n' '\0' < /bau/elf | xargs -0 -P8 -n8 bash -euc 'for f; do i=$(readelf -n "$f" 2> /dev/null | awk "/Build ID/ {print \$3}"); if [ -n "$i" ] && readelf -SW "$f" | grep "\.debug_info" > /dev/null; then mkdir -p "$S/${i:0:2}"; objcopy --only-keep-debug --compress-debug-sections=zstd "$f" "$S/${i:0:2}/${i:2}.debug"; fi; strip --strip-unneeded "$f"; done' _
# Wayland kommt ohne festen Pfad aus dem Bau und nähme sonst Teile von Debian dazu
while read -r f; do case $f in ./system/*) continue;; esac; objdump -p "$f" 2> /dev/null | grep -q 'NEEDED' || continue; objdump -p "$f" | grep -qE 'R(UN)?PATH' || { patchelf --set-rpath "$P/lib" "$f"; echo "fester Pfad ergänzt: $f"; }; done < /bau/elf
# Der Starthelfer sucht KWin über PATH: Dieser Ordner enthält nur das
mkdir -p start system/start; ln -s ../bin/kwin_wayland start/kwin_wayland; ln -s /usr/lib64/ld-linux-x86-64.so.2 system/start/org_kde_powerdevil
# Seine Rückfragen („antwortet nicht“, „ohne Rahmen“) sucht KWin zuerst neben sich selbst. Dort stehen die Dialoge von SuisseTux; fehlen sie, gilt das Original in libexec
for n in kwin_killer_helper kwin_dialog_helper; do [ -x "libexec/$n" ] || { echo "$n fehlt" >&2; exit 1; }; ln -s /usr/lib/suissetux/dialoge/$n "bin/$n"; done
# Jede Datei findet ihre Bibliotheken über den festen Pfad, nie über einen fremden oder einen relativen
while read -r f; do r=$(objdump -p "$f" | awk '/R(UN)?PATH/ {print $2}'); [ -z "$r" ] || for x in ${r//:/ }; do case $x in "$P"/*|'$ORIGIN'*) ;; *) echo "fremder Bibliothekspfad in $f: $x" >&2; exit 1;; esac; done; done < /bau/elf
# Sind alle QML-Module da, die Effekte, Fensterwechsler und Sperrbildschirm laden? Fehlt eines, bliebe zum Beispiel die Fensterübersicht einfach weg. (kcms: Einstellungen von KDE; showfps: Messanzeige; beides liefern wir nicht)
for m in $(find /k/src/kwin/src "$D" -name '*.qml' -not -path '*/kcms/*' -not -path '*/showfps/*' -print0 | xargs -0 grep -hoE '^ *import +[A-Za-z][A-Za-z0-9_.]+' | awk '{print $2}' | sort -u); do
  case $m in Qt|org.kde.kwin|org.kde.KWin.Effect.*|HelperWidgets) continue;; esac # in KWin eingebaut oder nur im Qt Designer
  [ -e "qml/${m//.//}/qmldir" ] || { echo "QML-Modul fehlt: $m" >&2; exit 1; }; done
# Alles auflösbar? Eigene Teile aus der Kapsel, der Rest von Debian
rm -rf /bau/pruef; mv "$P" "$P.bau"; mkdir -p "$P"; cp -a "$D/." "$P/"; fehl=0
while read -r f; do f=${f#./}; case $f in system/*) continue;; esac # gegen das Qt von Debian, geprüft in system.sh
  if ldd "$P/$f" 2>&1 | grep 'not found' > /bau/fehlt; then echo "$f: $(tr -s '\n\t' ' ' < /bau/fehlt)" >&2; fehl=1; fi
  if ldd "$P/$f" | grep -E '/(libQt6|libKF6|libkwin|libwayland-(client|server)|libkdecorations|libKWayland|libKScreenLocker)[^ ]* ' | grep -vE "=> $P/lib/" > /bau/fremd; then echo "$f nimmt Debians $(awk '{print $1}' /bau/fremd | tr '\n' ' ')" >&2; fehl=1; fi
done < /bau/elf; for u in KDE SuisseTux:KDE ""; do env XDG_CURRENT_DESKTOP="$u" KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 KDE_HOME_READONLY=1 QT_QPA_PLATFORM=offscreen "$P/bin/kwin_wayland" --version || { echo "KWin stürzt schon beim Anlaufen ab (XDG_CURRENT_DESKTOP=$u)" >&2; fehl=1; }; done; rm -rf "$P"; mv "$P.bau" "$P"; [ $fehl = 0 ]
# Abhängigkeiten von Debians Paketen
mkdir -p /bau/dep/debian; printf 'Source: x\n\nPackage: x\nArchitecture: amd64\nDepends: ${shlibs:Depends}\nDescription: x\n' > /bau/dep/debian/control; cd /bau/dep
mapfile -t e < <(grep -v '^\./system/' /bau/elf | sed "s#^\.#$D#"); (mv "$P" "$P.bau"; trap 'mv "$P.bau" "$P"' EXIT; dpkg-shlibdeps -O --ignore-missing-info -l"$D/lib" "${e[@]}" 2> /k/protokoll/shlibdeps.log) | sed 's/^shlibs:Depends=//' > /bau/abhaengig; [ -s /bau/abhaengig ]; cat /bau/abhaengig
# Lizenzen aller Teile und unser Bauweg samt Korrekturen (GPL)
O="$Z/usr/share/doc/suissetux-kwin-$F"; mkdir -p "$O/lizenzen" "$O/bau"; cp -r /q/kwin/{versionen,teile,baupakete,baupakete-system,bauen.sh,system.sh,packen.sh,patches,ergaenzung,korrekturen-geprueft} "$O/bau/"
{ printf 'KWin %s, abgeschlossen für SuisseTux unter %s\n\nQuellen unverändert von https://download.kde.org, https://download.qt.io und https://gitlab.freedesktop.org, dazu die Korrekturen unter bau/patches und die Sicherheitskorrekturen von Qt.\nDie genauen Fassungen stehen in bau/versionen und bau/teile, der Bauweg in bau/bauen.sh.\n\nLizenzen (Texte unter lizenzen/):\n' "$PLASMA" "$P"
for s in /k/src/*/; do n=$(basename "$s"); l=; for t in "$s"LICENSES/* "$s"COPYING* "$s"LICENSE*; do [ -f "$t" ] || continue; h=$(sha256sum "$t" | cut -c1-8); b=$(basename "$t" .txt); [ "$b" != COPYING ] || b=COPYING-$n; [ -e "$O/lizenzen/$b.txt" ] && [ "$(sha256sum "$O/lizenzen/$b.txt" | cut -c1-8)" != "$h" ] && b=$b-$n; cp "$t" "$O/lizenzen/$b.txt"; l+=" $b"; done; printf '%s:%s\n' "$n" "$l"; done; } > "$O/copyright"
rm -rf "$E"; mkdir -p "$E"; cp -r --no-preserve=ownership,timestamps "$Z" "$E/wurzel"; cp /bau/abhaengig "$E/"; (cd "$E/wurzel"; find . -type f -print0 | sort -z | xargs -0 sha256sum) > "$E/inhalt.sha256"; rm -rf "$Z" /bau/dep
du -sh "$E/wurzel" "$S" | sed 's/^/Fertig: /'
