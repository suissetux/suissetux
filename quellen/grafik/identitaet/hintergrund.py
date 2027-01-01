#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux: baut das Hintergrundbild ab Werk (SuisseTux Berge, hell und dunkel) aus der Vorlage. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I hintergrund.py <SuisseTux-Berge.zip> <desktop/hintergrund>
import io, json, os, sys, zipfile
from concurrent.futures import ProcessPoolExecutor
from PIL import Image
Z = os.path.join(sys.argv[2], 'SuisseTux-Berge')
def eins(n):
    teil, datei = n.split('/')[-2:]; b = Image.open(io.BytesIO(zipfile.ZipFile(sys.argv[1]).read(n))).convert('RGB'); o = f'{Z}/contents/{teil}'; os.makedirs(o, exist_ok=True)
    # Volle Farbauflösung und wenig Verlust: Die weichen Verläufe zeigen sonst Stufen
    b.save(f'{o}/{datei[:-4]}.jpg', quality=95, subsampling=0, optimize=True)
    if datei == '3840x2400.png': b.resize((500, 312), Image.LANCZOS).save(f"{Z}/contents/screenshot{'_dark' if teil == 'images_dark' else ''}.jpg", quality=92, subsampling=0)
    return n
if __name__ == '__main__':
    with ProcessPoolExecutor(6) as p: print(len(list(p.map(eins, [n for n in zipfile.ZipFile(sys.argv[1]).namelist() if '/images' in n and n.endswith('.png')]))), 'Bilder')
    json.dump({'KPlugin': {'Authors': [{'Name': 'SuisseTux'}], 'Id': 'SuisseTux-Berge', 'License': 'GPL-3.0-or-later', 'Name': 'SuisseTux Mountains', 'Name[de]': 'SuisseTux Berge', 'Name[fr]': 'SuisseTux Montagnes', 'Name[it]': 'SuisseTux Montagne'}}, open(f'{Z}/metadata.json', 'w'), ensure_ascii=False, indent=1)
