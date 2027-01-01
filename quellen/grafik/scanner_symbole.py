#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Symbole von Sui-Scanner im Stil des Ordner-Symbols (Farben, Ecken, Verlauf und Glanzlinie aus stil.py). Alles selbst entworfen,
# aus NAPS2 ist kein Bild übernommen.   SPDX-License-Identifier: GPL-3.0-or-later
# Aufruf: python3 -I scanner_symbole.py ../symbole/bilder/klassisch/scanner
import math, os, sys, types
H = os.path.dirname(os.path.abspath(__file__)); Z = sys.argv[1]
St = types.ModuleType('stil'); exec(open(os.path.join(H, 'stil.py'), encoding='utf-8').read(), St.__dict__)
F, W, p, r, c, l, a, b, k = St.F, St.W, St.p, St.r, St.c, St.l, St.a, St.b, St.k
def w(n, s):
    with open(os.path.join(Z, n + '.svg'), 'w', encoding='utf-8') as f: f.write(s)
def d(n, z, f): w(n, St.ding_(z, f))
def farben(f, i='abc'):
    h, t = F[f]; return St.lg(i[0], h, t, .15, .1, .85, .9) + St.lg(i[1], St.misch(h, W, .45), h, .2, .1, .8, .9) + St.lg(i[2], t, St.misch(t, '#0B1424', .35), .2, .1, .8, .9)
def verl(i, x, y, x1=.15, y1=.1, x2=.85, y2=.9): return St.lg(i, x, y, x1, y1, x2, y2)
def eigen(n, f, body, mehr=''): w(n, St.svg(farben(f) + mehr, body))
BLATT = St.lg('s', '#FFFFFF', '#E9EFF6', .3, .1, .7, .9)
def blatt(x, y, bb, h, e=0):
    """Weisses Blatt mit feiner Kante wie bei den Dokument-Symbolen; e = Eselsohr"""
    q = f'M{x+2} {y}h{bb-2-(e or 2)}' + (f'l{e} {e}v{h-e-2}' if e else f'a2 2 0 0 1 2 2v{h-4}') + f'a2 2 0 0 1-2 2h{-(bb-4)}a2 2 0 0 1-2-2V{y+2}a2 2 0 0 1 2-2z'
    return p(q, 'url(#s)', 1, ' stroke="#8A99AD" stroke-width=".9" stroke-opacity=".8"') + (p(f'M{x+bb-e} {y}l{e} {e}h{-e+1.5}a1.500 1.500 0 0 1-1.500-1.500z', '#C9D5E3') if e else '')

# ---------- Programm: ein Blatt läuft durch den Scanner, das Licht liest es ----------
SCANNER = r(3, 24, 42, 18.500, 3, a) + r(8.5, 23.2, 31, 3.4, 1.700, '#0B3D66', .55) + r(9.5, 24, 29, 1.900, .95, '#9BFFC0') + r(9, 34.500, 17, 2.600, 1.300, W, .85) + c(38, 35.800, 2.1, '#7CF0A6')
w('suiscanner', St.svg(farben('azur') + BLATT, blatt(11.5, 4, 25, 24) + l('M16.500 10h15M16.500 14.800h15M16.500 19.600h9.500', '#2F8FD0', 2.3) + SCANNER))
# ---------- Werkzeuge ----------
d('scannen', 'scanner', 'azur'); d('pdf', 'text', 'rot'); d('mail', 'mail', 'azur'); d('drucken', 'drucker', 'schiefer'); d('einstellungen', 'zahnrad', 'grau'); d('ueber', 'info', 'azur')
w('uebernehmen', St.ordner('gelb', St.OZ['ab']))
def schieber(y, x): return r(10.5, y - 1.3, 27, 2.6, 1.3, W, .55) + c(x, y, 3.6, W)
eigen('profile', 'violett', r(4, 6, 40, 36, 2.5, a) + schieber(15, 30) + schieber(24, 18.5) + schieber(33, 26))
eigen('texterkennung', 'tuerkis', r(4, 6, 40, 36, 2.5, a) + l('M10 17v-4a1.500 1.500 0 0 1 1.500-1.500h4M32.500 11.500h4A1.500 1.500 0 0 1 38 13v4M38 31v4a1.500 1.500 0 0 1-1.500 1.500h-4M15.500 36.500h-4A1.500 1.500 0 0 1 10 35v-4', W, 2.3, ' stroke-opacity=".75"') + l('M17 32.500L24 15.500l7 17M19.600 26.700h8.800', W, 3))
BERGE = p('M4 34.500L15.500 21a2 2 0 0 1 3 0L28 32l4-4.500a2 2 0 0 1 3 0l9 9.500a2.500 2.500 0 0 1-2.500 3h-35A2.500 2.500 0 0 1 4 37.500z', W, .94)
eigen('bilder', 'azur', r(4, 8, 40, 32, 2.5, a) + BERGE + c(33.5, 17, 3.8, '#FFD263'))
eigen('bearbeiten', 'azur', r(3, 9, 36, 29, 2.5, a) + p('M3 33.500L13 21.500a1.800 1.800 0 0 1 2.700 0L27 35.500V38H5.500A2.500 2.500 0 0 1 3 35.500z', W, .94) + c(29, 17, 3.2, '#FFD263')
      + p('M22.500 43.800l1.900-8.300L38.700 21.200a2.200 2.200 0 0 1 3.100 0l3.300 3.300a2.200 2.200 0 0 1 0 3.100L30.800 41.900z', W) + p('M27 36L39.500 23.500l3.600 3.600L30.600 39.600z', 'url(#o)') + p('M24.200 42.100l1.300-5.300 4 4z', '#3A4A60'), verl('o', *F['orange']))
eigen('drehen', 'gruen', blatt(14, 15.500, 20, 26, 6) + p('M40.900 16.500A18.500 18.500 0 0 0 10.500 11.800L6.300 7.500V20h12.500l-4.600-4.600a13.200 13.200 0 0 1 21.500 3.200z', a), BLATT)
def pfeil(n, q): eigen(n, 'blau', p(q, a))
pfeil('hoch', 'M22.200 6.600a2.500 2.500 0 0 1 3.600 0L40.500 21.500a2.200 2.200 0 0 1-1.600 3.800H31.500V39.500A2.500 2.500 0 0 1 29 42H19a2.500 2.500 0 0 1-2.500-2.500V25.300H9.100a2.200 2.200 0 0 1-1.600-3.800z')
pfeil('runter', 'M25.800 41.400a2.500 2.500 0 0 1-3.600 0L7.500 26.500a2.200 2.200 0 0 1 1.600-3.800H16.500V8.500A2.500 2.500 0 0 1 19 6H29a2.500 2.500 0 0 1 2.500 2.500V22.700h7.400a2.200 2.200 0 0 1 1.600 3.800z')
eigen('ordnen', 'orange', blatt(4, 4, 21, 27, 6) + blatt(23, 17, 21, 27, 6) + p('M29 5.200h6.500A5.500 5.500 0 0 1 41 10.700V11h2.600a.8.800 0 0 1 .6 1.300L39.400 17a.9.900 0 0 1-1.300 0L33.400 12.300A.8.800 0 0 1 34 11h2.500a1.500 1.500 0 0 0-1.500-1.500h-6z', a) + p('M19 42.800h-6.500A5.500 5.500 0 0 1 7 37.300V37H4.400a.8.800 0 0 1-.6-1.300L8.600 31a.9.900 0 0 1 1.300 0l4.700 4.700A.8.800 0 0 1 14 37h-2.500a1.500 1.500 0 0 0 1.500 1.500h6z', a), BLATT)
eigen('loeschen', 'rot', blatt(7, 4, 28, 37, 8) + l('M13 18h16M13 24h11M13 30h8', '#A3B3C6', 2.4) + c(33.5, 33.5, 11.6, W) + c(33.5, 33.5, 10, a) + l('M29.700 29.700l7.600 7.600M37.300 29.700l-7.600 7.600', W, 3), BLATT)
eigen('leeren', 'rot', p('M10 14h28l-2.300 26.300A3 3 0 0 1 32.700 43H15.300a3 3 0 0 1-3-2.700z', a) + r(6.5, 8.500, 35, 6, 2.5, k) + p('M18 8.500l1.200-3A1.500 1.500 0 0 1 20.600 4.500h6.800a1.500 1.500 0 0 1 1.400 1L30 8.500z', k) + l('M18.600 20.500l1 16M24 20.500v16M29.400 20.500l-1 16', W, 2.6, ' stroke-opacity=".9"'))
eigen('stapel', 'azur', ''.join(blatt(12 - 3.500 * i, 3 + 4 * i, 25, 22) for i in (0, 1, 2))[0:] + r(3, 27, 42, 16, 3, a) + r(8, 27, 32, 1.900, .95, '#9BFFC0') + r(9, 34.500, 17, 2.600, 1.300, W, .85) + c(38, 36, 2.1, '#7CF0A6'), BLATT)
eigen('freigabe', 'gruen', r(3, 27, 42, 15, 3, a) + r(9, 33.500, 17, 2.600, 1.300, W, .85) + c(38, 34.800, 2.1, '#FFD263') + l('M10.500 16.500a19.500 19.500 0 0 1 27 0M16 22a11.700 11.700 0 0 1 16 0', a, 4))
eigen('beidseitig', 'violett', blatt(4, 6, 22, 30, 6) + r(22, 12, 22, 30, 2.5, a) + l('M27 20h12M27 25.500h12M27 31h7', W, 2.4) + l('M9 18h9M9 23.500h9M9 29h6', '#A3B3C6', 2.2), BLATT)
eigen('verschraenken', 'tuerkis', ''.join(r(5 + 9.500 * i, 8 + (0 if i % 2 else 5), 8, 27, 1.800, a if i % 2 else 'url(#o)') for i in range(4)), verl('o', *F['orange']))
eigen('netzscanner', 'azur', r(3, 25, 34, 16, 3, a) + p('M5 22L33 11l1.700 4.200L8 26z', b) + r(8, 31, 15, 2.400, 1.200, W, .85) + c(35.500, 34.500, 10.6, W) + c(35.500, 34.500, 9, 'url(#n)') + l('M26.900 34.500h17.200M35.500 25.900c-5 4.700-5 12.500 0 17.200M35.500 25.900c5 4.700 5 12.500 0 17.200', W, 1.600), verl('n', *F['gruen'], .55, .5, .92, .9))
w('frage', St.ding_('frage', 'azur')); w('warnung', St.ding_('warnung', 'orange')); w('wiederherstellen', St.ding_('sicherung', 'gruen')); w('schloss', St.ding_('schloss', 'grau')); w('tasten', St.ding_('tastatur', 'schiefer')); w('oberflaeche', St.ding_('pinsel', 'violett'))
