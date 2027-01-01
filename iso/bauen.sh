#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# iso/bauen.sh [ziel.iso]: baut die ISO aus arbeit/live.tar und arbeit/repo, ohne root. STUFE=3 schnell zum Testen, 19 klein zum Ausliefern; PRUEF=1 Testfassung
set -eu; cd "$(dirname "$0")/.."; Z=$(realpath -m "${1:-arbeit/suissetux.iso}"); B=/tmp/sxdeb-bau; mkdir -p -m755 $B; export STUFE=${STUFE:-19} PRUEF=${PRUEF:-0}; . werkzeug/umgebung
# Die Testfassung hat einen Fernzugang: Sie darf nie wie eine fertige ISO heissen
[ "$PRUEF" != 1 ] || case "$(basename "$Z")" in pruef*.iso) ;; *) echo "Testfassung nur als pruef*.iso" >&2; exit 1;; esac
# Der Testdienst liegt in einem eigenen Ordner. Ist er älter als die Quelle, installiert die Test-VM eine alte Paketliste, und der Test sagt nichts aus
if [ "$PRUEF" = 1 ]; then for f in arbeit/ziel-pruefung/release/suissetux-installd arbeit/ziel-installer/release/examples/auftrag; do
  q=quellen/installer/protokoll; [ "${f##*/}" = auftrag ] || q="$q quellen/installer/dienst"
  [ -f $f ] && [ -z "$(find $q -type f -newer $f -print -quit)" ] || { echo "Abbruch: $f ist älter als die Quelle. iso/pruefung.sh baut es neu" >&2; exit 1; }
done; fi
# Eine ISO zum Ausliefern: In keinem Paket steht etwas Privates, und die Adresse für Updates antwortet mit unserer Unterschrift. ADRESSE=spaeter übergeht nur die Adresse
if [ "$PRUEF" != 1 ]; then
  [ ! -e werkzeug/privat-pruefen ] || python3 -I werkzeug/privat-pruefen arbeit/repo; a=$(grep -m1 "^https://" quellen/software/daten/quelle); t=$(mktemp -d)
  if curl -fsS --max-time 30 -o "$t/InRelease" "$a/InRelease" && gpgv --keyring "$PWD/arbeit/repo/suissetux.gpg" -o /dev/null "$t/InRelease" 2> "$t/gpg"; then echo "Update-Adresse gut: $a"
  elif [ "${ADRESSE:-}" = spaeter ]; then echo "ACHTUNG: $a antwortet noch nicht mit unserer Unterschrift" >&2; else cat "$t/gpg" >&2 || true; echo "Abbruch: $a antwortet nicht mit unserer Unterschrift" >&2; exit 1; fi; rm -r "$t"
fi
B=$PWD; . werkzeug/compiler; . werkzeug/rustpfade; (cd quellen/system && CARGO_TARGET_DIR="$OLDPWD/arbeit/ziel-system" cargo build --release --quiet -p medium-suche)
werkzeug/ns bash -euc 'B=/tmp/sxdeb-bau; rm -rf $B/medium; mkdir $B/medium; tar -C $B/medium --numeric-owner --xattrs --exclude="./dev/*" -xpf arbeit/live.tar; iso/einrichten.sh $B/medium; iso/abbild.sh $B/medium "$1"' _ "$Z"
