#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# iso/einrichten.sh <live-baum>: macht aus dem Debian-Grundsystem das Live-System. Läuft in werkzeug/ns. PRUEF=1: Fernzugang für die Test-VM (nie ausliefern)
set -eu; cd "$(dirname "$0")/.."; R=${1:?}; [ -d "$R/usr/lib/modules" ]; c() { werkzeug/chr "$R" "$@"; }
mkdir -p "$R/opt"; cp -r arbeit/repo "$R/opt/suissetux-repo"; chown -R 0:0 "$R/opt/suissetux-repo"; echo 'deb [signed-by=/opt/suissetux-repo/suissetux.gpg] file:/opt/suissetux-repo ./' > "$R/etc/apt/sources.list.d/medium.list"
# mmdebstrap nennt den Schlüssel am Ort des Baurechners; im Live-System liegt er im Paket von Debian
rm -f "$R"/etc/apt/sources.list.d/0*.list; sed -i 's#signed-by=[^] ]*/debian.gpg#signed-by=/usr/share/keyrings/debian-archive-keyring.gpg#' "$R/etc/apt/sources.list"; ! grep -q "signed-by=/tmp" "$R/etc/apt/sources.list"
export NETZ=1; P="suissetux-release suissetux-boot suissetux-schluessel suissetux-cs9711 suissetux-klang suissetux-installer"; [ "${PRUEF:-0}" = 1 ] && P="$P openssh-server"
# Startabbild erst am Schluss, sonst entsteht es für jedes Paket neu
c dpkg-divert --quiet --local --rename --divert /usr/bin/dracut.echt --add /usr/bin/dracut; ln -s true "$R/usr/bin/dracut"
c sh -c "apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends $P" 2>&1 | grep -E "^(E:|W:|Err)|error" || true
rm "$R/usr/bin/dracut"; c dpkg-divert --quiet --local --rename --remove /usr/bin/dracut
c dpkg -s suissetux-installer | grep -q "^Status: install ok installed"
cp -r --no-preserve=ownership iso/wurzel/. "$R/"; install -Dm755 arbeit/ziel-system/release/medium-suche "$R/usr/lib/dracut/modules.d/80suissetux-medium/medium-suche"; install -Dm755 arbeit/ziel-system/release/grafik-probe "$R/usr/local/bin/grafik-probe"; rm -f "$R/etc/dracut.conf.d/50-suissetux.conf" "$R/etc/apt/sources.list.d/medium.list" "$R"/opt/suissetux-repo/suissetux-installer_*.deb; cp iso/dracut.conf "$R/etc/dracut.conf.d/50-medium.conf"
echo suissetux > "$R/etc/hostname"; printf '127.0.0.1 localhost\n127.0.1.1 suissetux\n' > "$R/etc/hosts"; echo LANG=C.UTF-8 > "$R/etc/locale.conf"; : > "$R/etc/machine-id"; rm -f "$R/var/lib/dbus/machine-id"
printf 'XKBMODEL="pc105"\nXKBLAYOUT="ch"\nXKBVARIANT=""\nXKBOPTIONS=""\nBACKSPACE="guess"\n' > "$R/etc/default/keyboard"
ln -sf ../run/systemd/resolve/stub-resolv.conf "$R/etc/resolv.conf"
c systemd-sysusers; c /usr/lib/suissetux/bootmenue
c systemctl --quiet set-default graphical.target; c systemctl --quiet enable NetworkManager systemd-resolved systemd-timesyncd suissetux-installd suissetux-installer suissetux-probe
for d in apt-daily.timer apt-daily-upgrade.timer unattended-upgrades.service dpkg-db-backup.timer e2scrub_all.timer e2scrub_reap.service fstrim.timer NetworkManager-wait-online.service systemd-networkd.service systemd-networkd.socket systemd-networkd-wait-online.service console-setup.service; do c systemctl --quiet disable "$d" 2>/dev/null || true; done
if [ "${PRUEF:-0}" = 1 ]; then c systemctl --quiet enable ssh; mkdir -p "$R/root/.ssh"; cp geheim/vm-key.pub "$R/root/.ssh/authorized_keys"; chmod 700 "$R/root/.ssh"; chown -R 0:0 "$R/root/.ssh"; cp arbeit/ziel-installer/release/examples/auftrag "$R/usr/bin/"; cp arbeit/ziel-pruefung/release/suissetux-installd "$R/usr/bin/suissetux-installd"; fi
K=$(ls "$R/usr/lib/modules" | sort -V | tail -1); c dracut --force --kver "$K" "/boot/initrd.img-$K" 2>&1 | grep -iE "error|cannot|not found" || true
# Ohne diese Teile findet das Medium sein System nicht und schaltet gleich wieder aus
for m in dmsquash-live overlayfs plymouth suissetux-medium; do c lsinitrd -m "/boot/initrd.img-$K" 2> /dev/null | grep -qx "$m" || { echo "Abbruch: Im Startabbild fehlt $m" >&2; exit 1; }; done
rm -rf "$R"/var/lib/apt/lists/* "$R"/var/cache/apt/*.bin "$R"/var/log/*.log "$R"/var/log/apt/*
# Fertige ISO: Vom Fernzugang der Testfassung darf nichts drin sein
if [ "${PRUEF:-0}" != 1 ]; then
  rmdir "$R/root/.ssh" 2>/dev/null || true   # legt Debian leer an
  for f in usr/sbin/sshd root/.ssh usr/bin/auftrag; do [ ! -e "$R/$f" ] || { echo "Abbruch: $f gehört nur in die Testfassung" >&2; exit 1; }; done
  ! grep -qaE "PRUEF_KONSOLE|authorized_keys" "$R/usr/bin/suissetux-installd" || { echo "Abbruch: suissetux-installd ist die Testfassung" >&2; exit 1; }
fi
