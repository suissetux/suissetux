# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Netzwerkgerät im eigenen Netzraum, dazu eine eigene Freigabe, die nicht erscheinen darf
cd /tmp/pr; als() { runuser -l test -c "cd /tmp/pr; XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus $1"; }
pkill -f "[n]achbau.py"; ip netns del geraet 2>/dev/null; ip link del vg0 2>/dev/null; sleep .3
ip netns add geraet; ip link add vg0 type veth peer name vg1; ip link set vg1 netns geraet; ip addr add 192.168.77.1/24 brd + dev vg0; ip link set vg0 up; ip netns exec geraet ip addr add 192.168.77.2/24 brd + dev vg1; ip netns exec geraet ip link set vg1 up; ip netns exec geraet ip link set lo up; sleep 2
sed 's/^b = dbus.SystemBus.*/if False:/; s/^import socket; i = .*/    pass/; s/^if wirt: .*//; s/^g.AddService.*//' nachbau.py > nachbau2.py
ip netns exec geraet python3 nachbau2.py 192.168.77.2 80 x e3248000-80ce-11db-8000-3c2af4000002 -1 5 > nb2.log 2>&1 &
sed "s/^http.server.ThreadingHTTPServer.*/time.sleep(200)/" nachbau.py > ansage.py; python3 ansage.py 192.168.77.2 80 "Brother Netz" e3248000-80ce-11db-8000-3c2af4000002 vg0 5 > nb3.log 2>&1 &
sleep 1.5; cat nb2.log nb3.log

einmal() { rm -f $1.pdf; A=$(date +%s%N); als "timeout 60 suiscanner scan --driver $2 --device $4 --source $3 --dpi 100 -o $1.pdf 2>&1 | tail -2"; echo "$2 $3: $(( ($(date +%s%N)-A)/1000000 )) ms $(pdfinfo $1.pdf 2>/dev/null | grep Pages)"; }
einmal a escl feeder l2960dw; ip netns exec geraet curl -s -X PUT http://192.168.77.2/4; einmal b escl auto l2960dw; einmal c escl auto l2960dw
journalctl -k --since -2min | grep -i "apparmor.*DENIED" | grep -o 'profile="[^"]*" name="[^"]*"' | sort | uniq -c | head -5
pkill -f "[n]achbau2.py"; pkill -f "[a]nsage.py"
