#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# messen.sh [beschriftung]: Zeit je Bild auf der echten Grafikkarte bei 5120x2160 (werkzeug/gpu-probe), Fenster fast bildschirmfüllend. Braucht den Baum /tmp/sxdeb-gpu/w.
set -e; H=$(cd "$(dirname "$0")/.." && pwd); B=$H/../..; T=/tmp/sxdeb-gpu/software; Z=$B/arbeit/ziel-software; mkdir -p $T/bilder
"$H/bauen" build --release -p suisoftware --example messen 2>&1 | grep -E '^error' -A8 || true
cp "$Z/release/examples/messen" $T/
# Katalog und Logos dieses Rechners, nur gelesen
if [ ! -f $T/katalog.json ]; then XDG_CACHE_HOME=$T/ablage $T/messen $T/katalog.json; for o in /var/lib/swcatalog/icons /var/lib/flatpak/appstream/flathub/x86_64/active/icons; do [ -d $o ] && mkdir -p "$T/bilder$o" && cp -rL $o/. "$T/bilder$o/"; done; fi
TEIL=$T HEIM=/probe/heim XKWIN="${XKWIN:-}" UMG="KATALOG=/probe/katalog.json BILDER=/probe/bilder TEXT=${TEXT:-1} ICED_PRESENT_MODE=${TAKT:-immediate} ${UMG:-}" "$B/werkzeug/gpu-probe" 'mkdir -p $HOME/.config; /probe/messen 2>/probe/messen.log'
