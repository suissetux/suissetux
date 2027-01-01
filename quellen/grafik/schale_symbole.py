#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Symbole der eigenen Programme (Schale, Einstellungen, Sui-Software, Kalender, Installer) im Stil des Ordner-Symbols.
# Massgebend ist der persönliche Ordner: fast eckige Ecken (2,5 von 48), ruhiger Verlauf von oben links nach unten rechts, feine Glanzlinie, weisse Zeichen.
# SPDX-License-Identifier: GPL-3.0-or-later
# Aufruf: python3 -I schale_symbole.py ../symbole/bilder/klassisch/schale     (korb_store.py zeichnet den Papierkorb dazu)
import math, os, sys, types
H = os.path.dirname(os.path.abspath(__file__)); Z = sys.argv[1]
St = types.ModuleType('stil'); exec(open(os.path.join(H, 'stil.py'), encoding='utf-8').read(), St.__dict__)
F, W, p, r, c, l, a, b, k = St.F, St.W, St.p, St.r, St.c, St.l, St.a, St.b, St.k
def w(n, s):
    with open(os.path.join(Z, n + '.svg'), 'w', encoding='utf-8') as f: f.write(s)
def d(n, z, f): w(n, St.ding_(z, f))
def farben(f, i='abc'):
    h, t = F[f]; return St.lg(i[0], h, t, .15, .1, .85, .9) + St.lg(i[1], St.misch(h, W, .45), h, .2, .1, .8, .9) + St.lg(i[2], t, St.misch(t, '#0B1424', .35), .2, .1, .8, .9)
def verl(i, x, y, x1=.15, y1=.1, x2=.85, y2=.9): return St.lg(i, x, y, x1, y1, x2, y2)
def eigen(n, f, body, mehr=''): w(n, St.svg(farben(f) + mehr, body))

# ---------- Programme ----------
w('files', St.ordner('gelb', r(17, 32.5, 14, 2.6, 1.3, W, .95), True))
for n, z, f in (('web','netz','azur'),('music','note','musik'),('video','film','lila'),('mail','mail','azur'),('cal','kalender','rot'),('cloud','wolke','azur'),('map','karte','gruen'),('scan','scanner','azur'),('druck','drucker','schiefer'),
                ('info','info','azur'),('spiele','spiel','violett'),('pdf','text','rot'),('set','zahnrad','grau'),('laufwerk','platte','grau'),('kernel','chip','blau'),('grafik','grafik','gruen'),('teile','paket','orange')): d(n, z, f)
BERGE = p('M4 34.500L15.500 21a2 2 0 0 1 3 0L28 32l4-4.500a2 2 0 0 1 3 0l9 9.500a2.500 2.500 0 0 1-2.500 3h-35A2.500 2.500 0 0 1 4 37.500z', W, .94)
eigen('photos', 'azur', r(4, 8, 40, 32, 2.5, a) + BERGE + c(33.5, 17, 3.8, '#FFD263'))
eigen('bilder', 'azur', r(14, 6, 30, 24, 2.5, 'url(#g)') + St.GLANZ % 'M16.500 6.500h25' + r(3, 13, 35, 28, 3, W, .9) + r(4, 14, 33, 26, 2.5, a)
      + p('M4 35l9-10.500a1.700 1.700 0 0 1 2.600 0L23.500 33.500l3.300-3.700a1.700 1.700 0 0 1 2.600 0L37 37.500a2.500 2.500 0 0 1-2.500 2.500h-28A2.500 2.500 0 0 1 4 37.500z', W, .94) + c(28.5, 21.500, 3.2, '#FFD263'), verl('g', *F['orange']))
eigen('calc', 'schiefer', r(8, 4, 32, 40, 2.5, a) + r(12.5, 8.5, 23, 8.5, 1.2, '#CFE8FF') + ''.join(r(x, y, 5.6, 5, 1.1, '#F9A14A' if x > 29 and y > 28 else W, 1 if x > 29 and y > 28 else .92) for y in (21, 28.2, 35.4) for x in (12.5, 21.2, 29.9)))
eigen('cam', 'schiefer', St.D['kamera'] + c(24, 26, 4.6, 'url(#g)') + c(22.4, 24.300, 1.3, W, .85), verl('g', *F['azur'], .35, .4, .65, .7))
eigen('note', 'gelb', p('M8.500 5h31A2.500 2.500 0 0 1 42 7.500V31L30 43H8.500A2.500 2.500 0 0 1 6 40.500v-33A2.500 2.500 0 0 1 8.500 5z', a) + p('M42 31H32.500a2.500 2.500 0 0 0-2.500 2.500V43z', '#C98613') + l('M13.500 15h21M13.500 22.500h21M13.500 30h10', '#8A5606', 2.6))
# Sui-Software: drei gestapelte Kacheln, vorne der Pfeil in die Ablage
eigen('store', 'blau', r(20, 4, 23, 23, 2.5, 'url(#o)') + St.GLANZ % 'M22.500 4.500h18' + r(4, 8, 25, 25, 2.5, 'url(#q)') + St.GLANZ % 'M6.500 8.500h20' + r(10, 13, 32.500, 31, 3, W, .9) + r(11, 14, 30.500, 29.500, 2.5, a)
      + l('M26.200 19.500v11.500M20.700 26l5.500 5.500 5.500-5.500M19 37.500h14.500', W, 3), verl('o', *F['orange']) + verl('q', *F['lila']))
# ---------- Teile von Sui-Software ----------
eigen('flatpak', 'lila', r(4, 4, 40, 40, 2.5, a) + r(11, 11, 11, 11, 1.5) + r(26, 11, 11, 11, 1.5, W, .6) + r(11, 26, 11, 11, 1.5, W, .6) + l('M31.500 26v11M26 31.500h11', W, 3))
eigen('appimage', 'orange', r(4, 4, 40, 40, 2.5, a) + St.OZ['rakete'].replace('d="', 'transform="translate(24 24) scale(1.45) translate(-24 -28.500)" d="', 1))
eigen('willkommen', 'azur', p('M7 5h34a3 3 0 0 1 3 3v27a3 3 0 0 1-3 3H26l-9.500 7v-7H7a3 3 0 0 1-3-3V8a3 3 0 0 1 3-3z', a) + p('M24 32.500c-6.300-4.200-9.500-7.700-9.500-11.500 0-3 2.200-5 4.900-5 1.900 0 3.500 1 4.600 2.800C25.100 17 26.700 16 28.600 16c2.700 0 4.900 2 4.900 5 0 3.800-3.200 7.300-9.500 11.500z', '#DB4F48') + p('M24 32.500c-6.300-4.200-9.500-7.700-9.500-11.500 0-3 2.200-5 4.900-5 1.900 0 3.500 1 4.600 2.800C25.100 17 26.700 16 28.600 16c2.700 0 4.900 2 4.900 5 0 3.800-3.200 7.300-9.500 11.500z', W, .15))
# Erinnerung: Glocke mit einem Punkt für Neues
eigen('glocke', 'violett', r(4, 4, 40, 40, 2.5, a) + p('M24 10.500c-6.100 0-9.800 4.300-9.800 10v6.300l-2.700 4.700a1.200 1.200 0 0 0 1 1.800h23a1.200 1.200 0 0 0 1-1.800l-2.700-4.700v-6.300c0-5.700-3.700-10-9.800-10z', W, .95) + l('M20.700 37.300a3.600 3.600 0 0 0 6.600 0', W, 2.6) + c(33.500, 14.500, 5.200, '#FFD263'))
eigen('firmware', 'tuerkis', r(4, 6, 40, 36, 2.5, a) + l('M10 14h6M10 20.500h6M10 34.500v-7M38 35h-9', W, 2.2, ' stroke-opacity=".6"') + r(20, 12, 18, 17, 1.5, W, .94) + p('M30.500 14l-6 7.500h4l-1.500 5.500 6.500-7.700h-4.200z', '#DB5F1C') + c(21.5, 35, 2.4, '#FFD263'))
# ---------- Wetter ----------
SONNE = ('#FFD263', '#F0A92B')
WOLKE = 'M14 39a11 11 0 0 1-1.300-21.900 14.500 14.500 0 0 1 28 3A9.600 9.600 0 0 1 38 39z'
def wolke(x, y, s, f): return f'<g transform="translate({x} {y}) scale({s})">' + p(WOLKE, f) + St.glanz(WOLKE).replace('.45', '.8') + '</g>'
hell, grau, dunkel = verl('w', '#E3EDF8', '#94B2D6', .2, .2, .8, .95), verl('w', *F['grau']), verl('h', '#8FA2B8', '#5C7089')
def strahlen(x, y, rr): return l(''.join(f'M{x+(rr+4.2)*math.cos(t):.2f} {y+(rr+4.2)*math.sin(t):.2f}L{x+(rr+8.2)*math.cos(t):.2f} {y+(rr+8.2)*math.sin(t):.2f}' for t in [math.pi*i/4 for i in range(8)]), '#F0A92B', 3.2)
def wetter(n, defs, body): w('wetter-' + n, St.svg(defs, body))
gs = St.lg('v', *SONNE, .2, .15, .8, .85); mond = verl('v', *F['violett'], .2, .1, .8, .9)
wetter('sonne', gs, strahlen(24, 24, 11.5) + c(24, 24, 11.5, 'url(#v)'))
wetter('heiter', gs + hell, c(32, 16, 10, 'url(#v)') + wolke(-1.5, 6.5, .93, 'url(#w)'))
wetter('wolke', hell + dunkel, wolke(12.500, -2, .74, 'url(#h)') + wolke(-1.5, 6, .93, 'url(#w)'))
wetter('regen', grau, wolke(-1, -5.5, 1, 'url(#w)') + l('M15 38l-2.500 6M24.500 38L22 44M34 38l-2.500 6', '#1878C2', 3.2))
wetter('schnee', hell, wolke(-1, -5.5, 1, 'url(#w)') + c(13, 39, 2.3, '#45A6E0') + c(24, 39, 2.3, '#45A6E0') + c(35, 39, 2.3, '#45A6E0') + c(18.5, 44.300, 2.3, '#45A6E0') + c(29.5, 44.300, 2.3, '#45A6E0'))
wetter('gewitter', dunkel, wolke(-1, -5.5, 1, 'url(#h)') + l('M12.500 38L10 44M37 38l-2.500 6', '#1878C2', 3.2) + p('M26.500 26L16.500 38.500h6.500L20.500 47 31.500 34.500H25L29.500 26z', '#FFC23D', 1, ' stroke="#E08A12" stroke-width=".8" stroke-linejoin="round"'))
MOND = 'M18.58 8.25A17.5 17.5 0 1 0 38.75 28.42A14.5 14.5 0 0 1 18.58 8.25z'
STERN = lambda x, y, s: f'<path d="M{x} {y-s}l{s*.3:.2f} {s*.7:.2f} {s*.7:.2f} {s*.3:.2f}-{s*.7:.2f} {s*.3:.2f}-{s*.3:.2f} {s*.7:.2f}-{s*.3:.2f}-{s*.7:.2f}-{s*.7:.2f}-{s*.3:.2f} {s*.7:.2f}-{s*.3:.2f}z" fill="#F0A92B"/>'
wetter('nacht', mond, p(MOND, 'url(#v)') + STERN(33, 12.500, 6) + STERN(41, 23, 3.8))
wetter('nacht-heiter', mond + hell, f'<g transform="translate(18 -.5) scale(.68)">{p(MOND, "url(#v)")}</g>' + wolke(-1.5, 6.5, .93, 'url(#w)'))
# ---------- Bereiche: Einstellungen (e-) und Kategorien von Sui-Software (k-) ----------
for n, z, f in (('bildschirm','monitor','azur'),('ton','lautsprecher','pink'),('aussehen','pinsel','violett'),('internet','netz','blau'),('geraete','maus','grau'),('apps','kacheln','gruen'),('sicherheit','schild','tuerkis'),('system','zahnrad','grau'),
                ('schriften','schrift','violett'),('bluetooth','bluetooth','blau'),('maus','maus','grau'),('tastatur','tastatur','schiefer'),('drucker','drucker','schiefer'),('zeit','uhr','orange'),('info','info','azur')): d('e-' + n, z, f)
for n, z, f in (('internet','netz','blau'),('buero','text','orange'),('grafik','palette','pink'),('medien','film','lila'),('spiele','spiel','gruen'),('technik','code','schiefer'),('lernen','hut','tuerkis'),('system','zahnrad','grau')): d('k-' + n, z, f)
eigen('e-energie', 'gruen', r(4, 4, 40, 40, 2.5, a) + p('M27.500 8.500L13 27h9l-2.500 12.500L34.500 20.500h-9.300z', W, .96))
# Frühere Stände: Rückwärtspfeil um eine Uhr
eigen('e-wiederherstellung', 'tuerkis', r(4, 4, 40, 40, 2.5, a) + l('M13.700 18.500A12 12 0 1 1 12 24.500M13 10.500v8.500h8.500M24 17.500v7l5 3.200', W, 3.200))
# ---------- Verbundene Bluetooth-Geräte in der Taskleiste, je Art ein eigenes Bild (kern/src/btart.rs) ----------
for n, z, f in (('unbekannt','bluetooth','blau'),('spiel','spiel','violett'),('kopfhoerer','kopfhoerer','pink'),('mikrofon','mikro','rot'),('tastatur','tastatur','azur'),('maus','maus','tuerkis'),('stift','stift','orange'),('handy','telefon','gruen'),
                ('uhr','uhr','orange'),('kamera','kamera','lila'),('drucker','drucker','schiefer'),('bildschirm','monitor','azur'),('fernbedienung','fernbed','violett')): d('bt-' + n, z, f)
eigen('bt-headset', 'pink', St.D['kopf'] + l('M39.500 40c0 3.300-3 4.800-7.500 4.800', k, 2.6) + r(24, 42, 9, 5, 2.2, b))
eigen('bt-lautsprecher', 'orange', r(9, 3, 30, 42, 4, a) + c(24, 29, 10.500, k) + c(24, 29, 6.800, b) + c(24, 29, 2.600, W, .9) + c(24, 11.500, 4.200, k) + c(24, 11.500, 1.700, W, .9))
eigen('bt-pc', 'blau', r(7, 8, 34, 25, 3, k) + r(9.500, 10.500, 29, 20, 1.2, a) + p('M9.500 27V18L30 10.500h7.300a1.200 1.200 0 0 1 1.200 1.200V12z', W, .12) + p('M3 35h42l-2.500 4.200a2.500 2.500 0 0 1-2.100 1.300H7.600a2.500 2.500 0 0 1-2.100-1.300z', b))
# ---------- USB-Geräte in den Mitteilungen (schale/src/dienste/geraete.rs) ----------
# Sicherheitsschlüssel: dunkler Anhänger mit goldener Berührungsfläche, deutlich anders als der türkise USB-Stick
eigen('usb-schluessel', 'schiefer', r(17.500, 2.500, 13, 11, 1.6, '#C9D6E4') + r(20.200, 5.600, 2.600, 3.400, .5, '#64778F') + r(25.200, 5.600, 2.600, 3.400, .5, '#64778F') + r(12.500, 11, 23, 34.500, 4.500, a) + c(24, 25, 7, '#FFD263') + c(24, 25, 4, 'url(#v)') + c(24, 39, 2.500, W, .9), verl('v', '#F0A92B', '#D98914'))
eigen('usb-hub', 'azur', l('M24 17v-6.500a4 4 0 0 1 4-4h9', '#8C9BB0', 3.4) + r(3.500, 16, 41, 21, 3, a) + ''.join(r(x, 22, 6.400, 9, 1, W, .94) + r(x + 1.700, 24, 3, 5, .5, '#1878C2') for x in (7, 16.200, 25.400, 34.600)))
eigen('usb-geraet', 'blau', r(4, 4, 40, 40, 2.5, a) + l('M24 35V14M24 31l-7.500-4.500v-4M24 27l7.500-4.500v-3.500', W, 2.6) + p('M24 8.500l4 6.500h-8z', W) + c(24, 36.500, 3.300, W) + c(16.500, 20.800, 2.600, W) + r(28.900, 14.600, 5.200, 5.200, .8, W))
eigen('usb-netz', 'gruen', r(4, 4, 40, 40, 2.5, a) + p('M12 12.500h24a1.500 1.500 0 0 1 1.500 1.500v16h-5.500v5.500H16V30h-5.500V14a1.500 1.500 0 0 1 1.500-1.500z', W, .95) + l('M16.500 16v5.500M20.300 16v5.500M24 16v5.500M27.700 16v5.500M31.500 16v5.500', '#12805F', 2))
# VPN in der Leiste: das Schild der Sicherheit in Blau, darin ein geschlossenes Schloss
eigen('vpn', 'blau', p('M24 3.500l16.500 5.800a1.800 1.800 0 0 1 1.200 1.700v11.500c0 10.500-7.300 18.300-17.100 21.900a1.800 1.800 0 0 1-1.200 0C13.600 40.800 6.300 33 6.300 22.500V11a1.800 1.800 0 0 1 1.200-1.700z', a) + l('M18.300 22v-4a5.700 5.700 0 0 1 11.400 0v4', W, 3.2) + r(14.500, 21, 19, 13.500, 2.2, W, .97) + c(24, 26.500, 2.300, '#1B56B5') + l('M24 27v3.600', '#1B56B5', 2.4))
eigen('usb-leser', 'violett', r(10, 3, 28, 26, 2.5, '#E3EDF8') + r(14.500, 8, 9, 7.500, 1.300, '#F0A92B') + l('M27.500 10h6M27.500 14h4', '#94B2D6', 2.2) + r(4, 20, 40, 24, 3, a) + r(8.500, 24, 31, 3, 1.500, '#1B2050', .55) + c(37, 37, 2, '#7CF5A3'))
d('usb-seriell', 'chip', 'schiefer'); eigen('usb-finger', 'tuerkis', r(4, 4, 40, 40, 2.5, a) + l('M13 31v-7.500a11 11 0 0 1 22 0V27M35 32v1.500M18 35.500V23.500a6 6 0 0 1 12 0V31M30 35.500v1M24 23.500V37M15.500 12.500a15 15 0 0 1 17 0', W, 2.6))
def ziegel(x, y, br): return r(x, y, br, 6.6, 1.2, W, .92)
eigen('e-firewall', 'rot', r(4, 6, 40, 36, 2.5, a) + ''.join(ziegel(*z) for z in ((8, 10, 13), (23.5, 10, 16.5), (8, 19, 6.5), (17, 19, 13), (32.5, 19, 7.5), (8, 28, 13), (23.5, 28, 16.5)))
      + p('M31 20.500c1.200 4.300 7.500 6.700 7.500 13.500a9.500 9.500 0 0 1-19 0c0-3.600 2-5.800 3.600-7.900.7 1.900 1.500 2.700 2.600 3.200.2-4 2-7 5.300-8.800z', W) + p('M30.700 23.500c1.100 3.400 5.800 5.500 5.800 10.700a7.500 7.500 0 0 1-15 0c0-2.200.9-3.900 1.900-5.200 1 1.500 2.200 2.200 4 2.400-.2-3.300.8-6 3.300-7.900z', 'url(#v)'), verl('v', '#FFD263', '#EE7A1B', .5, .5, .7, .9))
d('k-extras', 'puzzle', 'gelb')
print(len([x for x in os.listdir(Z) if x.endswith('.svg')]), 'Symbole')
