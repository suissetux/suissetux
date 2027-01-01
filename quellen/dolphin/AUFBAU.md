# Dolphin-Zusätze: Aufbau

Rechtsklick-Menü, Dateiaktionen, Drucken, Vorlagen, Laufwerke und Menüstil. Paket `suissetux-dateien`. Dolphin selbst bleibt das Paket von Debian 13.

## Quellen
- `aktion/`: Rust-Programm `suissetux-aktion`. Alles, was Dateien anfasst, geschieht hier, nie über eine Shell.
  - `main.rs` Aufrufe, `art.rs` Dateiarten, `bild.rs` Hintergrund und Drehen, `drucken.rs`, `vorlagen.rs`, `ziel.rs` Entpacken nach und Verknüpfung auf dem Desktop, `abbild.rs` ISO-Dateien, `melden.rs` Mitteilungen, `texte.rs` vier Sprachen.
- `qt/`: C++, weil Qt und KDE Module nur so laden.
  - `stil.cpp` (mit `dialog.h`, `farben.h`, `glas.h`): Qt-Stil «SuisseTux» auf Breeze, für alle Qt6-Programme. Eingeschaltet mit `widgetStyle=SuisseTux` in `/etc/xdg/kdeglobals` (liefert die Schale). Fehlt er, nimmt KDE von selbst Breeze.
  - `menue.cpp`: Rechtsklick-Menü von Dolphin.
  - `laufwerke.cpp`, `laufwerksart.h`: Namen, Symbole und Menü der Seitenleiste.
  - `arbeitsplatz.cpp`: Ordner `arbeitsplatz:/`, eine Übersicht aller Laufwerke. Der Inhalt kommt von `suissetux-aktion arbeitsplatz`.
- `wurzel/`: feste Dateien. `mimeapps.list`, `kservicemenurc` (doppelte Zusatzmodule aus), `dolphinrc`, KDE-Vorlagen ausgeblendet, Dienst `suissetux-vorlagen`, Seite «Netzwerk» (`remoteview`).
- Eigene Worte und Schweizer Schreibweise für KDE-Programme: `quellen/worte`.

## Schnittstelle `suissetux-aktion`
Dolphin und der Desktop benutzen dieselbe. Rückgabe: 0 gut, 1 fehlgeschlagen (die Mitteilung ist schon gezeigt), 2 falscher Aufruf.
- `kann <dateien…>`: je Zeile eine mögliche Aktion, ohne Nebenwirkung. Fehlt eine Zeile, den Eintrag weglassen. Alle Namen: `ALLE` in `main.rs`.
- `<aktion> <dateien…>`: läuft, bis fertig. Von der Oberfläche losgelöst starten, es kann Minuten dauern.
- `vorlagen`: `Anzeigename<Tab>Pfad`, unsere vier zuerst, dann eigene des Benutzers.
- `neu <Vorlage|ordner> <zielordner>`: gibt den neuen Pfad aus. Statt des Pfads gehen auch Anzeigename oder Endung.
- `--` vor den Dateien ist erlaubt. Mit `--liste` kommen sie durch Nullzeichen getrennt über die Eingabe; Tausende hätten in der Befehlszeile nicht Platz.
- Adressen im Netz (`smb://…`) nimmt nur `auf-den-desktop` an.
- Intern: `vorlagen-einrichten` (bei jeder Anmeldung), `vorlage-name`, `abbild`, `arbeitsplatz`.

## Entscheide mit Grund
- **Menü aus Stellvertretern:** Zusatzmodule lädt KDE auch für die freie Fläche und bei Mehrfachauswahl, aber nicht im Papierkorb. Darum horcht das Modul auf `DolphinContextMenu` (Polish, dann `aboutToShow`) und wird zusätzlich vom Stil beim Start von Dolphin geladen. Die Originale werden nur ausgelöst, nie verändert. Fehlt etwas Wichtiges, bleibt Dolphins eigenes Menü stehen.
- **Dateiname einer Vorlage:** KDE nimmt den Menünamen als Dateinamen. Das Modul kürzt ihn im Dialog («Neues Dokument.docx»).
- **Vorlagen folgen der Sprache:** Eine Vorlage unter dem Namen einer anderen Sprache wird umbenannt, nie überschrieben. Der Inhalt wird nur ersetzt, wenn er noch gleich einer Leervorlage von OnlyOffice ist. Der Merker nennt nur Endungen, darum darf der Vorlagenordner umziehen.
- **Fehlertexte:** 7z, lp und Rust melden nur Englisch. `texte::fehler` und `fehler_aus` übersetzen; der Wortlaut geht ins Protokoll.
- **«Im Netzwerk freigeben»** erscheint nur, wenn Samba da ist und der Benutzer freigeben darf.
- **ISO-Dateien** werden nur lesend eingehängt. Ein zweiter Doppelklick nimmt dasselbe gedachte Laufwerk. Der Dateityp hat mehrere Namen (`application/vnd.efi.iso` und ältere), alle stehen in `mimeapps.list`.
- **Fenstergrösse:** `menue.cpp` setzt sie nur beim allerersten Start. Danach gilt, was der Benutzer einstellt.
- **Seite «Netzwerk»:** Die Dateien von kio-extras lenkt `dpkg-divert` nach `/usr/share/suissetux/remoteview-debian`, sonst stünden sie doppelt da.

## Fallstricke
- Aktionen, die nur zum Menü gehören (Wiederherstellen, Papierkorb leeren), nie aus dem Menü entfernen: QMenu trennt dabei ihre Verbindung. Darum `selbst()` und `insertAction`.
- `partitionActionForIndex` ist intern gebunden und lässt sich nicht umlenken. «Laufwerke» und «Netzlaufwerk verbinden …» kommen über das Signal `contextMenuAboutToShow`.
- Das Fortschrittsfenster (Ark, Kopieren) kommt verspätet und legte sich über die Passwortfrage. `stil.cpp` hält es unsichtbar, solange ein Dialog offen ist, und macht den Dialog zu seinem Kind.
- Der Menüschatten bleibt bis zum Programmende bestehen, sonst stürzt Dolphin beim Schliessen ab.
- `stil.cpp` wird auch mit dem eigenen KWin gebaut (`quellen/kwin/bauen.sh`): Änderungen immer mit beiden Fassungen von Qt übersetzen.
- Englische Worte von KDE lassen sich nicht ersetzen: Englisch ist die Quellsprache, dafür fragt KDE keinen Katalog.

## Bauen und prüfen
- `./bauen-aktion` prüft und baut das Rust-Programm, `qt/bauen <ziel>` die vier Qt-Teile. Ganzes Paket: `pakete/bauen.sh suissetux-dateien`.
- Neue Texte in `aktion/src/texte.rs` in allen vier Sprachen. Die Tests `vollstaendig`, `menue_vollstaendig`, `alle_benutzten_da` und `desktop_dateien_vollstaendig` melden fehlende. Worte für KDE: Tabelle `WORTE` in `quellen/worte/src/worte.rs`.
- `test/` bedient eine Test-VM namens `rechtsklick` (Port 2253): `einspielen` oder `paket-einspielen`, `sprache <fr_CH.UTF-8>`, danach `fenster`, `flaeche`, `meldungen`, `druckprobe`. Einzelne Handgriffe: `neu`, `klick`, `zeile`, `doppel`. Bilder liegen in `arbeit/bilder-dolphin`.
- `SUISSETUX_MENUE_ZEIGEN=1` schreibt Dolphins ursprüngliches Menü ins Protokoll. Nützlich nach jedem Update von Dolphin.
- Auch den Rückfall prüfen: ohne Stil, ohne Modul und ohne Rust-Programm muss Dolphin brauchbar bleiben.
- Nur mit echten Geräten prüfbar: Drucker, Nextcloud, ESET.
