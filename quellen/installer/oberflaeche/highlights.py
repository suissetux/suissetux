#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Bilder der ersten drei Seiten der Bilderschau: echte Aufnahmen, je Sprache eine.   SPDX: GPL-3.0-or-later
#   highlights.py <Ordner mit tisch-de.png, tisch-fr.png …> [tisch|info|scan|calc …]
# tisch-*.png:  Bildschirmfoto mit offenem Startmenü und Wetterkarte aus einer Test-VM, aus vm/helfer/bilder.sh (Name im Konto neutral, etwa „Alex Muster“)
# Sui-Systeminfo: quellen/systeminfo, Test „installerbild“ (--ignored)  ->  arbeit/bilder-installer/<sprache>
# Sui-Scanner und Sui-Calc: ihre Bildtests                              ->  arbeit/bilder-scanner, arbeit/bilder-rechner/alle
# ordner: Ordner in den acht Farben aus dem Symbolsatz
# motive: Hintergrundbilder (hell, dunkel und weichgezeichnet für das Glas) und das Bootmenü ohne Einträge, aus quellen/desktop und quellen/boot
# Die Sprache der App-Bilder bestimmt LC_ALL beim Test (de_CH, fr_CH, it_CH, en_GB).
import os, shutil, sys
from PIL import Image, ImageFilter
H = os.path.dirname(os.path.abspath(__file__)); A = H + '/../../../arbeit'; Z = H + '/ui/bilder/dia'
def ab(bild, breite, name):
    b = bild.convert('RGB'); b.resize((breite, round(b.height * breite / b.width)), Image.LANCZOS).save(f'{Z}/{name}.jpg', quality=88, subsampling=0, optimize=True)
NUR = sys.argv[2:]  # z. B. „info“: nur diese Bilder neu
if not NUR or 'ordner' in NUR:
    for f in ('blau', 'indigo', 'smaragd', 'rose', 'kupfer', 'graphit', 'tuerkis', 'gelb'): shutil.copyfile(f'{H}/../../grafik/aus/symbole/suissetux{"" if f == "blau" else "-" + f}/places/48/folder.svg', f'{Z}/ordner-{f}.svg')
if not NUR or 'motive' in NUR:
    for n, q in (('berge', 'SuisseTux-Berge'), ('stroemung', 'SuisseTUX-Stroemung')):
        for a, o in (('hell', 'images'), ('dunkel', 'images_dark')): ab(Image.open(f'{H}/../../desktop/hintergrund/{q}/contents/{o}/5120x2880.jpg'), 916, f'{n}-{a}')
    g = Image.open(f'{Z}/berge-hell.jpg').convert('RGB'); ab(g.filter(ImageFilter.GaussianBlur(g.width / 38)), 458, 'berge-glas')
    b = Image.open(f'{H}/../../boot/grub/hintergrund.png').convert('RGBA'); k = Image.open(f'{H}/../../boot/grub/kopf.png').convert('RGBA'); b.alpha_composite(k, (760, 77)); ab(b.crop((260, 40, 1660, 762)), 916, 'bootmenue')
if NUR and not set(NUR) & {'tisch', 'info', 'scan', 'calc'}: sys.exit()
for s in ('de', 'fr', 'it', 'en'):
    o = lambda a: A + a + ('' if s == 'de' else '/' + s)
    if not NUR or 'tisch' in NUR: t = Image.open(f'{sys.argv[1]}/tisch-{s}.png'); ab(t.crop((t.width // 96, t.height * 23 // 216, t.width, t.height)), 916, 'h-tisch-' + s)  # unter dem ersten Symbol samt zweizeiligem Namen (Italienisch), sonst wäre er angeschnitten
    if not NUR or 'info' in NUR: i = Image.open(f'{A}/bilder-installer/{s}/systeminfo-tiny-skia.png'); ab(i, 720, 'h-info-' + s); ab(i.crop((1090, 470, 1706, 1002)), 440, 'h-karte-' + s)
    if not NUR or 'scan' in NUR: ab(Image.open(o('/bilder-scanner') + '/hell-03-seiten-tiny-skia.png'), 680, 'h-scan-' + s)
    if not NUR or 'calc' in NUR: ab(Image.open(o('/bilder-rechner/alle') + '/hell-01-standard-tiny-skia.png'), 264, 'h-calc-' + s)
