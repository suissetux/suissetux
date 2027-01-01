#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: misst das Logo (Pinguin im Ring) aus der Vorlage aus und schreibt die Umrisse als Kurven. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I vermessen.py <vorlage.png> <masse.json>
import json, math, sys
from PIL import Image
bild = Image.open(sys.argv[1]).convert('RGB'); pix = bild.load()
def farbe(x, y, dy=0):
    "Farbe zwischen den Bildpunkten; Bildpunktmitte bei +0.5"
    x -= .5; y += dy - .5; i, j = math.floor(x), math.floor(y); u, v = x - i, y - j
    return [sum(w * pix[i + a, j + b][k] for a, b, w in ((0, 0, (1 - u) * (1 - v)), (1, 0, u * (1 - v)), (0, 1, (1 - u) * v), (1, 1, u * v))) for k in range(3)]
GRUND = pix[1000, 20]; GRUND_D = pix[1000, 670]; DUNKEL = 650   # die dunkle Fassung liegt 650 Punkte tiefer
abst = lambda a, b: math.sqrt(sum((p - q) ** 2 for p, q in zip(a, b)))

# --- Ring: auf Strahlen von der Mitte aus die beiden Ränder suchen -----------------------------------------------
def kreis(p):
    "Ausgleichskreis (Kåsa)"
    n = len(p); mx = sum(a for a, _ in p) / n; my = sum(b for _, b in p) / n; suu = svv = suv = suuu = svvv = suvv = svuu = 0
    for a, b in p:
        u, v = a - mx, b - my; suu += u * u; svv += v * v; suv += u * v; suuu += u ** 3; svvv += v ** 3; suvv += u * v * v; svuu += v * u * u
    d = suu * svv - suv * suv; uc = ((suuu + suvv) * svv - (svvv + svuu) * suv) / (2 * d); vc = ((svvv + svuu) * suu - (suuu + suvv) * suv) / (2 * d)
    return mx + uc, my + vc, math.sqrt(uc * uc + vc * vc + (suu + svv) / n)
def rand(x0, y0, x1, y1, dy=0, grund=GRUND):
    "erster Übergang vom Grund zur Farbe auf der Strecke, auf halbem Weg zur vollen Farbe"
    n = int(math.hypot(x1 - x0, y1 - y0) * 10); w = [abst(farbe(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, dy), grund) for i in range(n + 1)]
    for i in range(n - 25):
        if w[i] > 25:
            voll = max(w[i:i + 25]); k = next(j for j in range(max(0, i - 12), i + 25) if w[j] >= voll / 2); t = k / n; return x0 + (x1 - x0) * t, y0 + (y1 - y0) * t
    return None
def strahl(w, cx, cy, r): a = math.radians(w); return cx + r * math.sin(a), cy - r * math.cos(a)
cx, cy = 1232.0, 262.0
for _ in range(6):
    p = [q for w in range(50, 300, 3) if (q := rand(*strahl(w, cx, cy, 190), *strahl(w, cx, cy, 130)))]; cx, cy, R = kreis(p)
def baender(w, dy, grund):
    "alle Farbbänder auf einem Strahl von aussen nach innen: (aussen, innen)"
    N = 620; rs = [185 - i * .1 for i in range(N)]; d = [abst(farbe(*strahl(w, cx, cy, r), dy), grund) for r in rs]; v = []; i = 0
    while i < N:
        if d[i] > 45:
            a = i
            while i < N and d[i] > 45: i += 1
            b = i - 1; voll = max(d[a:b + 1]); m = (a + b) // 2
            x = m
            while x > 0 and d[x] > d[min(m, a + 12)] / 2: x -= 1
            y = m
            while y < N - 1 and d[y] > d[max(m, b - 12)] / 2: y += 1
            v.append((rs[x], rs[y], voll))
        i += 1
    return v
ring = []   # Winkel im Uhrzeigersinn ab oben, von der korallenen Spitze (rund 1°) über rechts, unten, links bis zur dunklen Spitze (rund 391°)
for w in range(0, 394):
    v = baender(w % 360, 0, GRUND); v = [b for b in v if b[1] > 128]
    if not v: continue
    # oben liegen zwei Bänder übereinander: innen beginnt der Ring, aussen endet er
    b = v[-1] if w < 60 else v[0]
    if w >= 360 and len(v) < 2 and w < 388: pass
    ring.append((w, b[0], b[1]))
def farbverlauf(dy):
    r = []
    for w, a, b in ring:
        r.append((w, [round(c) for c in farbe(*strahl(w % 360, cx, cy, (a + b) / 2), dy)]))
    return r

# --- Pinguin: Höhenlinien --------------------------------------------------------------------------------------
KOERPER = (195, 205, 227); BAUCH = pix[1250, 330]; FLUEGEL = pix[1170, 350]
achse = [k - g for k, g in zip(KOERPER, GRUND)]; lang = sum(a * a for a in achse)
def t(x, y): return sum((c - g) * a for c, g, a in zip(pix[x, y], GRUND, achse)) / lang
X0, Y0, X1, Y1 = 1125, 125, 1345, 410
feld = {(x, y): t(x, y) for x in range(X0, X1 + 1) for y in range(Y0, Y1 + 1)}
def linien(stufe):
    "Höhenlinien des Feldes als verkettete Punktfolgen"
    nach = {}
    def q(a, b): u, v = feld[a], feld[b]; s = (stufe - u) / (v - u); return (round(a[0] + s * (b[0] - a[0]) + .5, 4), round(a[1] + s * (b[1] - a[1]) + .5, 4))
    for x in range(X0, X1):
        for y in range(Y0, Y1):
            e = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)]; o = [feld[p] >= stufe for p in e]; s = [q(e[i], e[(i + 1) % 4]) for i in range(4) if o[i] != o[(i + 1) % 4]]
            for i in range(0, len(s), 2): nach.setdefault(s[i], []).append(s[i + 1]); nach.setdefault(s[i + 1], []).append(s[i])
    aus = []
    while nach:
        st = next((p for p in nach if len(nach[p]) == 1), next(iter(nach))); k = [st]
        while True:
            n = nach.get(k[-1]);
            if not n: nach.pop(k[-1], None); break
            b = n.pop(); nach[b].remove(k[-1])
            if not n: nach.pop(k[-1])
            k.append(b)
        if len(k) > 12: aus.append(k)
    return aus
json.dump(dict(mitte=(cx, cy, R), ring=ring, hell=farbverlauf(0), dunkel=farbverlauf(DUNKEL), aussen=linien(.5), bauch=linien(.65), fluegel=linien(.85),
    farben=dict(hell=dict(koerper=pix[1200, 160], bauch=pix[1250, 330], gesicht=pix[1245, 210], fluegel=pix[1170, 350], grund=GRUND), dunkel=dict(koerper=pix[1200, 810], bauch=pix[1250, 980], gesicht=pix[1245, 860], fluegel=pix[1170, 1000], grund=GRUND_D))), open(sys.argv[2], 'w'))
print('Mitte', round(cx, 2), round(cy, 2), 'Radius', round(R, 2), 'Ring', len(ring), ring[0], ring[90], ring[180], ring[270], ring[-1])
