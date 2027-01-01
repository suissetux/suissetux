# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Nachgestellter Brother: python3 nachbau.py <Adresse> <Port> <Name> <uuid> <Schnittstelle|-1> <Blätter>. Meldet „leer“, wenn man zu schnell nach der nächsten Seite fragt
import sys, time, threading, http.server, io, dbus
from PIL import Image, ImageDraw
ip, port, name, uuid, nic, blaetter = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5], int(sys.argv[6])
S = dict(da=blaetter, geholt=0, zuletzt=0, quelle='', laeuft=False, nr=0); L = threading.Lock()
R = 'xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm"'
E = '<scan:MinWidth>16</scan:MinWidth><scan:MaxWidth>2550</scan:MaxWidth><scan:MinHeight>16</scan:MinHeight><scan:MaxHeight>4200</scan:MaxHeight><scan:SettingProfiles><scan:SettingProfile><scan:ColorModes><scan:ColorMode>RGB24</scan:ColorMode><scan:ColorMode>Grayscale8</scan:ColorMode></scan:ColorModes><scan:DocumentFormats><pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat></scan:DocumentFormats><scan:SupportedResolutions><scan:DiscreteResolutions>' + ''.join(f'<scan:DiscreteResolution><scan:XResolution>{d}</scan:XResolution><scan:YResolution>{d}</scan:YResolution></scan:DiscreteResolution>' for d in (100, 200, 300)) + '</scan:DiscreteResolutions></scan:SupportedResolutions></scan:SettingProfile></scan:SettingProfiles>'
def bild(n):
    i = Image.new('RGB', (827, 1169), 'white'); ImageDraw.Draw(i).text((100, 100 * n), f'Seite {n}', fill='black'); b = io.BytesIO(); i.save(b, 'JPEG', dpi=(100, 100)); return b.getvalue()
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def aus(s, c, d=b'', art='text/xml', kopf={}):
        s.send_response(c); s.send_header('Content-Type', art); s.send_header('Content-Length', str(len(d))); [s.send_header(*k) for k in kopf.items()]; s.end_headers(); s.wfile.write(d)
    def log_message(s, *a): pass
    def frueh(s): return S['geholt'] > 0 and time.time() - S['zuletzt'] < .15
    def do_GET(s):
        with L:
            if s.path.endswith('ScannerCapabilities'): return s.aus(200, f'<?xml version="1.0"?><scan:ScannerCapabilities {R}><pwg:Version>2.63</pwg:Version><pwg:MakeAndModel>Brother MFC-L2960DW series</pwg:MakeAndModel><scan:UUID>{uuid}</scan:UUID><scan:Platen><scan:PlatenInputCaps>{E}</scan:PlatenInputCaps></scan:Platen><scan:Adf><scan:AdfSimplexInputCaps>{E}</scan:AdfSimplexInputCaps></scan:Adf></scan:ScannerCapabilities>'.encode())
            if s.path.endswith('ScannerStatus'): return s.aus(200, f'<?xml version="1.0"?><scan:ScannerStatus {R}><pwg:Version>2.63</pwg:Version><pwg:State>{"Processing" if S["laeuft"] else "Idle"}</pwg:State><scan:AdfState>{"ScannerAdfEmpty" if S["da"] == 0 or s.frueh() else "ScannerAdfLoaded"}</scan:AdfState></scan:ScannerStatus>'.encode())
            if s.path.endswith('NextDocument'):
                adf = S['quelle'] == 'Feeder'
                if not S['laeuft'] or (not adf and S['geholt']) or (adf and S['da'] == 0): S['laeuft'] = False; return s.aus(404)
                if s.frueh(): return s.aus(404)
                S['geholt'] += 1; S['da'] -= adf; time.sleep(.3); S['zuletzt'] = time.time(); return s.aus(200, bild(S['geholt']), 'image/jpeg')
        s.aus(404)
    def do_POST(s):
        b = s.rfile.read(int(s.headers['Content-Length'])).decode()
        with L:
            q = 'Feeder' if '>Feeder<' in b else 'Platen'
            if q == 'Feeder' and S['da'] == 0: return s.aus(409)
            S.update(quelle=q, geholt=0, laeuft=True, nr=S['nr'] + 1); s.aus(201, kopf={'Location': f'http://{ip}:{port}/eSCL/ScanJobs/{S["nr"]}'})
    def do_DELETE(s): S['laeuft'] = False; s.aus(200)
    def do_PUT(s): S['da'] = int(s.path[1:]); s.aus(200)
b = dbus.SystemBus(); sv = dbus.Interface(b.get_object('org.freedesktop.Avahi', '/'), 'org.freedesktop.Avahi.Server'); g = dbus.Interface(b.get_object('org.freedesktop.Avahi', sv.EntryGroupNew()), 'org.freedesktop.Avahi.EntryGroup')
import socket; i = -1 if nic == '-1' else socket.if_nametoindex(nic); wirt = '' if nic == 'lo' else 'brother-probe.local'
if wirt: g.AddAddress(i, 0, dbus.UInt32(16), wirt, ip)
g.AddService(i, 0, dbus.UInt32(0), name, '_uscan._tcp', 'local', wirt, dbus.UInt16(port), dbus.Array([dbus.ByteArray(t.encode()) for t in ('txtvers=1', 'ty=Brother MFC-L2960DW series', 'rs=eSCL', 'pdl=image/jpeg', f'UUID={uuid}', 'is=platen,adf', 'cs=color,grayscale', 'duplex=F')], signature='ay')); g.Commit()
http.server.ThreadingHTTPServer((ip, port), H).serve_forever()
