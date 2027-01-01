#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – schreibt die Bilder, die unsere eigenen Programme eingebaut haben (Crate quellen/symbole), und die des Installers.
#   symbole/bilder/kiesel/<gruppe>/<name>.svg          neuer Satz; „<name>+<farbe>.svg“ = dasselbe Bild mit Ordner in dieser Farbe
#   symbole/bilder/<satz>/thema/<name>.svg             wichtigste Themenbilder als Rückfall, falls das Symbolthema auf der Platte fehlt
#   installer/oberflaeche/ui/bilder, kalender/…        immer Kiesel mit blauen Ordnern: vor der Anmeldung gibt es noch keine Wahl
# Klassisch Modern selbst kommt aus schale_symbole.py, scanner_symbole.py, rechner_symbole.py und dialoge_symbole.py.
# Aufruf: python3 -I bilder.py <ordner aus/symbole>   (alles zusammen: bau/werkzeug/symbole-erzeugen)   SPDX-License-Identifier: GPL-3.0-or-later
import os, shutil, sys, types
H = os.path.dirname(os.path.abspath(__file__)); Q = os.path.dirname(H); AUS = sys.argv[1]
K = types.ModuleType('kiesel'); K.__file__ = os.path.join(H, 'kiesel.py'); exec(open(K.__file__, encoding='utf-8').read(), K.__dict__)
def w(p, s):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, 'w', encoding='utf-8') as f: f.write(s)
Z = os.path.join(Q, 'symbole/bilder'); zahl = 0
# Die beiden Pixelbilder (-128.png) schreibt danach symbole-pruefen png; hier stehen lassen, sonst baut der Scanner nach einem einzelnen Aufruf nicht mehr
for o, _, d in os.walk(os.path.join(Z, 'kiesel')):
    for n in d:
        if n.endswith('.svg'): os.remove(os.path.join(o, n))
for g, bilder in K.GRUPPEN.items():
    for n in bilder:
        w(f'{Z}/kiesel/{g}/{n}.svg', K.klein(lambda: K.appbild(bilder, n)) if g == 'kalender' else K.appbild(bilder, n)); zahl += 1      # der Kalender zeigt sie nur klein
        if n in K.MIT_ORDNER.get(g, ()):
            for f in K.ORDNERFARBEN:
                if f != 'blau': w(f'{Z}/kiesel/{g}/{n}+{f}.svg', K.appbild(bilder, n, f)); zahl += 1
w(f'{Z}/kiesel/systeminfo/_titelbild-pc.svg', K.titelbild())
# Das Startlogo (für hellen und dunklen Grund) ist in beiden Sätzen dasselbe und wird nie umgezeichnet
for n in ('start', 'start-dunkel', 'k-suissetux'): shutil.copyfile(f'{Z}/klassisch/schale/{n}.svg', f'{Z}/kiesel/schale/{n}.svg')

ORDNER = 'folder folder-open user-home user-desktop folder-documents folder-downloads folder-music folder-pictures folder-videos folder-publicshare folder-templates folder-network folder-remote folder-appimage'.split()
REST = '''user-trash user-trash-full text-x-generic image-x-generic audio-x-generic video-x-generic package-x-generic application-x-executable application-pdf text-csv
x-office-document x-office-spreadsheet x-office-presentation drive-harddisk drive-harddisk-external drive-removable-media drive-optical media-flash-sd-mmc
dialog-information dialog-question dialog-warning dialog-error dialog-password network-server application-vnd.appimage image-missing system-file-manager suissetux-netzlaufwerk'''.split()
def thema(satz, haupt, farben):
    shutil.rmtree(f'{Z}/{satz}/thema', ignore_errors=True)
    def suche(t, n):
        for o in 'places/48 mimetypes/48 devices/48 devices status/48 status apps/48 apps'.split():
            p = f'{AUS}/{t}/{o}/{n}.svg'
            if os.path.isfile(p): return open(p, encoding='utf-8').read()
    for n in ORDNER + REST:
        s = suche(haupt, n); assert s, f'{haupt}: {n} fehlt'; w(f'{Z}/{satz}/thema/{n}.svg', s)
        for f in farben:
            a = suche(f'{haupt}-{f}', n)
            if a and a != s: w(f'{Z}/{satz}/thema/{n}+{f}.svg', a)
thema('kiesel', 'suissetux', [f for f in K.ORDNERFARBEN if f != 'blau']); thema('klassisch', 'suissetux-klassisch', ['blau'])

I = os.path.join(Q, 'installer/oberflaeche/ui/bilder')
for n in K.INSTALLER: w(f'{I}/{n}.svg', K.appbild(K.INSTALLER, n))
for n in K.DIA: w(f'{I}/dia/{n}.svg', K.appbild(K.DIA, n))
# Die Bilderschau zeigt alle Ordnerfarben: dieselben Zeichnungen wie im Symbolthema
for f in K.ORDNERFARBEN: shutil.copyfile(f'{AUS}/suissetux{"" if f == "blau" else "-" + f}/places/48/folder.svg', f'{I}/dia/ordner-{f}.svg')
for n, f in (('ssd-blau', 'blau'), ('ssd-grau', 'grau')): w(f'{I}/{n}.svg', K.nvme(f))
w(os.path.join(Q, '../kalender/packaging/files/suicalendar.svg'), K.appbild(K.SCHALE, 'cal'))
print(zahl, 'Bilder für die eigenen Programme,', len(K.INSTALLER) + len(K.DIA) + 2 + len(K.ORDNERFARBEN), 'für den Installer')
