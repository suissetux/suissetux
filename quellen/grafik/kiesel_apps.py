# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Symbolsatz „Kiesel“: die Bilder der eigenen Programme (Schale, Einstellungen, Sui-Software, Sui-Scanner, Sui-Calc, Sui-Systeminfo,
# Dialoge, Installer). Baut auf kiesel.py und kiesel_dinge.py auf und wird von kiesel.py geladen.   SPDX-License-Identifier: GPL-3.0-or-later
def _pfeil(o, x, y, ab=True, l_=11, w=5.4, b=3.6, f=W, s='#0B2F66'):
    v = 1 if ab else -1; return o.zl(f'M{x} {y-v*l_/2}v{v*l_}M{x-w} {y+v*(l_/2-w)}l{w} {v*w} {w} {-v*w}', b, s, .34, f)
def blitz(o, f): return o.k('M28.300 3.800L9.300 25.200c-1.300 1.500-.5 3.500 1.500 3.500h8.700l-3.300 13.200c-.6 2.500 2 3.900 3.700 1.900l18.900-21.900c1.300-1.500.5-3.500-1.500-3.500H29l3-12.700c.6-2.500-2-3.900-3.700-1.900z', f, 2, 45)
def tasche(o, f):
    b = 'M16.500 17v-4.500a7.500 7.500 0 0 1 15 0V17'; o.l(b, tief(paar(f)[1], .35), 4.4).l(b, heller(f, .1)[0], 2.2)
    return o.k('M9.700 14h28.600c2.100 0 3.500 1.200 3.800 3.300l2.300 19.500c.5 4.300-2 7.200-6.300 7.200H9.900c-4.300 0-6.800-2.900-6.300-7.200l2.300-19.500C6.200 15.200 7.600 14 9.700 14z', f, 13, 45).zl('M24 21v14.500M17.300 29L24 35.700 30.700 29', 3.9, zeichenfarbe(f)[1])
def blatt_klein(o, x, y, b, h, f='hell', e=5, zeilen=3):
    """kleines Blatt mit Zeilen"""
    o.k(r(x, y, b, h, e), f, y, y+h, licht=0 if f == 'hell' else .7)
    return o.l(''.join(f'M{x+b*.24:g} {y+h*(.24+.21*i):g}h{b*(.52 if i < zeilen-1 else .32):g}' for i in range(zeilen)), STEIN if f == 'hell' else W, 2.3)
def ziegel(o, f): return o.k(r(3.5, 6, 41, 36, 8.5), f, 5, 43).l('M4.500 18h39M4.500 30h39M18 6.500V18M32 6.500V18M11 18v12M25 18v12M38 18v12M18 30v11.500M32 30v11.500', W, 2, .8)
def flamme(o): return o.k('M31.300 17.800c.3-1.300 1.700-1.700 2.700-.8 4.800 4.200 10.500 8.700 10.500 16 0 6.500-4.800 11.500-11.300 11.500S22 39.500 22 33.300c0-3.700 1.500-6.200 3.300-8.300.8-.9 2.200-.7 2.700.4.300.6.600 1 1 1.400 1.600-2.400 2.300-5.400 2.300-9z', 'sonne', 16, 45).p('M33.300 30c2.700 2.300 4.200 4.200 4.200 6.800a4.200 4.200 0 0 1-8.400 0c0-2.700 1.900-4.300 4.200-6.800z', '#FFF3CF')
def rund(o, f, zeichen, m=1.12): return o.k(k(24, 24, 20.5), f, 3, 45).g(zeichen, f, 24, 24, m)
FINGER = 'M12 17.500C14.600 12 18.300 9.400 24 9.400s9.400 2.600 12 7.100M9.500 29.500c0-9.300 5.500-15.200 14.500-15.200s14.500 5.900 14.500 15.200c0 2.600-.2 4.600-.8 7M14.500 38.500c1-2.800 2.200-4.500 2.200-9 0-5 2.900-8.400 7.300-8.400s7.300 3.400 7.300 8.400c0 4.600-.6 7.700-2.200 11.300M20.700 42.500c2-3.600 3.300-7 3.300-13'
def finger(o, f): return o.k(r(5, 2.5, 38, 43, 13), f, 2, 46).zl(tr(FINGER, .84, 3.8, 2.6), 2.9, zeichenfarbe(f)[1])
def lautsprecher(o, f): return o.k(r(8.5, 2.5, 31, 43, 9), f, 2, 46).k(k(24, 29.5, 10.3), 'tief', 19, 40, False, .3).k(k(24, 29.500, 5.6), 'hell', 23, 36, False, 0).p(k(24, 29.500, 2.2), DUNKEL).k(k(24, 11.5, 4.3), 'tief', 7, 16, False, .3).p(k(24, 11.5, 1.6), W, .9)
def laptop(o, f): return o.k(r(6.5, 7, 35, 27, 6), 'nacht', 6, 35).k(r(9.5, 10, 29, 20.5, 3.5), heller(f, .1), 9, 31, False).p('M13 10h9.500L13 30.500h0a3.500 3.500 0 0 1-3.500-3.500V13.500A3.500 3.500 0 0 1 13 10z', W, .22).k('M4.500 33.500h39c1.300 0 2 .9 1.800 2.100-.6 3.400-3 5.400-6.500 5.400H9.200c-3.500 0-5.900-2-6.500-5.400-.2-1.200.5-2.100 1.800-2.100z', 'stahl', 33, 41).l('M20.500 36h7', tief('#6F8298', .3), 1.8, .7)
def armbanduhr(o, f): return o.k(rp('16,2.5,3 32,2.5,3 34.500,14,.5 13.500,14,.5'), dunkler(f, .1), 2, 15).k(rp('13.500,34,.5 34.500,34,.5 32,45.500,3 16,45.500,3'), dunkler(f, .1), 33, 46).k(r(8.5, 8.5, 31, 31, 10), f, 8, 40).k(r(13, 13, 22, 22, 6.5), 'hell', 13, 35, False, 0).l('M24 17.500V24l4.500 3', DUNKEL, 3)
def geschichtet(o):
    B.kante = 1.8       # verkleinert gezeichnet, die Kante bleibt gleich kräftig
    try: return bei(bei(o, 12.5, .5, .74, lambda o: foto(o, 'orange')), -1.200, 9.500, .82, lambda o: foto(o, 'azur'))
    finally: B.kante = 1
def firewall(o, f): return flamme(ziegel(o, f))
def flatpak(o, f):
    for (x, y), g in zip(((4, 4), (26, 4), (4, 26)), (f, heller(f, .34), heller(f, .34))): o.k(r(x, y, 18, 18, 6), g, y, y+18)
    return o.rohr('M35 27.500v15M27.500 35h15', 'gruen', 5, 26, 44)
def glocke_neu(o, f): return D['glocke'](o, f).k(k(36.5, 11.5, 6.2), 'koralle', 5, 18)
def platine(o, f): return o.k(r(3, 5, 42, 38, 8), f, 4, 44).l('M9 14h7M9 22h7M9 30h5M14 38v-5M38 38v-5M26 38v-5', W, 2.3, .6).k(r(19, 10.5, 20, 19, 5), 'hell', 10, 30, False, 0).k(tr(G['blitz'][0][1], .66, 21.1, 12), 'sonne', 12, 29, False, .3)
def notiz(o, f): return o.k('M13 4h22c5.200 0 8.500 3.300 8.500 8.500V29c0 1.700-.5 3-1.700 4.200l-8.600 9.100c-1.200 1.200-2.500 1.700-4.200 1.700H13c-5.200 0-8.500-3.300-8.500-8.500v-23C4.500 7.300 7.800 4 13 4z', f, 3, 45).p('M31 43.500V36c0-3 1.500-4.500 4.500-4.500h7.700c-.3.6-.8 1.200-1.400 1.800l-8.600 9.100c-.7.6-1.400 1-2.200 1.100z', '#A85C0A', .8).zl('M12.500 14.500h23M12.500 22.500h23M12.500 30.500h11', 3, '#FFF0C2', .3, '#7A4600')
def eimerblau(o, voll):
    o.k(el(24, 11.5, 18.5, 6.3), dunkler('blau', .15), 5, 18).k(el(24, 11.8, 15.3, 4.2), 'tief', 7, 16, False, 0)
    if voll: o.k(rp('10.500,13,1 12.500,5,3 23.500,2.800,3 26,14,1'), 'hell', 2, 15, licht=0).k(k(31, 8.300, 6), 'koralle', 2, 15).k(rp('17,15,1 20,7,3 29.500,9,3 29,16,1'), 'sonne', 6, 16)
    o.k('M5.500 11.800c0 3.500 8.300 6.300 18.500 6.300s18.500-2.800 18.500-6.300l-3.300 26.700c-.5 3.900-6.500 7-15.200 7s-14.700-3.100-15.200-7z', 'blau', 10, 46)
    return o.zl(''.join('M' + 'L'.join(f'{n_(24+a*math.cos(w)-b*math.sin(w))} {n_(31.5+a*math.sin(w)+b*math.cos(w))}' for a, b in q) for w in (0, 2*math.pi/3, 4*math.pi/3) for q in (((-4.2, -5.300), (0, -8.200), (4.200, -5.300)), ((.6, -4.700), (4.500, -4.900), (4.700, -9.200)))), 2.5, '#0B2F66')
def usbkasten(o, f): return usbzeichen(o.k(r(6, 3, 36, 42, 11), f, 2, 46), '#0B2F66')
def hub(o, f): o.rohr('M24 18v-7.500a5.500 5.500 0 0 1 5.500-5.500H40', 'stahl', 4, 3, 18).k(r(2.5, 15.5, 43, 23, 8.5), f, 15, 39); return o.z(''.join(r(x, 21.500, 7, 11, 2) for x in (7.200, 16.200, 25.200, 34.200)), '#0B2F66').p(''.join(r(x+2, 24, 3, 6, .8) for x in (7.200, 16.200, 25.200, 34.200)), mitte(f))
def leser(o, f): o.k(r(9, 3, 30, 27, 5), 'hell', 2, 30, licht=0).p(r(14, 8, 9, 7.5, 2), '#F2A321').l('M28 9.800h6M28 14.300h4', STEIN, 2.3).k(r(3, 20, 42, 24.5, 8), f, 19, 45); return o.p(r(8.5, 25, 31, 3.600, 1.800), '#1B1D50', .6).p(k(37, 37, 2.1), GRUENLICHT)
def usbschluessel(o, f): return o.k(r(16.5, 2.5, 15, 13, 2.8), 'stahl', 2, 16).p(r(19.6, 6.2, 3, 4, .8)+r(25.4, 6.2, 3, 4, .8), DUNKEL).k(r(11, 11.5, 26, 34, 8.5), f, 11, 46).k(k(24, 25, 7.7), 'sonne', 17, 33, False).l(k(24, 25, 4), '#8A5200', 1.6, .6).p(k(24, 39, 2.5), W, .92)
def vpn(o, f): return o.k(SCHILD, f, 3, 45).g('schloss', f, 24, 23.5, 1)
def monitor_puls(o, f): return o.k(r(27, 5, 18, 37, 6), 'nacht', 4, 43).p(k(38.5, 12, 2.2), '#6FE0FF').l('M36.500 34h5M36.500 29.500h5', W, 1.9, .55).k('M13.500 33h9l.6 5.500h2.700c1.300 0 2 .7 2 1.700v.6c0 1-.7 1.700-2 1.700H10.200c-1.300 0-2-.7-2-1.700v-.6c0-1 .7-1.700 2-1.700h2.700z', 'stahl', 33, 43).k(r(2.5, 9, 31, 26, 6), 'nacht', 8, 35).k(r(5.2, 11.700, 25.600, 20.600, 3.800), f, 11, 33, False).zl('M8 22.500h4.500l3-6 4.500 11 3-7 1.600 2H28', 2.7)
SUN = ('#FFD25E', '#F09A1E')
def strahlen(o, x, y, q, b=3.4): return o.rohr(''.join(f'M{x+(q+4.4)*math.cos(t):.2f} {y+(q+4.4)*math.sin(t):.2f}L{x+(q+8)*math.cos(t):.2f} {y+(q+8)*math.sin(t):.2f}' for t in [math.pi*i/4 for i in range(8)]), SUN, b, 2, 46)
def wo(o, m, x, y, f): return o.k(tr(WOLKE, m, x, y), f)
HIMMEL, REGEN, TROPF = ('#F4F9FF', '#A9C1DE'), ('#B4C1D0', '#6D8097'), ('#6CC8F3', '#1F82CE')
def tropfen(o, xs): return o.rohr(''.join(f'M{x} 38.500l-2.300 5.200' for x in xs), TROPF, 3.2, 37, 45)
def wetter(o, q):
    if q == 'sonne': return strahlen(o, 24, 24, 11.5).k(k(24, 24, 11.5), SUN, 12, 36)
    if q == 'heiter': return wo(o.k(k(32, 15.5, 10.5), SUN, 5, 26), .93, -1.5, 7, HIMMEL)
    if q == 'wolke': return wo(wo(o, .72, 12.3, -1.500, REGEN), .92, -1.3, 7, HIMMEL)
    if q == 'regen': return tropfen(wo(o, 1, -1, -5.5, REGEN), (15.500, 25, 34.500))
    if q == 'schnee': return wo(o, 1, -1, -5.5, HIMMEL).k(''.join(k(x, y, 2.3) for x, y in ((13, 38.700), (24, 38.700), (35, 38.700), (18.5, 44), (29.5, 44))), TROPF, 36, 47)
    if q == 'gewitter': return tropfen(wo(o, 1, -1, -5.5, ('#93A4B8', '#506379')), (12.500, 38.500)).k(rp('27,24.500,1 16,38,1 22.500,38,.5 20,47,1 32,33.700,1 25.700,33.700,.5 30.500,24.500,1'), SUN, 24, 47)
    if q == 'nacht': return funken(funken(o.k(MOND, 'violett'), 34, 12.5, 7.5), 42, 23, 4.2)
    return wo(o.k(tr(MOND, .62, 19, -1.500), 'violett'), .93, -1.5, 7, HIMMEL)
SCHALE = {}
for _n, _z, _f in (('web','netz','azur'),('music','note','musik'),('video','film','lila'),('mail','mail','azur'),('cal','kalender','rot'),('cloud','wolke','azur'),('map','karte','gruen'),('scan','scanner','azur'),('druck','drucker','schiefer'),('info','info','azur'),('spiele','spiel','violett'),('set','zahnrad','stahl'),
 ('laufwerk','platte','grau'),('kernel','chip','blau'),('grafik','grafik','gruen'),('teile','paket','orange'),('photos','bild','azur'),('calc','rechner','schiefer'),('cam','kamera','schiefer'),('fenster','fensterwechsel','lila'),('usb-seriell','chip','sonne'),
 ('e-bildschirm','monitor','azur'),('e-ton','ton','beere'),('e-aussehen','palette','lila'),('e-internet','netz','blau'),('e-geraete','maus','stahl'),('e-maus','maus','stahl'),('e-apps','kacheln','gruen'),('e-sicherheit','schild','gruen'),('e-system','chip','see'),('e-schriften','schrift','violett'),('e-bluetooth','bluetooth','blau'),
 ('e-tastatur','tasten','schiefer'),('e-drucker','drucker','schiefer'),('e-zeit','uhr','orange'),('e-wiederherstellung','sicherung','gruen'),('e-info','info','azur'),('k-internet','netz','blau'),('k-buero','text','orange'),('k-grafik','palette','pink'),('k-medien','film','lila'),('k-spiele','spiel','gruen'),('k-technik','code','schiefer'),('k-lernen','hut','tuerkis'),('k-system','zahnrad','stahl'),('k-extras','puzzle','gelb'),
 ('bt-unbekannt','bluetooth','blau'),('bt-spiel','spiel','violett'),('bt-kopfhoerer','kopf','see'),('bt-mikrofon','mikro','rot'),('bt-tastatur','tasten','azur'),('bt-maus','maus','tuerkis'),('bt-stift','bleistift','orange'),('bt-handy','telefon','gruen'),('bt-kamera','kamera','lila'),('bt-drucker','drucker','schiefer'),('bt-bildschirm','monitor','azur'),('bt-fernbedienung','fernbed','violett')):
    SCHALE[_n] = (lambda z, f: lambda o: D[z](o, f))(_z, _f)
SCHALE.update({'files': lambda o, f='blau': _ordner(o, None, f, True), 'pdf': lambda o: _blatt(o, 'rot') and o.g('pdf', (W, DF['rot'][2]), 24, 27, 1.05), 'bilder': geschichtet, 'store': lambda o: tasche(o, 'koralle'), 'flatpak': lambda o: flatpak(o, 'lila'), 'glocke': lambda o: glocke_neu(o, 'sonne'), 'firmware': lambda o: platine(o, 'see'), 'note': lambda o: notiz(o, 'gelb'),
 'e-energie': lambda o: blitz(o, 'sonne'), 'e-firewall': lambda o: firewall(o, 'rot'), 'bt-headset': lambda o: D['kopf'](o.rohr('M39 40v1a4.500 4.500 0 0 1-4.500 4.500H28', 'stahl', 2.6, 39, 47), 'see').k(r(20.500, 41.500, 9, 5.5, 2.7), 'nacht', 41, 47),
 'bt-lautsprecher': lambda o: lautsprecher(o, 'orange'), 'bt-pc': lambda o: laptop(o, 'blau'), 'bt-uhr': lambda o: armbanduhr(o, 'orange'), 'korb-leer': lambda o: eimerblau(o, False), 'korb-voll': lambda o: eimerblau(o, True), 'usb-geraet': lambda o: usbkasten(o, 'blau'), 'usb-hub': lambda o: hub(o, 'azur'), 'usb-leser': lambda o: leser(o, 'violett'),
 'usb-netz': lambda o: D['kabel'](o, 'gruen'), 'usb-schluessel': lambda o: usbschluessel(o, 'nacht'), 'usb-finger': lambda o: finger(o, 'see'), 'vpn': lambda o: vpn(o, 'blau')})
SCHALE.update({'appimage': lambda o: o.k(r(3.5, 3.5, 41, 41, 12), 'orange', 3, 45).g('rakete', 'orange', 24, 24, 1.28),
 'willkommen': lambda o: o.k('M14 5h20c6 0 10 3.800 10 9.500v14c0 5.700-4 9.500-10 9.500h-7.500l-7 6.300c-1.500 1.300-3 .6-3-1.300v-5H14C8 38 4 34.200 4 28.500v-14C4 8.800 8 5 14 5z', 'azur', 4, 45).k('M24 32.500c-6.300-4.200-9.500-7.700-9.500-11.500 0-3 2.200-5 4.900-5 1.900 0 3.500 1 4.600 2.800C25.100 17 26.700 16 28.600 16c2.700 0 4.900 2 4.900 5 0 3.800-3.200 7.300-9.500 11.500z', 'koralle', 15, 33, False, .4)})
for _q in ('sonne', 'heiter', 'wolke', 'regen', 'schnee', 'gewitter', 'nacht', 'nacht-heiter'): SCHALE['wetter-' + _q] = (lambda q: lambda o: wetter(o, q))(_q)

# ---------- Sui-Systeminfo ----------
def scheibe_bunt(o, f, x=24, y=24, q=20.5):
    def an(w, e): return f'{n_(x+e*math.cos(math.radians(w)))} {n_(y+e*math.sin(math.radians(w)))}'
    o.k(k(x, y, q) + loch(x, y, q*.17), f, y-q, y+q)
    for w, g in ((200, '#7FD4FF'), (222, '#C3A5FF'), (244, '#FFB3D2'), (20, '#8FF0C6'), (42, '#FFE08A'), (64, '#FFB59A')): o.p(f'M{an(w, q*.42)}L{an(w, q*.9)}A{n_(q*.9)} {n_(q*.9)} 0 0 1 {an(w+22, q*.9)}L{an(w+22, q*.42)}A{n_(q*.42)} {n_(q*.42)} 0 0 0 {an(w, q*.42)}z', g, .75)
    return o.k(k(x, y, q*.42) + loch(x, y, q*.17), 'hell', y-q*.4, y+q*.4, False, 0).l(k(x, y, q*.42), '#8AA0B5', .9, .7)
def laufwerk(o): return scheibe_bunt(o, 'hell', 24, 17, 14).k(r(3, 25, 42, 18.5, 7), 'nacht', 24, 44).p(r(8.5, 30, 31, 3.4, 1.7), '#141F2E', .75).p(k(36.5, 38.2, 1.7), GRUENLICHT).l('M10 38.200h7', W, 2, .6)
def diskette(o, f): return o.k('M11.500 3.500h21c1.900 0 3.300.6 4.700 1.900l5.400 5.400c1.300 1.400 1.900 2.800 1.900 4.700v21c0 5-3 8-8 8h-25c-5 0-8-3-8-8v-25c0-5 3-8 8-8z', f, 3, 45).k('M15 4h16v9.500c0 2-1 3-3 3H18c-2 0-3-1-3-3z', 'stahl', 4, 17, False).p(r(24.5, 6.300, 3.6, 7, 1.2), DUNKEL).k('M14.500 24h19c2 0 3 1 3 3v17h-25V27c0-2 1-3 3-3z', 'hell', 24, 44, False, 0).l('M16.500 30.500h15M16.500 36.500h9.500', '#F0861E', 2.6)
def schichten(o):
    for y, f in ((20, 'blau'), (11, 'see'), (2, 'azur')): o.k(rp(f'24,{y},4 46,{y+11.5},4 24,{y+23.500},4 2,{y+11.5},4'), f, y, y+24)
    return o
def firmware(o, f): o.l(STIFTE, tief('#6F8298', .3), 3.7).l(STIFTE, '#A9B8C9', 2.4).k(r(7.5, 7.5, 33, 33, 8.5), f, 7, 41); return _pfeil(o, 24, 22, True, 13, 5.4, 3.5, W, '#2D1C6E').zl('M17 33.500h14', 3, '#2D1C6E')
def gpu(o, f): return luefter(luefter(o.rohr('M3.500 7v35', 'stahl', 3.2).k(r(12, 33, 18, 7, 2), 'sonne', 32, 40).k(r(4.5, 11, 41.5, 25, 6.5), f, 10, 37), 15.7, 23.5, 8), 34.700, 23.5, 8)
def wuerfel(o, f): return o.k(rp('24,2.500,3.5 44,13,3.5 44,35,4 24,45.500,3.5 4,35,4 4,13,3.5'), f, 3, 45).k(rp('24,2.500,3.5 44,13,3.5 24,23.500,2 4,13,3.5'), heller(f, .35), 3, 24, False).k(rp('44,13.300,3.5 44,35,4 24,45.500,3.5 24,23.700,1'), dunkler(f, .2), 13, 45, False, .3)
def grossluefter(o): return luefter(o.k(r(3.5, 3.5, 41, 41, 10), 'nacht', 3, 45).p(k(9.500, 9.500, 1.7) + k(38.5, 9.5, 1.7) + k(9.5, 38.5, 1.7) + k(38.5, 38.5, 1.7), W, .55), 24, 24, 16.500)
def hauptplatine(o): return o.k(r(4, 3, 40, 42, 8), 'gruen', 2, 46).k(r(14, 8, 15, 15, 3.5), 'hell', 8, 23, False, 0).p(r(18, 12, 7, 7, 1.8), STEIN).k(r(33, 8, 3.200, 17, 1.4) + r(38, 8, 3.200, 17, 1.400), 'blau', 8, 25, False, .3).k(r(9.5, 28, 21, 4.200, 1.600) + r(9.5, 35.500, 21, 4.200, 1.600), 'tief', 28, 40, False, .3).k(r(34, 31, 7, 8.500, 2), 'sonne', 31, 40, False).p(r(8, 8, 3, 13, 1.2), '#0A4A30', .7)
def netzteil(o): return blitz_klein(o.k(r(3, 7, 42, 34, 8.5), 'nacht', 6, 42).k(k(17.5, 24, 10.5), 'tief', 13, 35, False, .3).l(k(17.5, 24, 7) + k(17.5, 24, 3.2), '#8EA2BA', 1.8), 29.700, 14.5, .85)
def blitz_klein(o, x, y, m, f='sonne'): return o.k(tr(G['blitz'][0][1], m, x-4*m, y-2*m), f)
def nas(o): 
    o.k(r(4, 3.5, 40, 41, 8.5), 'nacht', 3, 45)
    for x in (9.5, 25): o.k(r(x, 9, 13.5, 24.5, 3.5), 'stahl', 9, 34, False).l(f'M{x+4} 14h5.500', DUNKEL, 2.4)
    return o.p(k(12, 39, 1.8) + k(17.500, 39, 1.8), GRUENLICHT).l('M31 39h6', W, 2.2, .6)
def m2(o, f): return o.k('M9 14.500h33c2.300 0 3.500 1.200 3.500 3.500v3.500a3 3 0 0 0 0 6V31c0 2.300-1.200 3.500-3.500 3.500H9z', f, 14, 35).k(r(2.5, 16, 7.5, 7, 1) + r(2.5, 25.5, 7.5, 7.500, 1), 'sonne', 15, 34).k(''.join(r(x, 18.5, w, 12, 2.2) for x, w in ((14, 8.500), (25, 8.5))), 'tief', 18, 31, False, .25).p(r(36, 20, 6, 9, 1.6), W, .8)
def sata(o): return o.k(r(17, 37, 8, 7.5, 1.4) + r(27, 37, 12, 7.5, 1.4), 'sonne', 36, 45).k(r(6, 3, 36, 37, 8), 'nacht', 2, 41).k(r(11, 8, 26, 20, 4), 'azur', 8, 28, False).zl('M15.500 14.500h13M15.500 20.500h8', 2.6).p(k(34.5, 34, 1.9), GRUENLICHT)
def cpu(o, f): p_ = ''.join(f'M{x} 3v5M{x} 40v5M3 {x}h5M40 {x}h5' for x in (14, 20.700, 27.300, 34)); return o.l(p_, '#8A4E08', 3.7).l(p_, '#F7B436', 2.4).k(r(7, 7, 34, 34, 8), f, 6, 42).k(r(13.5, 13.5, 21, 21, 5), 'hell', 13, 35, False, 0).l('M19 20.500h10M19 26.500h6', STEIN, 2.5)
def chipschloss(o): return bei(o.l(STIFTE, tief('#6F8298', .3), 3.7).l(STIFTE, '#A9B8C9', 2.4).k(r(7.5, 7.5, 33, 33, 8.5), 'nacht', 7, 41), 11.300, 9.7, .53, lambda o: schloss(o, 'sonne'))
def anhaenger(o): return o.gr('rotate(38 24 24)', lambda o: usbschluessel(o, 'nacht'))
def thermometer(o, f='rot'): return o.l('M36 11h7M36 18h5M36 25h7', '#72869D', 2.8).k('M21.500 2.500a7 7 0 0 1 7 7v15.700a11.300 11.300 0 1 1-14 0V9.500a7 7 0 0 1 7-7z', 'glas', 2, 46).k('M21.500 14a2.700 2.700 0 0 1 2.700 2.700v11.800a6.700 6.700 0 1 1-5.400 0V16.700a2.700 2.700 0 0 1 2.700-2.700z', f, 14, 42, False, .4)
def stick_schraeg(o, f): return o.gr('rotate(38 24 24)', lambda o: D['usb'](o, f))
def webcam(o): return linse(o.k('M17.500 38h13l3.800 4.200c1.200 1.300.4 2.800-1.300 2.800H15c-1.700 0-2.500-1.500-1.300-2.800z', 'stahl', 38, 45).k(k(24, 21.5, 18.5), 'nacht', 2, 41), 24, 21.5, 12).p(k(36.300, 11, 0) if False else k(24, 6.200, 1.500), GRUENLICHT)
def zeichentablett(o): return bei(o.k(r(2.5, 10, 41, 31, 8), 'nacht', 9, 42).k(r(7.5, 15, 28, 21, 4), 'glas', 15, 36, False, 0).l('M12 29.500c3-8 6-8 7.500-3s4 4 6.500-1.500', '#6547C4', 2.8), 20.500, 1.500, .58, lambda o: stift(o, 'orange'))
def linear(o, x, y): return o
def kreisel(o, f, ab): return _pfeil(o.k(k(24, 24, 20.5), f, 3, 45), 24, 24, ab, 19, 8, 4.4)
SYSTEMINFO = {n: (lambda z, f: lambda o: D[z](o, f))(z, f) for n, z, f in (('info','info','azur'),('akku','akku','gruen'),('bluetooth','bluetooth','blau'),('drucker','drucker','schiefer'),('externe-festplatte','ssd','blau'),('fenstermanager','fensterwechsel','blau'),('gamepad','spiel','violett'),('kamera','kamera','schiefer'),('maus','maus','stahl'),('mikrofon','mikro','rot'),('monitor','monitor','azur'),('netzwerk','kabel','see'),('scanner','scanner','stahl'),
 ('secure-boot','schild','gruen'),('secure-boot-aus','schildaus','schiefer'),('smartphone','telefon','see'),('speicherkarte','sdkarte','blau'),('tastatur','tasten','schiefer'),('theme','palette','lila'),('wlan','wlan','azur'))}
SYSTEMINFO.update({'arbeitsspeicher': lambda o: ram(o, 'see'), 'betriebssystem': lambda o: monitor_puls(o, 'azur'), 'blu-ray': lambda o: scheibe_bunt(o, 'blau'), 'cd-dvd-laufwerk': laufwerk, 'cd': lambda o: scheibe_bunt(o, 'stahl'), 'diskette': lambda o: diskette(o, 'blau'), 'distro-basis': schichten, 'download': lambda o: kreisel(o, 'blau', True), 'upload': lambda o: kreisel(o, 'see', False),
 'festplatte': lambda o: teller(o.k(r(6, 3, 36, 42, 8.5), 'nacht', 2, 46), 24, 20.500, 13).rohr('M36 38.500L27.500 25', 'stahl', 3.2, 24, 41).p(k(12, 39, 1.8), GRUENLICHT), 'firmware': lambda o: firmware(o, 'lila'), 'grafikkarte': lambda o: gpu(o, 'nacht'), 'headset': lambda o: SCHALE['bt-headset'](o), 'kernel': lambda o: wuerfel(o, 'orange'), 'lautsprecher': lambda o: lautsprecher(o, 'schiefer'), 'luefter': grossluefter, 'mainboard': hauptplatine,
 'netzteil': netzteil, 'netzwerkspeicher': nas, 'nvme-ssd': lambda o: m2(o, 'blau'), 'pakete': lambda o: D['paket'](o, 'braun'), 'prozessor': lambda o: cpu(o, 'see'), 'sata-ssd': sata, 'sicherheitschip': chipschloss, 'sicherheitsschluessel': anhaenger, 'stromverbrauch': lambda o: blitz(o, 'sonne'), 'temperatur': thermometer, 'usb-hub': lambda o: hub(o, 'stahl'), 'usb-stick': lambda o: stick_schraeg(o, 'lila'), 'webcam': webcam, 'zeichentablett': zeichentablett})
BERGFARBEN = ('#BFCBFA', '#A7AFF7', '#8E92F4', '#7573E9', '#5B53DE')
def berge(x, y, b, h, e=0):
    "Die SuisseTux-Berge (dieselben Linien wie in quellen/designs/src/landschaft.rs) in einem Feld, unten mit runden Ecken vom Halbmesser e"
    q = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../designs/src/landschaft.rs'), encoding='utf-8').read(); ketten = re.findall(r'"(M0 [^"]+)V560H0Z"', q); assert len(ketten) == 5
    def um(t): z = [float(v) for v in t.split()]; return ' '.join(n_(x + v * b / 1440 if i % 2 == 0 else y + v * h / 560) for i, v in enumerate(z))
    return [re.sub(r'[MC]([^C]+)', lambda m: m[0][0] + um(m[1]), c) + f'V{y+h-e:g}' + (f'a{e:g} {e:g} 0 0 1 {-e:g} {e:g}H{x+e:g}a{e:g} {e:g} 0 0 1 {-e:g} {-e:g}z' if e else f'H{x:g}z') for c in ketten]
def titelbild():
    """grosses Bild der Übersicht: Bildschirm und Rechner, 250 × 188"""
    o = B(); H_ = 'M9 40a7 7 0 0 1 7-7'
    o.p(el(125, 180, 118, 6), '#0A1222', .12).k(r(192, 14, 52, 164, 15), 'nacht', 12, 180).k(r(199, 22, 38, 106, 9), 'tief', 20, 130, False, .3)
    for y, f in ((47, 'azur'), (84, 'lila')): o.l(k(218, y, 13.5), paar(f)[0], 3.6).p(k(218, y, 4), paar(f)[0], .8)
    o.k(r(204, 108, 28, 11, 5), 'see', 106, 120, False).k(k(218, 150, 6), 'hell', 143, 157, False, 0)
    o.k('M84 130h22l4 38h12c5 0 8 2.500 8 6s-3 6-8 6H68c-5 0-8-2.500-8-6s3-6 8-6h12z', 'stahl', 130, 180).k(r(4, 14, 182, 124, 20), 'nacht', 12, 140).k(r(12, 22, 166, 108, 13), ('#F3F4FF', '#C6CBFB'), 20, 132, False)
    for d, f in zip(berge(12, 62, 166, 68, 13), BERGFARBEN): o.p(d, f)
    o.p('M25 22h44L30 130h-5a13 13 0 0 1-13-13V35a13 13 0 0 1 13-13z', W, .14)
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="250" height="188" viewBox="0 0 250 188"><defs>{o.d}</defs>{o.b}</svg>\n'

# ---------- Sui-Scanner ----------
def scannerblatt(o, f): blatt_klein(o, 10, 2.500, 28, 28, 'hell', 6, 3); return o.k(r(3, 21.500, 42, 21, 7.5), f, 21, 43).p(r(8.5, 26, 31, 3.2, 1.6), '#B8FFD6').p(k(37.7, 36.3, 2), GRUENLICHT)
def freigabe(o, f): return o.rohr('M12 15.500a17 17 0 0 1 24 0M17.700 21.500a9 9 0 0 1 12.600 0', f, 4, 9, 23).k(r(3, 26.500, 42, 17.5, 7), f, 26, 44).zl('M10.500 35.300h13', 2.8, zeichenfarbe(f)[1]).p(k(36.500, 35.3, 2.2), '#FFE08A')
def beidseitig(o): return blatt_klein(blatt_klein(o, 4, 4, 25, 33, 'hell', 6), 19, 11, 25, 33, 'violett', 6)
def drehen(o): return blatt_klein(o, 13, 17, 26, 28, 'hell', 6).rohr('M40.500 13.500A17 17 0 0 0 14.500 10', 'gruen', 5, 3, 15).k(rp('4,13.500,2.5 10,2,2 18.500,14.500,2.5'), 'gruen', 2, 16)
def loeschen(o): return bei(blatt_klein(o, 6, 3, 30, 41, 'hell', 7), 23, 23, .5, lambda o: D['kreuz'](o, 'rot'))
def netzscanner(o): return bei(scanner(o, 'azur'), 24.5, 24, .47, lambda o: D['netz'](o, 'gruen'))
def ordnen(o): return blatt_klein(blatt_klein(o, 4, 4, 23, 28, 'hell', 5, 3), 21, 16, 23, 28, 'hell', 5, 3).rohr('M33 6.500h2a5 5 0 0 1 5 5M15 41.500h-2a5 5 0 0 1-5-5', 'orange', 3.6, 4, 44)
def profile(o, f):
    o.k(r(3.5, 4.5, 41, 39, 9.5), f, 4, 44).l('M11 15h26M11 24h26M11 33h26', W, 2.7, .75)
    for x, y in ((30, 15), (18, 24), (27, 33)): o.k(k(x, y, 4), 'hell', y-4, y+4, False, 0).l(k(x, y, 4), tief(mitte(f), .3), .8, .6)
    return o
def pfeil(o, f, ab): return o.k(tr(PFEIL, 1.1, -2.4, 2.800), f, 4, 44) if ab else o.k(dreh(tr(PFEIL, 1.1, -2.4, 2.800), 180), f, 4, 44)
def stapel(o, f): blatt_klein(o, 16, 2, 26, 24, 'hell', 5, 0); blatt_klein(o, 11, 6, 26, 24, 'hell', 5, 0); blatt_klein(o, 6, 10, 26, 24, 'hell', 5, 2); return o.k(r(3, 25, 42, 19, 7), f, 24, 44).p(r(8.5, 29, 31, 3, 1.5), '#D8FFE8').p(k(37.7, 38, 2), '#FFE08A')
def texterkennung(o, f): return o.rohr(ECKEN, f, 4.6).rohr('M15.500 33.500L24 13.500l8.500 20M18.500 27h11', f, 4.8, 12, 35)
def verschraenken(o):
    for i, (y, f) in enumerate(((4, 'orange'), (11, 'see'), (4, 'orange'), (11, 'see'))): o.k(r(3.5+10.8*i, y, 8.700, 33, 3.4), f, y, y+33)
    return o
SCANNER = {n: (lambda z, f: lambda o: D[z](o, f))(z, f) for n, z, f in (('bilder','bild','azur'),('drucken','drucker','schiefer'),('einstellungen','zahnrad','stahl'),('frage','frage','azur'),('leeren','eimer','rot'),('mail','mail','azur'),('oberflaeche','pinsel','violett'),('scannen','scanner','azur'),('schloss','schloss','grau'),('tasten','tasten','schiefer'),('ueber','info','azur'),('warnung','warn','orange'),('wiederherstellen','sicherung','gruen'))}
SCANNER.update({'bearbeiten': lambda o: bei(foto(o, 'azur'), 21.500, 20.500, .55, lambda o: stift(o, 'orange')), 'beidseitig': beidseitig, 'drehen': drehen, 'freigabe': lambda o: freigabe(o, 'gruen'), 'hoch': lambda o: pfeil(o, 'blau', False), 'runter': lambda o: pfeil(o, 'blau', True), 'loeschen': loeschen, 'netzscanner': netzscanner, 'ordnen': ordnen, 'pdf': SCHALE['pdf'],
 'profile': lambda o: profile(o, 'violett'), 'stapel': lambda o: stapel(o, 'gruen'), 'suiscanner': lambda o: scannerblatt(o, 'azur'), 'texterkennung': lambda o: texterkennung(o, 'see'), 'uebernehmen': lambda o, f='blau': _ordner(o, 'ab', f, False), 'verschraenken': verschraenken})

# ---------- Sui-Calc ----------
def druckmesser(o, f):
    o.k(r(18.5, 37, 11, 8.500, 2.5), 'stahl', 36, 46).k(k(24, 22, 19.5), f, 2, 42).k(k(24, 22, 14.2), 'hell', 7, 37, False, 0)
    return o.l(''.join(f'M{24+11.3*math.cos(a):.2f} {22+11.3*math.sin(a):.2f}L{24+9*math.cos(a):.2f} {22+9*math.sin(a):.2f}' for a in [math.radians(w) for w in (150, 195, 240, 300, 345, 390)]), DUNKEL, 1.8, .7).l('M24 22l5.500-6.500', '#DE4A43', 3).p(k(24, 22, 2.7), DUNKEL)
def flaeche(o, f): return o.k(r(3.5, 3.5, 41, 41, 10), f, 3, 45).zl('M28 12h8v8M36 12L26.500 21.500M20 36h-8v-8M12 36l9.500-9.500', 3.4)
def kurve(o, f): return o.k(r(3, 5, 42, 38, 9), f, 4, 44).l('M11.500 11.500v25h26', W, 2.5, .8).zl('M14.500 32c5.500 0 6-16 11.500-16S31.500 27.500 38 27.500', 3.4).k(k(26, 16, 3.7), 'sonne', 12, 20, False, .5)
def lineal(o, f): return o.k(r(1.5, 13, 45, 22, 6), f, 12, 36).l('M8 14v9M14.500 14v5.500M21 14v9M27.500 14v5.500M34 14v9M40.500 14v5.500', '#7A4600', 2.3, .85)
def stecker(o, f): return o.k(r(14, 2.500, 5.5, 14, 2.5) + r(28.5, 2.5, 5.5, 14, 2.5), 'stahl', 2, 17).rohr('M24 34v10', 'nacht', 5, 33, 46).k('M11 12.500h26c2 0 3 1 3 3V21c0 9-6.500 16-16 16S8 30 8 21v-5.500c0-2 1-3 3-3z', f, 12, 38).k(tr(G['blitz'][0][1], .72, 15.400, 15.200), 'sonne', 16, 33, False, .3)
def gewicht(o, f): return o.rohr(k(24, 9.5, 5.2), 'stahl', 4, 3, 16).k('M16 15.500h16c2.700 0 4.300 1.200 5 3.800l5 18.500c1.100 4-.9 6.700-5 6.700H11c-4.100 0-6.100-2.700-5-6.700l5-18.500c.7-2.600 2.300-3.800 5-3.800z', f, 15, 45).zl('M15.500 24.500v12M22 24.500l-5.300 6 5.300 6M33 26.500a4.500 4.500 0 1 0 .5 7.500v-3h-3', 2.8, '#22314A')
def tacho(o, f): return o.k('M24 7.500c11.900 0 21.500 9 21.500 21v4.500c0 4.700-2.800 7.500-7.500 7.500H10c-4.700 0-7.500-2.800-7.500-7.500v-4.500c0-12 9.600-21 21.500-21z', f, 7, 41).l('M9 28.500h3.500M35.500 28.500H39M24 13.500V17M13.500 17.700l2.500 2.500', W, 2.5, .85).l('M24 30.500L33 19', '#FFD25E', 3.8).k(k(24, 30.500, 4.4), 'hell', 26, 35, False, 0)
def becher(o, f): return o.k(rp('6.500,3.500,4 41.500,3.500,4 37.500,44.500,6 10.500,44.500,6'), 'glas', 3, 45).k('M9.500 20c5-3 9.500 2.500 15 .5s9-2.500 13.500-.5l-1.700 17c-.4 3.700-2.300 5.300-5.800 5.300h-13c-3.500 0-5.400-1.600-5.800-5.300z', f, 19, 43, False, .4).zl('M31 27.500h3.500M29 33h5', 2.5)
def muenzen(o):
    for y in (36, 29.500, 23): o.k(f'M20 {y-2}c0-3 5.800-5 12.500-5S45 {y-5+3} 45 {y-2}v4.500c0 3-5.800 5-12.500 5S20 {y+5.500} 20 {y+2.500}z', 'sonne', y-7, y+7)
    return o.k(k(16, 16, 13.5), 'gelb', 2, 30).zl('M20.300 12.300c-.6-1.700-2.200-2.500-4.300-2.500-2.500 0-4.300 1.200-4.300 3.200 0 4.300 8.800 2 8.800 6.300 0 2-2 3.200-4.500 3.200-2.300 0-4-1-4.600-2.700M16 7.500v17', 2.4, '#FFF0C2', .3, '#7A4600')
def winkel(o, f): return o.k('M6.500 6.500c0-2.700 2.700-3.800 4.600-1.900l32.300 32.300c2.700 2.700 1.300 7.100-2.500 7.100h-28c-4 0-6.400-2.400-6.400-6.400zM15 24.500v8.500c0 1.700 1 2.700 2.700 2.700h8.500z', f, 4, 45, regel='e').zl('M12.500 40.300v-2.500M19 40.300v-2.500M25.500 40.300v-2.500M32 40.300v-2.500', 2)
def datenbank(o, f):
    for y in (31, 20.500, 10): o.k(f'M5 {y}c0-3.300 8.500-6 19-6s19 2.700 19 6v5.500c0 3.300-8.500 6-19 6s-19-2.700-19-6z', f, y-6, y+12)
    return o.p(el(24, 10, 16, 4), W, .4)
RECHNER = {n: (lambda z, f: lambda o: D[z](o, f))(z, f) for n, z, f in (('suicalc','rechner','schiefer'),('standard','rechner','schiefer'),('datum','kalender','rot'),('programmierer','terminal','gruen'),('wissenschaftlich','kolben','lila'),('zeit','uhr','orange'))}
RECHNER.update({'druck': lambda o: druckmesser(o, 'marine'), 'energie': lambda o: rund(o, 'orange', 'blitz', 1.25), 'flaeche': lambda o: flaeche(o, 'gruen'), 'grafik': lambda o: kurve(o, 'azur'), 'laenge': lambda o: lineal(o, 'gelb'), 'leistung': lambda o: stecker(o, 'see'), 'masse': lambda o: gewicht(o, 'grau'), 'temperatur': thermometer, 'tempo': lambda o: tacho(o, 'blau'), 'volumen': lambda o: becher(o, 'blau'), 'waehrung': muenzen, 'winkel': lambda o: winkel(o, 'see'), 'daten': lambda o: datenbank(o, 'lila')})
DIALOGE = {'suidialog': lambda o: lock(fen(o, 2.5, 5, 40, 33, 'blau', 7.5, 9.5).l('M9 21.500h18M9 27h11', STEIN, 2.7), 'sonne', 22.5, 19.5, .58)}
# SuiCalendar: Seitenleiste, Konten und „Heute“
KALENDER = {n: (lambda z, f: lambda o: D[z](o, f))(z, f) for n, z, f in (('heute','heute','rot'),('listen','liste','gruen'),('konten','personen','violett'),('einstellungen','zahnrad','stahl'),('netz','wolke','azur'),('pc','monitor','blau'))}
EINSTELLUNGEN = {'e-handy': lambda o: D['telefon'](o, 'azur')}

# ---------- Installer ----------
def nvme(f):
    """Speicherriegel für die Laufwerksliste, 132 × 66"""
    o = B(); o.k('M10 9h108c7 0 10 3 10 10v7.500a6.500 6.500 0 0 0 0 13V47c0 7-3 10-10 10H10z', f, 8, 58).k(''.join(r(3.500, y, 11, 4.600, 1.300) for y in (12, 18, 24, 30, 43, 49)), 'sonne', 10, 56, False, .3)
    o.k(''.join(r(x, 17, w, 32, 5) for x, w in ((24, 25), (56, 25), (88, 15))), 'tief', 16, 50, False, .3).k(r(108, 19, 9, 16, 2.5), 'hell', 18, 36, False, 0)
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="132" height="66" viewBox="0 0 132 66"><defs>{o.d}</defs>{o.b}</svg>\n'
def kachel_(o, f): return o.k(r(3.5, 3.5, 41, 41, 11), f, 3, 45)
PINGUIN = '<path d="M24 9.500c5.200 0 7.600 4 7.600 9 0 5.500 5.400 9.300 5.400 14.700 0 3.800-5 5.800-13 5.800s-13-2-13-5.800c0-5.400 5.400-9.200 5.400-14.700 0-5 2.400-9 7.600-9z" fill="#16202E"/><path d="M24 20c4.200 3.500 7 8.300 7 12.200 0 3.300-3 4.800-7 4.800s-7-1.500-7-4.800C17 28.300 19.800 23.500 24 20z" fill="#FFFFFF"/><circle cx="21" cy="16.500" r="2" fill="#FFFFFF"/><circle cx="27" cy="16.500" r="2" fill="#FFFFFF"/><circle cx="21.300" cy="16.800" r=".9" fill="#16202E"/><circle cx="26.700" cy="16.800" r=".9" fill="#16202E"/><path d="M24 18.300c1.800 0 3.300.9 3.300 1.800S25.500 22.600 24 22.600s-3.300-1.600-3.300-2.500 1.500-1.800 3.300-1.800z" fill="#F5A52A"/>'
INSTALLER = {n: (lambda z, f: lambda o: D[z](o, f))(z, f) for n, z, f in (('sprache','sprache','see'),('region','netz','see'),('tastatur','tasten','schiefer'),('cpu','chip','see'),('grafik','monitor','azur'),('schild','schild','gruen'),('usb','usb','see'),('platte','platte','grau'),('passwort','schluessel','gelb'),('konto','person','gruen'),('warnung','warn','gelb'),('fehler','kreuz','rot'),('gut','haken','gruen'),('schloss','schloss','gelb'),('extern','hdd','schiefer'),('weg','kreuz','rot'))}
INSTALLER.update({'finger': lambda o: finger(o, 'koralle'), 'ram': lambda o: ram(o, 'gruen'), 'lineal': lambda o: o.gr('rotate(-40 24 24)', lambda o: lineal(o, 'gelb')), 'sys-windows': lambda o: kachel_(o, 'azur').z(r(10.5, 12, 27, 24, 4.5) + r(13.3, 19.2, 21.4, 14, 2.2)), 'sys-linux': lambda o: kachel_(o, 'marine').t(PINGUIN),
 'sys-mac': lambda o: kachel_(o, 'grau').z(r(10, 11.5, 28, 19, 4) + 'M20 32h8l1 4.500h-10z' + r(16, 35.500, 16, 2.800, 1.4)), 'sys-start': lambda o: kachel_(o, 'gelb').g('strom', 'gelb', 24, 24, 1.15), 'hinweise': lambda o: D['text'](o, 'blau')})
DIA = {n: SCHALE[n] for n in 'cal cloud files kernel note photos set spiele store video wetter-heiter calc info scan e-bildschirm e-ton e-aussehen e-internet e-geraete e-apps e-sicherheit e-system e-energie'.split()}
DIA.update({'kdeconnect': lambda o: D['telefon'](o, 'azur'), 'org.kde.kate': lambda o: D['stift'](o, 'orange'), 'org.kde.konsole': lambda o: D['terminal'](o, 'schiefer'), 'org.kde.okular': lambda o: D['buch'](o, 'rot'),
 # Neutrale Zeichen für Programme anderer Anbieter: Ihre Logos dürfen wir nicht weitergeben, der Name steht daneben
 'web': SCHALE['web'], 'mail': SCHALE['mail'], 'buero': lambda o: D['text'](o, 'orange'), 'nachricht': lambda o: o.k('M14 6h20c6 0 10.5 4.500 10.5 10.500v6c0 6-4.500 10.500-10.500 10.500H24.500l-9 8.500c-1 .9-2.500.2-2.500-1.100V33C7.500 32.500 3.500 28 3.500 22.500v-6C3.500 10.500 8 6 14 6z', 'violett', 6, 42).z(k(15.5, 19.500, 2.6) + k(24, 19.500, 2.6) + k(32.5, 19.500, 2.6))})
GRUPPEN = dict(schale=SCHALE, systeminfo=SYSTEMINFO, scanner=SCANNER, rechner=RECHNER, dialoge=DIALOGE, einstellungen=EINSTELLUNGEN, kalender=KALENDER)
def appbild(gruppe, name, farbe=None): o = B(); gruppe[name](*(o, farbe) if farbe else (o,)); return o.svg()
MIT_ORDNER = dict(schale=('files',), scanner=('uebernehmen',))     # Bilder, die einen Ordner zeigen: je Ordnerfarbe eines
