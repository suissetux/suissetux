# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – die Gegenstände des Symbolsatzes „Kiesel“, jeder mit eigenem Umriss. kiesel.py lädt diese Datei in seinen Namensraum.
# Aufruf der Zeichnungen: ding(name, farbe) → SVG; klein(lambda: ding(…)) → Fassung für 16 bis 27 Punkte.   SPDX-License-Identifier: GPL-3.0-or-later
_ARG = dict(m=2, l=2, h=1, v=1, c=6, s=4, q=4, t=2, a=7, z=0)
def tr(d, m=1.0, dx=0.0, dy=0.0):
    """Pfad vergrössern und verschieben"""
    aus = ''
    for b, z in re.findall(r'([a-zA-Z])([^a-zA-Z]*)', d):
        w, n, k_, ab = [float(v) for v in re.findall(r'-?(?:\d+\.?\d*|\.\d+)', z)], _ARG[b.lower()], b.lower(), b.isupper(); t = []
        for i in range(0, len(w), n or 1):
            v = w[i:i+n]
            if k_ == 'a': t += [n_(v[0]*m), n_(v[1]*m), n_(v[2]), str(int(v[3])), str(int(v[4])), n_(v[5]*m+(dx if ab else 0)), n_(v[6]*m+(dy if ab else 0))]
            else: t += [n_(a*m + ((dy if k_ == 'v' or (k_ != 'h' and j % 2) else dx) if ab else 0)) for j, a in enumerate(v)]
        aus += b + ' '.join(t)
    return aus
GRUENLICHT, DUNKEL, STEIN = '#9CF5B8', '#33445A', '#8AA0B5'
def warm(f): return f in ('sonne', 'gelb', 'orange', 'koralle', 'rot', 'braun', 'musik')
def mitte(f): a, b = paar(f); return misch(a, b, .5)
def ruf(o, f, y1=17.5, l_=11, b=4.6, q=2.9): h, s = zeichenfarbe(f); return o.zl(f'M24 {y1}v{l_}', b, s, .34, h).z(k(24, y1+l_+7, q), s, .34, h)
D = {}
def d_(*namen):
    def w(fn):
        for n in namen: D[n] = fn
        return fn
    return w

SCHILD = 'M21.900 3.900a5 5 0 0 1 4.200 0l12.700 4.600c2 .7 3.200 2.300 3.200 4.500v9.500c0 10.500-6 17.400-15.700 21.600a5.500 5.500 0 0 1-4.600 0C12 39.900 6 33 6 22.500V13c0-2.200 1.200-3.800 3.200-4.500z'
WOLKE = 'M13.500 39.500a11 11 0 0 1-1.300-21.900 14.500 14.500 0 0 1 28 3A9.600 9.600 0 0 1 38 39.500z'
STIFT = (rp('36.2,3.2,3 44.800,11.800,3 41,15.600,.5 32.400,7,.5'), rp('31.4,8,.8 40,16.600,.8 19,37.600,.8 10.400,29,.8'), rp('10.6,28.800,.8 19.200,37.400,.8 5.500,42.700,3'))
def stift(o, f):
    o.k(STIFT[2], ('#FFE6C2', '#E8B981'), 26, 44).p('M8.400 36.200l3.700 3.700-4 1.600c-1.400.500-2.300-.4-1.800-1.800z', DUNKEL)
    return o.k(STIFT[0], 'koralle' if not warm(f) else 'stahl', 2, 16).k(STIFT[1], f, 6, 39).l('M34.500 12.500L15.500 31.500', W, 1.6, .5)
def bei(o, x, y, m, bau):
    """kleines Zusatzbild (Marke) mit weichem Rand"""
    return o.gr(f'translate({x} {y}) scale({m})', bau)
def schloss(o, f='sonne'):
    h, s = zeichenfarbe(f); o.rohr('M15 23v-7.500a9 9 0 0 1 18 0V23', 'stahl', 5, 5, 24); return o.k(r(7.5, 20, 33, 24.5, 7.5), f).z(k(24, 30, 3.4) + r(22.4, 31, 3.2, 7, 1.6), s, .3, h)
def fen(o, x, y, b, h, f, e=6.5, kopf=8.5):
    o.k(r(x, y, b, h, e), 'hell', y, y+h, licht=0).k(f'M{x+e:g} {y:g}h{b-2*e:g}a{e:g} {e:g} 0 0 1 {e:g} {e:g}v{kopf-e:g}h{-b:g}v{-(kopf-e):g}a{e:g} {e:g} 0 0 1 {e:g} {-e:g}z', f, y, y+kopf, False)
    return o.p(k(x+b-6, y+kopf/2, 1.45) + k(x+b-10.8, y+kopf/2, 1.45), W, .92)
ZEIGER = 'M22.900 20.200c-.6-1.600.9-3.100 2.500-2.500l17.800 6.800c1.800.7 1.800 3.200 0 3.900l-6.700 2.500c-.6.2-1 .7-1.300 1.300l-2.500 6.700c-.7 1.800-3.200 1.800-3.900 0z'

d_('monitor')(lambda o, f: o.k('M20 32h8l.8 7.500h3.400c1.500 0 2.300.8 2.300 2v.3c0 1.200-.8 2-2.300 2H15.800c-1.500 0-2.300-.8-2.300-2v-.3c0-1.200.8-2 2.300-2h3.400z', 'stahl', 32, 44).k(r(3, 4.5, 42, 30, 7), 'nacht', 4, 35).k(r(6, 7.5, 36, 24, 4.5), heller(f, .12), 7, 32, False).p('M10.500 7.500h13L12 31.500h-1.500A4.500 4.500 0 0 1 6 27V12a4.500 4.500 0 0 1 4.500-4.500z', W, .2))
d_('bluetooth')(lambda o, f: o.k(r(10, 2.5, 28, 43, 14), f).zl('M16.500 16.700L31 30.700 24 37.500v-27l7 6.800-14.500 14', 3.3))
d_('netz')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).zl('M4.500 24h39M24 4.500c-12 11.500-12 27.500 0 39M24 4.500c12 11.500 12 27.500 0 39', 2.4, zeichenfarbe(f)[1], .3))
@d_('pinsel')
def _(o, f):
    o.k('M17.200 25.300l5.600 5.600c1 5.500-2.500 12.600-16 12.800-1.800 0-2.300-1.600-1.200-2.800 2.200-2.400 2-4.600 2.600-7.900.9-4.700 4.500-7.700 9-7.700z', f, 24, 45)
    return o.k(rp('37.500,4.500,3.4 44,11,3.4 27.500,28.500,.8 19.700,20.700,.8'), 'sonne' if not warm(f) else 'violett', 3, 28).k(rp('21.500,18.800,1 29.300,26.600,1 23.300,32.300,1.5 15.800,24.700,1.5'), 'stahl', 18, 33)
@d_('kacheln')
def _(o, f):
    q = ('see', 'sonne', 'lila', 'koralle') if f == 'gruen' else (f, heller(f, .34), heller(f, .34), 'sonne' if not warm(f) else 'see')
    for (x, y), g in zip(((4, 4), (26, 4), (4, 26)), q): o.k(r(x, y, 18, 18, 6), g, y, y+18)
    return o.k(k(35, 35, 9), q[3], 26, 44)
SCHULTERN = 'M5 40c0-8.600 8-14 19-14s19 5.400 19 14c0 2.800-1.700 4.500-4.500 4.500h-29C6.700 44.500 5 42.800 5 40z'
d_('person')(lambda o, f: o.k(SCHULTERN, f).k(k(24, 13.5, 10), f))
d_('personen')(lambda o, f: o.k(tr(SCHULTERN, .7, 15.5, 9), heller(f)).k(k(32.5, 15, 7.4), heller(f)).k(tr(SCHULTERN, .8, -2, 8.6), f).k(k(17.2, 18, 8.4), f))
@d_('uhr')
def _(o, f):
    o.k(k(24, 24, 20.5), f, 3, 45).k(k(24, 24, 15), 'hell', 9, 39, False, 0).p(''.join(k(24+12*math.sin(t*math.pi/2), 24-12*math.cos(t*math.pi/2), 1.2) for t in range(4)), STEIN)
    return o.l('M24 14.500V24l6.500 4.200', DUNKEL, 3.4)
SPIEL = 'M14.500 10.500h19c5.600 0 9 3.300 10.100 8.800l2.200 11.200c1.300 6.500-6 10.200-10.200 5.400L31.500 31.500h-15l-4.100 4.400C8.200 40.700.9 37 2.200 30.500l2.200-11.200C5.500 13.800 8.900 10.500 14.500 10.500z'
d_('spiel')(lambda o, f: o.k(SPIEL, f).zl('M15 16.700v8.600M10.700 21h8.600', 3.4).z(k(31, 23.6, 2.3) + k(35.7, 18.500, 2.3)))
d_('mensch')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).z(k(24, 13.2, 3.5)).zl('M13.500 19.500c7 2.400 14 2.400 21 0M24 21.500v7M19 37.500l5-9.500 5 9.500', 3.6))
d_('schildaus')(lambda o, f: o.k(SCHILD, f, 3, 45).zl('M16.500 24h15', 4.4, zeichenfarbe(f)[1], .34, zeichenfarbe(f)[0]))
d_('schild')(lambda o, f: o.k(SCHILD, f, 3, 45).zl('M16 24l6 6 11-12', 4, zeichenfarbe(f)[1], .34, zeichenfarbe(f)[0]))
d_('neu')(lambda o, f: o.k(zahnrund(24, 24, 21.8, 19, 10, 7), f, 3, 45).zl('M14.500 22.500a10 10 0 0 1 17.600-5M33.500 25.500a10 10 0 0 1-17.600 5M33.200 11.800v6.500h-6.500M14.800 36.200v-6.500h6.500', 3.4))
d_('zahnrad')(lambda o, f: o.k(zahnrund(24, 24, 21, 16.6) + k(24, 24, 6.8), f, 3, 45, regel='e').l(k(24, 24, 11.6), tief(mitte(f), .5), 1.6, .35).l(k(24, 24.5, 11.6), W, 1, .45))
GLOCKE = 'M24 4.500c-8.600 0-14 6-14 14.200v7.600c0 1.600-.4 2.700-1.300 4l-2.900 4.200c-1.400 2.100-.3 4.500 2.300 4.500h31.800c2.600 0 3.700-2.400 2.300-4.500l-2.900-4.200c-.9-1.300-1.300-2.400-1.300-4v-7.600C38 10.500 32.600 4.500 24 4.500z'
d_('glocke')(lambda o, f: o.k(k(24, 39.3, 5.2), dunkler(f)).k(GLOCKE, f).l('M16 18.700c0-4.600 2.700-7.500 6.500-8', W, 2.2, .55))
d_('ton')(lambda o, f: o.rohr('M33.500 16.800a10.500 10.500 0 0 1 0 14.400M38.600 11.600a18 18 0 0 1 0 24.800', f, 3.4).k('M7.500 17.500h5L21 9.300c2.300-2.200 5.500-1 5.500 2.200v25c0 3.200-3.200 4.400-5.500 2.200l-8.500-8.200h-5c-2.300 0-4-1.700-4-4v-5c0-2.300 1.700-4 4-4z', f, 8, 40))
d_('akku')(lambda o, f: o.k(r(39, 17.5, 7, 13, 3), 'stahl').k(r(2.5, 10.5, 39, 27, 8.5), 'nacht').k(r(6.5, 14.5, 25, 19, 5), f, 14, 34, False))
d_('maus')(lambda o, f: o.k(r(11, 3.5, 26, 41, 13), f, 3, 45).l('M24 4.500v14', tief(mitte(f), .5), 1.5, .45).k(r(21.5, 11, 5, 10.5, 2.5), 'hell', 11, 22, False))
d_('tasten')(lambda o, f: o.k(r(2.5, 9.5, 43, 29, 8), f).z(''.join(r(8+6.9*i, y, 4.7, 4.7, 1.5) for y in (15.5, 22.2) for i in range(5)) + r(14.9, 28.9, 18.500, 4.4, 1.7), zeichenfarbe(f)[1], .34, zeichenfarbe(f)[0]))
d_('schrift')(lambda o, f: o.rohr('M36.800 25.700a6.700 6.700 0 1 0 0 13.400 6.700 6.700 0 0 0 0-13.400M43.500 25.500V39.500', 'sonne' if not warm(f) else 'see', 4.6, 24, 42).rohr('M5 39.500L16 8.500l11 31M9.300 29.500h13.400', f, 6.4, 5, 42))
BERG = 'M6.500 31.500l8.300-9.300c1.100-1.200 2.900-1.200 4 0l8 9 3.500-3.800c1.100-1.200 2.900-1.200 4 0l7.200 7.700c-.2 1.700-2 2.400-4.500 2.400h-26c-2.900 0-4.500-1.700-4.500-4.500z'
def foto(o, f): return o.k(r(3, 7, 42, 34, 8), 'hell', 6, 42, licht=0).k(r(6.5, 10.5, 35, 27, 5), f, 10, 38, False, .3).p(BERG, W, .95).k(k(32.3, 18, 3.6), 'sonne' if f not in ('gelb', 'sonne') else 'koralle', 14, 22, False, .4)
D['bild'] = foto
def drucker(o, f, streifen=STEIN): o.k(r(12, 3.5, 24, 18, 4), 'hell', 3, 22).k(r(3.5, 13.5, 41, 24, 8), f, 13, 38).p(k(37.5, 20.5, 1.8), GRUENLICHT).k(r(11, 26.5, 26, 18, 4.5), 'hell', 26, 45); return o.l('M16.500 32.700h15M16.500 38.300h9.500', streifen, 2.4)
D['drucker'] = drucker
def platte(o, f): return o.k('M14 9h20c2.300 0 3.700 1 4.500 3.200L44.700 29H3.300l6.200-16.800C10.300 10 11.700 9 14 9z', heller(f, .4), 8, 28).k(r(3, 22.5, 42, 17.5, 7), f, 22, 40).p(k(37, 31.3, 2.1), GRUENLICHT).zl('M10.500 31.300h13', 2.6, DUNKEL, .3)
D['platte'] = platte
@d_('palette')
def _(o, f):
    o.k('M24 4.500C12.500 4.500 3.500 12.800 3.500 24S12.500 43.500 23 43.500c2.800 0 4.300-1.900 4.300-4.100 0-2.900-2.300-3.500-2.300-6 0-2.200 1.700-3.700 4.200-3.700h5.300c6 0 10-3.700 10-9.300C44.500 10.900 35.500 4.500 24 4.500z', f, 4, 44)
    for x, y, g in ((13, 25.5, 'koralle' if f not in ('rot', 'koralle', 'pink', 'beere') else 'azur'), (15.5, 15.5, 'sonne'), (25, 11.5, 'gruen'), (34.5, 17, 'hell')): o.k(k(x, y, 4), g, y-4, y+4, False, .5)
    return o
d_('sprache')(lambda o, f: o.k(tr(BLASE, 1.12, 19.5, 20), heller(f, .38)).k(tr(BLASE, 1.42, -.8, -1.2), f).zl('M10.500 19.500L16.200 7.500l5.700 12M12.700 15.800h7', 2.9))
d_('terminal')(lambda o, f: o.k(r(3.5, 6, 41, 36, 8.5), f, 5, 43).zl('M12.500 18l6.500 6-6.500 6', 3.6, '#000000', .3).l('M23.500 31h11', '#8FF0C6' if f in ('schiefer', 'grau', 'nacht') else W, 3.6))
d_('bleistift')(stift)
d_('stift')(lambda o, f: bei(o.k(r(4, 4, 31, 40, 7), 'hell', 3, 45).l('M10.500 13h17M10.500 20h13M10.500 27h7', STEIN, 2.6), 9.5, 8, .8, lambda o: stift(o, f)))
@d_('rechner')
def _(o, f):
    o.k(r(7.5, 3, 33, 42, 8.5), f, 2, 46).k(r(12, 7.5, 24, 9.5, 3.5), 'glas', 7, 18, False, .4)
    for y in (24, 31.2, 38.4):
        for x in (15.2, 24, 32.8): o.p(k(x, y, 2.9), '#FFB44A' if x > 30 and not warm(f) else W, 1 if x > 30 else .95)
    return o
d_('buch')(lambda o, f: o.k(r(7.5, 6, 33, 39, 7), dunkler(f)).p(r(11, 34, 28, 8, 3), '#F2F6FA').k('M15 3.500h19c4 0 6.500 2.500 6.500 6.500v26.500H14.500c-3.500 0-7 2-7 5.500V11c0-4.500 3-7.500 7.500-7.500z', f, 3, 41).zl('M17 13.500h14M17 20.500h9', 2.8, zeichenfarbe(f)[1], .34, zeichenfarbe(f)[0]))
d_('film')(lambda o, f: o.k(r(2.5, 7.5, 43, 33, 9), f, 7, 41).p(''.join(r(x, y, 3.2, 3.6, 1.1) for x in (6.4, 38.4) for y in (15, 22.200, 29.4)), W, .6).g('film', f, 24.6, 24, 1.05))
NOTE = r(13.5, 12, 6, 25, .5) + r(36.5, 8, 6, 24, .5) + rp('13.500,11.500,3 42.500,4.500,3 42.500,14.500,.5 13.500,21.500,.5') + el(11.7, 36.5, 8.2, 7) + el(34.500, 32, 8.2, 7)
d_('note')(lambda o, f: o.k(NOTE, f, 3, 44))
ECKEN = 'M5 15.500V11.500a6.500 6.500 0 0 1 6.500-6.500h4M32.500 5h4a6.500 6.500 0 0 1 6.500 6.500v4M43 32.500v4a6.500 6.500 0 0 1-6.500 6.500h-4M15.500 43h-4a6.500 6.500 0 0 1-6.500-6.500v-4'
d_('ausschnitt')(lambda o, f: o.rohr(ECKEN, f, 4.6).k('M20 13.500h8l2 2.700h1.500c2.800 0 4.500 1.700 4.500 4.500v8.800c0 2.800-1.700 4.500-4.500 4.500h-15c-2.800 0-4.500-1.700-4.500-4.500v-8.800c0-2.800 1.700-4.500 4.500-4.500H18z', f, 13, 35).k(k(24, 25, 5), 'hell', 20, 30, False, 0).p(k(24, 25, 2.6), DUNKEL))
def kalender(o, f, punkte=True):
    o.k(r(4, 7, 40, 37.5, 8.5), 'hell', 6, 45, licht=0).k('M12.500 7h23c5.200 0 8.500 3.300 8.500 8.500V18H4v-2.500C4 10.300 7.300 7 12.500 7z', f, 6, 18, False).k(r(12, 3, 5, 9.5, 2.5), 'nacht', 3, 13, licht=.3).k(r(31, 3, 5, 9.5, 2.5), 'nacht', 3, 13, licht=.3)
    if punkte: o.p(''.join(r(x, y, 6, 5.4, 1.8) for y in (23.300, 32.800) for x in (10, 21, 32) if (x, y) != (21, 32.800)), '#A9B9C9').p(r(21, 32.800, 6, 5.4, 1.8), paar(f)[1])
    return o
D['kalender'] = kalender
# SuiCalendar, „Heute“: Kalenderblatt mit hervorgehobenem Tag. Nur für den Kalender, nie für Dolphin
d_('heute')(lambda o, f: kalender(o, f, False).p(''.join(r(x, y, 6, 5.4, 1.8) for x, y in ((9, 22.300), (9, 33), (33, 22.300), (33, 33))), '#A9B9C9').k(r(16.500, 22.300, 15, 16.100, 4.6), 'azur' if f != 'azur' else 'koralle', 22, 39, False, .45))
d_('liste')(lambda o, f: o.k(r(5, 3.500, 38, 41, 9), 'hell', 3, 45, licht=0).k(r(10.500, 10, 12.500, 12.500, 3.8), f, 9, 23, False, .4).k(r(10.500, 26, 12.500, 12.500, 3.8), 'azur' if f != 'azur' else 'gruen', 25, 39, False, .4).l('M28.500 16.300H36.500M28.500 32.300H36.500', STEIN, 4).zl('M13.600 16.600l2.400 2.400 4.200-4.900M13.600 32.600l2.400 2.400 4.200-4.900', 2.6))
d_('etikett')(lambda o, f: o.k('M6.500 5h15.700c1.800 0 3.300.6 4.600 1.900l16 16c2.500 2.500 2.500 6.300 0 8.800L31.500 43c-2.500 2.500-6.300 2.500-8.800 0l-16-16C5.400 25.700 4.800 24.200 4.800 22.400L5 6.500C5 5.500 5.500 5 6.500 5z', f, 4, 45).k(k(14.200, 14.200, 4), 'hell', 10, 18, False, 0))
d_('mail')(lambda o, f: o.k(r(3, 8.5, 42, 31.5, 8.5), f, 8, 41).p('M5.700 11.300C7.200 9.500 9 8.500 11.500 8.500h25c2.500 0 4.300 1 5.800 2.800L27.500 24.300c-2 1.700-5 1.700-7 0z', W, .3).zl('M7 13.500l12.700 11.200c2.500 2.200 6.100 2.200 8.600 0L41 13.500', 3))
@d_('paket')
def _(o, f):
    h, t = heller(f, .3), dunkler(f, .2)
    o.k(rp('24,3,3.5 43.500,12.700,3.5 43.500,35,4 24,45,3.5 4.500,35,4 4.500,12.700,3.5'), f, 3, 45).k(rp('24,3,3.5 43.500,12.700,3.5 24,22.700,2 4.500,12.700,3.5'), h, 3, 23, False).k(rp('43.500,13,3.5 43.500,35,4 24,45,3.5 24,22.900,1'), t, 13, 45, False, .3)
    return o.p('M13.500 8.200l19.600 10v7.300c0 .7-.7 1.100-1.300.8l-3.200-1.600c-.4-.2-.6-.6-.6-1v-3L8.400 10.800z', W, .72)
d_('puls')(lambda o, f: o.k(r(3, 6, 42, 36, 10), f, 5, 43).zl('M9 25h6.500l4-10.500 7.500 19 4.500-12L33.500 25H39', 3.4))
d_('telefon')(lambda o, f: o.k(r(11, 2.5, 26, 43, 7.5), 'nacht', 2, 46).k(r(14, 5.7, 20, 36.600, 4.5), heller(f, .1), 5, 42, False).p('M18.500 5.700h8L14 28V10.200a4.500 4.500 0 0 1 4.500-4.500z', W, .22).l('M21 38.700h6', W, 2, .9))
d_('tablett')(lambda o, f: o.k(r(6, 2.5, 36, 43, 7.5), 'nacht', 2, 46).k(r(9.3, 5.8, 29.4, 36.4, 4.5), heller(f, .1), 5, 42, False).p('M13.800 5.800h12L9.300 32V10.300a4.500 4.500 0 0 1 4.500-4.500z', W, .22).l('M20.500 38.700h7', W, 2, .9))
SCHLUESSEL = k(15.5, 32.5, 12) + loch(12.800, 35.200, 4) + rp('19,24.500,.5 38.500,5,3.2 43.500,10,3.2 24,29.500,.5') + rp('31.500,14,.5 35.500,10,.5 43.300,17.800,2.4 38.800,22.300,2.4') + rp('25.500,20,.5 29.500,16,.5 35,21.500,2.2 31,25.500,2.2')
d_('schluessel')(lambda o, f: o.k(SCHLUESSEL, f, 4, 45))
d_('torte')(lambda o, f: o.k('M19.300 7.700c1.700-.2 2.700.8 2.700 2.300v13c0 2 1 3 3 3h13c1.500 0 2.500 1 2.300 2.700C39 38 31.300 45 22 45 11.300 45 3 36.700 3 26 3 16.700 10 9 19.300 7.700z', f).k('M28.700 3.200C37 4.500 43.500 11 44.800 19.300c.2 1.700-.8 2.700-2.300 2.700H29c-2 0-3-1-3-3V5.500c0-1.500 1-2.500 2.700-2.300z', 'sonne' if not warm(f) else 'see'))
d_('lupe')(lambda o, f: o.rohr('M32.500 32.500l8.300 8.300', 'nacht', 7.500, 30, 44).p(k(20, 20, 12), '#D6EEFC', .92).k(k(20, 20, 17) + loch(20, 20, 11.5), f, 3, 37).l('M13.200 18.500a7.500 7.500 0 0 1 5.300-5.300', W, 2.4, .95))
def linse(o, x, y, q, f='azur'): return o.k(k(x, y, q), 'hell', y-q, y+q, False, 0).k(k(x, y, q*.72), 'tief', y-q, y+q, False, .2).k(k(x, y, q*.42), f, y-q*.4, y+q*.5, False, .5).p(k(x-q*.28, y-q*.3, q*.13), W, .95)
KAMERA = 'M18.300 7.500h11.400c1.500 0 2.500.5 3.300 1.700l2 2.800h2.500c4.700 0 7.500 2.800 7.500 7.500V33c0 4.700-2.800 7.500-7.500 7.500h-27C5.800 40.500 3 37.700 3 33V19.500c0-4.700 2.800-7.500 7.500-7.500H13l2-2.800c.8-1.200 1.800-1.700 3.300-1.700z'
d_('kamera')(lambda o, f: linse(o.k(KAMERA, f, 7, 41), 24, 26, 10.5).p(k(38.2, 18.300, 1.8), '#FFE08A'))
def buegel(o, f): a, b = paar(f); return o.l('M8 29v-4.500a16 16 0 0 1 32 0V29', tief(b, .3), 5).l('M8.300 27.500v-3a15.700 15.700 0 0 1 31.400 0v3', misch(a, b, .25), 2.7)
d_('kopf')(lambda o, f: buegel(o, f).k(r(3.5, 25.5, 12.5, 18.5, 5.5), f, 25, 45).k(r(32, 25.5, 12.5, 18.5, 5.5), f, 25, 45))
d_('disc')(lambda o, f: o.k(k(24, 24, 20.5) + loch(24, 24, 3.6), f, 3, 45).p('M24 24L8.500 13a19 19 0 0 1 8.200-6.500zM24 24l15.500 11a19 19 0 0 1-8.200 6.500z', W, .42).k(k(24, 24, 8.5) + loch(24, 24, 3.6), 'hell', 15, 33, False, 0))
STIFTE = ''.join(f'M{x} 3.500v5M{x} 39.500v5M3.500 {x}h5M39.500 {x}h5' for x in (16, 24, 32))
d_('chip')(lambda o, f: o.l(STIFTE, tief('#6F8298', .3), 3.7).l(STIFTE, '#A9B8C9', 2.4).k(r(7.5, 7.5, 33, 33, 8.5), 'nacht', 7, 41).k(r(15.5, 15.5, 17, 17, 5), f, 15, 33, False))
def stick(o, f): return o.k(r(16, 3, 16, 16, 3), 'stahl', 3, 18).p(r(19.5, 7.5, 3, 4, .8) + r(25.5, 7.5, 3, 4, .8), DUNKEL).k(r(11.5, 15, 25, 30, 7.5), f, 14, 46)
def usbzeichen(o, sch): return o.zl('M24 38V23M24 34.500l-5-3.500v-3M24 32l5-3.500v-3', 2.2, sch).z(k(24, 39, 2.5) + k(19, 27, 2.2) + k(29, 24.5, 2.2) + 'M24 18.800l3 4.700h-6z', sch)
d_('usb')(lambda o, f: usbzeichen(stick(o, f), zeichenfarbe(f)[1]))
@d_('fenster')
def _(o, f): fen(o, 3, 6, 42, 36, f, 8, 10); return o.p(r(8, 21, 13, 16, 3), mitte(f), .85).p(r(25, 21, 15, 6.500, 2.4) + r(25, 30.5, 15, 6.5, 2.4), '#B4C2D1')
D['ordner'] = lambda o, f: _ordner(o, None, FARBORDNER.get(f, 'blau') if isinstance(FARBORDNER.get(f, 'blau'), str) else FARBORDNER[f], False)
d_('warn')(lambda o, f: ruf(o.k(rp('24,2.500,8 46.500,43,8 1.500,43,8'), f, 5, 44), f, 17, 10.5))
@d_('rakete')
def _(o, f):
    o.k('M24 45.500c-3.500-2.600-5.500-5.800-5-10.500h10c.5 4.700-1.500 7.900-5 10.500z', 'sonne', 34, 46)
    o.k('M14 20.500l-7.200 8.400c-1.300 1.600-1.700 3.200-1.500 5.200l.3 3.300c.1 1.300 1.300 1.900 2.400 1.200l7.500-4.600z', dunkler(f, .1), 20, 40).k('M34 20.500l7.200 8.400c1.300 1.600 1.700 3.200 1.500 5.200l-.3 3.300c-.1 1.300-1.300 1.900-2.400 1.200L32.500 34z', dunkler(f, .1), 20, 40)
    return o.k('M22.300 3.100a2.500 2.500 0 0 1 3.400 0C32 8.300 35.500 15.600 35.500 23.500c0 4.500-1 8.600-2.600 12-.6 1.300-1.500 1.900-2.900 1.900H18c-1.400 0-2.300-.6-2.900-1.900-1.600-3.400-2.600-7.500-2.600-12 0-7.900 3.500-15.200 9.800-20.400z', 'hell', 2, 38, licht=0).k('M22.300 3.100a2.500 2.500 0 0 1 3.400 0c2.700 2.200 4.900 4.900 6.600 7.900H15.700c1.700-3 3.900-5.700 6.600-7.900z', f, 2, 12, False).k(k(24, 19.500, 5), f, 14, 25, False, .4).p(k(24, 19.500, 2.900), '#DDF1FF')
KREUZ = r(20.3, 9, 7.4, 30, .5) + r(9, 20.3, 30, 7.4, .5) + rp('24,1.8,3 33,12.500,3 15,12.500,3') + rp('24,46.200,3 15,35.500,3 33,35.500,3') + rp('46.200,24,3 35.500,33,3 35.500,15,3') + rp('1.800,24,3 12.500,15,3 12.500,33,3')
d_('verschieben')(lambda o, f: o.k(KREUZ, f, 2, 46))
d_('stern')(lambda o, f: o.k(tr(G['stern'][0][1], 2.05, -.5, -.6), f, 2, 45))
d_('emoji')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).p(el(16.8, 19.5, 2.6, 3.6) + el(31.2, 19.5, 2.6, 3.6), '#5A3200').l('M14.500 28.500c2.200 4.500 5.300 6.500 9.500 6.500s7.300-2 9.500-6.500', '#5A3200', 3.2))
d_('blase')(lambda o, f: o.k(tr(BLASE, 1.95, .6, .2), f, 3, 45).zl('M13.500 15.500h21M13.500 23.500h13', 3.4, zeichenfarbe(f)[1], .34, zeichenfarbe(f)[0]))
def blatt_(o, f, zeichen=None): t = _blatt(o, f if f in DF else 'grau'); return o.g(zeichen, (W, t), 24, 27, .95) if zeichen else o
D['vorlage'], D['text'] = lambda o, f: blatt_(o, f), lambda o, f: blatt_(o, f, 'text')
D['schloss'] = schloss
d_('finger')(lambda o, f: o.k(r(3, 6.5, 42, 35, 8.5), f, 6, 42).zl('M4.500 32.500h39M24 33v7.500', 2.2).zl(k(24, 19.5, 7.8), 2.2).z(k(24, 19.500, 4)))
d_('wolke')(lambda o, f: o.k(WOLKE, f, 6, 41))
def scanner(o, f, licht=True): o.k(rp('4.500,18.500,3 40.500,4.500,3.4 43.500,11.500,3 9,26,2'), heller(f, .4), 4, 26).k(r(3, 21.5, 42, 21, 7.5), f, 21, 43); return o.p(r(8.5, 26.5, 31, 3.2, 1.6), '#D8FBFF').p(k(37.7, 36.3, 2), GRUENLICHT)
D['scanner'] = scanner
d_('code')(lambda o, f: o.rohr('M27.500 8.500l-7 31', 'sonne' if not warm(f) else 'stahl', 4.8).rohr('M14.500 13.500L5 24l9.500 10.500M33.500 13.500L43 24l-9.500 10.500', ('#B4C2D1', '#6A7F97') if f in ('schiefer', 'nacht', 'tief') else f, 6, 10, 38))
d_('puzzle')(lambda o, f: o.k('M12.500 12h6c-.3-.8-.5-1.600-.5-2.500a6 6 0 0 1 12 0c0 .9-.2 1.700-.5 2.500h6c3 0 5 2 5 5v6.500c-.8-.3-1.600-.5-2.500-.5a6 6 0 0 0 0 12c.9 0 1.700-.2 2.500-.5V39.500c0 3-2 5-5 5h-6c.3-.8.5-1.600.5-2.500a6 6 0 0 0-12 0c0 .9.2 1.700.5 2.500h-6c-3 0-5-2-5-5V17c0-3 2-5 5-5z', f, 3, 45))
d_('sicherung')(lambda o, f: o.rohr('M10 15a17.500 17.500 0 1 1-3.200 13', f, 5.6).k(rp('4,5.500,2 18.500,19,2 4.500,20.500,3'), f, 5, 21).rohr('M25 15.500V25l6.500 4.500', 'stahl', 4.2, 14, 31))
d_('info')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).g('info', f, 24, 24, 1.12))
d_('frage')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).g('frage', f, 24, 23.6, 1.12))
@d_('container')
def _(o, f):
    for x, y, g in ((13.5, 4, heller(f, .3)), (3, 24.5, f), (25, 24.5, dunkler(f, .15))): o.k(r(x, y, 20, 18.5, 5), g, y, y+19).l(''.join(f'M{x+5+5*i} {y+5.5}v7.5' for i in range(3)), W, 2.3, .85)
    return o
@d_('server')
def _(o, f):
    for y, g in ((4, f), (25, dunkler(f, .15))): o.k(r(3.5, y, 41, 19, 7), g, y, y+19).p(k(12.500, y+9.5, 2.3), GRUENLICHT).p(k(19.500, y+9.5, 2.3), '#FFE08A').zl(f'M27 {y+9.5}h10', 2.8, DUNKEL, .3)
    return o
d_('wlan')(lambda o, f: o.rohr('M5 19.500a27 27 0 0 1 38 0M12.300 27.500a16.800 16.800 0 0 1 23.400 0', f, 5.4, 9, 32).k(k(24, 37, 5.2), f))
d_('hut')(lambda o, f: o.k('M10.500 20v14.500c0 3 6 6.500 13.500 6.500s13.500-3.500 13.500-6.500V20z', dunkler(f), 20, 41).k(rp('24,5.500,4 46.500,17.500,3.500 24,30,4 1.500,17.500,3.500'), f, 5, 30).rohr('M24 17.500l17.500 4V33', 'sonne', 2.4, 16, 36).k(k(41.5, 35, 3.4), 'sonne'))
d_('formel')(lambda o, f: o.k(rp('8.500,4.500,3 39.500,4.500,3 39.500,13.500,3 22,13.500,1 31,24,3 22,34.500,1 39.500,34.500,3 39.500,43.500,3 8.500,43.500,3 8.500,36.500,2 19,24,2 8.500,11.500,2'), f, 4, 44))
KOLBEN = 'M18 5v12.500L6.800 37c-2.200 3.900 0 7.500 4.500 7.500h25.400c4.500 0 6.700-3.600 4.500-7.500L30 17.500V5z'
def kolben(o, f): return o.k(KOLBEN, 'glas', 4, 45).k('M14.500 27.500h19l5.700 10.300c1.300 2.500 0 4.700-2.700 4.700h-25c-2.700 0-4-2.200-2.700-4.700z', f, 27, 43, False, .4).p(k(20, 35, 2) + k(27.5, 32, 1.5) + k(29.5, 37.5, 2.200), W, .9).k(r(14.5, 2.5, 19, 5.500, 2.7), 'stahl', 2, 8)
D['kolben'] = kolben
PFEIL = 'M19.500 3.500h9c1.700 0 2.700 1 2.700 2.700V17.500h5.600c2.600 0 3.800 2.900 2 4.800L26.600 35c-1.500 1.500-3.700 1.500-5.200 0L9.200 22.300c-1.800-1.900-.6-4.800 2-4.800h5.600V6.200c0-1.700 1-2.700 2.700-2.700z'
d_('ab')(lambda o, f: o.rohr('M5 32v5a7 7 0 0 0 7 7h24a7 7 0 0 0 7-7v-5', 'stahl', 4.6, 30, 45).k(PFEIL, f, 3, 36))
d_('karte')(lambda o, f: o.k(rp('3,12,3.5 17,6.500,1 31,11.500,1 45,6,3.5 45,37,3.5 31,42.500,1 17,37.500,1 3,43,3.5'), f, 6, 43).p('M17 6.500l14 5v31l-14-5z', W, .28).l('M8 34c4-7 9-3 12-8', W, 2.4, .85).k('M33 3.500a9 9 0 0 1 9 9c0 5.700-5 9.600-7.200 13.200a2.100 2.100 0 0 1-3.600 0C29 22.100 24 18.200 24 12.500a9 9 0 0 1 9-9z', 'koralle' if f not in ('rot', 'koralle') else 'azur', 3, 27).p(k(33, 12.500, 3.4), W))
d_('tabelle')(lambda o, f: o.k(r(3, 5, 42, 38, 8.5), 'hell', 4, 44, licht=0).k('M11.500 5h25c5.200 0 8.500 3.300 8.500 8.500V16H3v-2.500C3 8.300 6.300 5 11.500 5z', f, 5, 16, False).p('M3.500 16H16v26.500h-4.500c-5 0-8-3-8-8z', mitte(f), .2).l('M16 16v26.500M30.500 16v26.500M4 25h40M4 34h40', '#9DB0C4', 1.7))
d_('folie')(lambda o, f: o.rohr('M24 33v5M14.500 44.500L24 36l9.500 8.500', 'stahl', 3.8, 32, 45).k(r(3, 4, 42, 30, 8), f, 4, 34).z(r(12, 19, 5.5, 8.5, 1.8) + r(21.2, 10.500, 5.5, 17, 1.8) + r(30.5, 15, 5.5, 12.500, 1.8)))
d_('mikro')(lambda o, f: o.rohr('M10 22.500v1.500a14 14 0 0 0 28 0v-1.500M24 38.500v5M16 44h16', 'stahl', 4, 22, 46).k(r(15, 2.5, 18, 29.5, 9), f, 2, 32).zl('M20 13.500h8M20 19.500h8', 2.4))
d_('radio')(lambda o, f: o.rohr('M14 14L35 4', 'stahl', 3.4, 3, 15).k(r(2.5, 12.5, 43, 30, 8.5), f, 12, 43).k(k(16, 27.5, 8.8), 'nacht', 18, 37, False).p(k(16, 27.5, 3.6), '#E9F1F8').zl('M30 21h10M30 27h10', 2.6).k(k(35, 35, 3.6), 'sonne' if f != 'gelb' else 'koralle', 31, 39, False, .5))
d_('fernbed')(lambda o, f: o.k(r(14, 2.5, 20, 43, 8.5), f, 2, 46).k(k(24, 13, 6), 'hell', 7, 19, False, 0).p(k(24, 13, 2.2), mitte(f)).z(''.join(k(x, y, 1.9) for y in (24.5, 31, 37.5) for x in (20, 28))))
KABEL_ = 'M24 14v-4.500a5.500 5.500 0 0 1 5.500-5.500H40'
d_('ssd')(lambda o, f: o.rohr(KABEL_, 'stahl', 4, 2, 15).k(r(4, 13, 40, 31, 10), f, 12, 45).zl('M12 24h13M12 31.500h8', 2.8).p(k(35.5, 35.5, 2.3), GRUENLICHT))
def teller(o, x, y, q): return o.k(k(x, y, q), 'hell', y-q, y+q, False, 0).l(k(x, y, q*.62), '#B4C2D1', 1.6).p(k(x, y, q*.26), DUNKEL)
d_('hdd')(lambda o, f: teller(o.rohr(KABEL_, 'stahl', 4, 2, 15).k(r(5, 12, 38, 33, 8.5), f, 12, 45), 22.500, 28, 11).rohr('M37 39L27 30.500', 'stahl', 3, 28, 41).p(k(37.500, 18.300, 1.9), GRUENLICHT))
d_('sdkarte')(lambda o, f: o.k('M15 3h13.500c2 0 3.500.6 5 2l5 5c1.500 1.500 2 3 2 5v22.500c0 4.700-2.800 7.500-7.500 7.500H15c-4.700 0-7.500-2.800-7.500-7.500v-27C7.500 5.800 10.300 3 15 3z', f, 2, 46).p(''.join(r(x, 7, 3.4, 8, 1.3) for x in (13.300, 19, 24.700, 30.4)), '#FFD77A').k(r(13, 22, 22, 17, 4), 'hell', 22, 39, False, 0).l('M17.500 28h13M17.500 33.500h8', mitte(f), 2.4))
d_('haken')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).g('haken', f, 24, 24, 1.12))
ACHTECK = rp('16,3,3.500 32,3,3.500 45,16,3.500 45,32,3.500 32,45,3.500 16,45,3.500 3,32,3.500 3,16,3.500')
d_('kreuz')(lambda o, f: o.k(ACHTECK, f, 3, 45).g('kreuz', f, 24, 24, 1.05))
d_('haus')(lambda o, f: o.k(r(8.5, 17, 31, 27.5, 6.5), 'hell', 16, 45, licht=0).k('M20.500 44.500V34c0-1.900 1.100-3 3-3h1c1.900 0 3 1.100 3 3v10.500z', f, 30, 45, False, .3).k('M21 4.300a4.500 4.500 0 0 1 6 0l16.700 14.800c2.500 2.300 1 6-2.300 6H6.600c-3.300 0-4.800-3.700-2.300-6z', f, 3, 26))
def tonne(o, f): return o.k('M9.500 15h29l-2.300 23.500c-.4 3.800-2.700 6-6.500 6H18.300c-3.800 0-6.100-2.200-6.500-6z', f, 14, 45).zl('M18.500 22.500l1 14.500M24 22.500V37M29.500 22.500l-1 14.500', 2.8)
d_('eimer')(lambda o, f: tonne(o, f).rohr('M18.500 8.500V7a3.500 3.500 0 0 1 3.500-3.500h4A3.500 3.500 0 0 1 29.500 7v1.500', f, 3, 3, 9).k(r(4.5, 8, 39, 8, 4), f, 8, 16))
d_('eimervoll')(lambda o, f: tonne(o.k(rp('12,17,1 15,3.500,3 26,6.500,3 24,18,1'), 'hell', 3, 18).k(rp('22,17,1 26.500,6,3 37,9.500,3 34,18,1'), 'sonne', 5, 18), f).k(r(5, 13, 38, 6.5, 3.2), f, 13, 20))
d_('projekt')(lambda o, f: o.k(r(3, 5, 42, 38, 9), f, 4, 44).z(r(9, 11.5, 8.4, 25, 2.8) + r(19.8, 11.5, 8.4, 15, 2.8) + r(30.6, 11.5, 8.4, 20, 2.8)))
def uhrmarke(o, f='orange'): return o.k(k(24, 24, 21), f, 3, 45).k(k(24, 24, 14.5), 'hell', 9, 39, False, 0).l('M24 14.500V24l6.500 4.500', DUNKEL, 4.2)
d_('zuletzt')(lambda o, f: bei(blatt_(o, f, None).z(DZ['text'], '#0B2F66', .3), 23, 22.5, .5, lambda o: uhrmarke(o, 'orange' if not warm(f) else 'azur')))
# Dolphin, „Heute geändert“ und „Gestern geändert“: Dateien, darum Blatt mit Stift und Blatt mit Pfeil zurück, kein Kalender
d_('geaendert')(lambda o, f: bei(blatt_(o, f, None).z(DZ['text'], '#0B2F66', .3), 21, 19.500, .58, lambda o: D['bleistift'](o, 'orange')))
d_('geaendert-gestern')(lambda o, f: bei(blatt_(o, f, None).z(DZ['text'], '#0B2F66', .3), 22, 21.5, .53, lambda o: o.k(k(24, 24, 21.5), 'violett', 3, 46).zl('M34.500 24H14.500M23 14.500L13.500 24l9.500 9.500', 5.4)))
d_('fensterverhalten')(lambda o, f: fen(o, 3, 5, 38, 31, f).k(ZEIGER, 'nacht', 17, 41))
d_('fensterwechsel')(lambda o, f: fen(fen(o, 3, 4, 30, 25, heller(f, .35)), 14, 17, 31, 26, f))
d_('fensterregeln')(lambda o, f: fen(o, 3, 5, 42, 38, f, 8, 10).l('M9.500 22.500l2.700 2.700 4.800-5.200M9.500 34l2.700 2.700 4.800-5.200', mitte(f), 3).l('M23 23h15M23 34.500h15', STEIN, 3))
d_('sitzung')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).g('strom', f, 24, 24.2, 1.2))
d_('startschutz')(lambda o, f: o.k(SCHILD, f, 3, 45).g('strom', f, 24, 24, 1.02))
def lock(o, f='sonne', x=23, y=20.5, m=.56): return bei(o, x, y, m, lambda o: schloss(o, f))
d_('laufwerkschloss')(lambda o, f: lock(platte(o, f)))
def ram(o, f): o.k(''.join(r(7+6*i, 30, 4, 8, 1.2) for i in range(6)), 'sonne', 29, 39).k(r(2.5, 11.5, 43, 22, 5.5), f, 11, 34); return o.k(''.join(r(x, 16.500, 7, 11.5, 2.2) for x in (7.500, 17, 26.500, 35.500 - 1)), 'tief', 16, 28, False, .25)
d_('auslagerung')(lambda o, f: lock(ram(o, f)))
d_('begrenzt')(lambda o, f: lock(fen(o, 3, 5, 38, 32, f), 'gruen'))
MOND = 'M20.500 5.500c1.500-.6 2.800.9 2.200 2.400A15.500 15.500 0 0 0 40.100 25.300c1.500-.6 3 .7 2.400 2.200A20 20 0 1 1 20.500 5.500z'
def funken(o, x, y, s, f='sonne'): return o.k(rp(' '.join(f'{x+q*s*math.sin(i*math.pi/4):.2f},{y-q*s*math.cos(i*math.pi/4):.2f},{s*.16:.2f}' for i in range(8) for q in ((1, .42)[i % 2],))), f, y-s, y+s)
d_('nachtlicht')(lambda o, f: o.k(k(24, 24, 20.5), f, 3, 45).k(tr(MOND, .62, 9.5, 9.5), 'sonne', 12, 37, False, .5).p(k(33, 14.5, 1.7) + k(37, 21, 1.3), W))
def luefter(o, x, y, q, f='tief'): return o.k(k(x, y, q), f, y-q, y+q, False, .3).p(''.join(dreh(tr('M12 11c-3-3-3.500-8 0-10 3.500 1.500 4 6.500 0 10z', q/12.5, x-12*q/12.5, y-12*q/12.5), w, x, y) for w in range(0, 360, 60)), '#DCE8F4', .92).p(k(x, y, q*.24), '#8AA0B5')
d_('grafik')(lambda o, f: luefter(o.rohr('M4 7v35', 'stahl', 3.4).k(r(13, 32, 20, 7.5, 2), 'sonne', 31, 40).k(r(5, 11, 41, 24, 6.5), f, 10, 36), 18.5, 23, 8.8).zl('M32.500 19h7.500M32.500 26.500h7.500', 2.8))
d_('kabel')(lambda o, f: o.k(r(3.5, 3.5, 41, 41, 10), f, 3, 45).k('M12.500 34.500V21.500c0-1.300.7-2 2-2H17v-2.500c0-1.300.7-2 2-2h1.500V13c0-1.300.7-2 2-2h3c1.300 0 2 .7 2 2v2H29c1.300 0 2 .7 2 2v2.500h2.500c1.300 0 2 .7 2 2v13c0 1.300-.7 2-2 2h-19c-1.300 0-2-.7-2-2z', 'tief', 11, 37, False, .2).l('M17.500 31v-4.500M21.800 31v-4.500M26.200 31v-4.500M30.500 31v-4.500', '#FFD77A', 2.2))
@d_('mobil')
def _(o, f):
    for i, h in enumerate((11, 20, 30, 40)): o.k(r(3.5+10.7*i, 44-h, 8.8, h, 3.6), f, 3, 45)
    return o
# Gesichter: gelber Kopf, Augen und Mund je nach Stimmung
_A, _MD = el(16.8, 19.5, 2.6, 3.6) + el(31.2, 19.5, 2.6, 3.6), dict(froh='M14.500 28.500c2.200 4.500 5.300 6.500 9.500 6.500s7.300-2 9.500-6.500', neutral='M16.500 32h15', traurig='M15.500 34.500c2-3.700 4.800-5.300 8.500-5.300s6.500 1.600 8.500 5.300', klein='M19 31.500c1.500 1.300 3 1.900 5 1.900s3.500-.6 5-1.900')
def gesicht(art):
    o, br, st, w = B(), '#5A3200', 3.2, art; o.k(k(24, 24, 20.5), 'rot' if w == 'boese' else 'gelb', 3, 45); br = W if w == 'boese' else br
    zu = lambda y=20: o.l(f'M13.500 {y}c1.700-2.300 4.900-2.300 6.600 0M27.900 {y}c1.700-2.300 4.900-2.300 6.600 0', br, 2.8)
    if w in ('lachend', 'grinsen'): o.p(_A, br).p('M13.500 27h21c1 0 1.700.8 1.500 1.800C35 34.500 30.500 38 24 38s-11-3.500-12-9.200c-.2-1 .5-1.800 1.500-1.800z', br).p('M15.500 28.500h17c-.4 1.800-1.200 2.800-2.700 2.800H18.200c-1.500 0-2.300-1-2.700-2.800z', W)
    elif w == 'zwinkern': o.p(el(16.8, 19.5, 2.6, 3.6), br).l('M27.900 20.500c1.700-2.300 4.900-2.300 6.600 0', br, 2.8).l(_MD['froh'], br, st)
    elif w == 'erstaunt': o.p(_A, br).p(el(24, 32.5, 4, 5), br)
    elif w == 'cool': o.p('M9 16.500c0-.8.6-1.300 1.400-1.300h27.200c.8 0 1.400.5 1.400 1.300 0 5.500-2.700 8.700-7 8.700-3.900 0-6.200-2.300-6.800-6.200h-2.400c-.6 3.900-2.900 6.200-6.800 6.200-4.300 0-7-3.200-7-8.700z', '#26323F').l(_MD['klein'], br, st)
    elif w == 'brille': o.p(_A, br).l(k(16.8, 19.5, 6) + k(31.2, 19.5, 6) + 'M22.800 18.500c.8-.6 1.600-.6 2.400 0', '#26323F', 2).l(_MD['klein'], br, st)
    elif w == 'boese': o.p(el(16.8, 21.5, 2.4, 3) + el(31.2, 21.5, 2.4, 3), br).l('M12 14l7.500 3.500M36 14l-7.500 3.500', br, 3).l(_MD['traurig'], br, st)
    elif w == 'muede': zu(); o.l(_MD['neutral'], br, st)
    elif w == 'weinend': o.p(_A, br).l(_MD['traurig'], br, st).k('M34.500 26c1.800 2.600 2.700 4.300 2.700 5.700a2.700 2.700 0 0 1-5.400 0c0-1.400.9-3.100 2.700-5.700z', 'azur', 26, 35, False)
    elif w == 'kuss': o.p(_A, br).p(el(24, 32, 2.6, 2.9), '#D8436B')
    elif w == 'verliebt': o.t(''.join(f'<path d="{tr("M12 20.500C5 15.500 3 12 3 8.700 3 5.500 5.300 3.500 7.800 3.500c1.800 0 3.300.9 4.200 2.500.9-1.600 2.400-2.500 4.200-2.500C18.700 3.500 21 5.500 21 8.700c0 3.300-2 6.800-9 11.800z", .5, x, 13.5)}" fill="#DE3A5C"/>' for x in (10.8, 25.2))).l(_MD['froh'], br, st)
    elif w == 'engel': zu(); o.l(_MD['froh'], br, st).l(el(24, 5.5, 10, 2.8), '#8A5A00', 3).l(el(24, 5.5, 10, 2.8), '#FFE9A8', 1.6)
    elif w == 'zunge': o.p(_A, br).p('M20.500 30.500h8.500v4.500a4.250 4.250 0 0 1-8.500 0z', '#DE4A63').l('M15.500 30h17', br, st)
    else: o.p(_A, br).l(_MD[w], br, st)
    return o.svg()
DING = dict(_St.DING)
def ding(name, f): o = B(); D[DING.get(name, name)](o, f); return o.svg()
