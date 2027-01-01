#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# SuisseTux – Symbole von SuiCalendar für „Klassisch Modern“ (Farben, Ecken, Verlauf und Glanzlinie aus stil.py). Selbst entworfen.
# SPDX-License-Identifier: GPL-3.0-or-later      Aufruf: python3 -I kalender_symbole.py <zielordner>
import os, sys, types
H = os.path.dirname(os.path.abspath(__file__)); St = types.ModuleType('stil'); exec(open(os.path.join(H, 'stil.py'), encoding='utf-8').read(), St.__dict__)
for n, z, f in (('heute', 'heute', 'rot'), ('listen', 'liste', 'gruen'), ('konten', 'personen', 'violett'), ('einstellungen', 'zahnrad', 'grau'), ('netz', 'wolke', 'azur'), ('pc', 'monitor', 'blau')):
    with open(os.path.join(sys.argv[1], n + '.svg'), 'w', encoding='utf-8') as d: d.write(St.ding_(z, f))
