#!/bin/bash
# pakete/bauen.sh [name …]: baut die eigenen Pakete und die signierte Paketquelle nach arbeit/repo
set -euo pipefail; cd "$(dirname "$0")/.."; B=$PWD; Q=$B/quellen; REPO=$B/arbeit/repo; V=1.0.$(date +%Y%m%d%H%M); mkdir -p "${REPO:?}"
exec 9> "$B/arbeit/repo.sperre"; flock 9   # nie zwei Läufe zugleich in dieselbe Paketquelle
. "$B/werkzeug/compiler"; . "$B/werkzeug/rustpfade"
T=$(mktemp -d); trap 'rm -rf "${T:?}"' EXIT
export CARGO_TARGET_DIR="$B/arbeit/ziel-system"; (cd quellen/system && cargo build --release --quiet && cargo test --release --quiet > /dev/null); R=$CARGO_TARGET_DIR/release; RI=$B/arbeit/ziel-installer/release
VERMERK='Original: SuisseTux, https://github.com/suissetux/suissetux'
grep -qF "$VERMERK" "$Q/herkunft/src/lib.rs" && grep -qF "$VERMERK" "$Q/release/copyright" && "$B/werkzeug/vermerke" > /dev/null || { echo "Herkunftsvermerk fehlt: werkzeug/vermerke zeigt, wo (mit --setzen ergänzt es ihn)" >&2; exit 1; }
printf '%s\n© 2026 SuisseTux. GPL-3.0-or-later mit Zusatz nach Ziffer 7: Dieser Vermerk muss erhalten bleiben.\n' "$VERMERK" > "$T/vermerk"
# Schreibt den Vermerk in den Abschnitt .suissetux jedes eigenen Programms (zeigen: readelf -p .suissetux <programm>). Ausgenommen: das Modul für kded, es steht unter der LGPL von KDE, und Programme von KDE selbst (kwin-nachtrag)
vermerken() {
  local f; while IFS= read -r -d '' f; do
    [ "$(head -c 4 "$f" | tr -d '\0')" = $'\x7fELF' ] || continue; case $f in */kf6/kded/* | */kwin-nachtrag/*/hdrcalibrator) continue ;; esac
    readelf -S -W "$f" | grep -qF ' .suissetux ' || objcopy --add-section .suissetux="$T/vermerk" --set-section-flags .suissetux=noload,readonly "$f"
    readelf -p .suissetux "$f" | grep -qF "$VERMERK" || { echo "Herkunftsvermerk fehlt in ${f#"$Z"}" >&2; return 1; }
  done < <(find "$Z" -type f -print0); }
paket() { # name, abhängigkeiten, beschreibung; Inhalt liegt in $Z
  local n=${1:?} gr s; gr=$(du -sk "$Z" | cut -f1); mkdir -p "$Z/DEBIAN" "$Z/usr/share/doc/$n"
  # Lizenz des Pakets und aller eingebauten Rust-Bibliotheken; RUST setzt die .paket-Datei auf den Ordner mit Cargo.toml
  # Der Herkunftsvermerk (quellen/herkunft) steht in jedem Paket und in jedem eigenen Programm. KWin samt Qt ist nicht von uns und bleibt, wie es ist
  local c="$Z/usr/share/doc/$n/copyright" h=
  case $n in suissetux-kwin) printf '%s\n' "KWin und Qt sind freie Software von KDE und der Qt Company, nicht von SuisseTux." "Dieses Paket enthält nur den Verweis auf die aktuelle Fassung. Alle Lizenzen, der ganze Quelltext der Änderungen und die Bauanleitung liegen im Paket suissetux-kwin-<Fassung> unter /usr/share/doc." > "$c" ;; esac
  case $n in suissetux-kwin*) ;; *) h=$'\nHomepage: https://github.com/suissetux/suissetux'
    [ -f "$c" ] || cp "$Q/release/copyright" "$c"
    grep -qF "$VERMERK" "$c" || { echo; sed -n '/^Herkunft/,$p' "$Q/release/copyright"; } >> "$c"
    if [ "$n" != suissetux-cs9711 ]; then vermerken; fi ;; esac
  if [ -n "$RUST" ]; then (cd "$RUST" && cargo metadata --offline --locked --format-version 1 --filter-platform x86_64-unknown-linux-gnu) | python3 -I "$B/werkzeug/lizenzen.py" > "$Z/usr/share/doc/$n/DRITTE.txt"; [ -s "$Z/usr/share/doc/$n/DRITTE.txt" ]; fi
  printf 'Package: %s\nVersion: %s\nArchitecture: amd64\nMaintainer: SuisseTux <suissetux@localhost>\nInstalled-Size: %s\nDepends: %s\nSection: misc\nPriority: optional%s\nDescription: %s\n' "$n" "$V" "$gr" "$2" "$h" "$3" > "$Z/DEBIAN/control"
  # Der Systemname in suissetux-release ist keine Einstellung: er soll jedes Update mitmachen
  if [ -d "$Z/etc" ]; then (cd "$Z" && find etc -type f | sed 's#^#/#' | { grep -vxE '/etc/lsb-release' || true; } > DEBIAN/conffiles); fi
  chmod -R u=rwX,go=rX "$Z"; for s in preinst postinst prerm postrm; do if [ -f "$Z/DEBIAN/$s" ]; then chmod 755 "$Z/DEBIAN/$s"; fi; done
  # Nichts von diesem PC darf ins Paket: kein Heimordner (steht sonst als Pfad in Programmen), kein privater Schlüssel
  s=$(grep -rlaF -e "$HOME" "$Z" || true; grep -rlaE -e '^-----BEGIN ([A-Z]+ )*PRIVATE KEY( BLOCK)?-----' "$Z" || true)
  if [ -n "$s" ]; then echo "Heimordner oder privater Schlüssel in $n: ${s//"$Z"/}" >&2; return 1; fi
  # Im UEFI steht immer genau ein Eintrag (feste Regel): Nur der Installer und uefi-eintrag dürfen dort schreiben
  # „shim-signed“ davor: die Liste unentfernbarer Pakete in quellen/entfernbar, sie nennt efibootmgr nur beim Namen
  s=$(grep -rlaP -e '(?<!shim-signed)efibootmgr|grub-(multi-)?install' "$Z/usr" "$Z/etc" "$Z/DEBIAN" "$Z/opt" 2> /dev/null | sed "s#^$Z/##" | grep -vxE 'usr/lib/suissetux/uefi-eintrag|usr/sbin/grub-install|DEBIAN/(control|preinst|postrm)|usr/share/doc/.*' || true)
  if [ -n "$s" ] && [ "$n" != suissetux-installer ]; then echo "$n fasst Starteinträge im UEFI an: $s" >&2; return 1; fi
  rm -f "${REPO:?}/${n:?}"_*.deb; dpkg-deb --root-owner-group -Zzstd --build "$Z" "$REPO/${n}_${V}_amd64.deb" > /dev/null; }
i() { install -Dm644 "$@"; }; x() { install -Dm755 "$@"; }
# Tests laufen still; scheitert einer, steht im Protokoll, welcher
still() { local o; o=$(mktemp); if "$@" > "$o" 2>&1; then rm -f "$o"; else grep -E "^error|panicked|FAILED|failed|^  *(left|right):" "$o" | head -30 || true; tail -15 "$o"; rm -f "$o"; return 1; fi; }
# install -t legt den Zielordner mit -D selbst an
# Vier Pakete gleichzeitig, jedes in seinem eigenen Unterprozess mit eigenem Protokoll (GUT steht fest, bevor das Rezept läuft: Es darf $n selbst benutzen). Scheitert eines, scheitert der ganze Lauf.
# Nicht mit && oder || an den Unterprozess hängen: Dann gälte „set -e“ darin nicht mehr.
L=(); for f in "$B"/pakete/*.paket; do n=$(basename "$f" .paket); if [ $# = 0 ] || [[ " $* " == *" $n "* ]]; then
  while [ "$(jobs -rp | wc -l)" -ge 4 ]; do sleep .2; done; L+=("$n")
  (trap - EXIT; set -euo pipefail; Z=$T/$n; RUST=; mkdir -p "$Z"; readonly GUT="$T/$n.gut"; . "$f"; touch "$GUT") > "$T/$n.log" 2>&1 &
fi; done; wait
fehl=0; for n in "${L[@]}"; do cat "$T/$n.log"; if [ -e "$T/$n.gut" ]; then echo "gebaut: $n"; else echo "FEHLER: $n"; fehl=1; fi; done; [ $fehl = 0 ]
# Zwei Pakete mit derselben Datei liessen sich nicht zusammen installieren
s=$(cd "$REPO"; for d in *.deb; do dpkg-deb -c "$d" | awk -v p="${d%%_*}" '$1 !~ /^d/ {print $6, p}'; done | sort | awk '{if ($1 == l && $2 != q) print $1, q, $2; l=$1; q=$2}'); if [ -n "$s" ]; then echo "Dieselbe Datei in zwei Paketen: $s" >&2; exit 1; fi
cd "$REPO"; apt-ftparchive packages . > Packages; apt-ftparchive -o APT::FTPArchive::Release::Origin=SuisseTux -o APT::FTPArchive::Release::Label=SuisseTux release . > "$T/Release"; mv "$T/Release" Release
gpg --homedir "$B/geheim/gnupg" --batch --yes --clearsign -o InRelease Release; gpg --homedir "$B/geheim/gnupg" --batch --yes --export -o suissetux.gpg; chmod -R go+rX .; ls -la | awk '{print $5,$9}' | tail -n +4
