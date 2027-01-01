#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# iso/live.sh: baut das Live-System des Installationsmediums ohne root nach arbeit/live.tar
cd "$(dirname "$0")/.."; . werkzeug/umgebung; . werkzeug/quellen; rm -f arbeit/live.tar
mmdebstrap --mode=unshare --variant=apt --aptopt='APT::Install-Recommends "false"' --aptopt='Acquire::Languages "none"' \
 --dpkgopt='path-exclude=/usr/share/man/*' --dpkgopt='path-exclude=/usr/share/doc/*' --dpkgopt='path-include=/usr/share/doc/*/copyright' \
 --setup-hook="$REGELN" --include="$(grep -v '^#' iso/live-pakete | paste -sd,)" trixie - "${DEBIAN[@]}" > arbeit/live.tar 2> arbeit/live.log
r=$?; echo "Ende $r"; tail -${1:-12} arbeit/live.log; ls -la arbeit/live.tar; exit $r
