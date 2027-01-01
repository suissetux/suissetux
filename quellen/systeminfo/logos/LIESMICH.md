# Logos

Sui-Systeminfo zeigt statt fremder Logos den Namen des Herstellers in einem Feld. Ein Logo liegt nur bei, wenn der Inhaber es ohne Bewilligung erlaubt (geprüft am 31.12.2026, siehe `Wissen/05-Bauen-Pruefen-Ausliefern.md`).

- `debian.svg`: „Open Use Logo“, © 1999 Software in the Public Interest, Inc., LGPL-3.0-or-later oder CC-BY-SA-3.0. Zeigt, dass Debian erkannt wurde.
- `kde.svg`: Logo von KDE, LGPL. Zeigt, dass der Fenstermanager KWin läuft.
- `logos.json`: Bei allen anderen steht unter `grund`, warum sie fehlen.

## Regeln

- NVIDIA, AMD, Intel, Microsoft, Canonical und fast alle anderen Hersteller erlauben ihre Logos nur mit schriftlicher Bewilligung. Den Namen darf man nennen, um ein Gerät zu bezeichnen.
- Nichts nachzeichnen, auch nicht ähnlich.
- Kommt eine Bewilligung, gehört sie mit Datum in `regeln`; erst dann `vorhanden` und `darf_mitgeliefert_werden` setzen. Nur solche Dateien kommen ins Paket, ein Test prüft es.
- Das Logo der laufenden Distribution kommt aus dem Symbolthema (`LOGO=` in `/etc/os-release`).
- SVG-Dateien vor dem Einbau prüfen: keine Skripte, keine externen Verweise.
