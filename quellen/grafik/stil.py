# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Zeichenstil „sachlich modern“: ruhige Formen, eine kräftige Farbe je Ordnerart, weisses Zeichen. Alles selbst entworfen.
# SPDX-License-Identifier: GPL-3.0-or-later   (wird von symbole.py und entwurf.py eingebunden)
import math, re
def misch(a, b, t): return '#' + ''.join(f'{round(int(a[i:i+2],16)*(1-t)+int(b[i:i+2],16)*t):02X}' for i in (1,3,5))
def lg(i, a, b, x1=0, y1=0, x2=1, y2=1): return f'<linearGradient id="{i}" gradientUnits="userSpaceOnUse" x1="{x1*48}" y1="{y1*48}" x2="{x2*48}" y2="{y2*48}"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'
def svg(d, b): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48"><defs>{d}</defs>{b}</svg>\n'
F = dict(blau=('#3FA0EE','#1A62BD'), azur=('#45BDEB','#1878C2'), marine=('#5686D6','#254A98'), tuerkis=('#36BFB4','#0E7C86'), gruen=('#4CC38A','#12805F'), lime=('#9CCB4A','#558B22'), gelb=('#FFD263','#F0A92B'), orange=('#F9A14A','#DB5F1C'),
 rot=('#F0736A','#C0322F'), pink=('#E777AC','#AE3A7C'), lila=('#A680EC','#6638BD'), violett=('#7F8CEB','#4048B0'), grau=('#A3B3C6','#64778F'), schiefer=('#5F7490','#2B3B52'), braun=('#CC9C70','#8C5D36'), musik=('#F2895A','#B34A86'), tisch=('#3FC6D3','#1F6CBB'))
W = '#FFFFFF'
def l(d, f=W, b=2.6, extra=''): return f'<path d="{d}" fill="none" stroke="{f}" stroke-width="{b}" stroke-linecap="round" stroke-linejoin="round"{extra}/>'
def _p(d, f=W, o=1, r=''): return f'<path d="{d}" fill="{f}"' + (f' fill-opacity="{o}"' if o != 1 else '') + r + '/>'
def _r(x, y, b, h, rx=1.5, f=W, o=1): return f'<rect x="{x}" y="{y}" width="{b}" height="{h}" rx="{rx}" fill="{f}"' + (f' fill-opacity="{o}"' if o != 1 else '') + '/>'
def _c(x, y, rr, f=W, o=1): return f'<circle cx="{x}" cy="{y}" r="{rr}" fill="{f}"' + (f' fill-opacity="{o}"' if o != 1 else '') + '/>'
def ring(x, y, rr, f=W, b=2.6): return f'<circle cx="{x}" cy="{y}" r="{rr}" fill="none" stroke="{f}" stroke-width="{b}"/>'
def zahn(x, y, ra, ri, loch, f, n=8):
    q = []
    for i in range(n):
        a = 2 * math.pi * i / n
        for w, rr in ((-.27, ri), (-.17, ra), (.17, ra), (.27, ri)): q.append(f'{x+rr*math.cos(a+w):.2f} {y+rr*math.sin(a+w):.2f}')
    return f'<path d="M{"L".join(q)}zM{x-loch} {y}a{loch} {loch} 0 1 0 {2*loch} 0a{loch} {loch} 0 1 0 {-2*loch} 0z" fill="{f}" stroke="{f}" stroke-width="1.6" stroke-linejoin="round" fill-rule="evenodd"/>'

# ---------- Glanzlinie: Massgebend ist das Ordner-Symbol. Jede farbige Fläche bekommt an der Oberkante dieselbe feine, helle Linie ----------
GEFUELLT = ('url(#a)', 'url(#b)', 'url(#c)', 'url(#v)'); GLANZ = '<path d="%s" fill="none" stroke="#FFFFFF" stroke-width=".9" stroke-linecap="round" stroke-linejoin="round" stroke-opacity=".45"/>'
def _bogen(x0, y0, rx, ry, w, gross, s, x1, y1):
    if not rx or not ry: return [(x1, y1)]
    f = math.radians(w); co, si = math.cos(f), math.sin(f); dx, dy = (x0-x1)/2, (y0-y1)/2; a, b = co*dx+si*dy, -si*dx+co*dy
    k = a*a/rx/rx + b*b/ry/ry
    if k > 1: rx *= math.sqrt(k); ry *= math.sqrt(k)
    q = rx*rx*b*b + ry*ry*a*a; m = math.sqrt(max(0, (rx*rx*ry*ry - q)/q)) if q else 0
    if gross == s: m = -m
    cx, cy = m*rx*b/ry, -m*ry*a/rx; mx, my = co*cx-si*cy+(x0+x1)/2, si*cx+co*cy+(y0+y1)/2
    t0, t1 = math.atan2((b-cy)/ry, (a-cx)/rx), math.atan2((-b-cy)/ry, (-a-cx)/rx); d = t1 - t0
    if s and d < 0: d += 2*math.pi
    if not s and d > 0: d -= 2*math.pi
    n = max(2, int(abs(d)*max(rx, ry)/.5)+1)
    return [(mx+co*rx*math.cos(t0+d*i/n)-si*ry*math.sin(t0+d*i/n), my+si*rx*math.cos(t0+d*i/n)+co*ry*math.sin(t0+d*i/n)) for i in range(1, n)] + [(x1, y1)]
def flach(d):
    """Pfad in Punktlisten zerlegen"""
    z = re.findall(r'[A-Za-z]|-?(?:\d*\.\d+|\d+\.?)(?:e-?\d+)?', d); i = 0; x = y = sx = sy = 0; alle = []; q = []; bef = ''; lc = None
    def n():
        nonlocal i; i += 1; return float(z[i-1])
    while i < len(z):
        if z[i].isalpha(): bef = z[i]; i += 1
        g = bef.upper(); rel = bef.islower(); ox, oy = (x, y) if rel else (0, 0)
        if g == 'Z': x, y = sx, sy; alle.append(q); q = [(x, y)]; continue
        if g == 'M':
            x, y = ox+n(), oy+n(); sx, sy = x, y
            if len(q) > 1: alle.append(q)
            q = [(x, y)]; bef = 'l' if rel else 'L'; continue
        if g == 'L': x, y = ox+n(), oy+n(); q.append((x, y))
        elif g == 'H': x = ox+n(); q.append((x, y))
        elif g == 'V': y = oy+n(); q.append((x, y))
        elif g in 'CS':
            if g == 'C': a = (ox+n(), oy+n())
            else: a = (2*x-lc[0], 2*y-lc[1]) if lc else (x, y)
            b = (ox+n(), oy+n()); e = (ox+n(), oy+n())
            for j in range(1, 17): u = j/16; v = 1-u; q.append(tuple(v**3*(x, y)[k]+3*v*v*u*a[k]+3*v*u*u*b[k]+u**3*e[k] for k in (0, 1)))
            x, y = e; lc = b; continue
        elif g == 'A':
            a = [n() for _ in range(5)]; e = (ox+n(), oy+n()); q += _bogen(x, y, abs(a[0]), abs(a[1]), a[2], bool(a[3]), bool(a[4]), *e); x, y = e
        else: raise ValueError(bef)
        lc = None
    if len(q) > 2: alle.append(q)
    return [[a for a, b in zip(q, q[1:]+[None]) if a != b] for q in alle if len(q) > 2]
def glanz(d, mind=6, tief=.5):
    """helle Linie knapp innerhalb aller Kanten, die nach oben zeigen"""
    aus = ''; aussen = []
    for q in flach(d):
        q = [a for a, b in zip(q, q[1:]+q[:1]) if math.dist(a, b) > .02]
        if len(q) < 3: continue
        xs, ys = [a for a, _ in q], [b for _, b in q]; kasten = min(xs), min(ys), max(xs), max(ys)
        if any(k[0] <= kasten[0] and k[1] <= kasten[1] and k[2] >= kasten[2] and k[3] >= kasten[3] for k in aussen): continue
        aussen.append(kasten)
        if sum(a[0]*b[1]-b[0]*a[1] for a, b in zip(q, q[1:]+q[:1])) < 0: q = q[::-1]   # im Uhrzeigersinn: Oberkanten laufen nach rechts
        m = len(q); ob = []
        for j in range(m):
            a, b = q[j], q[(j+1)%m]; L = math.dist(a, b); ob.append((b[0]-a[0])/L > .72)
        if all(ob) or not any(ob): continue
        s = next(j for j in range(m) if ob[j] and not ob[j-1]); j = 0
        while j < m:
            if not ob[(s+j)%m]: j += 1; continue
            e = j
            while e < m and ob[(s+e)%m]: e += 1
            pk = [q[(s+k)%m] for k in range(j, e+1)]; le = sum(math.dist(a, b) for a, b in zip(pk, pk[1:]))
            if le >= mind:
                w = []
                for k, (px, py) in enumerate(pk):
                    a, b = pk[max(0, k-1)], pk[min(len(pk)-1, k+1)]; L = math.dist(a, b) or 1; w.append((px-(b[1]-a[1])/L*tief, py+(b[0]-a[0])/L*tief))
                # an beiden Enden etwas kürzer, damit die runden Enden in der Fläche bleiben
                def kurz(v, u):
                    while len(v) > 2 and math.dist(v[0], v[1]) <= u: u -= math.dist(v[0], v[1]); v = v[1:]
                    L = math.dist(v[0], v[1]); u = min(u, L*.4); return [(v[0][0]+(v[1][0]-v[0][0])*u/L, v[0][1]+(v[1][1]-v[0][1])*u/L)] + v[1:]
                w = kurz(kurz(w, .8)[::-1], .8)[::-1]; k = [w[0]]
                for v in w[1:-1]:
                    if math.dist(v, k[-1]) > .9: k.append(v)
                aus += 'M' + 'L'.join(f'{a:.2f} {b:.2f}' for a, b in k + [w[-1]])
            j = e
    return GLANZ % aus if aus else ''
def p(d, f=W, o=1, r=''): return _p(d, f, o, r) + (glanz(d) if f in GEFUELLT and o == 1 else '')
def r(x, y, b, h, rx=1.5, f=W, o=1):
    gross = f in GEFUELLT and o == 1 and b >= 11 and h >= 5
    if min(b, h) >= 14 and rx <= 5: rx = min(rx, 2.5)   # Ecken wie beim Ordner
    return _r(x, y, b, h, rx, f, o) + (GLANZ % f'M{x+max(rx,.8):g} {y+.5:g}h{b-2*max(rx,.8):g}' if gross else '')
def c(x, y, rr, f=W, o=1):
    s, k = (rr-.5)*math.sin(math.radians(44)), (rr-.5)*math.cos(math.radians(44))
    return _c(x, y, rr, f, o) + (GLANZ % f'M{x-s:.2f} {y-k:.2f}A{rr-.5:g} {rr-.5:g} 0 0 1 {x+s:.2f} {y-k:.2f}' if f in GEFUELLT and o == 1 and rr >= 5 else '')

# ---------- Ordner: Rückwand mit Reiter, glatte Front, Zeichen mittig ----------
ORDNERFARBE = {'suissetux': 'gelb', 'suissetux-blau': 'blau'}
def ordner(farbe='gelb', zeichen='', offen=False):
    h, d = F[farbe]; hinten = misch(d, '#101828', .06 if farbe == 'gelb' else .2)
    df = lg('v', h, d, .1, .3, .9, .95) + lg('b', misch(hinten, h, .15), hinten, 0, .1, 0, .6)
    s = _p('M3 10.500A2.500 2.500 0 0 1 5.500 8h11.200c.8 0 1.500.3 2 .9l3 3.300c.5.500 1.200.8 1.900.8h18.900A2.500 2.500 0 0 1 45 15.500V19.2H3z', 'url(#b)')
    if offen:
        s += r(6, 15.5, 36, 14, 1.2, '#F7F9FC') + _p('M9 21h35.700a2 2 0 0 1 2 2.500l-3.600 14.600A2.500 2.500 0 0 1 40.700 40H5.500A2.500 2.500 0 0 1 3 37.500l3.600-14.600A2.500 2.500 0 0 1 9 21z', 'url(#v)')
    else:
        s += _p('M3 19.200A2.200 2.200 0 0 1 5.200 17h37.600a2.200 2.200 0 0 1 2.200 2.200v18.300a2.500 2.500 0 0 1-2.500 2.500h-37A2.500 2.500 0 0 1 3 37.500z', 'url(#v)') + l('M5 17.500h38', W, .9, ' stroke-opacity=".45"')
    return svg(df, s + zeichen)
# Zeichen auf der Ordnerfront: Mitte (24, 28.5)
OZ = dict(
 text=r(14,22,20,2.6,1.3)+r(14,27.2,20,2.6,1.3)+r(14,32.4,12.5,2.6,1.3), ab=l('M24 20.800v11M19 27.300l5 5 5-5')+l('M16.500 36.300h15'),
 note=l('M20.600 33.300V22.800l10-2.200v10.500')+c(18.1,33.6,2.9)+c(28.1,31.4,2.9), bild=p('M12.500 37l8.300-10.300a1.500 1.500 0 0 1 2.300 0l4.300 5.300 2-2.300a1.500 1.500 0 0 1 2.300 0L37 37z')+c(32.2,23.6,2.5),
 film=p('M19.500 22.300v12.800a1.500 1.500 0 0 0 2.300 1.300l10.300-6.400a1.500 1.500 0 0 0 0-2.600l-10.300-6.400a1.500 1.500 0 0 0-2.300 1.300z'), monitor=l('M15 22h18v10.500H15zM20.500 36.500h7M24 33v3', W, 2.4),
 haus=p('M24 20.300l10 8.400h-2.700V36h-5v-5h-4.600v5h-5v-7.300H14z',W,1,f' stroke="{W}" stroke-width="1" stroke-linejoin="round"'), spiel=p('M18.500 23h11c3 0 4.600 2 5.200 5l.9 4.700c.5 2.600-2.700 4-4.400 1.900L29 32h-10l-2.200 2.600c-1.700 2.100-4.900.7-4.400-1.900l.9-4.700c.6-3 2.200-5 5.200-5z'),
 netz=ring(24,28.700,7.700,W,2.2)+l('M16.500 28.700h15M24 21c-4.500 4.500-4.500 11 0 15.400M24 21c4.500 4.500 4.500 11 0 15.400',W,1.8), personen=c(20.5,24.2,3.3)+p('M13.500 35.500c0-4 3-6.300 7-6.300s7 2.300 7 6.300z')+c(29.7,25,2.6,W,.75)+p('M29.300 35.500h5.700c0-3.500-2.300-5.700-5.800-5.600 1 1.500 1.100 3.500.1 5.600z',W,.75),
 vorlage=p('M18 20.500h8l5 5V36a1 1 0 0 1-1 1H18a1 1 0 0 1-1-1V21.500a1 1 0 0 1 1-1z',W,.45)+l('M18 20.500h8l5 5V36a1 1 0 0 1-1 1H18a1 1 0 0 1-1-1V21.500a1 1 0 0 1 1-1z',W,1.8), stern=p('M24 20l2.700 5.500 6 .9-4.400 4.200 1 6L24 33.800l-5.300 2.800 1-6-4.400-4.200 6-.9z'),
 wolke=p('M18.500 35.500a4.900 4.900 0 0 1-.6-9.700 6.600 6.600 0 0 1 12.700 1.300 4.300 4.300 0 0 1-.5 8.400z'), uhr=ring(24,28.700,7.600,W,2.3)+l('M24 24.500v4.500l3 1.900',W,2.2), schloss=r(17,27,14,10,1.8)+l('M20 27v-2.500a4 4 0 0 1 8 0V27',W,2.3), code=l('M20 23.500l-5.500 5.200 5.500 5.200M28 23.500l5.500 5.200-5.500 5.200',W,2.5),
 mail=r(14.5,22,19,13.5,1.8)+l('M15.500 23.800l8.500 6 8.500-6','#1878C2',1.7), paket=p('M24 20.500l8 4-8 4-8-4z')+p('M15.500 26l7.700 3.800V37.500l-7.700-3.800zM32.500 26l-7.700 3.800V37.500l7.700-3.800z',W,.8), daten=p('M16.500 23.500c0-3.600 15-3.600 15 0s-15 3.600-15 0z')+p('M16.500 26.300c2 2.800 13 2.800 15 0v3.300c0 3.600-15 3.600-15 0zM16.500 32.300c2 2.800 13 2.800 15 0v2c0 3.600-15 3.600-15 0z',W,.85))

# ---------- Dokument: weisses Blatt, Zeichen in der Farbe des Typs, ruhiger Fuss mit der Endung ----------
def seite(zeichen, farbe, text, schrift, klein=False):
    h, d = F[farbe]; fuss = {'gelb':'#C98613'}.get(farbe, d); t = '#D08A12' if farbe == 'gelb' else misch(h, d, .6)
    df = lg('s', '#FFFFFF', '#F1F4F8', .3, .1, .7, .9) + lg('f', misch(fuss, h, .3), fuss, .2, .7, .8, .95) + lg('z', misch(t, h, .35), t, .3, .25, .7, .65)
    s = p('M9 6A2.500 2.500 0 0 1 11.500 3.500H29.500L39 13v29a2.500 2.500 0 0 1-2.500 2.500h-25A2.500 2.500 0 0 1 9 42z', 'url(#s)')
    g = DZ[zeichen].replace('@', 'url(#z)')
    if text: s += p('M9 32.500h30V42a2.500 2.500 0 0 1-2.500 2.500h-25A2.500 2.500 0 0 1 9 42z', 'url(#f)') + schrift(text, 24, 38.500, 5.6, 25) + g
    elif klein: s += f'<g transform="translate(-9.600 -5.300) scale(1.4)">{g}</g>'
    else: s += f'<g transform="translate(-3.600 1.500) scale(1.150)">{g}</g>'
    s += p('M29.500 3.500L39 13h-7.500a2 2 0 0 1-2-2z', '#D3DCE7') + p('M9.400 6a2.100 2.100 0 0 1 2.100-2.100h17.800l9.300 9.300V42a2.100 2.100 0 0 1-2.100 2.100h-25A2.100 2.100 0 0 1 9.400 42z', 'none', 1, ' stroke="#8A99AD" stroke-width=".8" stroke-opacity=".75"')
    return svg(df, s)
def dl(d, b=2): return l(d, '@', b)
# Mitte (24, 22), etwa 16 breit
DZ = dict(text=dl('M15 15.500h11M15 20h18M15 24.500h18M15 29h10',1.9), tabelle=p('M16.500 14.500h15a1.500 1.500 0 0 1 1.500 1.500v3H15v-3a1.500 1.500 0 0 1 1.500-1.500z','@')+dl('M15.800 19v8.700a1 1 0 0 0 1 1h14.400a1 1 0 0 0 1-1V19M15.800 23.700h16.400M21.500 19v9.700M27 19v9.700',1.5),
 folie=dl('M15 15h18M16.500 15v9.500h15V15M24 24.500v3M20 29.500l4-2 4 2',1.7)+dl('M20 21.500l2.700-2.700 2 1.600 3-2.900',1.6), bild=dl('M15.800 14.500h16.400a1 1 0 0 1 1 1v12.200a1 1 0 0 1-1 1H15.800a1 1 0 0 1-1-1V15.500a1 1 0 0 1 1-1z',1.6)+p('M16.500 27.500l5-6.200a1 1 0 0 1 1.500 0l3 3.600 1.300-1.500a1 1 0 0 1 1.500 0l2.900 4.100z','@')+c(28.6,18.7,1.6,'@'),
 note=dl('M20.500 26.700V16.300l9.500-2v10.300',2)+c(18.2,26.9,2.7,'@')+c(27.7,24.8,2.7,'@'), film=p('M19 15.600v12.800a1.300 1.300 0 0 0 2 1.100l10-6.400a1.300 1.300 0 0 0 0-2.200l-10-6.400a1.300 1.300 0 0 0-2 1.100z','@'), paket=p('M24 13.800l8 3.900-8 3.900-8-3.900z','@')+p('M15.500 19.300l7.700 3.700v7.200l-7.700-3.700zM32.500 19.300L24.800 23v7.200l7.700-3.700z','@',.78),
 code=dl('M20 16.500L14.500 22l5.500 5.500M28 16.500l5.500 5.500-5.500 5.500M25.400 15l-2.800 14',2), welt=f'<circle cx="24" cy="22" r="7.800" fill="none" stroke="@" stroke-width="1.8"/>'+dl('M16.200 22h15.600M24 14.200c-4.500 4.500-4.500 11 0 15.600M24 14.200c4.500 4.500 4.500 11 0 15.600',1.5), disc=p('M24 13.700a8.300 8.300 0 1 0 0 16.600 8.300 8.300 0 0 0 0-16.600zm0 5.800a2.500 2.500 0 1 1 0 5 2.500 2.500 0 0 1 0-5z','@'),
 terminal=dl('M16 16.500l5.500 5.500-5.500 5.500M24 28h8',2.3), stift=p('M16 29l1-4.700L28.200 13.100a1.800 1.800 0 0 1 2.500 0l1.200 1.200a1.800 1.800 0 0 1 0 2.500L20.700 28z','@'), buch=p('M23.200 16.500c-2.500-1.800-5.400-2-8.700-1.500v12.500c3.300-.5 6.200-.2 8.700 1.500zM24.800 16.500c2.500-1.800 5.400-2 8.700-1.500v12.500c-3.300-.5-6.200-.2-8.700 1.500z','@'),
 schrift=dl('M15 28.500l5.500-14 5.500 14M17 24h7',2)+f'<circle cx="29.700" cy="25.700" r="2.700" fill="none" stroke="@" stroke-width="1.9"/>'+dl('M32.500 22.800v5.800',1.9), zahnrad=zahn(24,22,8,5.8,2.6,'@'), leer='')

# ---------- Dinge: gefüllte Formen ohne Kachel, für Einstellungen, Programme und Geräte ----------
def ding(n, farbe):
    h, d = F[farbe]; return svg(lg('a', h, d, .15, .1, .85, .9) + lg('b', misch(h, W, .45), h, .2, .1, .8, .9) + lg('c', d, misch(d, '#0B1424', .35), .2, .1, .8, .9), D[n])
a, b, k = 'url(#a)', 'url(#b)', 'url(#c)'
D = dict(
 monitor=p('M19 33h10l1.300 6H17.700z',k)+r(14,38.5,20,3,1.5,k)+r(4,7,40,27,3,k)+r(6.5,9.5,35,22,1.2,a)+p('M6.500 31V20L30 9.500h10.300a1.200 1.200 0 0 1 1.200 1.200V11z',W,.12),
 bluetooth=r(9,4,30,40,2.5,a)+l('M17.500 17.500l12.500 12-6 5.500V13l6 5.500-12.500 12',W,2.5), netz=c(24,24,19,a)+l('M5.500 24h37M24 5c-11 11-11 27 0 38M24 5c11 11 11 27 0 38M9 14.500c8 4 22 4 30 0M9 33.500c8-4 22-4 30 0',W,1.7,' stroke-opacity=".9"'),
 pinsel=p('M41.500 5.200a3 3 0 0 1 1.200 4.200L29.500 28.700l-6-4.700L37.600 5.900a3 3 0 0 1 3.900-.7z',b)+p('M22 25.500l6 4.700-1.700 2.500-6.500-5.200z',k)+p('M18.800 28.500l6.500 5.200c.8 6-4.800 10.300-10.800 10.300-4 0-7-1-9.500-2.800 3.500-.7 4-3 4.500-6 .6-3.800 4.800-7.500 9.300-6.700z',a),
 kacheln=r(6,6,16.5,16.5,3,a)+r(25.5,6,16.5,16.5,3,b)+r(6,25.5,16.5,16.5,3,b)+r(25.5,25.5,16.5,16.5,3,a), person=c(24,14.5,9.5,a)+p('M6 40.500C6 32 13.500 27 24 27s18 5 18 13.500a2.500 2.500 0 0 1-2.500 2.500h-31A2.500 2.500 0 0 1 6 40.500z',a),
 uhr=c(24,24,20,a)+c(24,24,15.5,'#F7FAFD')+l('M24 14.500V24l6.500 4.500','#2B3B52',2.8), spiel=p('M15 12h18c6 0 9 4 10.200 9.500l2.200 10.500c1.300 6-5.600 9-9.300 4.500L32 31H16l-4.100 5.500C8.200 41 1.300 38 2.600 32l2.200-10.500C6 16 9 12 15 12z',a)+l('M15.500 17.500v7M12 21h7',W,2.7)+c(31,23.3,2.1)+c(35.2,18.9,2.1),
 mensch=c(24,24,20,a)+c(24,13.5,3.2)+l('M14.500 19.500l6.500 2v6L17.500 36M33.500 19.500l-6.500 2v6L30.500 36M21 21.500h6M22 27l2-1 2 1',W,2.9), schild=p('M24 4l17 6v12.500C41 33 34 40.500 24 44 14 40.500 7 33 7 22.500V10z',a)+p('M24 4l17 6v12.500C41 33 34 40.500 24 44z',k,.35)+l('M16.500 24l5.500 5.500L32.500 19',W,3.2),
 neu=c(24,24,20,a)+l('M33.500 20.500A10.300 10.300 0 0 0 15 19M14.500 27.500A10.300 10.300 0 0 0 33 29',W,3)+l('M14 13.500V19.500h6M34 34.500V28.500h-6',W,3), zahnrad=zahn(24,24,20.5,15.5,6.8,a), glocke=p('M24 4a13 13 0 0 1 13 13v11l4 6.500H7L11 28V17A13 13 0 0 1 24 4z',a)+p('M18 37h12a6 6 0 0 1-12 0z',k),
 ton=p('M6 17.500h8L25 8.500v31L14 30.500H6A2 2 0 0 1 4 28.500v-9A2 2 0 0 1 6 17.500z',a)+l('M31 18a9 9 0 0 1 0 12M36 12a17 17 0 0 1 0 24',b,3.4), akku=r(3,14,37,20,4,k)+r(6,17,24,14,2,a)+r(41.5,20,3.5,8,1.5,k), maus=r(12,4,24,40,12,a)+l('M24 4.500V19',W,1.6,' stroke-opacity=".6"')+r(22,11,4,8.5,2),
 tasten=r(3,11,42,26,3.5,a)+''.join(r(x,y,4.6,4.6,1) for y in (15.5,22) for x in (7.5,14.6,21.7,28.8,35.9))+r(14.6,28.5,18.8,4.6,1), schrift=l('M6 38L17 10l11 28M10 29.500h14',a,4.4)+ring(35.5,31.5,6,a,4)+l('M42 25v13',a,4), bild=r(4,8,40,32,3.5,a)+p('M4 34l11.500-13a2 2 0 0 1 3 0L28 32l4-4.500a2 2 0 0 1 3 0l9 9.500a3 3 0 0 1-3 3H7.500A3.500 3.500 0 0 1 4 36.500z',W,.92)+c(33.5,17,3.6),
 drucker=r(13,5,22,14,1.5,'#C9D4E1')+r(5,15,38,20,3.5,a)+r(11.2,26.2,25.6,17.6,2,'#C9D4E1')+r(12,27,24,16,1.5,'#F7FAFD')+l('M16.500 33h15M16.500 38h10','#64778F',2)+c(37.5,20.5,1.7), platte=p('M10 13h28l6 15H4z',b)+r(4,26,40,12,2.5,a)+c(38,32,1.8,'#7CF0A6')+l('M9 32h14',W,2,' stroke-opacity=".55"'),
 palette=p('M24 5C12.500 5 4 13.500 4 24s8.500 19 19 19c4 0 5.300-3 3.800-5.800C25 33.500 27.500 30 31.500 30H37c4 0 7-3 7-7C44 12.500 35 5 24 5z',a)+c(13.5,24,3)+c(18,14.5,3)+c(28.5,12.8,3)+c(36.5,19.5,3), sprache=p('M7 6h22a3 3 0 0 1 3 3v15a3 3 0 0 1-3 3H15l-7 6v-6H7a3 3 0 0 1-3-3V9a3 3 0 0 1 3-3z',a)+p('M35 17h6a3 3 0 0 1 3 3v15a3 3 0 0 1-3 3h-1v6l-7-6H20a3 3 0 0 1-3-3v-5h12a6 6 0 0 0 6-6z',b)+l('M12.500 21.500L18 11l5.500 10.500M14.500 18h7',W,2.3),
 terminal=r(4,7,40,34,3.5,k)+p('M4 10.500A3.500 3.500 0 0 1 7.500 7h33a3.500 3.500 0 0 1 3.500 3.500V14H4z',b)+l('M11 21l6.500 5.500L11 32M21.500 33h10',W,2.8), stift=r(7,5,29,38,3,'#C9D4E1')+r(7.9,5.9,27.2,36.2,2.3,'#F7FAFD')+l('M13 14h17M13 21h12M13 28h7','#8A99AD',2.3)+p('M21 39.500l1.800-7.300L37 18a3.300 3.300 0 0 1 4.700 0l.8.8a3.300 3.300 0 0 1 0 4.700L28.300 37.700z',a), rechner=r(8,4,32,40,3.5,a)+r(12.5,8.5,23,8.5,1.2,'#EAF6F0')+''.join(r(x,y,5.6,5,1.1,W,.92) for y in (21,28.2,35.4) for x in (12.5,21.2,29.9)),
 buch=p('M22.700 12C17 8 11 7.500 4 8.500v28.300c7-1 13-.4 18.700 3.200z',a)+p('M25.300 12C31 8 37 7.500 44 8.500v28.300c-7-1-13-.4-18.700 3.200z',b), film=r(4,8,40,32,3.5,a)+p('M19.500 17v14a1.500 1.500 0 0 0 2.300 1.300l11-7a1.500 1.500 0 0 0 0-2.600l-11-7a1.500 1.500 0 0 0-2.300 1.300z'), note=c(24,24,20,a)+l('M20 31V16.500l12.500-2.700v14',W,2.8)+c(17,31.3,3.6)+c(29.5,28.3,3.6),
 ausschnitt=l('M6 16V9a3 3 0 0 1 3-3h7M32 6h7a3 3 0 0 1 3 3v7M42 32v7a3 3 0 0 1-3 3h-7M16 42H9a3 3 0 0 1-3-3v-7',a,4)+r(13,15,22,18,2.5,b)+c(24,24,5.2)+c(24,24,2.8,d:='#6638BD'), kalender=r(5,7,38,36,3.5,'#C9D4E1')+r(5.9,12,36.2,30.1,2.8,'#F7FAFD')+p('M5 10.500A3.500 3.500 0 0 1 8.500 7h31a3.500 3.500 0 0 1 3.500 3.500V17H5z',a)+l('M14 4.500v6M34 4.500v6','#2B3B52',2.8)+''.join(r(x,y,5.5,5,1,'#A3B3C6') for y in (21.5,29) for x in (11,21.2,31.5))+r(21.2,29,5.5,5,1,a),
 mail=r(4,9,40,30,3,a)+p('M5 11l17 14.500a3 3 0 0 0 4 0L43 11a3 3 0 0 0-2-2H7a3 3 0 0 0-2 2z',b), paket=p('M24 4l19 9.500-19 9.500L5 13.500z',b)+p('M4 16l18.700 9.300V44L4 34.700z',a)+p('M44 16l-18.700 9.300V44L44 34.700z',k), puls=r(4,7,40,34,3.5,k)+l('M8 26h7l4-10 6.500 17 4.500-11 2 4h8',b,2.8), telefon=r(12,3,24,42,4,k)+r(14.3,7.5,19.4,31,1.2,a)+c(24,41.8,1.3),
 schluessel=ring(15,33,8.5,a,5.5)+l('M21.500 26.500L40 8M33 15l6 6',a,5), torte=p('M21 8a18 18 0 1 0 19 19H21z',a)+p('M26 4a18 18 0 0 1 18 18H26z',b), lupe=ring(20,20,13,a,5)+c(20,20,10.5,b,.3)+l('M30.500 30.500L41 41',k,6.5), kamera=p('M8 13h6l3-5h14l3 5h6a4 4 0 0 1 4 4v19a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V17a4 4 0 0 1 4-4z',a)+c(24,26,9.5)+c(24,26,6.3,k),
 kopf=l('M8 28v-4a16 16 0 0 1 32 0v4',k,4)+r(4,25,11,17,4,a)+r(33,25,11,17,4,a), disc=f'<path d="M24 4a20 20 0 1 0 0 40 20 20 0 0 0 0-40zm0 15a5 5 0 1 1 0 10 5 5 0 0 1 0-10z" fill="{a}"/>'+ring(24,24,9.5,W,1.4), chip=l('M16 4v40M24 4v40M32 4v40M4 16h40M4 24h40M4 32h40','#8A99AD',2.6)+r(9,9,30,30,3,a)+r(16.5,16.5,15,15,1.5,b), usb=r(14,15,20,29,4,a)+r(17.5,4,13,11.5,1.2,'#C3CEDB')+r(20.3,7.5,2.6,4,.5,'#64778F')+r(25.1,7.5,2.6,4,.5,'#64778F'),
 fenster=r(4,7,40,34,3.5,'#C9D4E1')+r(4.9,12,38.2,28.1,2.7,'#F7FAFD')+p('M4 10.500A3.500 3.500 0 0 1 7.500 7h33a3.500 3.500 0 0 1 3.500 3.500V15H4z',a)+r(9,20,13,16,1.5,b)+r(26,20,13,6.5,1.5,'#C3CEDB')+r(26,29.5,13,6.5,1.5,'#C3CEDB'), ordner=p('M3 11A3 3 0 0 1 6 8h11l5 5h20a3 3 0 0 1 3 3v14H3z',k)+r(3,17,42,23,2.8,a)+r(17,33.5,14,2.6,1.3,W,.9), warn=p('M21.200 6.500a3.200 3.200 0 0 1 5.600 0l17.300 31A3.200 3.200 0 0 1 41.300 42H6.700a3.200 3.200 0 0 1-2.800-4.500z',a)+l('M24 17v12',W,3.6)+c(24,35.3,2.2),
)
D.update(
 rakete=p('M14 20l-7 8v9l8-5zM34 20l7 8v9l-8-5z',k)+p('M19 30h10l-5 14z','#F9A14A')+p('M24 3c8 6 11 14 10 27H14C13 17 16 9 24 3z',a)+c(24,17,4.2), verschieben=p('M24 3l7 8h-4.500v10.500H37V17l8 7-8 7v-4.500H26.500V37H31l-7 8-7-8h4.500V26.500H11V31l-8-7 8-7v4.500h10.500V11H17z',a),
 stern=p('M24 4l6.200 12.600 13.800 2-10 9.800 2.400 13.800L24 35.700l-12.400 6.500L14 28.400 4 18.600l13.800-2z',a), emoji=c(24,24,20,a)+c(17.5,19.5,2.6,'#2B3B52')+c(30.5,19.5,2.6,'#2B3B52')+l('M15 28.500c4 6.500 14 6.500 18 0','#2B3B52',2.8),
 blase=p('M8 6h32a4 4 0 0 1 4 4v21a4 4 0 0 1-4 4H24l-10 9v-9H8a4 4 0 0 1-4-4V10a4 4 0 0 1 4-4z',a)+l('M13 16.500h22M13 24.500h14',W,2.8), vorlage=p('M11 3.500h17.500L39.500 14.500V42a2.500 2.500 0 0 1-2.500 2.500H11A2.500 2.500 0 0 1 8.500 42V6A2.500 2.500 0 0 1 11 3.500z',a)+p('M28.500 3.500l11 11H31a2.500 2.500 0 0 1-2.500-2.500z',b),
 schloss=l('M15 22v-6a9 9 0 0 1 18 0v6',k,4.5)+r(8,20,32,24,4,a)+c(24,30,3.2)+r(22.6,31,2.8,7,1.4), finger=r(4,8,40,32,4,a)+l('M5 31h38M24 31v8.500',W,1.8,' stroke-opacity=".8"')+c(24,19.500,3.6,W,.9), wolke=p('M14 39a11 11 0 0 1-1.300-21.900 14.500 14.500 0 0 1 28 3A9.600 9.600 0 0 1 38 39z',a),
 scanner=p('M6 19.500L39.500 6.500l1.900 4.700L9 23.800z',b)+r(4,23,40,16,3,a)+r(9,27.5,20,2.4,1.2,W,.8)+c(38,33,1.8,'#7CF0A6'), code=r(4,7,40,34,3.5,a)+l('M18 17l-7.500 7 7.500 7M30 17l7.500 7-7.500 7M26 15.500l-4 17',W,2.7),
 puzzle=p('M19 10a5 5 0 0 1 10 0v2h9a3 3 0 0 1 3 3v8h-2a5 5 0 0 0 0 10h2v8a3 3 0 0 1-3 3h-9v-2a5 5 0 0 0-10 0v2h-9a3 3 0 0 1-3-3v-9h2a5 5 0 0 0 0-10H7v-7a3 3 0 0 1 3-3h9z',a), sicherung=c(24,24,20,a)+l('M14.500 19A10.800 10.800 0 1 1 13.500 27',W,3)+l('M13.500 12.500V19.500h7',W,3)+l('M24 18v6.500l4.500 2.500',W,2.8),
 info=c(24,24,20,a)+l('M24 22v12',W,3.8)+c(24,14.5,2.5), frage=c(24,24,20,a)+l('M18 18.500a6 6 0 1 1 9 5.200c-2 1.200-3 2.300-3 4.800',W,3.4)+c(24,35,2.3), container=r(3,11,42,26,2.5,a)+l('M10.500 17v14M17.200 17v14M24 17v14M30.800 17v14M37.500 17v14',W,2.3,' stroke-opacity=".85"'),
 server=''.join(r(5,y,38,11.5,2.5,f)+c(12,y+5.75,1.9,'#7CF0A6')+l(f'M20 {y+5.75}h16',W,2.2,' stroke-opacity=".7"') for y,f in ((4.5,a),(18.2,a),(32,k))), wlan=l('M5 19a27 27 0 0 1 38 0M12.500 27.500a16.500 16.500 0 0 1 23 0',a,4.6)+c(24,37,4.8,a), hut=p('M11 25v10c6 6 20 6 26 0V25l-13 6z',k)+p('M24 9L2 19l22 10 22-10z',a)+l('M42 21v12',a,2.6)+c(42,35.5,2.7,a),
 formel=r(5,5,38,38,4,a)+l('M33 14H16l9 10-9 10h17',W,3.2), kolben=p('M19 6h10v12l12 19a4 4 0 0 1-3.400 6H10.400A4 4 0 0 1 7 37l12-19z','#C9D9E6')+p('M13.300 27h21.400L41 37a4 4 0 0 1-3.400 6H10.400A4 4 0 0 1 7 37z',a)+r(16,4,16,4,2,k)+c(20,36,2.3,W,.8)+c(28,32.5,1.7,W,.8), ab=c(24,24,20,a)+l('M24 11.500v17M16.500 21.500l7.500 7.500 7.500-7.500M16 35.500h16',W,3.2),
 karte=p('M4 11l13-5v31L4 42z',a)+p('M17 6l14 5v31l-14-5z',b)+p('M31 11l13-5v31l-13 5z',a)+p('M24 11a7.500 7.500 0 0 1 7.500 7.500C31.500 24 24 31.500 24 31.500S16.500 24 16.500 18.500A7.500 7.500 0 0 1 24 11z','#D8413C')+c(24,18.5,2.8), tabelle=r(4,7,40,34,3,'#C9D4E1')+r(4.9,7.9,38.2,32.2,2.3,'#F7FAFD')+l('M5 24.500h38M5 32.500h38M17 16v24M30.500 16v24','#A3B3C6',1.5)+p('M4 10A3 3 0 0 1 7 7h34a3 3 0 0 1 3 3v6.500H4z',a),
 folie=r(21.5,32,5,8,0,k)+r(13,39,22,3.4,1.7,k)+r(4,6,40,28,2.5,a)+l('M11 26l7-7 5.500 4.500L33 13.500',W,3), personen=c(33,16,6.5,b)+p('M27 27.500c9-2.500 18 2 18 10.500a2 2 0 0 1-2 2H31z',b)+c(17.5,14.500,8,a)+p('M3 38.500C3 31 9 27 17.500 27S32 31 32 38.500a2.500 2.500 0 0 1-2.500 2.500h-24A2.500 2.500 0 0 1 3 38.500z',a),
 mikro=r(16,3,16,26,8,a)+l('M9.500 22a14.500 14.500 0 0 0 29 0M24 37v6M16 43.500h16',k,3.4), radio=l('M12 13.500L38 5',k,2.6)+r(4,13,40,28,3.5,a)+c(16,27,7.8)+c(16,27,4.2,k)+r(28,20,11,3,1.5)+r(28,26,11,3,1.5,W,.7)+r(28,32,7,3,1.5,W,.7), fernbed=r(14,2.5,20,43,5,k)+c(24,12.5,5,b)+''.join(r(x,y,4,3.4,1.2,W,.85) for y in (22,28.500,35) for x in (18.5,25.5)), tablett=r(7,3,34,42,3.5,k)+r(9.8,6.500,28.4,33.5,1.2,a)+c(24,42.4,1.2),
 ssd=l('M24 17v-5a6 6 0 0 1 6-6h9','#8A99AD',3.2)+r(5,16,38,27,6,a)+r(11,22.500,15,3.2,1.6,W,.92)+r(11,28.500,9,3.2,1.6,W,.6)+c(36.5,36.500,2,'#7CF0A6'), hdd=l('M32 11V8.500A4.500 4.500 0 0 1 36.500 4H42','#8A99AD',3.2)+r(6,10,34,34,4.5,a)+c(23,26,11.5,'#EEF2F7')+ring(23,26,7.500,'#B5C1CF',1.2)+c(23,26,3.3,k)+l('M35.500 39L27.500 31','#64778F',2.8)+c(35.5,39,2,'#7CF0A6'),
 sdkarte=p('M11 4h17.500a3 3 0 0 1 2.100.9l7.500 7.500a3 3 0 0 1 .9 2.100V41a3 3 0 0 1-3 3H11a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3z',a)+''.join(r(x,7.500,3.4,8,1,'#FFD98A') for x in (12.500,18,23.500))+r(13,23,21,15,2,W,.92)+r(16.500,27,14,2.4,1.2,b)+r(16.500,31.800,9,2.4,1.2,b),
 haken=c(24,24,20,a)+l('M14.500 24.500l6.500 6.500 12.500-13',W,3.8), kreuz=c(24,24,20,a)+l('M17 17l14 14M31 17L17 31',W,3.8), haus=p('M24 5L4 22.500h4.500V41a2 2 0 0 0 2 2h27a2 2 0 0 0 2-2V22.500H44z',a,1,f' stroke="{a}" stroke-width="2" stroke-linejoin="round"')+r(19.500,28,9,16,1.2),
 eimer=p('M9 14h30l-2.600 27a3 3 0 0 1-3 2.700H14.600a3 3 0 0 1-3-2.700z',a)+l('M18.500 20.500l1 17M24 20.500v17M29.500 20.500l-1 17',W,2.2,' stroke-opacity=".75"')+r(18,4.500,12,6,2.2,k)+r(6,8.500,36,5,2,k),
 eimervoll=p('M12 15l3-10 9 3.500L32 4l5 11z','#F7FAFD',1,' stroke="#A3B3C6" stroke-width="1" stroke-linejoin="round"')+l('M20 14l4-5.500 4 5.500','#A3B3C6',1)+p('M9 14h30l-2.600 27a3 3 0 0 1-3 2.700H14.600a3 3 0 0 1-3-2.700z',a)+l('M18.500 20.500l1 17M24 20.500v17M29.500 20.500l-1 17',W,2.2,' stroke-opacity=".75"')+r(6,12,36,4,2,k),
)
HELL, RAND, TIEF = '#F7FAFD', '#C9D4E1', '#2B3B52'
def _fen(x, y, br, h, kopf=a): return r(x,y,br,h,3,RAND)+r(x+.9,y+.9,br-1.8,h-1.8,2.2,HELL)+p(f'M{x} {y+3}a3 3 0 0 1 3-3h{br-6}a3 3 0 0 1 3 3v4.500H{x}z',kopf)
def _schloss(x, y, f=('#FFD263','#E79A1E')): return f'<g transform="translate({x} {y})">'+l('M4 9V6a4.500 4.500 0 0 1 9 0v3','#8A99AD',2.6)+r(0,8,17,13,2.6,f[1])+r(0,8,17,11.5,2.6,f[0])+c(8.5,12.8,1.9,'#7A4E08')+r(7.6,13.5,1.8,3.6,.9,'#7A4E08')+'</g>'
D.update(
 # Projekte: Tafel mit Aufgabenkarten; Verlauf: Blatt mit Uhr
 projekt=r(4,6,40,36,3.5,a)+r(8.5,11,9,25,1.8,W,.95)+r(19.5,11,9,16,1.8,W,.95)+r(30.5,11,9,20.5,1.8,W,.95),
 heute=r(5,7,38,36,3.5,'#C9D4E1')+r(5.9,12,36.2,30.1,2.8,'#F7FAFD')+p('M5 10.500A3.500 3.500 0 0 1 8.500 7h31a3.500 3.500 0 0 1 3.500 3.500V17H5z',a)+l('M14 4.500v6M34 4.500v6','#2B3B52',2.8)+''.join(r(x,y,5.5,5,1,'#A3B3C6') for x,y in ((9,21.5),(9,32),(33.500,21.5),(33.500,32)))+r(16.500,21.5,15,15.5,2.5,'#1E7BE0'),
 etikett=p('M7.500 5h14.700a4 4 0 0 1 2.800 1.200l17 17a4 4 0 0 1 0 5.600L28.800 42a4 4 0 0 1-5.600 0l-17-17A4 4 0 0 1 5 22.200V7.500A2.500 2.500 0 0 1 7.500 5z',a)+c(14.500,14.500,3.8), liste=r(6,4,36,40,3.5,RAND)+r(6.9,4.9,34.2,38.2,2.6,HELL)+r(11,10,12,12,2.2,a)+r(11,26,12,12,2.2,'#1E7BE0')+l('M28.500 16h8M28.500 32h8','#8A99AD',3.4)+l('M13.900 16.200l2.200 2.200 4-4.600M13.900 32.200l2.200 2.200 4-4.600',W,2.4),
 zuletzt=p('M9 3.500h15.500L34 13v26a2.500 2.500 0 0 1-2.500 2.500H9A2.500 2.500 0 0 1 6.500 39V6A2.500 2.500 0 0 1 9 3.500z',a)+p('M24.500 3.500L34 13h-7a2.500 2.500 0 0 1-2.500-2.500z',b)+l('M12.500 18h14M12.500 24.500h9M12.500 31h6',W,2.8)+c(33.5,33.5,12,HELL)+c(33.5,33.5,10.5,'#EE7F2D')+l('M33.500 27.500v6.300l4.200 2.600',W,2.8),
 geaendert=p('M9 3.500h15.500L34 13v26a2.500 2.500 0 0 1-2.500 2.500H9A2.500 2.500 0 0 1 6.500 39V6A2.500 2.500 0 0 1 9 3.500z',a)+p('M24.500 3.500L34 13h-7a2.500 2.500 0 0 1-2.500-2.500z',b)+l('M12.500 18h14M12.500 24.500h9M12.500 31h6',W,2.8)+c(33.5,33.5,12,HELL)+c(33.5,33.5,10.5,'#EE7F2D')+p('M28.500 38.500l1.100-4 7.200-7.200 2.900 2.900-7.200 7.200z',W),
 **{'geaendert-gestern': p('M9 3.500h15.500L34 13v26a2.500 2.500 0 0 1-2.500 2.500H9A2.500 2.500 0 0 1 6.500 39V6A2.500 2.500 0 0 1 9 3.500z',a)+p('M24.500 3.500L34 13h-7a2.500 2.500 0 0 1-2.500-2.500z',b)+l('M12.500 18h14M12.500 24.500h9M12.500 31h6',W,2.8)+c(33.5,33.5,12,HELL)+c(33.5,33.5,10.5,'#7A4FD0')+l('M38.500 33.500H29M32.800 29.200l-4.300 4.300 4.300 4.300',W,2.7)},
 # Fenster: Verhalten (Zeiger), Wechsel (zwei hintereinander), Regeln (Häkchenliste)
 fensterverhalten=_fen(4,6,36,29)+p('M24.500 20.500l17.200 9.300-7.500 1.900 4.300 7.700-4 2.200-4.300-7.700-5.400 5.500z',TIEF,1,f' stroke="{W}" stroke-width="1.8" stroke-linejoin="round"'),
 fensterwechsel=_fen(4,6,29,23,k)+_fen(15,18,29,24),
 fensterregeln=_fen(4,6,40,36)+l('M10 21.500l2.500 2.500 4-4.500M10 32.500l2.500 2.500 4-4.500',a,2.8)+l('M22 22.500h16M22 33.500h16','#8A99AD',2.8),
 sitzung=c(24,24,20,a)+l('M16.600 16.200a11 11 0 1 0 14.800 0',W,3.6)+l('M24 11.500v11.500',W,3.6),
 startschutz=D['schild'].split('<path')[0]+p('M24 4l17 6v12.500C41 33 34 40.500 24 44 14 40.500 7 33 7 22.500V10z',a)+l('M18.300 17.300a8.300 8.300 0 1 0 11.400 0M24 13.500v9',W,3),
 laufwerkschloss=p('M9 10h26l5 14H4z',b)+r(3,22,38,13,2.5,a)+c(10,28.5,1.9,'#7CF0A6')+l('M15 28.500h8',W,2.2,' stroke-opacity=".8"')+_schloss(27,22),
 auslagerung=r(4,9,40,22,3,a)+r(9.5,14,7,9,1.2,W,.92)+r(20.5,14,7,9,1.2,W,.92)+r(31.5,14,7,9,1.2,W,.92)+l('M9 31v4.500M15 31v4.500M21 31v4.500',k,2.8)+_schloss(27,23),
 begrenzt=_fen(4,6,36,30)+_schloss(27,22.5,('#5BCB97','#12805F')),
 nachtlicht=c(24,24,20,a)+p('M29.800 32.800A11.500 11.500 0 0 1 21 12.300a12.200 12.200 0 1 0 14.500 17.200 11.500 11.500 0 0 1-5.700 3.300z','#FFE08A')+c(32,16,1.6,W)+c(36.5,22,1.2,W),
 grafik=r(4,10,40,23,2.5,a)+c(17,21.5,7.8,k)+c(17,21.5,2.4,W)+l('M17 15.500a6 6 0 0 1 4.500 3M23 21.500a6 6 0 0 1-3 4.900M13 26a6 6 0 0 1-1.800-5.500',W,2)+r(30,15.5,9.5,3,1.2,W,.85)+r(30,21.5,9.5,3,1.2,W,.85)+r(9,33,22,4.5,1,'#E7A93A')+l('M2.500 7v32',k,3),
 kabel=r(4,5,40,38,4,a)+p('M12 34V20.500h4.500v-4h4.500v-4h6v4h4.500v4H36V34z',W)+l('M17 34v-5M21.700 34v-5M26.300 34v-5M31 34v-5','#1F6CBB',2.2),
 mobil=r(6,31,6,11,1.6,a)+r(16,24,6,18,1.6,a)+r(26,15,6,27,1.6,a)+r(36,6,6,36,1.6,a))
D['text'] = D['vorlage'] + l('M15 22h18M15 28.500h18M15 35h11', W, 2.6)
DZ.update({
 'formel':dl('M31 14.500H18l7 7.500-7 7.500h13',2.2), 'diagramm':p('M15.500 22h4v7.500h-4zM22 17.500h4v12h-4zM28.500 14h4v15.500h-4z','@'), 'kalender':p('M16 15h16a1 1 0 0 1 1 1v3.500H15V16a1 1 0 0 1 1-1z','@')+dl('M15.800 19.500v8.700a1 1 0 0 0 1 1h14.400a1 1 0 0 0 1-1v-8.700M19.500 13v3M28.500 13v3',1.6)+p('M19 22h3v3h-3zM26 22h3v3h-3z','@'), 'person':c(24,17.5,3.9,'@')+p('M16 29.500c0-4.500 3.500-6.800 8-6.800s8 2.300 8 6.800z','@'),
 'mail':p('M15.500 15.500h17a1 1 0 0 1 .6 1.800L24.800 23a1.500 1.500 0 0 1-1.600 0l-8.300-5.700a1 1 0 0 1 .6-1.800z','@')+p('M14.800 19.500l8 5.300a2.300 2.300 0 0 0 2.400 0l8-5.300v8a1.200 1.200 0 0 1-1.200 1.200H16a1.200 1.200 0 0 1-1.200-1.200z','@',.8), 'schluessel':ring(19,26,3.8,'@',2.3)+dl('M22 23l9.500-9.500M28.500 16.500l3 3',2.3),
 'blase':p('M16 14.500h16a1.500 1.500 0 0 1 1.500 1.500v9a1.500 1.500 0 0 1-1.500 1.500h-7l-4.500 4v-4H16a1.500 1.500 0 0 1-1.500-1.500v-9a1.500 1.500 0 0 1 1.500-1.500z','@'), 'palette':p('M24 13.500a8.500 8.500 0 0 0 0 17c1.800 0 2.200-1.400 1.600-2.500-.8-1.500.2-3 1.900-3h2a3 3 0 0 0 3-3.200c0-4.500-3.800-8.300-8.500-8.300z','@')+c(19.5,22,1.4)+c(22,17.6,1.4)+c(27,17.8,1.4), 'karte':dl('M15 16.500l6-2.300 6 2.300 6-2.300v13.500l-6 2.300-6-2.300-6 2.300zM21 14.200v13.500M27 16.500V30',1.7),
 'lesezeichen':p('M18.500 13.500h11a1 1 0 0 1 1 1V30L24 25.500 17.500 30V14.500a1 1 0 0 1 1-1z','@'), 'schloss-auf':r(17,20.5,14,10,1.8,'@')+dl('M20 20.500v-3a4 4 0 0 1 7.700-1.500',2.3), 'podcast':c(24,20,2.4,'@')+dl('M24 24v6M19 25.500a7 7 0 1 1 10 0',2), 'sprache':dl('M16.500 28.500l6-14 6 14M18.600 24h7.800',2.2), 'telefon':r(18.5,13.5,11,17,2,'@'),
 'kacheln':r(15.5,13.5,7.6,7.6,1.4,'@')+r(24.9,13.5,7.6,7.6,1.4,'@',.7)+r(15.5,22.9,7.6,7.6,1.4,'@',.7)+r(24.9,22.9,7.6,7.6,1.4,'@'), 'warnung':dl('M24 14.500v9',3)+c(24,28.7,1.9,'@'), 'kreuz':dl('M18 16l12 12M30 16L18 28',2.6),
 'drucker':p('M18.500 13.500h11v4h-11zM15.500 18.500h17a1 1 0 0 1 1 1v6.500a1 1 0 0 1-1 1H31v-3H17v3h-1.500a1 1 0 0 1-1-1v-6.500a1 1 0 0 1 1-1zM18.500 25.500h11v5h-11z','@')})
OZ['rakete'] = p('M24 20c3.300 2.300 4.700 5.400 4.700 9v3c0 .7-.4 1.100-1.100 1.100h-7.200c-.7 0-1.100-.4-1.100-1.100v-3c0-3.600 1.400-6.700 4.700-9zM24 24.8a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM17.800 29.3v4.500l-1.700 1.500c-.7.6-1.500.2-1.500-.7v-1.800c0-.7.2-1.100.7-1.600zM30.200 29.3v4.500l1.700 1.500c.7.6 1.500.2 1.500-.7v-1.800c0-.7-.2-1.100-.7-1.600zM21.700 34.4h4.600L24.700 37.4c-.3.600-1 .6-1.400 0z', W, .95)
DZ['rakete'] = p('M24 13c3.300 2.300 4.700 5.400 4.700 9v3c0 .7-.4 1.100-1.100 1.100h-7.200c-.7 0-1.100-.4-1.100-1.100v-3c0-3.600 1.400-6.700 4.700-9zM24 17.8a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM17.800 22.3v4.500l-1.700 1.500c-.7.6-1.500.2-1.500-.7v-1.800c0-.7.2-1.100.7-1.600zM30.200 22.3v4.500l1.700 1.500c.7.6 1.500.2 1.500-.7v-1.800c0-.7-.2-1.100-.7-1.600zM21.700 27.4h4.600L24.700 30.4c-.3.600-1 .6-1.400 0z','@')
OZ['projekt'] = r(13.5,21,6,15.5,1.4)+r(21,21,6,9.5,1.4)+r(28.5,21,6,12.5,1.4)
DING = dict(lautsprecher='ton', tastatur='tasten', batterie='akku', kopfhoerer='kopf', welt='netz', warnung='warn', sanduhr='uhr', praesentation='folie'); DING['pfeil-ab'] = 'ab'
ZEI = dict(praesentation='folie', datenbank='daten', pinsel='stift', sanduhr='uhr'); ZEI['pfeil-ab'] = 'ab'
def ding_(n, f): return ding(DING.get(n, n), f)
def ordner_(n, f, offen=False):   # Zeichen auf dem Ordner; fehlt eines, wird das vom Dokument weiss und verschoben verwendet
    n = {'welt':'netz'}.get(n, ZEI.get(n, n))
    return ordner(f, OZ[n] if n in OZ and n != 'mail' else f'<g transform="translate(0 6.500)">{DZ[n].replace("@", W)}</g>', offen)
def seite_(n, f, text, schrift, klein=False):
    n = {'vorlage':'leer'}.get(n, ZEI.get(n, n))
    if n not in DZ: DZ[n] = f'<g transform="translate(0 -6.500)">{OZ[n].replace(W, "@")}</g>'
    return seite(n, f, text, schrift, klein)
