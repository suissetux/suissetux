# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
which ippeveprinter ipptool lpinfo; ufw status | head -1
ip netns list; ip -br a show vg0
mkdir -p /tmp/pr/sp; cd /tmp/pr
ip netns exec geraet ippeveprinter -r off -n brotherdruck.local -p 8631 -M Brother -m "MFC-L2960DW series" -f application/pdf,image/urf,image/pwg-raster -2 -k -d /tmp/pr/sp "Brother Druck" > ipp.log 2>&1 &
sleep 1; busctl call org.freedesktop.Avahi / org.freedesktop.Avahi.Server GetHostName >/dev/null && cat > an.py <<'P'
import dbus,time
b=dbus.SystemBus(); s=dbus.Interface(b.get_object('org.freedesktop.Avahi','/'),'org.freedesktop.Avahi.Server')
import socket; i=socket.if_nametoindex('vg0')
h='brotherdruck.local'
g=dbus.Interface(b.get_object('org.freedesktop.Avahi',s.EntryGroupNew()),'org.freedesktop.Avahi.EntryGroup')
g.AddAddress(i,0,dbus.UInt32(16),h,'192.168.77.2')
t=['txtvers=1','qtotal=1','rp=ipp/print','ty=Brother MFC-L2960DW series','product=(Brother MFC-L2960DW series)','pdl=application/pdf,image/urf,image/pwg-raster','Color=F','Duplex=T','URF=V1.4,CP1,W8,RS600,DM1','UUID=e3248000-80ce-11db-8000-3c2af4000009','usb_MFG=Brother','usb_MDL=MFC-L2960DW series']
g.AddService(i,0,dbus.UInt32(0),'Brother Druck','_ipp._tcp','',h,dbus.UInt16(8631),[dbus.ByteArray(x.encode()) for x in t])
g.AddServiceSubtype(i,0,dbus.UInt32(0),'Brother Druck','_ipp._tcp','','_universal._sub._ipp._tcp')
g.Commit(); time.sleep(70)
P
python3 an.py > an.log 2>&1 & sleep 2; cat an.log ipp.log | head
U=$(LC_ALL=C lpinfo --timeout 4 -v | grep -i "dnssd.*brother" | head -1 | cut -d" " -f2); echo "Adresse: $U"
runuser -l test -c "/usr/sbin/lpadmin -p pruefdruck -v '$U' -m everywhere -E && /usr/bin/lpoptions -p pruefdruck -l | cut -c1-110 | head -8; echo Testseite | lp -d pruefdruck"; sleep 5; lpstat -W completed -o pruefdruck; lpstat -p pruefdruck; ls -la sp | tail -3
lpadmin -x pruefdruck; pkill -f "[a]n.py"; pkill -f "[i]ppeveprinter"; journalctl -k --since -2min | grep -i "apparmor.*DENIED" | grep -o 'profile="[^"]*" name="[^"]*"' | sort | uniq -c | head
