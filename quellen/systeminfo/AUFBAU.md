# Sui-Systeminfo: Aufbau

Zeigt Hardware und System, ersetzt den Systemmonitor von KDE. Programm `suisysteminfo [seite]`, Paket `suissetux-systeminfo`. Oberfläche mit iced, wie die anderen eigenen Programme.

## Quellen
- `daten/`: liest alles aus, ohne Oberfläche und ohne besondere Rechte. Jede Datei geht über `Wurzel` (`wurzel.rs`), darum lässt sich alles gegen nachgebaute Ordner prüfen. `messer.rs` misst in eigenen Fäden und steht still, wenn das Fenster nicht gezeichnet wird. `bild.rs` enthält, was die Oberfläche gerade zeigt.
- `dienst/`: `suisysteminfo-dienst` läuft als root, startet über D-Bus und endet nach 30 Sekunden Ruhe. Genau zwei Methoden ohne Angaben: `Speichermodule` (SMBIOS) und `Verbrauch` (RAPL).
- `app/`: Fenster und Seiten (`seiten.rs`, `programmseite.rs`, `gesundheit.rs`), nur ein Fenster je Benutzer (`fenster.rs`), Beenden von Programmen über KWin (`kwin.rs`), `wache.rs` merkt, ob das Fenster gezeichnet wird.
- `paket/`: Starter, D-Bus, polkit, systemd, Lizenztext. Schutzprofile: `quellen/schutz/suisysteminfo` und `suisysteminfo-dienst`.
- `logos/`: nur Debian und KDE, beide frei. Sonst steht der Name. Regeln in `logos/LIESMICH.md`, ein Test wacht darüber.

## Regeln
- **Nichts erfinden:** Fehlt ein Wert, steht «Nicht messbar», «kein Sensor» oder «Nicht verfügbar» da.
- **Nichts aufwecken:** Eine ruhende Grafikkarte wird nicht gefragt, eine Festplatte nur, wenn sie gerade von sich aus arbeitet.
- **Nichts verraten:** Seriennummern, Adressen, Rechnername und selbst vergebene Namen bleiben aus dem Bericht.
- Angaben von Geräten sind fremde Daten: kurz halten, Steuerzeichen weg (`text.rs`).
- Neuer Text: Zeile in `daten/src/texte.rs`, sonst scheitert `app/tests/texte.rs`.
- Ändert der Desktop seine Symbolliste (`quellen/schale/schale/src/zustand.rs`, `symbol`), muss `EIGENE` in `app/src/symbole.rs` folgen. Ein Test vergleicht.

## Grössen
Die Seiten nennen überall die Masse des Entwurfs. Wie gross sie erscheinen, steht nur in `app/src/stil.rs`: `SCHRIFT` 0,9 und `GRAFIK` 0,85.
- Schrift geht in `tx` und `zahl` durch `punkt`, Abstände durch `klein` und `innen`, Breiten und Höhen mit Text durch `knapp`. Symbole, Logos, Ringe, Kurven und Raster verkleinern sich selbst.
- Neben dem Seitentitel bleibt die volle Grösse: `symbol_genau`, `marke_genau`, `titelbild`.
- `App::platz()` rechnet zurück ins Mass des Entwurfs, darum gelten alle Schwellen weiter.

## Spannung des Arbeitsspeichers (`daten/src/speicher.rs`, `spannung`)
Der Reihe nach:
1. Gemessen, wenn ein Fühler des Mainboards so heisst und der Wert zur Bauart passt.
2. BIOS-Angabe, wenn sie vom Grundwert abweicht. Den Grundwert (DDR5 1,10 V, DDR4 1,20 V) schreiben viele Mainboards immer hin, auch bei übertaktetem Speicher.
3. BIOS-Angabe gleich Grundwert: nur, wenn das Tempo ohne Übertaktung möglich ist. Passt zugleich ein Profil mit anderer Spannung, stehen beide Werte da.
4. XMP- oder EXPO-Profil, dessen Tempo passt. Mehrere passende: beide Werte oder ein Bereich.
5. Sonst «Nicht messbar».

`spd.rs` liest die Module über die Treiber des Kernels (`spd5118` DDR5, `ee1004` DDR4, `at24` DDR3). XMP 3.0 ab Byte 640, EXPO ab 832, XMP 2.0 ab 384, XMP 1.x ab 176. Profile mit falscher Prüfsumme zählen nicht; XMP 2.0 und 1.x haben keine, dort müssen die Werte möglich sein. Die Seriennummer wird nie gelesen (Test `seriennummern_bleiben_ungelesen`). Verlöteter Speicher hat meist keinen lesbaren Baustein.

`dienst/src/smbios.rs` gleicht Eigenheiten der Firmware aus: Takt in MHz statt MT/s, Kennung statt Name (`jedec.rs`), Einträge, die kein Arbeitsspeicher sind, LPDDR als «SO-DIMM». Kanäle, Bauform und Ränge stehen nur da, wenn sie eindeutig sind.

## Gesundheit der Laufwerke (`daten/src/smart.rs`)
**Weg:** UDisks2 über D-Bus. Der Dienst läuft ohnehin, fragt die Laufwerke selbst alle zehn Minuten und weckt keine schlafende Festplatte. So braucht es kein Passwort und keinen eigenen Code als root. **`SmartUpdate` nie aufrufen:** Es kann Laufwerke wecken, das Schutzprofil verbietet es zusätzlich.

| | Bald ersetzen | Beobachten |
|---|---|---|
| NVMe | kritische Warnung, Reserve unter der Grenze, Lebensdauer ab 100 % verbraucht | ab 80 % verbraucht, Reserve höchstens 10 Punkte über der Grenze, Datenfehler, Warnstufe der Temperatur, Selbsttest mit Fehler |
| SATA | Laufwerk meldet Ausfall, ein Ausfallwert an seiner Grenze, Lebensdauer ab 100 % verbraucht | Alterungswert an der Grenze, ersetzte oder schwebende Sektoren (nur Festplatten), unkorrigierbare Sektoren, gemeldete Lesefehler, ab 80 % verbraucht, ab 60 °C (Festplatte) oder 70 °C (SSD), Selbsttest mit Fehler |

- **Nie im Urteil:** Fehlerprotokoll und unsaubere Abschaltungen (NVMe zählt dort auch Harmloses), Übertragungsfehler (meist das Kabel), Lese- und Suchfehlerrate (je Hersteller anders gepackt).
- **Rohwerte bei SATA:** Gezeigt wird nur, was in `SICHER` steht, und nur bis zu einer glaubwürdigen Grösse. Manche Hersteller packen mehrere Zahlen in einen Wert. Verbrauchte Lebensdauer und geschriebene Daten gibt es nur für Marken mit bekannter Bedeutung (`Marke`).
- NVMe in einem USB-Gehäuse liest UDisks2 nicht; dort steht, dass es keine Gesundheitswerte gibt.
- Neue Regeln immer gegen `daten/tests/smart-proben.json` laufen lassen (Test `echte_proben`): echte Laufwerke, ohne Seriennummern.

## Bauen und prüfen
- `./bauen test`, `./bauen clippy --all-targets -- -D warnings`. Paket: `pakete/bauen.sh suissetux-systeminfo`.
- `./bauen run -p systeminfo-daten --example zeigen`: alle Werte dieses Computers als Text.
- `./bauen run -p systeminfo-daten --example module -- 6000 1100`: Profile der Speichermodule und was die App bei diesem Tempo (MT/s) und dieser BIOS-Angabe (mV) zeigt.
- `./bauen run --release -p systeminfo-daten --example last`: was das Auslesen kostet. Ohne sichtbares Fenster muss es null sein.
- `suisysteminfo --vorfuehrung`: erfundener PC zum Ansehen.
- Bilder aller Seiten: `app/tests/oberflaeche.rs`, Ausgabe in `arbeit/bilder-systeminfo`. Bild für den Installer: Test `installerbild` (`--ignored`), je Sprache mit `LC_ALL`. Ändert sich die Anordnung, den Ausschnitt in `quellen/installer/oberflaeche/highlights.py` nachführen.
- `--features x11` nur zum Ansehen ohne Wayland, nie ausliefern.
- Nur auf echter Hardware prüfbar: Watt über RAPL, Spannungen und Lüfter, Werte der Grafikkarte, SMART bei SATA und USB-Gehäusen, EXPO und Speicherprofile von DDR4 und DDR3 (bisher nur nachgebaut).
