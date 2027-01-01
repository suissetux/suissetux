<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="quellen/Logo/SuisseTux-Logo-Text-dunkler-Grund.png">
    <img src="quellen/Logo/SuisseTux-Logo-Text.png" alt="SuisseTux" width="420">
  </picture>
</h1>

<p align="center">
  <b>Homepage:</b> <a href="https://update.linux-tools.ch">Deutsch</a>, <a href="https://update.linux-tools.ch/fr/">Français</a>, <a href="https://update.linux-tools.ch/it/">Italiano</a>, <a href="https://update.linux-tools.ch/en/">English</a>
</p>

{{kopf}}

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="quellen/homepage/bilder/de/desktop-dunkel.webp">
  <img src="quellen/homepage/bilder/de/desktop-hell.webp" alt="{{de.bild_desktop}}">
</picture>

Ein privates Hobbyprojekt, noch in Arbeit: Eine ISO zum Herunterladen gibt es noch nicht.

SuisseTux baut auf Paketen von Debian auf, ist aber **nicht Debian**. Es gehört nicht zum Debian-Projekt und wird von dort weder unterstützt noch geprüft. Alle genannten Namen und Marken gehören ihren Inhabern und stehen nur zur Bezeichnung da.

{{philosophie}}

## Was dabei ist
| Bereich | Inhalt |
|---|---|
| Desktop | eigene Taskleiste, Startmenü mit Wetter und Suche, Mitteilungen und Einstellungen; sieben Designs, hell und dunkel; HDR und variable Bildrate |
| Eigene Programme | SuiCalendar, Sui-Scanner, Sui-Calc, Sui-Software, Sui-Systeminfo, Netzlaufwerk verbinden, SuisseTux-Willkommen |
| Spiele | Steam direkt von Valve und GameMode sind vorinstalliert, KWin ist deutlich aktueller als in Debian 13 |
| Wiederherstellung | mit Btrfs vor jedem Systemupdate ein Snapshot, dazu der Werkzustand; frühere Stände starten zuerst zur Probe |
| Sicherheit | Secure Boot, LUKS2, FIDO2-Schlüssel, Fingerabdruck, AppArmor-Profile, Firewall. Das Passwort geht immer |
| Grundlage | Debian 13 mit Kernel, Firmware und Mesa aus den Backports; ein älterer Kernel bleibt immer als Reserve im Bootmenü |
| Grafik | AMD, Intel und NVIDIA; der Installer erkennt die Karte und richtet den Treiber ein |
| Sprachen | Deutsch, Französisch, Italienisch, Englisch |

| | |
|---|---|
| ![{{de.bild_kal}}](quellen/homepage/bilder/de/kalender.webp) | ![{{de.bild_zurueck}}](quellen/homepage/bilder/de/wiederherstellung.webp) |
| ![{{de.bild_scan}}](quellen/homepage/bilder/de/scanner.webp) | ![{{de.bild_aussehen}}](quellen/homepage/bilder/de/aussehen.webp) |

## Updates
Installierte Systeme holen die eigenen Pakete unterschrieben von `https://update.linux-tools.ch/debian` (Projekt [suissetux/updates](https://github.com/suissetux/updates)). Alles Übrige kommt direkt von Debian und den Herstellern.

## Aufbau
- `quellen/`: Quelltext der eigenen Programme, der Desktop-Oberfläche, des Installers und der Grafik
- `quellen/Logo/`: das Logo in allen Fassungen, erzeugt mit `werkzeug/logo-bilder`
- `pakete/`: Rezepte für die Pakete, gebaut mit `pakete/bauen.sh`
- `iso/`: Bau der ISO
- `kalender/`: SuiCalendar
- `listen/`: welche Pakete installiert werden
- `werkzeug/`: Hilfen für Bau und Prüfung
- `quellen/homepage/`: die Homepage, gebaut mit `werkzeug/homepage`

Gebaut wird alles in einem Debian-13-Baum: `werkzeug/werk pakete/bauen.sh`, danach `iso/bauen.sh`. Zum Unterschreiben braucht es einen eigenen Schlüssel.

## Lizenz und Herkunftsvermerk
Die eigenen Programme sind freie Software: **GPL-3.0-or-later** (`LICENSE`) mit den Zusatzbedingungen in [`LIZENZ-ZUSATZ.md`](LIZENZ-ZUSATZ.md), soweit in einem Ordner nichts anderes steht. Sie dürfen sie verwenden, weitergeben, verändern und forken. Bedingung: Jede Kopie und jede veränderte Fassung behält den Vermerk

> Original: SuisseTux, https://github.com/suissetux/suissetux

und ist als verändert gekennzeichnet. Wer den Vermerk entfernt, verliert diese Rechte.

## Fremder Quelltext
KWin und Qt sind in `quellen/kwin/versionen` mit Fassung und Bezugsort festgehalten; die Quellen liegen bei [KDE](https://download.kde.org) und [Qt](https://download.qt.io). `werkzeug/kapsel` lädt und prüft sie, `werkzeug/kapsel-bauen` baut sie, Anpassungen liegen in `quellen/kwin`. Die Lizenzen aller eingebauten Bibliotheken liegen in jedem Paket unter `/usr/share/doc`.
