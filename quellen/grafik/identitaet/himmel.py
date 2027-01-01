#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: nimmt das Logo aus dem Himmel der SuisseTux-Berge. Übrig bleibt die Landschaft für Bootmenü, Startbild, Installer und Anmeldung,
# wo das Logo gross und beweglich darüber steht. Aufruf: python3 -I himmel.py <berge-5120x2880.png> <aus.png>. SPDX: GPL-3.0-or-later
import math, random, sys
from PIL import Image
b = Image.open(sys.argv[1]).convert('RGB'); p = b.load(); MX, MY, R = 3988, 571, 238; zufall = random.Random(1)
# Der Himmel ist ein weicher Schein: Werte am Rand und Steigung nach aussen messen, nach innen als Kuppel fortsetzen. Zufall unter einer Stufe verhindert Farbringe
def mittel(d, g): x, y = MX + d * math.sin(g), MY - d * math.cos(g); q = [p[int(x) + i, int(y) + j] for i in range(-4, 5) for j in range(-4, 5)]; return [sum(c[k] for c in q) / len(q) for k in range(3)]
N = 72; rand = [mittel(R + 6, 2 * math.pi * i / N) for i in range(N)]; fern = [mittel(R + 66, 2 * math.pi * i / N) for i in range(N)]
mitte = [sum(a[k] + (a[k] - f[k]) / 60 * R / 2 for a, f in zip(rand, fern)) / N for k in range(3)]
for y in range(MY - R, MY + R + 1):
    for x in range(MX - R, MX + R + 1):
        d = math.hypot(x - MX, y - MY)
        if d > R: continue
        g = math.atan2(x - MX, MY - y) % (2 * math.pi) / (2 * math.pi) * N; i = int(g) % N; t = g % 1; q = (d / R) ** 2
        p[x, y] = tuple(int(mitte[k] * (1 - q) + (rand[i][k] * (1 - t) + rand[(i + 1) % N][k] * t) * q + zufall.random()) for k in range(3))
b.save(sys.argv[2])
