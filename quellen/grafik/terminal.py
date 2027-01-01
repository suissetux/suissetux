#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: Logo für die Übersicht im Terminal (fastfetch) aus gewöhnlichen Zeichen, wie man es von neofetch kennt. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I terminal.py flaechen <bild.svg>   schreibt die Umrisse in Kennfarben; daraus macht werkzeug svg2png ein PNG
#         python3 -I terminal.py zeichen <bild.png> <logo.txt> [spalten]
# $1 bis $9 sind die Farben aus desktop/terminal/config.jsonc: 1 Ring-Ende (Schriftfarbe des Terminals), 2 bis 6 Ringfarben, 7 Körper, 8 Bauch und Gesicht, 9 Flügel
import json, math, os, sys
KENN = {1: (255, 0, 0), 2: (0, 255, 0), 3: (0, 0, 255), 4: (255, 255, 0), 5: (255, 0, 255), 6: (0, 255, 255), 7: (255, 255, 255), 8: (128, 0, 0), 9: (0, 128, 0)}
if sys.argv[1] == 'flaechen':
    F = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'identitaet/formen.json'))); mx, my = F['mitte']; R = F['ring']; c = lambda n: '#%02x%02x%02x' % KENN[n]
    def pkt(w, i): r = R[min(len(R) - 1, w - 1)][i]; t = math.radians(w); return f'{mx + r * math.sin(t):.2f} {my - r * math.cos(t):.2f}'
    def teil(a, b): w = range(a, b + 1); return 'M' + 'L'.join([pkt(x, 0) for x in w] + [pkt(x, 1) for x in reversed(w)]) + 'Z'
    o = ''.join(f'<path d="{F[n]}" fill="{c(k)}"/>' for n, k in (('umriss', 7), ('fluegel', 9), ('bauch', 8), ('gesicht', 8)))
    o += ''.join(f'<path d="{teil(a, b)}" fill="{c(k)}"/>' for a, b, k in ((1, 50, 2), (50, 90, 3), (90, 130, 4), (130, 170, 5), (170, 215, 6), (215, 390, 1)))
    open(sys.argv[2], 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 256 256" shape-rendering="crispEdges">{o}</svg>'); sys.exit()
from PIL import Image
n = int(sys.argv[4]) if len(sys.argv) > 4 else 36; h = n // 2; b = Image.open(sys.argv[2]).convert('RGBA'); W = b.width; px = b.load(); nach = {v: k for k, v in KENN.items()}
VOLL = {7: 'M', 8: ':', 9: 'N'}; zeilen = []
for z in range(h):
    zeile, alt = '', None
    for s in range(n):
        # 8 x 16 Proben je Zeichen, getrennt nach oberer und unterer Hälfte
        oben, unten = {}, {}
        for j in range(16):
            for i in range(8):
                f = px[int((s + (i + .5) / 8) * W / n), int((z + (j + .5) / 16) * W / h)]; k = nach.get(f[:3]) if f[3] > 127 else None
                if k: d = oben if j < 8 else unten; d[k] = d.get(k, 0) + 1
        alle = {k: oben.get(k, 0) + unten.get(k, 0) for k in {*oben, *unten}}; ring = sum(v for k, v in alle.items() if k < 7); voll = sum(alle.values())
        if voll < 30: zeile += ' '; continue
        # Der Ring ist schmal und geht vor, sonst bekäme er Lücken
        wahl = {k: v for k, v in alle.items() if (k < 7) == (ring >= 30)}; k = max(wahl, key=wahl.get); o, u = (sum(v for q, v in d.items() if (q < 7) == (k < 7)) / 64 for d in (oben, unten))
        c = '"' if o > .35 and u < .2 else '.' if u > .35 and o < .2 else VOLL.get(k, '#')
        if k != alt: zeile += f'${k}'; alt = k
        zeile += c
    zeilen.append(zeile.rstrip())
while zeilen and not zeilen[0]: zeilen.pop(0)
while zeilen and not zeilen[-1]: zeilen.pop()
open(sys.argv[3], 'w', encoding='utf-8').write('\n'.join(zeilen) + '\n'); print(len(zeilen), 'Zeilen,', n, 'Spalten')
