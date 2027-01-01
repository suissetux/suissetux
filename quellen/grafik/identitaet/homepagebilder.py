#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: Bilder der Homepage aus den Bergen (Ebenen aus berge.py, Himmel aus himmel.py). SPDX: GPL-3.0-or-later
# Aufruf: python3 homepagebilder.py <berge-ebene-dunkel.png> <berge-ebene-hell.png> <himmel-dunkel.png> <svg2png> <quellenordner>
import base64, io, os, subprocess, sys, tempfile
from PIL import Image
Q = sys.argv[5]; Z = f'{Q}/homepage'; sys.path.insert(0, f'{Q}/grafik'); sys.dont_write_bytecode = True; import logo
for p, n in ((sys.argv[1], 'nacht'), (sys.argv[2], 'tag')):
    b = Image.open(p).convert('RGBA'); b = b.crop((0, 780, 5120, 2880)).resize((2560, 1050), Image.LANCZOS); b.save(f'{Z}/berge-{n}.webp', quality=86, method=6)
# Vorschau beim Teilen eines Verweises: 1200 x 630
h = Image.open(sys.argv[3]).convert('RGB').resize((1200, 675), Image.LANCZOS).crop((0, 0, 1200, 630)); o = io.BytesIO(); h.save(o, 'PNG'); b = base64.b64encode(o.getvalue()).decode()
with tempfile.TemporaryDirectory() as t:
    open(f'{t}/t.svg', 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1200" height="630" viewBox="0 0 1200 630"><image width="1200" height="630" xlink:href="data:image/png;base64,{b}"/><g transform="translate(790 36) scale(.94)">{logo.inhalt("nacht", 1)}</g>{logo.schriftzug(80, 150, 92, logo.SCHNEE)}</svg>')
    subprocess.run([sys.argv[4], f'{Q}/schrift', f'{t}/t.svg', f'{t}/t.png'], check=True); Image.open(f'{t}/t.png').convert('RGB').save(f'{Z}/teilen.jpg', quality=88)
