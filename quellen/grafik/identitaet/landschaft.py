#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: Landschaft ohne Logo für Anmeldung, Sperrbildschirm, Willkommen und Installer. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I landschaft.py <leer-hell.png> <leer-dunkel.png> <ebene-hell.png> <ebene-dunkel.png> <quellen>   (leer-* entstehen mit himmel.py, ebene-* mit berge.py)
import os, sys
from PIL import Image, ImageFilter
H, D = (Image.open(p).convert('RGB') for p in sys.argv[1:3]); EH, ED = (Image.open(p).convert('RGBA') for p in sys.argv[3:5]); Q = sys.argv[5]; SPERRE = 'schale/daten/wurzel/usr/share/plasma/shells/org.suissetux.sperre/contents/lockscreen'
# Ganze Grösse, damit es auch auf 5120 Punkten scharf ist; volle Farbauflösung, sonst zeigen die weichen Verläufe Stufen
for b, n in ((D, 'anmeldung/suissetux/landschaft.jpg'), (H, f'{SPERRE}/landschaft-hell.jpg'), (D, f'{SPERRE}/landschaft-dunkel.jpg')):
    p = os.path.join(Q, n); b.save(p, quality=86, subsampling=0, optimize=True); print(n, os.path.getsize(p) // 1024, 'KB')
# Willkommen: Himmel und Berge getrennt, dazwischen geht das Logo auf. Der Himmel reicht hinter die Berge, denn sie bewegen sich ein wenig
def himmel(b):
    k = b.resize((1280, 720), Image.LANCZOS); p = k.load(); grenze = round(720 * .27)
    for x in range(1280):
        y = grenze
        while y < 718 and sum(abs(i - j) for i, j in zip(p[x, y], p[x, y + 2])) < 9: y += 1
        f = p[x, max(0, y - 6)]
        for z in range(max(0, y - 6), 720): p[x, z] = f
    return k.filter(ImageFilter.GaussianBlur(9))
OBEN = .26   # darüber ist nur Himmel
for a, b, e in (('hell', H, EH), ('dunkel', D, ED)):
    himmel(b).save(os.path.join(Q, f'willkommen/bilder/himmel-{a}.webp'), quality=96, method=6)
    w, h = e.size; e = e.crop((0, round(h * OBEN), w, h))
    for g, n in ((1400, ''), (2800, '-gross')):
        p = os.path.join(Q, f'willkommen/bilder/berge-{a}{n}.webp'); e.resize((g, round(e.height * g / w)), Image.LANCZOS).save(p, quality=90, method=6, alpha_quality=95); print(p[-32:], os.path.getsize(p) // 1024, 'KB')

# Installer: nur der Ausschnitt am Fuss der linken Seite. Bei 1750 Punkten Bildbreite liegt ihre Mitte bei 730; so breit wie auf sehr breiten Bildschirmen nötig
k = 5120 / 1750; x = 730 * k; a = ED.crop((round(x - 500 * k), 780, round(x + 500 * k), 780 + round(248 * k))); p = os.path.join(Q, 'installer/oberflaeche/ui/bilder/berge.png')
a = a.resize((2400, round(a.height * 2400 / a.width)), Image.LANCZOS); a.save(p, optimize=True); print('berge.png', a.size, os.path.getsize(p) // 1024, 'KB')
