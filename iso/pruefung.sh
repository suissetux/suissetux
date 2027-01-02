#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# iso/pruefung.sh: Installer und Pakete neu bauen und eine schnelle Test-ISO erzeugen (arbeit/pruef.iso, mit Fernzugang, nie ausliefern)
# iso/pruefung.sh nur-iso: Pakete in arbeit/repo nicht neu bauen. Nötig, wenn sie genau so bleiben müssen, wie sie online sind
set -e; cd "$(dirname "$0")/.."
# Übersetzt wird immer in der Bauumgebung: Auf dem PC gebaut, verlangten die Programme eine neuere C-Bibliothek, als Debian hat
if [ "${WERK:-}" != 1 ]; then werkzeug/werk iso/pruefung.sh "$@"; STUFE=3 PRUEF=1 iso/bauen.sh arbeit/pruef.iso 2>&1 | tail -2; exit; fi
B=$PWD; . werkzeug/compiler; . werkzeug/rustpfade; cd quellen/installer
CARGO_TARGET_DIR="$B/arbeit/ziel-installer" cargo build --release --quiet; CARGO_TARGET_DIR="$B/arbeit/ziel-installer" cargo build --release --quiet -p protokoll --example auftrag; CARGO_TARGET_DIR="$B/arbeit/ziel-pruefung" cargo build --release --quiet -p suissetux-installd --features pruefung
touch "$B/arbeit/ziel-pruefung/release/suissetux-installd" "$B/arbeit/ziel-installer/release/examples/auftrag" # cargo hat eben geprüft, dass beide aktuell sind; iso/bauen.sh vergleicht danach das Alter mit der Quelle
cd "$B"; [ "${1:-}" != nur-iso ] || exit 0; pakete/bauen.sh "$@" > arbeit/pakete.log 2>&1 || { tail -5 arbeit/pakete.log; exit 1; }
