#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: löst die Berge als eigene Ebene aus dem Himmel (durchsichtiger Himmel), für Bilder mit anderem Ausschnitt. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I berge.py <berge-5120x2880.png> <aus.png>   (das Logo im Himmel stört nicht)
import sys
from PIL import Image
b = Image.open(sys.argv[1]).convert('RGB'); W, H = b.size; p = b.load(); m = Image.new('L', (W, H), 255); q = m.load(); logo = (3760, 340, 4215, 800); grat = []
for x in range(W):
    # von oben her: der Grat ist dort, wo sich die Farbe innert weniger Bildpunkte klar vom Himmel löst
    y = 780
    while y < H:
        if logo[0] < x < logo[2] and y < logo[3]: y = logo[3]
        a, c = p[x, y], p[x, y + 6]
        if sum(abs(i - j) for i, j in zip(a, c)) > 22: break
        y += 2
    grat.append(y)
for x in range(W):   # einzelne Ausreisser glätten, dann genau auf die Kante legen
    y = sorted(grat[max(0, x - 4):x + 5])[len(grat[max(0, x - 4):x + 5]) // 2]; h = p[x, y - 3]; v = p[x, min(H - 1, y + 14)]; n = sum((i - j) ** 2 for i, j in zip(v, h)) or 1
    for k in range(0, y + 14): q[x, k] = 0 if k < y - 3 else max(0, min(255, round(255 * sum((i - j) * (u - j) for i, j, u in zip(v, h, p[x, k])) / n * 1.15)))
b.putalpha(m); b.save(sys.argv[2], compress_level=3); print('Grat von', min(grat), 'bis', max(grat))
