#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: macht aus den Messpunkten (vermessen.py) glatte Bézierkurven für das Logo. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I formen.py <masse.json> <formen.json>. Ergebnis im Feld 0 0 256 256, Mitte des Rings bei 128 128
import json, math, sys
m = json.load(open(sys.argv[1])); cx, cy, _ = m['mitte']
# --- Kurven einpassen (Verfahren von Schneider) ---
sub = lambda a, b: (a[0] - b[0], a[1] - b[1]); add = lambda a, b: (a[0] + b[0], a[1] + b[1]); mal = lambda a, s: (a[0] * s, a[1] * s); dot = lambda a, b: a[0] * b[0] + a[1] * b[1]
def norm(a): l = math.hypot(*a) or 1; return (a[0] / l, a[1] / l)
def bez(c, t): u = 1 - t; return tuple(u ** 3 * c[0][i] + 3 * u * u * t * c[1][i] + 3 * u * t * t * c[2][i] + t ** 3 * c[3][i] for i in (0, 1))
def einpassen(p, t1, t2, tol):
    if len(p) == 2: d = math.dist(*p) / 3; return [(p[0], add(p[0], mal(t1, d)), add(p[1], mal(t2, d)), p[1])]
    u = [0.]
    for a, b in zip(p, p[1:]): u.append(u[-1] + math.dist(a, b))
    u = [x / u[-1] for x in u]
    for runde in range(24):
        c = [[0, 0], [0, 0]]; x = [0, 0]
        for q, t in zip(p, u):
            b0, b1, b2, b3 = (1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3; a1, a2 = mal(t1, b1), mal(t2, b2); r = sub(q, add(mal(p[0], b0 + b1), mal(p[-1], b2 + b3)))
            c[0][0] += dot(a1, a1); c[0][1] += dot(a1, a2); c[1][1] += dot(a2, a2); x[0] += dot(a1, r); x[1] += dot(a2, r)
        c[1][0] = c[0][1]; det = c[0][0] * c[1][1] - c[0][1] ** 2; l = math.dist(p[0], p[-1])
        al, ar = ((x[0] * c[1][1] - x[1] * c[0][1]) / det, (c[0][0] * x[1] - c[1][0] * x[0]) / det) if abs(det) > 1e-12 else (0, 0)
        if al < l * 1e-3 or ar < l * 1e-3: al = ar = l / 3
        k = (p[0], add(p[0], mal(t1, al)), add(p[-1], mal(t2, ar)), p[-1]); f = [math.dist(bez(k, t), q) for q, t in zip(p, u)]; j = max(range(len(p)), key=lambda i: f[i])
        if f[j] < tol: return [k]
        if f[j] > tol * 12: break
        neu = []
        for q, t in zip(p, u):
            d = sub(bez(k, t), q); d1 = [3 * sum((s * (k[i + 1][z] - k[i][z])) for i, s in enumerate(((1 - t) ** 2, 2 * t * (1 - t), t * t))) for z in (0, 1)]; d2 = [6 * ((1 - t) * (k[2][z] - 2 * k[1][z] + k[0][z]) + t * (k[3][z] - 2 * k[2][z] + k[1][z])) for z in (0, 1)]
            n = dot(d1, d1) + dot(d, d2); neu.append(min(1, max(0, t - dot(d, d1) / n)) if n else t)
        u = neu
    j = min(max(j, 2), len(p) - 3) if len(p) > 5 else len(p) // 2; w = min(6, j, len(p) - 1 - j); t = norm(sub(p[j - w], p[j + w]))
    return einpassen(p[:j + 1], t1, t, tol) + einpassen(p[j:], mal(t, -1), t2, tol)
def glatt(p, n=3):
    "leichtes Glätten gegen das Raster, Enden bleiben"
    for _ in range(n): p = [p[0]] + [((a[0] + 2 * b[0] + c[0]) / 4, (a[1] + 2 * b[1] + c[1]) / 4) for a, b, c in zip(p, p[1:], p[2:])] + [p[-1]]
    return p
def gerade(p, ende):
    "Richtung am Anfang (0) oder Ende (1) eines Stücks, über rund 5 Bildpunkte"
    q = p[:8] if ende == 0 else p[::-1][:8]; return q[0], norm(sub(q[-1], q[0]))
def schnitt(a, b):
    (p, r), (q, s) = a, b; d = r[0] * s[1] - r[1] * s[0]
    if abs(d) < .15: return ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
    t = ((q[0] - p[0]) * s[1] - (q[1] - p[1]) * s[0]) / d; x = add(p, mal(r, t)); return x if math.dist(x, p) < 9 else ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
K = 250 / 343.4; VX, VY = 1231.85, 256.3   # Mitte des umschliessenden Rechtecks
E = lambda p: (128 + (p[0] - VX) * K, 128 + (p[1] - VY) * K)
def pfad(stuecke, zu=True):
    s = ''; letzter = None
    for st in stuecke:
        for k in st:
            k = [E(q) for q in k]
            if letzter is None: s += 'M%.2f %.2f' % k[0]
            elif math.dist(letzter, k[0]) > .02: s += 'L%.2f %.2f' % k[0]
            s += 'C%.2f %.2f %.2f %.2f %.2f %.2f' % (*k[1], *k[2], *k[3]); letzter = k[3]
    return s + ('Z' if zu else '')
def kurve(p, tol): p = glatt(p); return einpassen(p, norm(sub(p[min(5, len(p) - 1)], p[0])), norm(sub(p[-min(6, len(p))], p[-1])), tol)
def bis_rand(t, ende):
    'verlängert ein Stück, bis es auf der Unterkante liegt'
    p, r = gerade(t, ende); r = mal(r, -1)
    for i in range(400):
        q = add(p, mal(r, i * .05)); w = math.degrees(math.atan2(q[0] - cx, cy - q[1])) % 360; j = int(w) - 1
        if math.dist(q, (cx, cy)) >= innen[j] + (innen[j + 1] - innen[j]) * (w % 1) - spalt: return q
    return p
def stuecke(p, schnitte, tol=.28, weg=3):
    "zwischen den Ecken einpassen; die Ecken selbst aus den Verlängerungen, weil das Raster sie rundet"
    teile = [p[a + weg:b - weg + 1] for a, b in zip(schnitte, schnitte[1:])]; ecke = [None] * (len(teile) + 1)
    for i in range(1, len(teile)): ecke[i] = schnitt(gerade(teile[i - 1], 1), gerade(teile[i], 0))
    aus = []
    for i, t in enumerate(teile):
        a = ecke[i] or bis_rand(t, 0); b = ecke[i + 1] or bis_rand(t, 1); aus.append(kurve([a] + t + [b], tol))
    return aus
polar = lambda w, r: (cx + r * math.sin(math.radians(w)), cy - r * math.cos(math.radians(w)))
# --- Ring: Radien je Grad. An den Spitzen misst der Strahl schon die Rundung, darum dort verlängern ---
ring = {w: (a, b) for w, a, b in m['ring'] if 4 <= w <= 388}
def weich(v, n=14):
    for _ in range(n): v = [v[0]] + [(a + 2 * b + c) / 4 for a, b, c in zip(v, v[1:], v[2:])] + [v[-1]]
    return v
W = list(range(1, 391)); R = []
for i in (0, 1):
    v = [ring[w][i] for w in range(4, 389)]; a = (v[12] - v[0]) / 12; b = (v[-1] - v[-5]) / 4; R.append(weich([v[0] - a * k for k in (3, 2, 1)] + v + [v[-1] + b * k for k in (1, 2)]))
aussen, innen = R; spalt = 3.1   # Luft zwischen Pinguin und Ring
def bogen(von, bis, tiefer=()):
    "Unterkante des Pinguins dem Ring entlang, von einem Punkt zum andern; unter Bauch und Flügel etwas höher, damit keine Farbe durchscheint"
    w = lambda p: math.degrees(math.atan2(p[0] - cx, cy - p[1])) % 360
    a, b = w(von), w(bis); n = max(2, round(abs(b - a) / 2)); s = ''
    for i in range(n + 1):
        x = a + (b - a) * i / n; j = min(len(innen) - 2, int(x) - 1); r = innen[j] + (innen[j + 1] - innen[j]) * (x % 1) - spalt - (1.4 if any(u + 1.5 < x < v - 1.5 for u, v in tiefer) else 0); s += 'L%.2f %.2f' % E(polar(x, r))
    return s, (min(a, b), max(a, b))
# --- Pinguin ---
def schleife(s, n): return [tuple(q) for q in next(l for l in m[s] if l[0] == l[-1] and abs(len(l) - n) < 3)[:-1]]
def unten_zu(st, tiefer=()): t, w = bogen(st[-1][-1][-1], st[0][0][0], tiefer); return pfad(st, False) + t + 'Z', w
k = schleife('aussen', 1307); k = k[1304:] + k; v = len(k) - 1304
bauch, wb = unten_zu(stuecke(k, [745 + v, 945 + v, 1161 + v])); fluegel, wf = unten_zu(stuecke(schleife('fluegel', 1709), [1457, 1565, 1671])); umriss, _ = unten_zu(stuecke(k, [0, 389 + v, 460 + v, 512 + v, 717 + v]), (wb, wf))
g = schleife('aussen', 205); g = g[174:] + g[:174]; t = g[4:-4]; sp = schnitt(gerade(t, 0), gerade(t, 1)); gesicht = pfad([kurve([sp] + t + [sp], .22)])
json.dump(dict(feld=256, mitte=[round(q, 3) for q in E((cx, cy))], umriss=umriss, bauch=bauch, gesicht=gesicht, fluegel=fluegel, ring=[[round(a * K, 3), round(b * K, 3)] for a, b in zip(aussen, innen)]), open(sys.argv[2], 'w'), separators=(',', ':'))
print({n: len(x) for n, x in dict(umriss=umriss, bauch=bauch, gesicht=gesicht, fluegel=fluegel).items()}, 'Grad', len(W))
