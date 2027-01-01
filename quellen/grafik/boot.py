#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Alle Bilder für Bootmenü (GRUB), Startbild, Passwortabfrage, Updates und Ausschalten (Plymouth) und für das Menü des Installationsmediums. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I boot.py <berge-ebene-dunkel.png aus identitaet/berge.py> <svg2png> <bauordner>
# Schreibt nach quellen/boot, iso/start/bilder und in den Abschnitt «erzeugt» von suissetux.script. Die Texte der Abfragen (boot/texte/*/text-*.png) entstehen aus boot/svg/texte und bleiben unberührt.
import math, os, subprocess, sys, tempfile
from PIL import Image
sys.dont_write_bytecode = True; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import logo
EBENE, WERKZEUG, B = sys.argv[1:4]; Q = f'{B}/quellen'; P, G = f'{Q}/boot/bilder', f'{Q}/boot/grub'; T = tempfile.TemporaryDirectory()
OBEN, UNTEN, SCHEIN, HELL, GRAU, AKZENT, MARKE = '#0D0E1F', '#1B1A42', '#4B46A8', '#C9D2F2', '#AEB9DF', '#8C80FF', '#A79DFF'
rgb = lambda f: tuple(int(f[i:i + 2], 16) for i in (1, 3, 5))
def svg(b, h, s, feld=None): return f'<svg xmlns="http://www.w3.org/2000/svg" width="{b}" height="{h}" viewBox="{feld or f"0 0 {b} {h}"}">{s}</svg>'
def bild(s):
    open(f'{T.name}/a.svg', 'w', encoding='utf-8').write(s); subprocess.run([WERKZEUG, f'{Q}/schrift', f'{T.name}/a.svg', f'{T.name}/a.png'], check=True); return Image.open(f'{T.name}/a.png').convert('RGBA')
def ab(b, ordner, n): os.makedirs(ordner, exist_ok=True); b.save(f'{ordner}/{n}.png', optimize=True)
def text(x, y, t, g, farbe='#FFFFFF', dick=400, anker='start'): return f'<text x="{x}" y="{y}" font-family="Figtree" font-size="{g}" font-weight="{dick}" fill="{farbe}" text-anchor="{anker}" xml:space="preserve">{t}</text>'

# ---- Himmel und Berge. Die Ebene zeigt den Ausschnitt ab Zeile 780 der Vorlage. Gegen unten wird das Bild dunkler, Berge und Himmel gleich.
# Plymouth kennt nur einen Himmel aus zwei Farben (UNTEN gilt bei 65 % der Höhe, ganz unten wäre er heller); den Rest gleicht ein Schleier in der Ebene aus
R = Image.open(EBENE).convert('RGBA').crop((0, 780, 5120, 2380)).resize((2560, 800), Image.LANCZOS); L = R.copy(); px = L.load()
dunkel = lambda s: s / .6 * .10 if s < .6 else min(1.0, .10 + (s - .6) / .4 * .56)
TIEF = tuple(round(o + (u - o) * (1 - dunkel(.648)) / .648) for o, u in zip(rgb(OBEN), rgb(UNTEN)))   # steht als Zahl auch in suissetux.script und startbild.rs
for y in range(800):
    s = (700 + y * .75) / 1080; a = dunkel(s); h = max(0.0, 1 - (1 - a) * .648 / (1 - dunkel(.648)) / min(1, s))
    for x in range(2560):
        r, g, b, d = px[x, y]; d /= 255; g_ = d + h * (1 - d)
        px[x, y] = (*(round(((v * (1 - a) + z * a) * d + z * h * (1 - d)) / g_) for v, z in zip((r, g, b), rgb(OBEN))), round(g_ * 255)) if g_ > 0 else (0, 0, 0, 0)
ab(L, P, 'berge'); print('Himmel unten:', TIEF, ' '.join(f'{v / 255:.3f}' for v in TIEF))
ab(bild(svg(620, 620, f'<defs><radialGradient id="m"><stop offset="0" stop-color="{SCHEIN}" stop-opacity=".62"/><stop offset=".45" stop-color="#3A3690" stop-opacity=".28"/><stop offset="1" stop-color="#2C2870" stop-opacity="0"/></radialGradient></defs><circle cx="310" cy="310" r="310" fill="url(#m)"/>')), P, 'schein')

# ---- Logo in doppelter Grösse. Der Ring besteht aus Stücken, deren Lage auf einem Raster von 12 Punkten liegt: So passen sie nach dem Verkleinern genau aneinander
ende, koerper, bauch, fluegel = logo.FARBEN['start']; feld = '0 0 256 256'; D = 540
pinguin, bahn = logo.pinguin(koerper, bauch, fluegel), f'<path d="{logo._stueck(1, 390)}" fill="#FFFFFF" fill-opacity=".09"/>'
ganz = bild(svg(D, D, pinguin + logo.ring(ende, schritt=1), feld)); ab(ganz, P, 'logo'); ab(bild(svg(D, D, bahn, feld)), P, 'bahn'); ab(bild(svg(D, D, pinguin, feld)), P, 'pinguin')
STUECKE, lagen = 30, []
for i in range(STUECKE):
    a, e = 1 + i * 13, min(390, 1 + (i + 1) * 13 + .9); farben = ''.join(f'<path d="{logo._stueck(w, min(e, w + 1.9))}" fill="{logo.ringfarbe(w + .5, ende)}"/>' for w in range(round(a), math.ceil(min(e, 390))) if w < 389.5)
    kappen = (logo._kappe(1, logo.ringfarbe(0, ende)) if i == 0 else '') + (logo._kappe(390, ende) if i == STUECKE - 1 else ''); b = bild(svg(D, D, farben + kappen, feld)); k = b.getbbox()
    k = (k[0] // 12 * 12, k[1] // 12 * 12, min(D, -(-k[2] // 12) * 12), min(D, -(-k[3] // 12) * 12)); ab(b.crop(k), P, f'ring{i}'); ab(bild(svg(D, D, f'<path d="{logo._stueck(a, min(e, 390))}" fill="#FFFFFF"/>', feld)).crop(k), P, f'licht{i}'); lagen.append(k)
ab(bild(svg(800, 180, logo.schriftzug(400, 130, 132, logo.SCHNEE, 'middle'))), P, 'schriftzug')

# ---- Passwortfeld, Zeichen für Finger und Schlüssel
ab(bild(svg(840, 116, f'<rect x="1.500" y="1.500" width="837" height="113" rx="24" fill="{OBEN}" fill-opacity=".66" stroke="#FFFFFF" stroke-opacity=".22" stroke-width="3"/><rect x="16" y="110" width="808" height="6" rx="3" fill="{AKZENT}"/>')), P, 'feld')
ab(bild(svg(32, 32, '<circle cx="16" cy="16" r="15" fill="#FFFFFF"/>')), P, 'punkt')
LINIE = f'fill="none" stroke="{HELL}" stroke-width="5" stroke-linecap="round"'
ab(bild(svg(192, 192, f'<g {LINIE}><path d="M30 38C37 23 47 16 64 16s28 6 35 18"/><path d="M22 74c0-26 16-44 42-44s42 18 42 44c0 9-.5 16-2 24"/><path d="M27 96c3-8 9-12 9-23 0-17 11-29 28-29s28 12 28 29c0 14-2 25-7 36"/><path d="M40 108c6-10 10-20 10-35 0-9 5-15 14-15s14 6 14 15c0 17-4 29-11 41"/></g><path d="M64 73c0 15-4 27-11 38" fill="none" stroke="{MARKE}" stroke-width="5" stroke-linecap="round"/>', '0 0 128 128')), P, 'finger')
ab(bild(svg(192, 192, f'<g {LINIE}><rect x="40" y="42" width="48" height="74" rx="10"/><path d="M50 42V16h28v26"/><path d="M59 25v6M69 25v6"/></g><circle cx="64" cy="82" r="13" fill="none" stroke="{MARKE}" stroke-width="5"/>', '0 0 128 128')), P, 'schluessel')
ab(bild(svg(1680, 240, ''.join(text(840, 44 + 56 * i, z, 40 if i == 0 else 36, '#FFFFFF' if i == 0 else HELL, 400, 'middle') for i, z in enumerate([
    'Das Installationsmedium wird gesucht. Bitte den Stick einstecken.', 'Recherche du support d’installation. Veuillez brancher la clé USB.', 'Ricerca del supporto di installazione. Inserire la chiavetta USB.', 'Looking for the installation medium. Please plug in the USB stick.'])))), P, 'medium-fehlt')
# Beim Ausschalten und Neustarten
for s, (aus, neu) in {'de': ('Wird ausgeschaltet', 'Wird neu gestartet'), 'fr': ('Arrêt en cours', 'Redémarrage en cours'), 'it': ('Arresto in corso', 'Riavvio in corso'), 'en': ('Shutting down', 'Restarting')}.items():
    for n, t in (('aus', aus), ('neustart', neu)): ab(bild(svg(1400, 90, text(700, 62, t, 60, '#DDE3F8', 400, 'middle'))), f'{Q}/boot/texte/{s}', f'text-{n}')

# ---- Updates: Die Linie des Bergkamms leuchtet von links nach rechts auf
a = Image.open(EBENE).getchannel('A'); q = a.load(); roh = []
for x in [*range(0, 5120, 16), 5119]:
    y = 790
    while q[x, y] < 128: y += 1
    roh.append((x, y))
grat = [(x / 2, (sum(g[1] for g in roh[max(0, i - 1):i + 2]) / len(roh[max(0, i - 1):i + 2]) - 780) / 2) for i, (x, _) in enumerate(roh)]
KH = 380; weg = 'M' + 'L'.join(f'{x:.1f} {y + 20:.1f}' for x, y in grat); verlauf = '<linearGradient id="s" gradientUnits="userSpaceOnUse" x1="0" x2="2560">' + ''.join(f'<stop offset="{o}" stop-color="{f}"/>' for o, f in ((0, '#FF8F6B'), (.25, '#F3CC49'), (.5, '#50D08F'), (.75, '#3FB1F5'), (1, '#9A8CFF'))) + '</linearGradient>'
assert max(y for _, y in grat) + 40 < KH
ab(bild(svg(2560, KH, f'<path d="{weg}" fill="none" stroke="#FFFFFF" stroke-opacity=".16" stroke-width="4"/>')), P, 'kamm-grund')
ab(bild(svg(2560, KH, f'<defs>{verlauf}<filter id="w" filterUnits="userSpaceOnUse" x="-60" y="-60" width="2680" height="{KH + 120}"><feGaussianBlur stdDeviation="11"/></filter></defs><path d="{weg}" fill="none" stroke="url(#s)" stroke-width="17" opacity=".8" filter="url(#w)"/><path d="{weg}" fill="none" stroke="url(#s)" stroke-width="6.700" stroke-linejoin="round"/>')), P, 'kamm')
punkte = [grat[min(len(grat) - 1, round(i * 2))][1] for i in range(161)]
t = open(f'{Q}/boot/suissetux.script', encoding='utf-8').read(); vor, rest = t.split('// --- erzeugt von grafik/boot.py ---\n'); nach = rest.split('// --- Ende erzeugt ---\n')[1]
block = f'stuecke = {STUECKE}; kamm_h = {KH}; kamm_n = 160;\n' + '\n'.join(' '.join(f'lage_x[{i}] = {k[0]}; lage_y[{i}] = {k[1]}; lage_b[{i}] = {k[2] - k[0]}; lage_h[{i}] = {k[3] - k[1]};' for i, k in list(enumerate(lagen))[j:j + 4]) for j in range(0, STUECKE, 4)) + '\n' + '\n'.join(' '.join(f'kamm[{i}] = {punkte[i]:.1f};' for i in range(j, min(161, j + 10))) for j in range(0, 161, 10)) + '\n'
open(f'{Q}/boot/suissetux.script', 'w', encoding='utf-8').write(vor + '// --- erzeugt von grafik/boot.py ---\n' + block + '// --- Ende erzeugt ---\n' + nach)

# ---- Bootmenü. GRUB misst jede gelesene Datei ins Startprotokoll des TPM, und das fasst nur 64 KB: darum wenige Dateien (Logo und Name sind ein Bild, der Kasten ist ein Bild)
def himmel(b, h, kamm, mitte, radius):
    "Himmel mit Schein und Bergen; Streuung unter einer Stufe verhindert Streifen im Verlauf"
    o, u = rgb(OBEN), rgb(UNTEN); i = Image.new('RGB', (b, h)); z = i.load(); muster = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
    for y in range(h):
        t = min(1, y / h / .65); f = [p * (1 - t) + n * t for p, n in zip(o, u)]
        for x in range(b): d = (muster[y % 4][x % 4] + .5) / 16; z[x, y] = tuple(int(v + d) for v in f)
    i = i.convert('RGBA'); s = Image.open(f'{P}/schein.png').convert('RGBA').resize((2 * radius, 2 * radius), Image.BICUBIC); r = Image.new('RGBA', i.size); r.paste(s, (b // 2 - radius, mitte - radius)); i.alpha_composite(r)
    k = b / 2560; e = R.resize((b, round(800 * k)), Image.LANCZOS); r = Image.new('RGBA', i.size); r.paste(e, (0, round(h * kamm - 9 * k))); i.alpha_composite(r); z = i.load()
    for y in range(h):
        a = dunkel(y / h)
        for x in range(b): z[x, y] = (*(round(v * (1 - a) + n * a) for v, n in zip(z[x, y], o)), 255)
    return i.convert('RGB')
H = himmel(1920, 1080, .765, 172, 437); ab(H, G, 'hintergrund')
kopf = bild(svg(400, 280, f'<svg x="105" y="0" width="190" height="190" viewBox="{feld}">{pinguin}{logo.ring(ende, schritt=1)}</svg>' + logo.schriftzug(200, 253, 50, logo.SCHNEE, 'middle'))); ab(kopf, G, 'kopf')
# Solange die Zeit läuft, liegen Punkte in der Farbe des Himmels über dem Ring und verschwinden im Uhrzeigersinn: Der Ring füllt sich im Takt der Sekunden
f = H.getpixel((960 + 84, 172)); f = '#%02X%02X%02X' % tuple(round(v * .97 + 255 * .03) for v in f); ab(bild(svg(30, 30, f'<circle cx="15" cy="15" r="13.5" fill="{f}"/>')), G, 'deckel')
ab(Image.new('RGBA', (2, 2)), G, 'mitte')   # durchsichtig: Ohne Bild in der Mitte zeichnet GRUB den ganzen Kreis nicht
# Die Abstände hängen an der Höhe des Bildschirms (GRUB wählt 1080, 900 oder 720 Zeilen). Ab fünf Einträgen sind die Zeilen enger: So passen auch bei 720 alle fünf; sechs haben ab 900 Platz, sieben ab 1080, darunter rollt die Liste
B0, ZEILE = 1016, {n: 78 if n < 5 else 63 for n in range(3, 8)}
for n, z in ZEILE.items():
    h = n * z + 26; ab(bild(svg(B0, h, f'<rect x="1" y="1" width="{B0 - 2}" height="{h - 2}" rx="22" fill="{OBEN}" fill-opacity=".62" stroke="#FFFFFF" stroke-opacity=".13" stroke-width="1.500"/>')), G, f'kasten-{n}')
for name, h in (('wahl', 76), ('eng', 61)):
    w = bild(svg(64, h, f'<rect x="0" y="0" width="64" height="{h}" rx="13" fill="{AKZENT}" fill-opacity=".26"/><rect x="1.500" y="{h * .29:.1f}" width="4.500" height="{h * .42:.1f}" rx="2.250" fill="{MARKE}"/>'))
    for t, l, r in (('w', 0, 14), ('c', 30, 34), ('e', 50, 64)): ab(w.crop((l, 0, r, h)), G, f'{name}_{t}')
for n, z in ZEILE.items():
    a = {6: 40, 7: 57}.get(n, 24); open(f'{G}/theme-{n}.txt', 'w', encoding='utf-8').write(f'''# SuisseTux: Aussehen des Bootmenüs für {n} Zeilen. Erzeugt von grafik/boot.py
# Mit Secure Boot lädt GRUB keine eigenen Schriften, darum sind alle Beschriftungen Bilder (icons/sx-*.png, hinweis.png); /usr/lib/suissetux/bootmenue legt sie in der Systemsprache ab.
title-text: ""
desktop-image: "hintergrund.png"
desktop-image-scale-method: "crop"
desktop-image-v-align: "bottom"
desktop-color: "{OBEN}"
terminal-left: "0"
terminal-top: "0"
terminal-width: "100%"
terminal-height: "100%"
terminal-border: "0"
# GRUB macht die Liste mindestens so breit wie Bild, Abstand und die Wörter „Typical OS“ zusammen. Der Text der Einträge ist leer, darum darf der Abstand negativ sein
+ boot_menu {{
    left = 50%-494
    top = 12%+262
    width = 988
    height = {n * z if n < 6 else '35%+63'}
    item_color = "{HELL}"
    selected_item_color = "#FFFFFF"
    item_height = {z - 2}
    item_padding = 0
    item_spacing = 2
    item_icon_space = -64
    icon_width = 944
    icon_height = 40
    selected_item_pixmap_style = "{'wahl' if z == 78 else 'eng'}_*.png"
    scrollbar = false
}}
+ image {{ left = 50%-500 top = {a}%+{378 + n * z + 26 + 46 - 1080 * a // 100} width = 1000 height = 40 file = "hinweis.png" }}
+ circular_progress {{ id = "__timeout__" left = 50%-101 top = 6%+10 width = 201 height = 201 center_bitmap = "mitte.png" tick_bitmap = "deckel.png" num_ticks = 90 start_angle = -43 ticks_disappear = true }}
+ image {{ left = 50%-200 top = 6%+13 width = 400 height = 280 file = "kopf.png" }}
# Kasten hinter der Liste als ein Bild. Steht am Schluss, weil GRUB Späteres zuunterst zeichnet
+ image {{ left = 50%-508 top = 12%+249 width = {B0} height = {n * z + 26} file = "kasten-{n}.png" }}
''')
open(f'{G}/theme.txt', 'w', encoding='utf-8').write(open(f'{G}/theme-6.txt', encoding='utf-8').read())   # für Menüs, die noch die frühere Fassung geschrieben hat

# ---- Beschriftungen: Zeichen links, Text, rechts eine Angabe. Gleiche Masse wie system/boot/src/beschriftung.rs (944 x 40, Zeichen ab 12, Text ab 66, Schrift 26, Grundlinie 29)
LZ = f'fill="none" stroke="{HELL}" stroke-width="2.200" stroke-linecap="round" stroke-linejoin="round"'
ZEICHEN = {'start': f'<svg x="-1" y="-1" width="32" height="32" viewBox="{feld}">{logo.pinguin("#8C99D6", "#3A4690", "#6C7AC0")}{logo.ring(ende, schritt=3)}</svg>',
 'uhr': f'<g {LZ}><circle cx="15" cy="15" r="11"/><path d="M15 8.500V15l4.500 3"/></g>', 'staende': f'<path {LZ} d="M15 4l12 6.500-12 6.500L3 10.500zM4 16l11 6 11-6M4 21l11 6 11-6"/>',
 'chip': f'<rect x="6" y="6" width="18" height="18" rx="3.500" {LZ}/><path d="M11 2v4M19 2v4M11 24v4M19 24v4M2 11h4M2 19h4M24 11h4M24 19h4" {LZ}/><rect x="11" y="11" width="8" height="8" rx="1.500" fill="{HELL}"/>',
 'laufwerk': f'<g {LZ}><rect x="4" y="8" width="22" height="14" rx="3.500"/><path d="M9 15h6"/></g><circle cx="21" cy="15" r="1.700" fill="{HELL}"/>'}
for n, z in ZEICHEN.items(): ab(bild(svg(30, 30, z)), f'{Q}/system/boot/zeichen', n)
zeile = lambda z, t: bild(svg(944, 40, f'<svg x="12" y="5" width="30" height="30" viewBox="0 0 30 30" overflow="visible">{ZEICHEN[z]}</svg><text x="66" y="29" font-family="Figtree" font-size="26" fill="#FFFFFF" xml:space="preserve">{t}</text>'))
fett = '<tspan font-weight="600">SuisseTux</tspan>'
for s, (alt, uefi, wahl) in {'de': (' mit älterem Kernel', 'Einstellungen des PCs (UEFI)', 'Auswählen mit den Pfeiltasten, starten mit Enter'), 'fr': (' avec ancien noyau', 'Réglages du PC (UEFI)', 'Choisir avec les flèches, démarrer avec Entrée'),
  'it': (' con kernel precedente', 'Impostazioni del PC (UEFI)', 'Scegliere con le frecce, avviare con Invio'), 'en': (' with older kernel', 'PC settings (UEFI)', 'Select with the arrow keys, start with Enter')}.items():
    o = f'{Q}/boot/menue/{s}'; ab(zeile('start', fett), o, 'sx-start'); ab(zeile('uhr', fett + alt), o, 'sx-alt'); ab(zeile('chip', uefi), o, 'sx-uefi'); ab(bild(svg(1000, 40, text(500, 28, wahl, 22, HELL, 400, 'middle'))), o, 'hinweis')
# Installationsmedium: Die Sprache ist dort noch nicht gewählt, darum nur Wörter, die überall verstanden werden
I = f'{B}/iso/start/bilder'; ab(zeile('start', fett), I, 'sx-start'); ab(zeile('uhr', f'{fett}  <tspan fill="{GRAU}">nomodeset</tspan>'), I, 'sx-einfach'); ab(zeile('staende', 'Rettung  ·  Secours  ·  Soccorso  ·  Rescue'), I, 'sx-rettung')
ab(bild(svg(1000, 40, f'<g fill="none" stroke="{HELL}" stroke-width="2.200" stroke-linecap="round" stroke-linejoin="round"><path d="M430 28V13m-5 5l5-5 5 5M452 12v15m-5-5l5 5 5-5"/></g>' + text(482, 28, '·   Enter', 22, HELL))), I, 'hinweis')
print('fertig:', len(os.listdir(P)), 'Bilder fürs Startbild,', len(os.listdir(G)), 'Dateien fürs Bootmenü')
