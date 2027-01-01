#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# system.sh: baut das Testsystem für vm.sh (ohne root) nach arbeit/ziel-software/vm. Absichtlich mit altem Stand
# (nur „trixie“ ohne die Updates seither), damit echte Updates anstehen. Benutzer alex/geheim-Wort-7 (sudo). Nie ausliefern.
set -euo pipefail; B=$(cd "$(dirname "$0")/../../.." && pwd); ICH=$B/quellen/software/test/system.sh; cd "$B"; Q=$B/quellen; V=$B/arbeit/ziel-software/vm; Z=$V/system.raw; T=/tmp/sxdeb-bau/software-vm; K=/tmp/sxdeb-bau/software-quellen
if [ "${INNEN:-}" = 1 ]; then R=$T; c() { "$B/werkzeug/chr" "$R" "$@"; }
  mkdir -p "$R/root/.ssh"; cp "$V/schluessel.pub" "$R/root/.ssh/authorized_keys"; chmod 700 "$R/root/.ssh"; chown -R 0:0 "$R/root/.ssh"
  mkdir -p "$R/opt/suissetux-repo"; cp "$K"/repo/* "$R/opt/suissetux-repo/"; chown -R 0:0 "$R/opt"; printf 'Types: deb\nURIs: file:/opt/suissetux-repo\nSuites: ./\nSigned-By: /opt/suissetux-repo/suissetux.gpg\n' > "$R/etc/apt/sources.list.d/suissetux.sources"
  rm -f "$R"/etc/apt/sources.list "$R"/etc/apt/sources.list.d/0*; S=/usr/share/keyrings/debian-archive-keyring.gpg; C="main contrib non-free non-free-firmware"
  printf 'Types: deb\nURIs: https://deb.debian.org/debian\nSuites: trixie trixie-updates trixie-backports\nComponents: %s\nSigned-By: %s\n\nTypes: deb\nURIs: https://security.debian.org/debian-security\nSuites: trixie-security\nComponents: %s\nSigned-By: %s\n' "$C" "$S" "$C" "$S" > "$R/etc/apt/sources.list.d/debian.sources"
  c useradd -m -s /bin/bash -G sudo alex; echo 'alex:geheim-Wort-7' | c chpasswd; c useradd -m -s /bin/bash gast; mkdir -p "$R/etc/X11"; echo /usr/bin/sddm > "$R/etc/X11/default-display-manager"
  echo softwaretest > "$R/etc/hostname"; echo '/dev/vda / ext4 noatime 0 1' > "$R/etc/fstab"; printf 'LANG=de_CH.UTF-8\n' > "$R/etc/default/locale"; for l in de_CH fr_CH it_CH en_US; do sed -i "s/^# *\($l.UTF-8\)/\1/" "$R/etc/locale.gen"; done; c locale-gen > /dev/null
  printf '[Match]\nName=en* eth*\n[Network]\nDHCP=yes\n' > "$R/etc/systemd/network/10-t.network"; c systemctl -q enable systemd-networkd ssh sddm systemd-resolved; c systemctl -q disable apt-daily.timer apt-daily-upgrade.timer unattended-upgrades 2>/dev/null || true; c systemctl -q set-default graphical.target; ln -sf ../run/systemd/resolve/stub-resolv.conf "$R/etc/resolv.conf"
  mkdir -p "$R/etc/sddm.conf.d"; printf '[Autologin]\nUser=alex\nSession=suissetux\n[General]\nDisplayServer=wayland\n[Wayland]\nCompositorCommand=kwin_wayland --drm --no-lockscreen --no-global-shortcuts --locale1\n' > "$R/etc/sddm.conf.d/00-test.conf"
  mkdir -p "$R/etc/dracut.conf.d"; printf 'hostonly="no"\nomit_dracutmodules+=" network iscsi nbd nfs multipath lvm mdraid "\nadd_drivers+=" virtio_blk virtio_gpu ext4 "\ncompress="zstd"\n' > "$R/etc/dracut.conf.d/50-t.conf"
  N=$(ls "$R/usr/lib/modules" | sort -V | tail -1); c dracut --force --kver "$N" "/boot/initrd.img-$N" > "$V/dracut.log" 2>&1 || tail -20 "$V/dracut.log"
  cp "$R/boot/vmlinuz-$N" "$Z.kernel"; cp "$R/boot/initrd.img-$N" "$Z.initrd"; exit
fi
mkdir -p "$V" "$K/repo"; chmod 755 "$K"; [ -f "$V/schluessel" ] || ssh-keygen -q -t ed25519 -N '' -C software-test -f "$V/schluessel"
cp quellen/release/schluessel/*.gpg quellen/release/apt/50-suissetux "$K/"; (flock -s 9; cp arbeit/repo/* "$K/repo/") 9> arbeit/repo.sperre; chmod -R go+rX "$K"
. werkzeug/umgebung; . werkzeug/quellen
weg='^(grub|shim|efibootmgr|mokutil|linux-|firmware|amd64-m|intel-m|fwupd|onlyoffice|thunderbird|firefox|okular|kdeconnect|timeshift|libkscreen-bin|modemmanager|apparmor-profiles)'
P=$(cat listen/grund listen/desktop | grep -v '^#' | tr -s ' \n' '\n' | grep -vE "$weg" | sort -u | paste -sd,)
P=$P,linux-image-amd64,openssh-server,flatpak,okular,timeshift,suissetux-release,suissetux-desktop,suicalendar,fonts-noto-core,fonts-noto-color-emoji,firefox,firefox-l10n-de,thunderbird,thunderbird-l10n-de,sqlite3,strace,psmisc,wmctrl
werkzeug/ns rm -rf "$T"; mkdir -p "$T"; chmod 755 "$T"
mmdebstrap --mode=unshare --variant=apt --aptopt='APT::Install-Recommends "false"' --aptopt='Acquire::Languages "none"' --setup-hook="mkdir -p \"\$1/etc/apt/preferences.d\"; cp $K/50-suissetux \"\$1/etc/apt/preferences.d/\"" \
 --include="$P" trixie - "${DEBIAN[0]}" "${FREMD[@]:0:2}" \
 "deb [signed-by=$K/repo/suissetux.gpg] copy:$K/repo ./" 2> "$V/system.log" | werkzeug/ns tar -C "$T" --numeric-owner --exclude='./dev/*' -xpf -
INNEN=1 NETZ=1 werkzeug/ns "$ICH"; rm -f "$Z" "$Z".*.qcow2; truncate -s 24G "$Z"; werkzeug/ns mke2fs -q -F -t ext4 -E root_owner=0:0 -d "$T" "$Z"; werkzeug/ns rm -rf "$T"; rm -rf "$K"; echo fertig
