# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Zeichenstil „Kiesel“: weiche, runde Körper, Licht von oben, feine Aussenkante. Alles selbst entworfen, keine fremden Vorlagen.
# Freigegebenes Aussehen: Wissen/Bilder-Entwurf-Symbole. Eingebunden von symbole.py und kiesel_apps.py.   SPDX-License-Identifier: GPL-3.0-or-later
# Regeln: freie Formen statt gleicher Kacheln; Kante überall mindestens 3 zu 1 auf Weiss, #292B31 und #17181C (werkzeug/symbole-pruefen misst es);
# kein clipPath (nicht jedes Qt kann ihn): Die helle Innenkante ist ein eigener, nach innen versetzter Strich.
import functools, math, re, types, os
_St = types.ModuleType('stil'); exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'stil.py'), encoding='utf-8').read(), _St.__dict__)
flach, misch, W = _St.flach, _St.misch, '#FFFFFF'

# ---------- Formen ----------
def n_(v): return f'{v:.2f}'.rstrip('0').rstrip('.') if '.' in f'{v:.2f}' else f'{v:.2f}'
def r(x, y, b, h, e=1.5): e = min(e, b/2, h/2); return f'M{x+e:g} {y:g}h{b-2*e:g}a{e:g} {e:g} 0 0 1 {e:g} {e:g}v{h-2*e:g}a{e:g} {e:g} 0 0 1 {-e:g} {e:g}h{-(b-2*e):g}a{e:g} {e:g} 0 0 1 {-e:g} {-e:g}v{-(h-2*e):g}a{e:g} {e:g} 0 0 1 {e:g} {-e:g}z'
def k(x, y, q): return f'M{x-q:g} {y:g}a{q:g} {q:g} 0 1 1 {2*q:g} 0a{q:g} {q:g} 0 1 1 {-2*q:g} 0z'
def loch(x, y, q): return f'M{x-q:g} {y:g}a{q:g} {q:g} 0 1 0 {2*q:g} 0a{q:g} {q:g} 0 1 0 {-2*q:g} 0z'     # Gegenrichtung: stanzt aus
def el(x, y, a, b): return f'M{x-a:g} {y:g}a{a:g} {b:g} 0 1 1 {2*a:g} 0a{a:g} {b:g} 0 1 1 {-2*a:g} 0z'
def rp(punkte, e=3):
    """Vieleck mit weichen Ecken: 'x,y x,y …', e = Abstand vom Eckpunkt, ab dem gerundet wird ('x,y,e' setzt ihn einzeln)"""
    q = [tuple(float(v) for v in t.split(',')) for t in punkte.split()]; m = len(q); s = ''
    for i in range(m):
        (x0, y0), (x, y), (x1, y1) = q[i-1][:2], q[i][:2], q[(i+1) % m][:2]; w = q[i][2] if len(q[i]) > 2 else e
        a, b = math.dist((x0, y0), (x, y)), math.dist((x, y), (x1, y1)); u, v = min(w, a*.48)/a, min(w, b*.48)/b
        p, z = (x+(x0-x)*u, y+(y0-y)*u), (x+(x1-x)*v, y+(y1-y)*v); c, d = [(p[j]+((x, y)[j]-p[j])*.6, z[j]+((x, y)[j]-z[j])*.6) for j in (0, 1)], None
        s += ('L' if s else 'M') + f'{n_(p[0])} {n_(p[1])}C{n_(c[0][0])} {n_(c[1][0])} {n_(c[0][1])} {n_(c[1][1])} {n_(z[0])} {n_(z[1])}'
    return s + 'z'
def dreh(d, w, x=24, y=24):
    """dreht einen Pfad um w Grad; das Ergebnis ist ein weiches Vieleck"""
    c, s = math.cos(math.radians(w)), math.sin(math.radians(w)); return ''.join('M' + 'L'.join(f'{n_(x+(a-x)*c-(b-y)*s)} {n_(y+(a-x)*s+(b-y)*c)}' for a, b in _duenn(q, .02)) + 'z' for q in flach(d))
def zahnrund(x, y, ra, ri, n=8, m=9):
    """Zahnrad mit weichen Wellen statt Zacken, als Kurve durch n*m Punkte"""
    N = n*m; q = []
    for i in range(N):
        a = 2*math.pi*(i+.5)/N; h = math.tanh(2.1*math.cos(n*a)+.35)/math.tanh(2.45); rr = ri + (ra-ri)*(h+1)/2; q.append((x+rr*math.cos(a), y+rr*math.sin(a)))
    s = f'M{n_(q[0][0])} {n_(q[0][1])}'
    for i in range(N):
        a, b, c, d = q[i-1], q[i], q[(i+1) % N], q[(i+2) % N]; s += 'C' + ' '.join(n_(v) for v in (b[0]+(c[0]-a[0])/6, b[1]+(c[1]-a[1])/6, c[0]-(d[0]-b[0])/6, c[1]-(d[1]-b[1])/6, *c))
    return s + 'z'

# ---------- Innenkante: Pfad um t nach innen versetzt; auch bei Löchern und überlappenden Teilen ----------
def _seg(p, a, b):
    dx, dy = b[0]-a[0], b[1]-a[1]; L = dx*dx+dy*dy; u = 0 if not L else max(0, min(1, ((p[0]-a[0])*dx+(p[1]-a[1])*dy)/L)); return math.hypot(p[0]-a[0]-u*dx, p[1]-a[1]-u*dy)
def _duenn(q, tol):
    """Punkte weglassen, die nichts beitragen (Douglas-Peucker)"""
    if len(q) < 3: return q
    da = [False]*len(q); da[0] = da[-1] = True; st = [(0, len(q)-1)]
    while st:
        i, j = st.pop(); w, g = 0, None
        for m in range(i+1, j):
            u = _seg(q[m], q[i], q[j])
            if u > w: w, g = u, m
        if w > tol: da[g] = True; st += [(i, g), (g, j)]
    return [p for p, d in zip(q, da) if d]
def _drin(p, alle, gerade):
    w = 0
    for q in alle:
        for (ax, ay), (bx, by) in zip(q, q[1:]+q[:1]):
            if (ay > p[1]) != (by > p[1]) and p[0] < ax+(p[1]-ay)*(bx-ax)/(by-ay): w += 1 if by > ay else -1
    return w % 2 != 0 if gerade else w != 0
@functools.lru_cache(maxsize=None)
def innen(d, t, gerade=False):
    alle = [[a for a, b in zip(q, q[1:]+q[:1]) if math.dist(a, b) > .01] for q in flach(d)]; alle = [q for q in alle if len(q) > 2]; kanten = [(a, b) for q in alle for a, b in zip(q, q[1:]+q[:1])]; aus = ''
    for q in alle:
        # Lange gerade Stücke unterteilen, damit auch dort Stellen unter anderen Teilen erkannt werden
        v = []
        for a, b in zip(q, q[1:]+q[:1]): s = max(1, int(math.dist(a, b)/1.5)) if len(alle) > 1 else 1; v += [(a[0]+(b[0]-a[0])*i/s, a[1]+(b[1]-a[1])*i/s) for i in range(s)]
        m = len(v); lauf, laeufe = [], []
        for i in range(m):
            a, p, b = v[i-1], v[i], v[(i+1) % m]; u1 = ((p[0]-a[0])/(math.dist(a, p) or 1), (p[1]-a[1])/(math.dist(a, p) or 1)); u2 = ((b[0]-p[0])/(math.dist(p, b) or 1), (b[1]-p[1])/(math.dist(p, b) or 1))
            nx, ny = u1[1]+u2[1], -(u1[0]+u2[0]); L = math.hypot(nx, ny) or 1; nx, ny = nx/L, ny/L; f = min(2, 1/max(.3, nx*u1[1]-ny*u1[0]))
            s1, s2 = (p[0]+nx*t*f, p[1]+ny*t*f), (p[0]-nx*t*f, p[1]-ny*t*f); i1, i2 = _drin(s1, alle, gerade), _drin(s2, alle, gerade); z = s1 if i1 and not i2 else s2 if i2 and not i1 else None
            if z and min(_seg(z, *e) for e in kanten if abs(e[0][0]-z[0]) < 45) < t*.93: z = None
            if z: lauf.append(z)
            elif lauf: laeufe.append(lauf); lauf = [] if len(alle) > 1 else lauf; laeufe = laeufe if len(alle) > 1 else laeufe[:0]
        if lauf: laeufe.append(lauf)
        ganz = len(laeufe) == 1 and (len(alle) == 1 or len(laeufe[0]) == m)
        if not ganz and len(laeufe) > 1 and laeufe[0][0] and math.dist(laeufe[-1][-1], laeufe[0][0]) < 3: laeufe[0] = laeufe.pop() + laeufe[0]
        for l in laeufe:
            if len(l) < 3: continue
            if ganz: l = l + l[:1]; h = len(l)//2; l = _duenn(l[:h+1], .015) + _duenn(l[h:], .015)[1:-1]
            else: l = _duenn(l, .015)
            aus += 'M' + 'L'.join(f'{n_(a)} {n_(b)}' for a, b in l) + ('z' if ganz else '')
    return aus
def _hoehe(d): y = [b for q in flach(d) for _, b in q]; return min(y), max(y)

# ---------- Farben ----------
P = dict(see=('#52C9C4','#0F7F92'), seetief=('#1F98A3','#0A5F72'), blau=('#5AAEF5','#1D66C9'), stahl=('#C2CDDA','#6F8298'), hell=('#FFFFFF','#DFE7F0'), nacht=('#75889F','#3A4C64'), gruen=('#5BCB8B','#168A57'), koralle=('#FF9478','#DE4A43'), sonne=('#FFC95C','#EE8D1E'), beere=('#E886BE','#B23C86'), lila=('#A995F2','#6547C4'),
 azur=('#6CC8F3','#1F82CE'), marine=('#759EEA','#2C51AA'), lime=('#A6D45C','#5B9425'), gelb=('#FFD766','#F2A324'), orange=('#FFAB62','#E0601B'), rot=('#F98A7C','#CF3A36'), violett=('#9499F3','#4B4DC2'), braun=('#D8AE83','#94623A'), musik=('#F99C72','#C04B8B'), tisch=('#58CFDC','#2478C7'), tief=('#4A5D77','#22314A'), minze=('#A8F0CC','#5FD6A2'), glas=('#E9F5FF','#B4D7F2'))
P['tuerkis'], P['pink'], P['grau'], P['schiefer'] = P['see'], P['beere'], P['stahl'], P['nacht']
F = P
def paar(f): return P[f] if isinstance(f, str) else f
def heller(f, t=.35): a, b = paar(f); return misch(a, W, t), misch(b, W, t*.8)
def dunkler(f, t=.28): a, b = paar(f); return misch(a, '#0B1A30', t), misch(b, '#0B1A30', t)
def tief(f, t=.42): return misch(f, '#000000', t)
def hellton(f): return sum(w*int(f[i:i+2], 16) for i, w in ((1, .3), (3, .59), (5, .11))) > 118
def zeichenfarbe(f): return ('#6B3F00', '#FFF0C2') if f in ('gelb', 'sonne') else (W, misch(paar(f)[1], '#04101F', .62))   # auf Gelb ist Weiss nicht lesbar

# Kante auf jedem Grund sichtbar: aussen dunkel genug für Weiss, innen hell genug für dunkle Flächen, je mindestens 3 zu 1 (mit etwas Reserve für die Kantenglättung)
DUNKELGRUND, GENUG = '#292B31', 3.4
def _leucht(f): v = [int(f[i:i+2], 16)/255 for i in (1, 3, 5)]; v = [x/12.92 if x <= .03928 else ((x+.055)/1.055)**2.4 for x in v]; return .2126*v[0]+.7152*v[1]+.0722*v[2]
def kontrast(a, b): a, b = _leucht(a), _leucht(b); return (max(a, b)+.05)/(min(a, b)+.05)
@functools.lru_cache(maxsize=None)
def aussen(b, t):
    """Farbe der Aussenkante: b um t abgedunkelt, wenn nötig mehr"""
    while kontrast(tief(b, t), W) < GENUG and t < .9: t += .02
    return tief(b, t)
@functools.lru_cache(maxsize=None)
def grat(f):
    """so viel Weiss braucht die Farbe, um sich von dunklem Grund abzuheben"""
    return next(t/50 for t in range(51) if kontrast(misch(f, W, t/50), DUNKELGRUND) >= GENUG)

class B:
    """Zeichnung aus weichen Körpern. klein: für 16 bis 27 Punkte, ohne Schatten, mit kräftigerer Kante und dickeren Strichen"""
    klein, kante = False, 1
    def __init__(s): s.d = ''; s.b = ''; s.n = 0; s.weit = 0
    def _mass(s, d, rand):
        """merkt sich, wie weit die Zeichnung samt Kante über das 48er-Feld nach aussen reicht"""
        q = [v for t in flach(re.sub('(?<=.)M', 'h.01h.01M', d) + 'h.01h.01') for v in t]; s.weit = max(s.weit, *(24 - min(a, b) + rand for a, b in q), *(max(a, b) - 24 + rand for a, b in q)) if q else s.weit
    def v(s, a, b, y1, y2, x1=24, x2=24):
        s.n += 1; s.d += f'<linearGradient id="s{s.n}" gradientUnits="userSpaceOnUse" x1="{x1:g}" y1="{y1:g}" x2="{x2:g}" y2="{y2:g}"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'; return f'url(#s{s.n})'
    def k(s, d, farbe, y1=None, y2=None, schatten=True, licht=.75, regel=''):
        """weicher Körper: Schatten unten, feine dunkle Kante, Verlauf von oben, helle Innenkante"""
        a, b = paar(farbe); e = ' fill-rule="evenodd"' if regel else ''
        if y1 is None: y1, y2 = _hoehe(d); y1 -= 1; y2 += 1
        if schatten and not B.klein: s.b += ''.join(f'<path d="{d}" transform="translate(0 {dy})" fill="#0B2036" fill-opacity="{o}" stroke="#0B2036" stroke-opacity="{o}" stroke-width="{w}" stroke-linejoin="round"{e}/>' for dy, w, o in ((1.5, 2, .05), (1.2, 1, .07), (.9, .2, .10)))
        if schatten: s._mass(d, (1.4 if hellton(b) else 1.05)*(1.75 if B.klein else 1)/2)
        if schatten: s.b += f'<path d="{d}" fill="none" stroke="{aussen(b, .4 if hellton(b) else .28)}" stroke-width="{(1.4 if hellton(b) else 1.05)*(1.75 if B.klein else 1)*B.kante:g}" stroke-linejoin="round"/>'
        s.b += f'<path d="{d}" fill="{s.v(a, b, y1, y2)}"{e}/>'
        if licht:
            br = 1.3 if B.klein else .85; i = innen(d, br/2, bool(regel))
            if i: s.n += 1; s.d += f'<linearGradient id="l{s.n}" gradientUnits="userSpaceOnUse" x1="24" y1="{y1:g}" x2="24" y2="{y2:g}">{"".join(f'<stop offset="{q:g}" stop-color="#FFF" stop-opacity="{max(w, grat(misch(a, b, q)) if schatten else 0):g}"/>' for q, w in ((0, licht), (.45, .12), (.75, .12), (1, .34)))}</linearGradient>'; s.b += f'<path d="{i}" fill="none" stroke="url(#l{s.n})" stroke-width="{br}" stroke-linejoin="round"/>'
        return s
    def z(s, d, schatten='#06404E', o=.34, f=W):
        """aufgesetztes Zeichen mit feinem Schatten"""
        if not B.klein: s.b += f'<path d="{d}" transform="translate(0 .9)" fill="{schatten}" fill-opacity="{o}" fill-rule="evenodd"/>'
        s.b += f'<path d="{d}" fill="{f}" fill-rule="evenodd"' + (f' stroke="{f}" stroke-width=".7" stroke-linejoin="round"' if B.klein else '') + '/>'; return s
    def zl(s, d, b, schatten='#06404E', o=.34, fa=W):
        b = b*1.22 if B.klein else b
        for f, t, q in ((schatten, ' transform="translate(0 .9)"', o), (fa, '', 1))[1 if B.klein else 0:]: s.b += f'<path d="{d}"{t} fill="none" stroke="{f}"' + (f' stroke-opacity="{q}"' if q != 1 else '') + f' stroke-width="{b:g}" stroke-linecap="round" stroke-linejoin="round"/>'
        return s
    def l(s, d, f, b, o=1): s._mass(d, b*(1.15 if B.klein else 1)/2); s.b += f'<path d="{d}" fill="none" stroke="{f}" stroke-width="{b*(1.15 if B.klein else 1):g}" stroke-linecap="round" stroke-linejoin="round"' + (f' stroke-opacity="{o}"' if o != 1 else '') + '/>'; return s
    def p(s, d, f, o=1): s.b += f'<path d="{d}" fill="{f}"' + (f' fill-opacity="{o}"' if o != 1 else '') + ' fill-rule="evenodd"/>'; return s
    def rohr(s, d, farbe, b, y1=3, y2=45):
        """runder Bügel oder Draht: dunkle Kante, Verlauf, heller Grat"""
        x, y = paar(farbe); s.l(d, aussen(y, .4 if hellton(y) else .3), b + (2.3 if B.klein else 1.3)).l(d, s.v(misch(x, W, grat(x)), misch(y, W, grat(y)), y1, y2), b); return s if B.klein else s.l(d, W, b*.2, .4)
    def g(s, name, farbe, x=24, y=24, m=1.0, dick=1.0):
        """Zeichen aus G mittig auf (x, y), m = Mass zum 24er-Raster"""
        fa, sch = zeichenfarbe(farbe) if isinstance(farbe, str) else farbe; t = f'translate({n_(x-12*m)} {n_(y-12*m)}) scale({m:g})'
        def teile(f, extra=0): return ''.join(f'<path d="{d}" fill="{f}"' + (f' fill-opacity="{w}"' if art == 'o' else '') + ' fill-rule="evenodd"' + (f' stroke="{f}" stroke-width=".8" stroke-linejoin="round"' if B.klein and art == 'f' else '') + '/>' if art != 'l' else f'<path d="{d}" fill="none" stroke="{f}" stroke-width="{w*dick:g}" stroke-linecap="round" stroke-linejoin="round"/>' for art, d, w in ((*q, None)[:3] for q in G[name]))
        if not B.klein: s.b += f'<g transform="translate(0 .9)" opacity=".34"><g transform="{t}">{teile(sch)}</g></g>'
        s.b += f'<g transform="{t}">{teile(fa)}</g>'; return s
    def t(s, x): s.b += x; return s
    def gr(s, trans, bau):
        """Teilzeichnung verschoben oder verkleinert einsetzen"""
        alt, s.weit = s.weit, 0; s.b += f'<g transform="{trans}">'; bau(s); s.b += '</g>'; m = re.fullmatch(r'translate\((\S+) (\S+)\) scale\((\S+)\)', trans)
        if m: x, y, f = map(float, m.groups()); s.weit = s.weit*f + max(abs(x + 24*f - 24), abs(y + 24*f - 24))
        s.weit = max(alt, min(s.weit, 24)); return s
    def _feld(s): w = min(25, max(23, math.ceil(s.weit*2 + .2)/2)); return f'{24-w:g} {24-w:g} {2*w:g} {2*w:g}'      # so gross wie möglich, ohne etwas abzuschneiden
    def svg(s): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{s._feld() if B.klein else "0 0 48 48"}" width="48" height="48"><defs>{s.d}</defs>{s.b}</svg>\n'
def klein(bau):
    """dieselbe Zeichnung für kleine Grössen"""
    B.klein = True
    try: return bau()
    finally: B.klein = False

# ---------- Weisse Zeichen im 24er-Raster: ('f', Fläche), ('l', Strich, Breite), ('o', Fläche, Deckkraft) ----------
BLASE = 'M5.500 3h13A3.500 3.500 0 0 1 22 6.500v8a3.500 3.500 0 0 1-3.500 3.500H12.500L8.200 21.500c-.7.6-1.700.1-1.700-.8V18h-1A3.500 3.500 0 0 1 2 14.500v-8A3.500 3.500 0 0 1 5.500 3z'
G = dict(
 text=[('f', r(3,5,18,2.8,1.4)+r(3,10.4,18,2.8,1.4)+r(3,15.8,11,2.8,1.4))], ab=[('l','M12 3.500v14M5.500 11L12 17.500 18.500 11',3.6)], film=[('f','M6.500 5.300c0-2.100 2.200-3.300 3.900-2.200l9.900 6.500c1.700 1.100 1.700 3.500 0 4.600l-9.900 6.500c-1.700 1.100-3.900-.1-3.900-2.200z')],
 note=[('l','M9 17.500V6l10.500-2.300v11.500',2.7),('f',k(6.2,17.700,3.6)+'M19.700 15.300a3.400 3.400 0 1 1-6.800 0 3.400 3.400 0 0 1 6.800 0z')],
 bild=[('f','M3.200 20c-1.500 0-2.200-1.600-1.300-2.700l6.600-8.200c.9-1.100 2.600-1.100 3.500 0l4.200 5.300 1.900-2.200c.9-1.100 2.500-1.100 3.400 0l.9 1.100c.9 1.100 1.200 1.900 1.200 3v1c0 1.600-1.100 2.700-2.700 2.700z'),('f',k(18,6,2.7))],
 monitor=[('f',r(2,3.500,20,13.500,3.2)+r(10.5,16,3,3.500,.5)+r(7,18.800,10,2.500,1.250))], welt=[('l',k(12,12,9)+'M3.200 12h17.600M12 3c-5.300 5-5.300 13 0 18M12 3c5.300 5 5.300 13 0 18',2.1)],
 haus=[('f','M10.200 3.300a2.800 2.800 0 0 1 3.600 0l8 6.700c1.300 1.100.6 3-1 3H20v5.500c0 1.500-1 2.500-2.500 2.500H14v-4.500c0-1-.6-1.500-1.500-1.500h-1c-.9 0-1.500.5-1.500 1.500V21H6.500C5 21 4 20 4 18.500V13h-.8c-1.600 0-2.300-1.900-1-3z')],
 spiel=[('f','M7.300 6h9.400c3 0 4.800 1.900 5.300 4.900l.9 5.100c.6 3.200-3 4.900-5 2.500L15.700 16H8.300l-2.200 2.500c-2 2.400-5.600.7-5-2.500l.9-5.100C2.500 7.900 4.300 6 7.300 6zM7 8.700v1.700H5.300v1.900H7V14h1.900v-1.700h1.700v-1.900H8.900V8.700z'+k(16.300,11.300,1.700))],
 person=[('f',k(12,7,4.8)+'M3 19.300c0-4.500 3.800-6.900 9-6.900s9 2.400 9 6.900c0 1.300-.9 2.100-2.200 2.100H5.200C3.900 21.400 3 20.600 3 19.300z')], personen=[('f',k(8.700,7.300,4.2)+'M1 18.800c0-4.200 3.200-6.500 7.700-6.500s7.700 2.300 7.700 6.500c0 1.100-.8 1.800-1.900 1.800H2.900C1.800 20.600 1 19.900 1 18.800z'),('f','M15 4.100a3.500 3.500 0 1 1 .5 6.600c.7-2 .6-4.600-.5-6.600zM17 12.500c3.700-.2 6.200 2 6.200 5.300 0 1-.7 1.700-1.700 1.700h-3.200c.2-2.800-.3-5-1.300-7z')],
 vorlage=[('f','M8 2.500h5c.9 0 1.600.3 2.200.9l3.900 3.900c.6.6.9 1.300.9 2.200v8.500a3.500 3.500 0 0 1-3.500 3.500H8A3.500 3.500 0 0 1 4.500 18V6A3.500 3.500 0 0 1 8 2.500z'+r(8,10.500,8.500,2.1,1.05)+r(8,14.800,6,2.1,1.05))], uhr=[('l',k(12,12,8.800),2.6),('l','M12 7.200V12l3.300 2.100',2.500)],
 stern=[('f','M10.100 3.400c.8-1.600 3-1.600 3.800 0l1.700 3.500 3.900.6c1.700.2 2.400 2.400 1.200 3.600l-2.800 2.700.7 3.900c.3 1.700-1.500 3-3.100 2.200L12 18.100l-3.500 1.800c-1.600.8-3.400-.5-3.100-2.200l.7-3.900-2.800-2.700c-1.200-1.200-.5-3.400 1.200-3.600l3.900-.6z')], wolke=[('f','M6.700 19.500a5.400 5.400 0 0 1-.6-10.760 7 7 0 0 1 13.400 1.560A4.700 4.700 0 0 1 18.500 19.500z')],
 schloss=[('f',r(4,10.300,16,11.200,3.4)+k(12,15.900,2)),('l','M7.700 11V8a4.300 4.300 0 0 1 8.600 0v3',2.6)], offen=[('f',r(4,10.300,16,11.200,3.4)+k(12,15.900,2)),('l','M7.700 11V7.300a4.300 4.300 0 0 1 8.300-1.600',2.6)], code=[('l','M8 6.300L2.700 12 8 17.700M16 6.300l5.300 5.700-5.300 5.700',2.8)],
 mail=[('f','M5.500 4.500h13A3.500 3.500 0 0 1 22 8v8a3.500 3.500 0 0 1-3.500 3.500h-13A3.500 3.500 0 0 1 2 16V8a3.500 3.500 0 0 1 3.500-3.500zM5 7.600c-.6-.4-1.300.5-.8 1l6 4.700c1.100.8 2.500.8 3.600 0l6-4.700c.5-.5-.2-1.400-.8-1l-6 4.300c-.6.4-1.400.4-2 0z')],
 paket=[('f','M11 2.700a2.500 2.500 0 0 1 2 0l7.300 3.300c.9.4.9 1.500 0 1.900L13 11.200a2.500 2.500 0 0 1-2 0L3.700 7.900c-.9-.4-.9-1.500 0-1.900z'),('o','M4 9.700l6 2.800c.6.300 1 .9 1 1.600v6.200c0 .9-.9 1.400-1.700 1.100L4 19c-.8-.4-1.300-1.100-1.300-2v-6.400c0-.8.6-1.200 1.300-.9z',.86),('o','M20 9.700l-6 2.800c-.6.300-1 .9-1 1.600v6.200c0 .9.9 1.400 1.700 1.100L20 19c.8-.4 1.300-1.100 1.300-2v-6.400c0-.8-.6-1.200-1.300-.9z',.7)],
 daten=[('f','M3.500 5.800C3.500 1.500 20.500 1.500 20.500 5.800S3.500 10.100 3.500 5.800zM3.500 9c2.700 3.100 14.300 3.100 17 0v3.300c0 4.400-17 4.400-17 0zM3.500 15.200c2.700 3.100 14.300 3.100 17 0v3.100c0 4.500-17 4.500-17 0z')], projekt=[('f',r(2.5,3,5.400,18,1.9)+r(9.3,3,5.4,10.500,1.9)+r(16.1,3,5.400,14.500,1.9))],
 stift=[('f','M2.900 21.200l1.100-4.900c.1-.6.4-1.100.8-1.500L15.600 3.900a3 3 0 0 1 4.300 0l.4.4a3 3 0 0 1 0 4.300L9.400 19.500c-.4.4-.9.700-1.500.8z')], pinsel=[('f','M20.900 3c1.200 1 1.300 2.700.3 3.900l-7.500 8.900-4.300-3.900 8.200-8.500c.9-1 2.300-1.200 3.300-.4zM7.900 13.200l4.400 4c.2 3.200-2.300 5-5.700 5-2 0-3.700-.5-4.900-1.400 1.900-.6 2.100-1.800 2.300-3.400.3-2.100 1.700-3.900 3.900-4.200z')],
 lesezeichen=[('f','M7.500 2.500h9A2.500 2.500 0 0 1 19 5v14.900c0 1.200-1.400 1.900-2.400 1.100L12 17.300 7.400 21c-1 .8-2.400.1-2.400-1.100V5a2.500 2.500 0 0 1 2.500-2.500z')], schluessel=[('l',k(7.500,16.500,4.300),3),('l','M10.700 13.300L20.500 3.500M16.300 7.700l3 3',3)],
 tabelle=[('f','M5.500 4h5v4.500H3v-2A2.500 2.500 0 0 1 5.500 4zM12.700 4h5.800A2.500 2.500 0 0 1 21 6.500v2h-8.300zM3 10.500h7.500v3.500H3zM12.700 10.500H21v3.500h-8.300zM3 16h7.500v4.500h-5A2.500 2.500 0 0 1 3 18zM12.700 16H21v2a2.500 2.500 0 0 1-2.500 2.500h-5.800z')], diagramm=[('f',r(3,12,5.2,9,1.8)+r(9.400,3,5.2,18,1.8)+r(15.8,8,5.2,13,1.8))],
 folie=[('f',r(2,3,20,13,3)+r(6.800,9,2.4,4,.8)+r(10.800,6,2.4,7,.8)+r(14.800,7.500,2.4,5.500,.8)),('l','M7.500 21l4.500-3.500 4.500 3.500',2.3)], buch=[('f','M11 5.700C8.500 3.900 5.600 3.500 3 3.800c-.9.1-1.500.8-1.500 1.700v11.700c0 1 .8 1.700 1.800 1.600 2.900-.2 5.400.3 7.700 2zM13 5.700c2.500-1.800 5.400-2.200 8-1.900.9.1 1.500.8 1.500 1.700v11.700c0 1-.8 1.700-1.800 1.600-2.900-.2-5.400.3-7.700 2z')],
 drucker=[('f',r(6.5,2.500,11,4.300,1.4)+'M5.300 8.200h13.400A3.300 3.300 0 0 1 22 11.500V15a2.300 2.300 0 0 1-2.300 2.300h-.7v-1.600c0-1-.7-1.700-1.700-1.700H6.700c-1 0-1.700.7-1.700 1.700v1.600h-.7A2.300 2.300 0 0 1 2 15v-3.500a3.300 3.300 0 0 1 3.300-3.300z'+r(6.700,15.700,10.600,6,1.5))],
 podcast=[('f',k(12,10.200,3)+r(10.300,14.500,3.4,7.500,1.7)),('l','M6.700 15.700a7.700 7.700 0 1 1 10.600 0',2.400)], sprache=[('f',BLASE+'M10.700 6.100h2.600l3.500 9h-2.400l-.6-1.800h-3.600l-.6 1.800H7.200zM12 8.700l-1.100 2.900h2.200z')], blase=[('f',BLASE+r(6,7,12,2.200,1.1)+r(6,11.300,7.500,2.200,1.1))],
 telefon=[('f',r(5.500,1.700,13,20.600,3.6)+r(7.800,5,8.400,11.500,.8)+k(12,19.300,1.2))], kacheln=[('f',r(2.500,2.500,8.500,8.500,2.8)+r(13,2.500,8.500,8.500,2.8)+r(2.500,13,8.500,8.500,2.8)+k(17.250,17.250,4.300))], warnung=[('l','M12 4v9.500',4),('f',k(12,19.500,2.500))], kreuz=[('l','M5.500 5.500l13 13M18.500 5.500l-13 13',3.7)],
 haken=[('l','M4 12.700l5.500 5.500L20 6.500',3.8)], terminal=[('l','M4 5.500l6.500 6.500L4 18.500M13 19h7.500',3)], schrift=[('l','M4.500 20.500L12 3.500l7.500 17M7.500 14.500h9',3)], zahnrad=[('f',zahnrund(12,12,10.500,7.900,8,6)+k(12,12,3.400))], formel=[('l','M18.500 3.500H6L13.500 12 6 20.500h12.500',3)],
 kalender=[('f','M5.500 4h13A3.500 3.500 0 0 1 22 7.500V18a3.500 3.500 0 0 1-3.500 3.500h-13A3.500 3.500 0 0 1 2 18V7.500A3.500 3.500 0 0 1 5.500 4z'+r(4.600,9.500,14.800,9.500,1.6)),('f',r(6.800,11.600,3,2.600,.8)+r(12.200,11.600,3,2.600,.8)+r(6.800,15.400,3,2.200,.8)),('l','M7.500 2.500v3M16.500 2.500v3',2.4)],
 palette=[('f','M12 2.200C6.300 2.200 1.800 6.400 1.800 12s4.500 9.800 9.800 9.800c1.700 0 2.500-1.100 2.500-2.400 0-1.500-1.200-1.900-1.200-3.100 0-1.100.9-1.800 2.100-1.800h2.300c3 0 4.900-1.900 4.900-4.700 0-4.300-4.500-7.600-10.200-7.600z'+k(6.500,12.700,1.8)+k(8.300,7.500,1.8)+k(13.300,5.800,1.8)+k(17.700,9,1.8))],
 karte=[('f','M2.700 6.700c0-.8.5-1.500 1.200-1.800L8.200 3v15.200l-3.700 1.700c-.9.4-1.800-.2-1.800-1.200z'),('o','M9.700 3l4.600 2.300v15.700l-4.600-2.300z',.72),('f','M15.800 5.300l3.700-1.700c.9-.4 1.800.2 1.800 1.200v12c0 .8-.5 1.500-1.200 1.800L15.800 20.500z')], disc=[('f',k(12,12,10)+k(12,12,3.300)+k(12,12,1.200))], leer=[],
 plus=[('l','M12 4v16M4 12h16',3.9)], minus=[('l','M4 12h16',3.9)], info=[('l','M12 11v8.500',4),('f',k(12,4.800,2.500))], frage=[('l','M7.300 7.800a4.800 4.800 0 1 1 7.400 4.200c-1.800 1.100-2.700 1.800-2.700 3.300',3.5),('f',k(12,20.300,2.200))], verweis=[('l','M6 18.500L18 6M9 5.500h9.500V15',3.6)], teilen=[('l','M8 10.700l8-4.200M8 13.300l8 4.200',2.4),('f',k(5.700,12,3.600)+k(17.500,5.700,3.6)+k(17.500,18.300,3.6))],
 pause=[('l','M7.700 5v14M16.300 5v14',4)], punkt=[('f',k(12,12,6))], pfeilhoch=[('l','M12 20.500v-14M5.500 13L12 6.500l6.500 6.500',3.6)], strom=[('l','M7 6.700a8 8 0 1 0 10 0M12 2.800v8.500',2.9)], blitz=[('f','M13.700 2.100L4.900 12.300c-.8.900-.2 2 .9 2h4.400l-1.600 6.200c-.3 1.300 1 2 1.900 1l8.700-10.200c.8-.9.2-2-.9-2h-4.400l1.600-6.200c.4-1.300-.9-2-1.800-1z')],
 nadel=[('f','M12 1.800a7.500 7.500 0 0 1 7.500 7.500c0 4.800-4.200 9.300-6.100 11.800a1.800 1.800 0 0 1-2.800 0C8.700 18.600 4.500 14.100 4.500 9.300A7.500 7.500 0 0 1 12 1.800z'+k(12,9.300,2.900))], schild=[('f','M10.900 2.200a3 3 0 0 1 2.200 0l6.200 2.300c1.100.4 1.800 1.300 1.800 2.500v4.700c0 5.200-3 8.600-7.900 10.600a3 3 0 0 1-2.400 0c-4.900-2-7.900-5.400-7.900-10.600V7c0-1.200.7-2.100 1.800-2.500z')],
)
G['netz'], G['datenbank'], G['praesentation'], G['schloss-auf'], G['pfeil-ab'], G['sanduhr'] = G['welt'], G['daten'], G['folie'], G['offen'], G['ab'], G['uhr']

# ---------- Ordner: runder Körper, die Vorderseite steigt nach rechts in einer Welle an ----------
ORDNERFARBEN = dict(blau=('#5EA9FA','#1F5FD0','#2F74D8','#16409A','#FFFFFF','#0B2A66'), gelb=('#FFDC78','#F2A621','#E29A1E','#B96F0A','#6B3F00','#FFF0C2'), tuerkis=('#52C9C4','#0F7F92','#1F98A3','#0A5F72','#FFFFFF','#06404E'),
 indigo=('#8E8BF4','#4A3FC4','#5B52D2','#32298F','#FFFFFF','#1E1766'), smaragd=('#4FCB94','#0F7E54','#1E9A69','#0A5C3D','#FFFFFF','#043D27'), rose=('#F985A6','#CC2F63','#DB4B79','#95204A','#FFFFFF','#5E0F2C'), kupfer=('#FF9F62','#CC5517','#DB6A2C','#943A0C','#FFFFFF','#5C2205'), graphit=('#8D9BAD','#4A586B','#5F6E82','#364252','#FFFFFF','#1B2430'))
# Namen wie „folder-red“ meinen immer diese eine Farbe, gleich welche Ordnerfarbe gewählt ist
FARBORDNER = dict(blau='blau', azur=('#7CD0F6','#2585CF','#3A9BDD','#16609E','#FFFFFF','#0B3A66'), gruen='smaragd', grau='graphit', orange='kupfer', rot=('#FB8B7E','#C93532','#DB4F48','#932221','#FFFFFF','#5A0F10'), lila=('#B79DF5','#6A41C2','#7C55D3','#48288C','#FFFFFF','#2A1360'), pink='rose', gelb='gelb', braun=('#DDB48A','#93613A','#A87346','#6B4322','#FFFFFF','#3E240E'), schiefer=('#66788F','#2A3A50','#3E4F67','#1B283A','#FFFFFF','#0C1420'))
RUECK = 'M4 14.800c0-3.400 2.200-5.600 5.600-5.600h7.200c2.200 0 3.600.6 5 2l.9.9c1.200 1.200 2.400 1.600 4.200 1.600h11.500c3.400 0 5.600 2.200 5.600 5.600V34H4z'
FRONT = 'M3.500 26.300c0-2.700 1.700-4.300 4.300-4.300h9.400c2.200 0 3.600-.6 5-1.900l1.400-1.300c1.300-1.200 2.700-1.700 4.700-1.700h11.200c3.100 0 5 1.900 5 5v13.400c0 3.700-2.300 6-6 6h-29c-3.700 0-6-2.300-6-6z'
Z = dict(text='M16.300 27h15.400a1.300 1.300 0 0 1 0 2.600H16.300a1.300 1.300 0 0 1 0-2.600zM16.300 31.300h15.400a1.300 1.300 0 0 1 0 2.600H16.300a1.300 1.300 0 0 1 0-2.600zM16.300 35.600h9a1.300 1.300 0 0 1 0 2.600h-9a1.300 1.300 0 0 1 0-2.600z',
 bild='M14.300 37.800c-1.300 0-1.900-1.300-1.100-2.300l5.900-7.300c.8-1 2.200-1 3 0l3.600 4.500 1.600-1.900c.8-.9 2.100-.9 2.900 0l4.100 4.700c.8 1 .2 2.300-1 2.300zM31.700 23.700a2.500 2.500 0 1 1 0 5 2.500 2.500 0 0 1 0-5z',
 haus='M22.500 24.200a2.300 2.300 0 0 1 3 0l7.300 6.100c1.100.9.500 2.500-.9 2.500h-.7v3.800c0 1.100-.7 1.800-1.800 1.800h-3v-3.700c0-.8-.5-1.300-1.300-1.300h-2.200c-.8 0-1.300.5-1.300 1.300v3.700h-3c-1.100 0-1.800-.7-1.800-1.800v-3.800h-.7c-1.400 0-2-1.600-.9-2.500z')
def _ordner(o, was, farbe, voll):
    a, b, c, d, f, t = ORDNERFARBEN[farbe] if isinstance(farbe, str) else farbe; o.k(RUECK, (c, d), 9, 34, licht=.5)
    if voll: o.k('M10.500 17c0-1.900 1.100-3 3-3h21c1.900 0 3 1.100 3 3v14h-27z', 'hell', 13, 32, licht=0).l('M15.500 18.300h10', '#8AA0B5', 1.8)
    o.k(FRONT, (a, b), 17, 42)
    if voll: return o.z(r(17.500, 32.600, 13, 3, 1.5), t, .34, f)
    if B.klein and was: return o.g(was, (f, t), 24, 30.4, .96, 1.08)
    if was in Z: o.z(Z[was], t, .34, f)
    elif was in ('ab', 'pfeil-ab'): o.zl('M24 25v11.300M18.600 31.400L24 36.800l5.400-5.400', 3.2, t, .34, f)
    elif was == 'note': o.zl('M21.300 35.200V26l9.600-2v9.300', 2.5, t, .34, f).z(k(18.600, 35.300, 3) + k(28.200, 33.400, 3), t, .34, f)
    elif was: o.g(was, (f, t), 24, 31.2, .7, 1.05)
    return o
def ordner(farbe='blau', was=None, voll=False): return _ordner(B(), was, farbe, voll).svg()

# ---------- Dateien: ganzes Blatt in der Farbe der Art ----------
BLATT = 'M14.500 3h13.300c1.700 0 3 .5 4.200 1.700l6.300 6.300c1.200 1.200 1.700 2.500 1.700 4.200v23.300c0 3.900-2.600 6.500-6.500 6.500h-19C10.600 45 8 42.400 8 38.500v-29C8 5.600 10.600 3 14.500 3z'
OHR = 'M29.500 3.200c1 .2 1.800.7 2.500 1.500l6.300 6.300c.8.700 1.300 1.500 1.500 2.500h-6.300c-2.500 0-4-1.500-4-4z'
DF = dict(rot=('#F4705F','#C72F35','#6B1016'), blau=('#4C9DEE','#1A5CBB','#0B2F66'), gruen=('#45B87B','#117A4B','#063D24'), lila=('#9C82EE','#5A3BB8','#28126B'), azur=('#5BB8EC','#1C76BC','#0A3558'), marine=('#6A93E4','#294C9F','#10255C'), tuerkis=('#4CC0BC','#0F7787','#06404E'), lime=('#97C84F','#51861F','#263F0B'), gelb=('#F7B944','#CC7710','#5C3100'), orange=('#FA9A54','#D05817','#5E2205'),
 pink=('#E078B2','#A73379','#541238'), violett=('#8689EC','#4345B4','#1C1D66'), grau=('#93A4B8','#5A6D85','#1F2C3D'), schiefer=('#64778F','#304259','#0F1A28'), braun=('#CC9D70','#875731','#3E2410'), musik=('#F4905F','#B5437F','#4E123A'), tisch=('#4DC2D3','#206DB8','#0A2F58'))
DZ = dict(text='M15.500 12.800h9a1.300 1.300 0 0 1 0 2.600h-9a1.300 1.300 0 0 1 0-2.600zM15.500 18h17a1.300 1.300 0 0 1 0 2.600h-17a1.300 1.300 0 0 1 0-2.600zM15.500 23.200h17a1.300 1.300 0 0 1 0 2.600h-17a1.300 1.300 0 0 1 0-2.600z',
 pdf='M16.500 12.500h7a2 2 0 0 1 2 2v9.300a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2v-9.300a2 2 0 0 1 2-2zM29 18h3.500a1.300 1.300 0 0 1 0 2.600H29a1.300 1.300 0 0 1 0-2.600zM29 23.200h3.500a1.300 1.300 0 0 1 0 2.600H29a1.300 1.300 0 0 1 0-2.600z',
 tabelle='M15.300 12.500h5.200v4h-7v-2.200a1.800 1.800 0 0 1 1.800-1.800zM22.700 12.500h5.300v4h-5.300zM13.500 18.300h7v3.200h-7zM22.700 18.300h11.800v3.200H22.700zM13.500 23.300h7v4h-5.200a1.800 1.800 0 0 1-1.800-1.800zM22.700 23.300h11.800v2.200a1.800 1.800 0 0 1-1.800 1.800h-10z',
 bild='M15.200 27c-1.200 0-1.800-1.300-1-2.300l5.100-6.500c.7-.9 2-.9 2.700 0l3.200 4 1.500-1.700c.7-.8 1.900-.8 2.600 0l3.700 4.200c.8 1 .2 2.300-1 2.300zM17 11.500a2.300 2.300 0 1 1 0 4.600 2.300 2.300 0 0 1 0-4.600z')
def _blatt(o, f):
    a, b, t = DF[f] if isinstance(f, str) else f; o.k(BLATT, (a, b), 2, 46); o.p(OHR, W, .55); return t
def seite(zeichen, farbe, text='', schrift=None, klein_=False):
    def bau():
        o = B(); t = _blatt(o, farbe); g = 'text' if zeichen in ('vorlage', 'leer') else zeichen
        if B.klein: return o.g(g, (W, t), 24, 27, 1.02, 1.15).svg()
        if text:
            if g in DZ: o.z(DZ[g], t, .3)
            elif G[g]: o.g(g, (W, t), 22.700, 19.500, .74)
            return o.p(r(12, 30.500, 24, 10.500, 4), t, .42).t(schrift(text, 24, 35.750, 6.2, 19.500)).svg()
        return (o.g(g, (W, t), 24, 27, .92) if G.get(g) or g == 'pdf' else o).svg()
    return klein(bau) if klein_ else bau()
# Rakete: ein Programm in einer einzigen Datei (AppImage), eigenes Zeichen
G['rakete'] = [('f', 'M12 1.800c3.700 2.600 5.300 6.100 5.300 10.200v3.600c0 .8-.5 1.300-1.300 1.300H8c-.8 0-1.300-.5-1.300-1.300V12c0-4.100 1.600-7.600 5.300-10.200zM12 7.300a2.300 2.300 0 1 0 0 4.600 2.300 2.300 0 0 0 0-4.600zM5.100 12.300v5.200l-1.900 1.700c-.8.700-1.700.3-1.700-.8v-2c0-.8.2-1.300.8-1.900zM18.900 12.300v5.200l1.900 1.700c.8.700 1.700.3 1.700-.8v-2c0-.8-.2-1.300-.8-1.900zM9.300 18.500h5.400l-1.900 3.600c-.4.700-1.200.7-1.600 0z')]
G['pdf'] = [('f', r(2.5,4,9.5,14,2.4)+r(15,10.5,6.5,2.8,1.4)+r(15,16,6.5,2.8,1.4))]
for _n in ('kiesel_dinge.py', 'kiesel_apps.py'): exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), _n), encoding='utf-8').read(), globals())
