#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux-Logo: Pinguin im farbigen Ring. Einzige Quelle für alle Fassungen des Logos. SPDX: GPL-3.0-or-later
# Aufruf: python3 -I logo.py <quellenordner>: schreibt alle Fassungen nach Logo/, in die Symbolsätze und in den Installer (danach PNG: werkzeug/logo-bilder)
# Aus anderen Skripten: marke('hell'), marke('dunkel'), abzeichen(), schriftzug(). Die Umrisse stehen in identitaet/formen.json
import json, math, os, sys
F = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'identitaet/formen.json')))
NACHT, SCHNEE = '#18243F', '#F2F5FF'
STUFEN = [(30, '#FF8F6B'), (70, '#F3CC49'), (109.5, '#50D08F'), (149.5, '#3FB1F5'), (189, '#7B6BF3'), (229, None)]   # Winkel im Uhrzeigersinn ab oben
FARBEN = {  # Ring-Ende, Körper, Bauch und Gesicht, Flügel
    'hell': (NACHT, '#C3CDE3', '#E6EBF6', '#D2DBEC'),       # auf hellem Grund, wie die Vorlage
    'dunkel': (SCHNEE, '#33426A', '#1D2845', '#293659')}    # auf dunklem Grund, wie die Vorlage
def misch(a, b, t): return '#' + ''.join('%02X' % round(int(a[i:i + 2], 16) * (1 - t) + int(b[i:i + 2], 16) * t) for i in (1, 3, 5))
def ringfarbe(w, ende):
    s = [(a, c or ende) for a, c in STUFEN]
    if w <= s[0][0]: return s[0][1]
    for (a, x), (b, y) in zip(s, s[1:]):
        if w <= b: return misch(x, y, (w - a) / (b - a))
    return ende
MX, MY = F['mitte']; GRAD = len(F['ring'])   # Radien aussen und innen für jedes Grad ab 1
def _p(w, i):
    j = min(GRAD - 2, max(0, int(w) - 1)); a, b = F['ring'][j][i], F['ring'][j + 1][i]; r = a + (b - a) * (w - 1 - j); t = math.radians(w); return f'{MX + r * math.sin(t):.2f} {MY - r * math.cos(t):.2f}'
def _stueck(a, b, schritt=1.0):
    n = max(1, math.ceil((b - a) / schritt)); w = [a + (b - a) * i / n for i in range(n + 1)]; return 'M' + 'L'.join([_p(x, 0) for x in w] + [_p(x, 1) for x in reversed(w)]) + 'Z'
def _kappe(w, farbe): (a, b), t = F['ring'][min(GRAD, max(1, round(w))) - 1], math.radians(w); r = (a + b) / 2; return f'<circle cx="{MX + r * math.sin(t):.2f}" cy="{MY - r * math.cos(t):.2f}" r="{(a - b) / 2:.2f}" fill="{farbe}"/>'
def ring(ende, bis=390, schritt=1.5):
    "Ring bis zu einem Winkel (für die Bewegung beim Start); 390 = ganz. Ohne clipPath und ohne Kegelverlauf, das kann nicht jedes Programm"
    bis = min(bis, GRAD); w, s = 1.0, []
    if bis <= 1: return ''
    while w < min(bis, 229): b = min(w + schritt, bis, 229); s.append(f'<path d="{_stueck(w, min(b + .8, bis))}" fill="{ringfarbe((w + b) / 2, ende)}"/>'); w = b
    if bis > 229: s.append(f'<path d="{_stueck(229, bis)}" fill="{ende}"/>')
    return _kappe(1, ringfarbe(0, ende)) + _kappe(bis, ringfarbe(bis, ende)) + ''.join(reversed(s))
def pinguin(k, b, f): return f'<path d="{F["umriss"]}" fill="{k}"/><path d="{F["fluegel"]}" fill="{f}"/><path d="{F["bauch"]}" fill="{b}"/><path d="{F["gesicht"]}" fill="{b}"/>'
def inhalt(art='hell', schritt=1.5): e, k, b, f = FARBEN[art]; return pinguin(k, b, f) + ring(e, schritt=schritt)
def huelle(s, mass=256, feld='0 0 256 256'): return f'<svg xmlns="http://www.w3.org/2000/svg" width="{mass}" height="{mass}" viewBox="{feld}">{s}</svg>'
def marke(art='hell', mass=256, schritt=3): return huelle(inhalt(art, schritt), mass)
# Nacht: kräftigerer Pinguin für kleine Bilder auf dunklem Grund
FARBEN['nacht'] = (SCHNEE, '#8C99D6', '#3A4690', '#6C7AC0')
# Startbild und Bootmenü: der Pinguin tritt leise aus dem Nachthimmel hervor, der Ring trägt die Farbe
FARBEN['start'] = (SCHNEE, '#44558A', '#232F57', '#37467A')
# Installer: der Ring zeichnet sich dort mit dem Fortschritt, darum kommen Pinguin und Ring getrennt
FARBEN['installer'] = (SCHNEE, '#5A6CA6', '#2A3765', '#45558C')
def grund(art): e, k, b, f = FARBEN[art]; return huelle(f'<path d="{_stueck(1, GRAD, 2)}" fill="#FFFFFF" fill-opacity=".1"/>' + pinguin(k, b, f))
def ringstuecke(ende, schritt=3):
    "Ring als Liste für Slint: Umriss, Farbe und Winkel jedes Stücks; die Oberfläche blendet sie der Reihe nach ein"
    s, w = [], 1
    while w < GRAD: b = min(w + schritt, GRAD); s.append(f'    {{ d: "{_stueck(w, min(b + .7, GRAD), 1.5)}", f: {ringfarbe((w + b) / 2, ende)}, w: {w} }}'); w = b
    return '// Erzeugt von quellen/grafik/logo.py: der Ring des Logos in Stücken, im Uhrzeigersinn\nexport global Ring { out property <[{d: string, f: color, w: float}]> teile: [\n' + ',\n'.join(s) + ' ]; }'
HIMMEL = '<defs><linearGradient id="n" gradientUnits="userSpaceOnUse" x1="128" y1="4" x2="128" y2="252"><stop offset="0" stop-color="#14152F"/><stop offset="1" stop-color="#2A2768"/></linearGradient></defs>'
def abzeichen(mass=256, schritt=3, rand=''):
    "Logo auf rundem Nachthimmel: Symbol für Apps, Kacheln und überall, wo der Grund hell oder dunkel sein kann. Mit `rand` hebt es sich auch von dunklen Karten ab"
    kreis = f'<circle cx="128" cy="128" r="124" fill="{rand}"/><circle cx="128" cy="128" r="119" fill="url(#n)"/>' if rand else '<circle cx="128" cy="128" r="124" fill="url(#n)"/>'
    return huelle(f'{HIMMEL}{kreis}<g transform="translate(31.5 31.5) scale(.754)">{inhalt("nacht", schritt)}</g>', mass)
def aufgang(art='nacht', mass=512):
    "Bewegt für die Homepage: Der Ring zeichnet sich einmal, dann erscheint der Pinguin. Ohne Bewegung, wenn jemand das so eingestellt hat"
    e, k, b, f = FARBEN[art]; u = 2 * math.pi * 117
    stil = f'#m{{stroke-dasharray:{u:.1f};animation:r 1.5s cubic-bezier(.3,0,.2,1) .2s both}}#p{{animation:p .9s ease-out .9s both}}#e{{animation:p .35s linear 1.4s both}}@keyframes r{{from{{stroke-dashoffset:{u:.1f}}}to{{stroke-dashoffset:0}}}}@keyframes p{{from{{opacity:0}}to{{opacity:1}}}}@media(prefers-reduced-motion:reduce){{#m,#p,#e{{animation:none}}}}'
    # Beginnt knapp nach der Spitze: Genau oben liegt das runde Ende des hellen Bogens, es stünde sonst von Anfang an halb da
    bogen = f'<mask id="z" maskUnits="userSpaceOnUse" x="0" y="0" width="256" height="256"><circle id="m" cx="{MX}" cy="{MY}" r="117" fill="none" stroke="#fff" stroke-width="44" transform="rotate(-85 {MX} {MY})"/></mask>'
    return huelle(f'<style>{stil}</style>{bogen}<g id="p">{pinguin(k, b, f)}</g><g mask="url(#z)">{ring(e, 360, 1)}</g><g id="e"><path d="{_stueck(358, GRAD)}" fill="{e}"/></g>', mass)
def schriftzug(x, y, g, farbe=NACHT, anker='start'): return f'<text x="{x}" y="{y}" font-family="Figtree" font-size="{g}" text-anchor="{anker}" letter-spacing="{-g * .012:.2f}" fill="{farbe}"><tspan font-weight="300">Suisse</tspan><tspan font-weight="700">Tux</tspan></text>'
def mit_schrift(art): return f'<svg xmlns="http://www.w3.org/2000/svg" width="1180" height="320" viewBox="0 0 1180 320"><g transform="translate(20 20) scale(1.09375)">{inhalt(art, 1)}</g>{schriftzug(344, 212, 156, NACHT if art == "hell" else SCHNEE)}</svg>'
if __name__ == '__main__':
    Q = sys.argv[1]; zahl = 0
    def w(p, t):
        global zahl; p = os.path.join(Q, p); os.makedirs(os.path.dirname(p), exist_ok=True); open(p, 'w', encoding='utf-8').write(t + '\n'); zahl += 1
    w('Logo/SuisseTux-Logo.svg', marke('hell', 1024, 1)); w('Logo/SuisseTux-Logo-dunkler-Grund.svg', marke('dunkel', 1024, 1)); w('Logo/SuisseTux-Symbol.svg', abzeichen(1024, 1))
    w('Logo/SuisseTux-Logo-Text.svg', mit_schrift('hell')); w('Logo/SuisseTux-Logo-Text-dunkler-Grund.svg', mit_schrift('dunkel'))
    for satz in ('kiesel', 'klassisch'): w(f'symbole/bilder/{satz}/schale/start.svg', marke('hell')); w(f'symbole/bilder/{satz}/schale/start-dunkel.svg', marke('nacht')); w(f'symbole/bilder/{satz}/schale/k-suissetux.svg', abzeichen(rand='#7B6BF3'))
    w('anmeldung/suissetux/logo.svg', marke('nacht'))
    w('installer/oberflaeche/ui/bilder/logo.svg', abzeichen()); w('installer/oberflaeche/ui/bilder/dia/start.svg', marke('hell'))
    w('installer/oberflaeche/ui/bilder/logo-grund.svg', grund('installer')); w('installer/oberflaeche/ui/ring.slint', ringstuecke(SCHNEE))
    print(zahl, 'Logos')
