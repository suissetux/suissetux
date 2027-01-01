#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Symbol der Dialogfenster im Stil des Ordner-Symbols (Farben, Ecken, Verlauf und Glanzlinie aus stil.py). Selbst entworfen.
# SPDX-License-Identifier: GPL-3.0-or-later      Aufruf: python3 -I dialoge_symbole.py <zielordner>
import os, sys, types
H = os.path.dirname(os.path.abspath(__file__)); St = types.ModuleType('stil'); exec(open(os.path.join(H, 'stil.py'), encoding='utf-8').read(), St.__dict__)
F, W, p, r, c, l, a = St.F, St.W, St.p, St.r, St.c, St.l, St.a
h, t = F['blau']; d = St.lg('a', h, t, .15, .1, .85, .9) + St.lg('b', St.misch(h, W, .45), h, .2, .1, .8, .9) + St.lg('c', t, St.misch(t, '#0B1424', .35), .2, .1, .8, .9) + St.lg('s', '#FFFFFF', '#E9EFF6', .3, .1, .7, .9) + St.lg('g', *F['gelb'], .5, .45, .9, .95)
# Ein Fenster mit einer Frage und zwei Knöpfen, davor das Schloss
body = r(3, 6, 42, 32, 2.5, a) + p('M5 13.500h38V34a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z', 'url(#s)') + c(38.700, 9.800, 1.300, W, .9) + c(34.200, 9.800, 1.300, W, .6)
body += r(9.500, 18, 19, 2.500, 1.250, '#8A99AD') + r(9.500, 23, 13, 2.500, 1.250, '#C3CEDB') + r(9.500, 29, 10, 4, 1.500, '#C3CEDB')
body += l('M30.200 30.500v-4.200a5.300 5.300 0 0 1 10.600 0v4.200', '#6E7F95', 3) + r(25.500, 29.500, 20, 15, 2.500, 'url(#g)') + c(35.500, 35.700, 2.300, '#7A4E08') + r(34.500, 36.500, 2, 4.300, 1, '#7A4E08')
open(os.path.join(sys.argv[1], 'suidialog.svg'), 'w', encoding='utf-8').write(St.svg(d, body))
