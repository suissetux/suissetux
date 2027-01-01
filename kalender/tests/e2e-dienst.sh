#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Durchlauftest des Dienstes in einer eigenen D-Bus-Sitzung (stört den Desktop nicht).
set -euo pipefail
H=$(cd "$(dirname "$0")/.." && pwd); export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$H/../arbeit/ziel-kalender}
"$H/bauen" build --quiet -p mk-daemon --bin suicalendar-dienst --example e2e_seed
cd "$H"; exec dbus-run-session --config-file="$H/tests/dbus-test.conf" -- python3 -I tests/e2e_dienst.py "$(cd "$CARGO_TARGET_DIR/debug" && pwd)"
