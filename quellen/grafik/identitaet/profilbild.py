#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Profilbild (GitHub zeigt es rund). Aufruf: python3 -I profilbild.py <zielordner> [berge-ebene.png]   SPDX: GPL-3.0-or-later
import base64, io, os, sys
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.dirname(H)); import logo
Z = sys.argv[1]; berge = ''
if len(sys.argv) > 2:
    from PIL import Image
    b = Image.open(sys.argv[2]).crop((300, 780, 300 + 2100, 780 + 1100)).resize((1400, 733), Image.LANCZOS); o = io.BytesIO(); b.save(o, 'PNG'); berge = f'<image href="data:image/png;base64,{base64.b64encode(o.getvalue()).decode()}" x="-120" y="690" width="1264" height="662"/>'
NACHT = '<defs><linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#12132B"/><stop offset="1" stop-color="#232158"/></linearGradient><radialGradient id="m"><stop offset="0" stop-color="#5A54C4" stop-opacity=".55"/><stop offset="1" stop-color="#3A3690" stop-opacity="0"/></radialGradient></defs><rect width="1024" height="1024" fill="url(#h)"/><circle cx="512" cy="512" r="512" fill="url(#m)"/>'
TAG = '<defs><linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF"/><stop offset="1" stop-color="#E4E7FF"/></linearGradient></defs><rect width="1024" height="1024" fill="url(#h)"/>'
def w(n, grund, art, d, x, y, davor=''): open(os.path.join(Z, n), 'w').write(f'<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">{grund}{davor}<g transform="translate({x - d / 2} {y - d / 2}) scale({d / 256})">{logo.inhalt(art, .8)}</g></svg>')
w('profil-nacht.svg', NACHT, 'nacht', 780, 512, 512); w('profil-tag.svg', TAG, 'hell', 780, 512, 512)
if berge: w('profil-berge.svg', NACHT, 'nacht', 600, 512, 440, berge)
