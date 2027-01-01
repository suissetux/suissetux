#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# einspielen.sh [debug|release]: Programme und Dateien ohne Paketbau in die Test-VM kopieren (zum Entwickeln)
set -e; H=$(cd "$(dirname "$0")/.." && pwd); Z=$H/../../arbeit/ziel-software/${1:-debug}; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; F=$H/daten
l() { install -Dm"$1" "$2" "$T/$3"; }
[ -f "$Z/suisoftware" ] && { l 755 "$Z/suisoftware" usr/bin/suisoftware; strip "$T/usr/bin/suisoftware"; }
l 755 "$Z/suisoftware-dienst" usr/libexec/suissetux/suisoftware-dienst; l 644 "$F/suisoftware.desktop" usr/share/applications/suisoftware.desktop; l 644 "$H/../grafik/aus/symbole/hicolor/scalable/apps/suisoftware.svg" usr/share/icons/hicolor/scalable/apps/suisoftware.svg
l 644 "$F/org.suissetux.Software.conf" usr/share/dbus-1/system.d/org.suissetux.Software.conf; l 644 "$F/org.suissetux.Software.service" usr/share/dbus-1/system-services/org.suissetux.Software.service
l 644 "$F/org.suissetux.software.policy" usr/share/polkit-1/actions/org.suissetux.software.policy; l 644 "$F/suisoftware-dienst.service" usr/lib/systemd/system/suisoftware-dienst.service; l 644 "$F/claude.asc" usr/share/suissetux/software/claude.asc
l 755 "$Z/suissetux-treiber" usr/libexec/suissetux/suissetux-treiber; for u in service timer; do l 644 "$F/suissetux-treiber.$u" usr/lib/systemd/system/suissetux-treiber.$u; done
for u in service path; do l 644 "$F/suissetux-treiber-meldung.$u" usr/lib/systemd/user/suissetux-treiber-meldung.$u; done
l 644 "$H/../release/flathub.flatpakrepo" usr/share/flatpak/remotes.d/flathub.flatpakrepo
tar -C "$T" --owner=0 --group=0 -c usr | "$H/test/vm.sh" s 'systemctl stop suisoftware-dienst 2>/dev/null; tar -C / --keep-directory-symlink -x; systemctl daemon-reload; systemctl reload dbus-broker dbus 2>/dev/null; true'
