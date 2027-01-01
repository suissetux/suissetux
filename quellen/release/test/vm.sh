#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# quellen/release/test/vm.sh [minuten]: als root in der Test-VM laufen lassen, während der Testbenutzer angemeldet ist. Prüft Datenschutz und Härtung.
# Mit Minuten: horcht so lange mit, welche Namen der PC im Leerlauf nachschlägt. Danach Firefox und Thunderbird öffnen und wieder schliessen, sie zählen mit.
# Über die Standardeingabe kommt auf Wunsch das Passwort der Testinstallation: Dann sucht es nach Resten davon und nennt nur die Datei.
set -u; f=0; ok() { echo "gut      $*"; }; nein() { echo "SCHLECHT $*"; f=1; }; p() { local t=$1; shift; if "$@" > /dev/null 2>&1; then ok "$t"; else nein "$t"; fi; }
[ "$EUID" = 0 ] || { echo "Nur als root" >&2; exit 2; }
echo "== Systemname"
for n in /usr/lib/os-release; do p "$n von uns, Debians Datei daneben" sh -c "grep -q SuisseTux $n && ! dpkg --verify suissetux-release | grep -q $n && test -s $n.debian"; done
p "Paketquellen lesbar und ohne Widerspruch (auch mit Steam)" sh -c 'apt-get check && test -s /etc/apt/sources.list.d/steam.sources && ! test -e /etc/apt/sources.list.d/steam-stable.list'
echo "== Telemetrie"
p "thunderbird: Voreinstellung da" grep -q 'healthreport.uploadEnabled", false' /etc/thunderbird/defaults/pref/suissetux-privat.js
p "firefox: Standard von Mozilla, nichts von uns verstellt" test ! -e /etc/firefox/defaults/pref/suissetux-privat.js
p "KDE-Rückmeldung aus" grep -qx 'Enabled=false' /etc/xdg/KDE/UserFeedback.conf
for q in popularity-contest reportbug kerneloops; do p "$q gesperrt und nicht da" sh -c "! dpkg -s $q && ! apt-cache policy $q | grep -E '^  (Candidate|Installationskandidat|Candidat|Candidato)' | grep -q '[0-9]'"; done
echo "== Härtung"
for n in /proc/sys/net/ipv[46]/conf/*/accept_redirects; do [ "$(cat "$n")" = 0 ] || nein "$n"; done; ok "Umleitungen je Netzwerkkarte geprüft"
p "BPF gehärtet" [ "$(sysctl -n net.core.bpf_jit_harden)" = 1 ]
p "kein LLMNR, kein mDNS in resolved" sh -c '! ss -Hltun | grep -qE ":5355 "'
echo "offen nach aussen (erwartet: nur avahi 5353, KDE Connect 1716, DHCP):"; ss -Hltunp | awk '$5 !~ /^(127\.|\[::1\]|\[::ffff:127)/ {print "  ",$1,$5,$7}' | sort -u
echo "== Schutzprofile"
for n in $(grep -hoE "^profile [^ ]+" /etc/apparmor.d/sui* | cut -d" " -f2 | sort -u); do p "$n geladen und erzwungen" grep -qx "$n (enforce)" /sys/kernel/security/apparmor/profiles; done
systemctl start suisysteminfo-dienst.service; d=$(systemctl show -p MainPID --value suisysteminfo-dienst.service)
p "Dienst von Sui-Systeminfo läuft im Profil" grep -qx "suisysteminfo-dienst (enforce)" "/proc/$d/attr/current"
v=$(journalctl -b --no-pager | grep -E 'apparmor="DENIED".*(profile|label)="suisysteminfo' | grep -oE '(operation|name|member|interface)="[^"]*"' | sort | uniq -c); [ -z "$v" ] && ok "Sui-Systeminfo: nichts verweigert" || nein "Sui-Systeminfo: verweigert $v"
echo "== Absturz ohne Speicherabbild"
runuser -u nobody -- sh -c 'kill -SEGV $$'; sleep 4
p "Absturz steht im Protokoll" sh -c 'journalctl -b -t systemd-coredump --since -1min | grep -q "dumped core\|terminated abnormally"'
p "keine Abbilder auf der Platte" sh -c '[ -z "$(ls -A /var/lib/systemd/coredump)" ]'
if [ ! -t 0 ] && IFS= read -r w && [ -n "$w" ]; then echo "== Reste des Testpassworts"
  r=$(grep -rlaF -f <(printf '%s\n' "$w") /etc /var /home /root /boot /tmp /run --exclude-dir=proc 2>/dev/null); [ -z "$r" ] && ok "in keiner Datei" || nein "gefunden in: $r"
  [ "$(journalctl --no-pager | grep -cF -f <(printf '%s\n' "$w"))" = 0 ] && ok "nicht im Protokoll" || nein "im Protokoll"
fi
if [ "${1:-0}" -gt 0 ]; then echo "== Nachgeschlagene Namen in $1 Minuten"
  o=$(timeout "$(($1*60))" resolvectl monitor 2>/dev/null | grep -oE "Q: [^ ]+ IN [A-Z]+" | awk '{print $2}' | sort | uniq -c | sort -rn); echo "$o"
  # Firefox fragt beim allerersten Start sein Land ab (für die Suchmaschine). Standard von Mozilla, das bleibt so. Thunderbird darf das nicht: dann ist quellen/release/mozilla/thunderbird.js unwirksam
  if grep -q "location\.services" <<< "$o"; then
    if ls -d /home/*/.config/mozilla/firefox /home/*/.mozilla/firefox > /dev/null 2>&1; then echo "Hinweis: Länderabfrage gesehen, Firefox war offen (sein Standard). Im Zweifel Thunderbird allein mit frischem Profil prüfen"; else nein "Länderabfrage ohne Firefox"; fi
  fi
  if grep -qiE "telemetry|sentry\.io|incoming\.thunderbird|live\.thunderbird|ads\.mozilla|metrics|popcon|telemetry\.kde" <<< "$o"; then nein "Telemetrie im Netz"; else ok "keine bekannte Telemetrie-Adresse"; fi
fi
exit $f
