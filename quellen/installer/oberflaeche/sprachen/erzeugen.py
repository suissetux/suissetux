#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Baut aus texte.txt (Deutsch|Französisch|Italienisch|Englisch) die .po-Dateien und meldet Lücken.   SPDX: GPL-3.0-or-later
import glob, os, re, sys
H = os.path.dirname(os.path.abspath(__file__)); T = [l.rstrip('\n').split('|') for l in open(H + '/texte.txt', encoding='utf-8') if l.strip()]
im = {m for f in glob.glob(H + '/../ui/*.slint') for m in re.findall(r'@tr\("((?:[^"\\]|\\.)*)"', open(f, encoding='utf-8').read())}
fehler = [f'{len(z)} Spalten: {z[0]}' for z in T if len(z) != 4] + [f'nicht übersetzt: {m}' for m in im - {z[0] for z in T}] + [f'überflüssig: {z[0]}' for z in T if z[0] not in im]
fehler += [f'Platzhalter: {z[0]}' for z in T if len(z) == 4 for u in z[1:] if sorted(re.findall(r'\{\d?\}', u)) != sorted(re.findall(r'\{\d?\}', z[0]))]
for i, s in enumerate(('fr', 'it', 'en'), 1):
    os.makedirs(f'{H}/{s}/LC_MESSAGES', exist_ok=True)
    with open(f'{H}/{s}/LC_MESSAGES/suissetux-installer.po', 'w', encoding='utf-8') as f:
        f.write(f'msgid ""\nmsgstr ""\n"Language: {s}\\n"\n"Content-Type: text/plain; charset=UTF-8\\n"\n"Content-Transfer-Encoding: 8bit\\n"\n"Plural-Forms: nplurals=2; plural=(n != 1);\\n"\n\n')
        for z in T: f.write(f'msgid "{z[0]}"\nmsgstr "{z[i]}"\n\n')
print(len(T), 'Texte'); print('\n'.join(fehler)); sys.exit(bool(fehler))
