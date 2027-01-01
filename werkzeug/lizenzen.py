#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
"""Sammelt die Lizenztexte aller eingebauten Rust-Bibliotheken: cargo metadata … | lizenzen.py > DRITTE.txt   SPDX: GPL-3.0-only"""
import json, os, re, sys
m = json.load(sys.stdin); eigene = set(m['workspace_members']); knoten = {n['id']: n for n in m['resolve']['nodes']}
# Nur was wirklich ins Programm kommt: normale Abhängigkeiten, keine reinen Bau- oder Testhelfer
offen, drin = list(eigene), set()
while offen:
    k = offen.pop()
    if k in drin: continue
    drin.add(k); offen += [d['pkg'] for d in knoten[k]['deps'] if any(a['kind'] is None for a in d['dep_kinds'])]
texte, ohne = {}, []
for p in sorted((p for p in m['packages'] if p['id'] in drin - eigene), key=lambda p: p['name']):
    ort = os.path.dirname(p['manifest_path']); wer = f"{p['name']} {p['version']} ({p['license'] or 'siehe Text'})"
    dateien = [f for f in sorted(os.listdir(ort)) if re.match(r'(licen[cs]e|copying|notice|copyright|unlicense)', f, re.I) and os.path.isfile(os.path.join(ort, f))]
    for u in ('LICENSES', 'licenses'):
        if os.path.isdir(os.path.join(ort, u)): dateien += [u + '/' + f for f in sorted(os.listdir(os.path.join(ort, u)))]
    if not dateien: ohne.append(wer + '  ' + ', '.join(p['authors']) + '  ' + (p['repository'] or ''))
    for f in dateien:
        t = open(os.path.join(ort, f), encoding='utf-8', errors='replace').read().strip()
        texte.setdefault(t, []).append(wer)
print('Dieses Programm verwendet die folgenden Bibliotheken; einzelne davon sind nur wahlweise eingebunden.')
if any(p['name'] == 'slint' for p in m['packages']): print('Slint wird unter GPL-3.0-only verwendet.')
print()
for t, w in texte.items(): print('=' * 100 + '\n' + '\n'.join(sorted(set(w))) + '\n' + '-' * 100 + '\n' + t + '\n')
if ohne: print('=' * 100 + '\nOhne eigene Lizenzdatei; es gilt die angegebene Lizenz (Texte oben oder unter /usr/share/common-licenses):\n' + '\n'.join(ohne))
