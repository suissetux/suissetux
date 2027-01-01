#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# iso/ziel.sh <name> <listen …>: baut ein Zielsystem ohne root als Baum /tmp/sxdeb-bau/<name> (zum Entwickeln und Prüfen)
cd "$(dirname "$0")/.."; . werkzeug/umgebung; . werkzeug/quellen; n=$1; shift; B=/tmp/sxdeb-bau
P=$(for l in "$@"; do grep -v '^#' listen/$l; done | grep -v suissetux- | tr -s ' \n' ',' | sed 's/^,//;s/,$//')
A=(); case " $* " in *" spiele "*|*" nvidia "*) A=(--architectures=amd64,i386);; esac
mmdebstrap --mode=unshare --variant=apt "${A[@]}" --aptopt='APT::Install-Recommends "false"' --aptopt='Acquire::Languages "none"' --aptopt='Acquire::Queue-Mode "host"' \
 --setup-hook="$REGELN" --include="$P" trixie - "${DEBIAN[@]}" "${FREMD[@]}" > arbeit/$n.tar 2> arbeit/$n.log
r=$?; echo "Ende $r"; tail -12 arbeit/$n.log; [ $r = 0 ] || exit $r
werkzeug/ns bash -c "rm -rf $B/$n; mkdir -p $B/$n; tar -C $B/$n --numeric-owner --xattrs --exclude='./dev/*' -xpf arbeit/$n.tar; du -sh $B/$n"; rm arbeit/$n.tar
