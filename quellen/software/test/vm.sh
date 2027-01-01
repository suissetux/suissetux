#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# vm.sh start|neu|aus|hart: Test-VM „software“ (SSH-Port 2251). „neu“ verwirft alle Änderungen, „hart“ = Strom weg.
# vm.sh s <befehl>: als root darin. vm.sh a <befehl>: als alex in der laufenden Sitzung. vm.sh g …: bedienen und Bildschirmfoto (siehe bau/vm/gui.py)
set -u; B=$(cd "$(dirname "$0")/../../.." && pwd); V=$B/arbeit/ziel-software/vm; Z=$V/system.raw; T=/tmp/sxdeb-vm; n=software; port=2251; mkdir -p $T
S=(ssh -i "$V/schluessel" -p $port -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 root@127.0.0.1)
weg() { local p; [ -f $T/$n.pid ] || return 0; p=$(cat $T/$n.pid); kill "$1" "$p" 2>/dev/null; for _ in $(seq 100); do kill -0 "$p" 2>/dev/null || break; sleep .1; done; rm -f $T/$n.pid; }
b=$1; shift
case $b in
  s) exec "${S[@]}" "$@";;
  a) exec "${S[@]}" "sudo -u alex env XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus WAYLAND_DISPLAY=wayland-0 LANG=${L:-de_CH.UTF-8} sh -c $(printf %q "$*")";;
  g) exec python3 -I "$B/vm/gui.py" $T/$n "$@";;
  aus) weg -TERM; exit;;
  hart) weg -KILL; exit;;
  neu) weg -TERM; rm -f "$Z.$n.qcow2";;
esac
[ -f $T/$n.pid ] && kill -0 "$(cat $T/$n.pid)" 2>/dev/null && { echo "läuft schon"; exit 1; }
. "$B/werkzeug/umgebung"; . "$B/werkzeug/virtuell"; [ -f "$Z.$n.qcow2" ] || qemu-img create -q -f qcow2 -b "$Z" -F raw "$Z.$n.qcow2"
# cache=writeback: bei „hart“ bleibt, was der Gast mit fsync gesichert hat
setsid qemu-system-x86_64 "${QL[@]}" -name $n -machine q35,accel=kvm -cpu host -smp 6 -m 6G -display none -vga none -device virtio-vga,xres=1920,yres=1080 -audio none -drive "file=${Z//,/,,}.$n.qcow2,if=virtio,cache=writeback" \
 -kernel "$Z.kernel" -initrd "$Z.initrd" -append "root=/dev/vda rw quiet loglevel=3" -netdev user,id=n0,hostfwd=tcp:127.0.0.1:$port-:22 -device virtio-net-pci,netdev=n0,romfile= -device virtio-rng-pci -device virtio-keyboard-pci -device virtio-tablet-pci \
 -serial file:$T/$n.serial -qmp unix:$T/$n.qmp,server,nowait -pidfile $T/$n.pid > $T/$n.out 2>&1 < /dev/null &
for _ in $(seq 90); do "${S[@]}" true 2>/dev/null && { echo gestartet; exit 0; }; sleep 1; done; cat $T/$n.out; exit 1
