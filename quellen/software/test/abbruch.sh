#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# abbruch.sh: Strom weg mitten in einem vollen Update (Test-VM). Erwartet: Der nächste Lauf stellt alles fertig.
H=$(cd "$(dirname "$0")" && pwd); v() { "$H/vm.sh" "$@"; }
ruf() { v s "busctl --timeout=600 call org.suissetux.Software /org/suissetux/Software org.suissetux.Software1 $*"; }
stand() { ruf Stand | sed 's/^s "//; s/"$//; s/\\"/"/g'; }
fertig() { for _ in $(seq 900); do s=$(stand 2>/dev/null); case $s in *'"ergebnis":{'*) echo "$s"; return;; esac; sleep 1; done; echo "Zeit abgelaufen: $s"; }
bei=${1:-0.62}
v aus; v neu; v s 'apt-get update -q >/dev/null; apt-get install -yq appstream apt-config-icons apt-config-icons-large 2>&1 | tail -1'; "$H/einspielen.sh"
echo "1. Plan: $(ruf Planen sas aktualisieren 0 | wc -c) Zeichen"
v s 'busctl call org.suissetux.Software /org/suissetux/Software org.suissetux.Software1 Planen sas aktualisieren 0' | sed 's/^s "//; s/"$//; s/\\"/"/g' > /tmp/plan.$$; W=$(python3 -I -c 'import json,sys; p=json.load(open(sys.argv[1]))["Ok"]; w=[x["name"] for x in p["weg"]]; print(len(w),*w)' /tmp/plan.$$); rm /tmp/plan.$$
echo "   zu entfernen: $W"; ruf Ausfuehren sasas aktualisieren 0 $W
for _ in $(seq 3000); do s=$(stand); a=$(sed -n 's/.*"schritt":"einrichten","anteil":\([0-9.]*\).*/\1/p' <<< "$s"); [ -n "$a" ] && awk "BEGIN{exit !($a>=$bei)}" && break; case $s in *'"ergebnis":{'*) echo "zu früh fertig: $s"; exit 1;; esac; sleep .2; done
echo "2. Strom weg bei $a"; v hart; v start
v s 'echo "3. Reste: $(ls /var/lib/dpkg/updates | wc -l) offene Einträge"; dpkg --audit | head -5; dpkg-query -W -f "\${db:Status-Status}\n" | sort | uniq -c'
echo "4. nächster Lauf"; ruf Planen sas aktualisieren 0 | grep -o 'unterbrochen[^,]*'; ruf Ausfuehren sasas aktualisieren 0 $W; fertig
v s 'echo "5. danach"; dpkg --audit | wc -l; dpkg-query -W -f "\${db:Status-Status}\n" | sort | uniq -c; apt-get check -q; ls /boot; firefox --version; apt-get -s dist-upgrade | tail -1; systemctl --failed --no-legend; journalctl -u suisoftware-dienst --no-pager | tail -8; cp /var/log/suissetux-software.log /root/p.log'
v s 'cat /root/p.log' > "$H/../../../arbeit/ziel-software/abbruch-$bei.log"
