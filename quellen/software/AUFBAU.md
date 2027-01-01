# Sui-Software: Aufbau

App-Verwaltung und Updates: Entdecken, Suche, App-Seite, Installiert, Updates. Programm `suisoftware`, Paket `suissetux-software`. Quellen: eigene Pakete, Debian 13 über apt, Flathub, AppImage. Nie Snap.

## Quellen
- `kern/` (software-kern): alles ohne Fenster und ohne Rechte.
  - Katalog und Listen: `katalog.rs`, `dep11.rs` (Debian), `flathub.rs`, `auswahl.rs` (eigene Texte, Empfehlungen, Fragen beim ersten Start).
  - Pläne und Schutz: `apt.rs`, `plan.rs`, `namen.rs`, `schutz.rs`, `auftrag.rs` (Sprache zwischen Fenster und Dienst), `neustart.rs`, `dauer.rs` (Zeitschätzung).
  - Übriges: `flatpak.rs`, `terminal.rs`, `datei.rs` (Paketdateien ansehen), `firmware.rs`, `treiber.rs` (NVIDIA), `kwin.rs`, `ende.rs`, `quelle.rs` (eigene Paketquelle), `texte.rs` (vier Sprachen).
- `dienst/`: läuft als root. `suisoftware-dienst` (D-Bus `org.suissetux.Software`; `arbeit.rs` Aufträge, `werkzeug.rs` Aufruf von apt und dpkg). Dazu `suissetux-treiber`, `suissetux-kwin` (beide melden ihre Aufträge über `bote.rs` beim Dienst an) und `suissetux-ende` (Updates beim Ausschalten).
- `oberflaeche/`: das Fenster, läuft als Benutzer. `app.rs` Ablauf, `ansicht.rs` Rahmen und Dialoge, `seiten.rs`, `aktuell.rs` (Seite Updates), `appbild.rs` (AppImage), `bus.rs`, `flat.rs`, `firm.rs`, `umgebung.rs` (Apps starten), `stand.rs` (`--stand` für die Erinnerung des Desktops).
- `appimage/`: `suissetux-appimage`. Liest AppImages, ohne sie auszuführen, und hält sie aktuell.
- `daten/`: D-Bus, polkit, systemd, Starter, Adresse der Paketquelle (`quelle`), öffentlicher Schlüssel von Anthropic für Claude Desktop.

## Entscheide mit Grund
- **Kleiner Dienst:** Er nimmt nur feste Aufträge (`Art`) und geprüfte Namen an, nie Befehle oder Pfade. Alles wird zuerst simuliert. Pakete aus `schutz.rs` entfernt er nie.
- **Flatpak läuft als Benutzer** und prüft Rechte und Unterschriften selbst. Nur apt geht über den Dienst. Es läuft immer ein Auftrag zur Zeit, das Fenster führt die Warteschlange.
- **Eigene Apps** sind Pakete der eigenen Quelle, die mit `sui` beginnen, aber nicht mit `suissetux-`. Aus dieser Quelle kommen nur eigene Pakete (Regel in `quelle.rs`).
- **Firmware** kommt nur auf Wunsch, im Hintergrund werden nur Listen geladen. fwupd prüft Unterschrift, Strom und Rechte.
- **Updates-Seite** zeigt jede Art immer, mit Zeitpunkt, nicht nur Wartendes. Der Fehler einer Quelle darf die anderen nicht verwerfen.
- **Zurück:** `Stelle` merkt Seite, Suchtext, Filter, Länge der Liste und Rollstand; höchstens 200 Schritte. Die ganze Suche zählt als ein Schritt. Die Rücktaste gilt nur ausserhalb des Suchfelds. Hinter einem offenen Dialog bewegt sich nichts. Den Rollstand schreibt `bewegung.rs`, ohne die Ansicht neu zu bauen.
- **Fragen beim ersten Start** (`ERSTSTART` in `auswahl.rs`): `spur` ist die Datei, ab der die App nicht mehr fragt. Neue Einträge nur, wenn der Ablauf in der App nachgelesen ist. Wer die App über das Startmenü öffnet, sieht den Hinweis nicht.
- **App endet gleich mit Fehler:** `umgebung::starten` beobachtet die systemd-Einheit 10 Sekunden, bei Apps mit Frage länger, und zeigt die letzten Zeilen des Protokolls. Ein gewöhnliches Ende meldet nichts.

## Fallstricke
- **`APT::Status-Fd=1`** nimmt den Paketskripten die Ausgabe weg, sie enden mit «I/O error». Darum hat der Status einen eigenen Dateigriff (`werkzeug.rs`), und nach einem Fehler wird einmal nachgeheilt (`arbeit.rs`).
- **Fehlergründe** (`Grund`): «Quelle antwortet nicht» (etwa HTTP 503), «Keine Verbindung», falsche Unterschrift und «nicht gefunden» sind verschieden. apt und Flatpak benennen sie ungenau, darum Änderungen in `flatpak::grund` und `apt.rs` immer mit Tests.
- **Flatpak mit `-y`** unterdrückt polkit und scheitert still. Darum das Pseudo-Terminal in `terminal.rs`.
- **Fremde Daten** (Kataloge, Bilder, Pakete) nur in festen Grenzen lesen. Dienst und Kern brechen bei einem Rechenüberlauf ab (`overflow-checks` in `Cargo.toml`).
- **zbus 6 hier, zbus 5 in den anderen Programmen:** Hier heisst es `zbus::Variant` und `zbus::OwnedFd`. quick-xml 0.43 liefert `str` statt Bytes.
- Die Schriftart gilt ab dem nächsten Öffnen, Textgrösse und Animationsstufe sofort.
- Beim ersten Start von Claude Desktop kann KWallet nach einem Passwort fragen, wenn die Brieftasche noch nicht angelegt ist.

## Bauen und prüfen
- `./bauen check|test|build …`. Paket: `pakete/bauen.sh suissetux-software`.
- `oberflaeche/tests/fenster.rs` zeichnet und bedient alle Seiten ohne Bildschirm. Andere Sprache: `SUI_SPRACHE=fr`.
- Braucht einen laufenden Benutzer-Manager: `./bauen test --release -p suisoftware --lib -- --ignored gleich_beendet`.
- Ohne passende Hardware: `SUI_PCI` und `SUI_STROM` zeigen auf nachgebaute Ordner. Stand des Treibers ohne Rechte ansehen: `/usr/libexec/suissetux/suissetux-treiber zeigen`. Ergebnis in `/var/lib/suissetux-software/treiber.json`, ausgeschaltet mit der Datei `treiber-aus` daneben.
- Echte Paketdateien prüfen: `SUI_DEB=<datei>` oder `SUI_BUENDEL=<datei>` vor `./bauen test`.
- Test-VM: `test/system.sh` baut sie mit absichtlich altem Stand, `test/vm.sh start|neu|aus|hart` (Port 2251; `s` als root, `a` in der Sitzung, `g` bedienen), `test/einspielen.sh [debug|release]` ohne Paketbau.
- **Nach jeder Änderung am Dienst:** `test/abbruch.sh 0.62` (Strom weg mitten im Update). Der nächste Lauf muss alles fertigstellen, ohne offene Pakete und mit vollständigem Startabbild. Danach ein volles Update ohne Abbruch.
- Ebenfalls in der VM: Passwort ablehnen, geschützte Pakete, Konto ohne Verwalterrechte, Warten auf die Sperre von dpkg, Dienst mitten im Auftrag beenden. Ausgabe von apt: `/var/log/suissetux-software.log`.
- `test/messen.sh` misst die Zeit je Bild bei 5120 × 2160 auf einer echten Grafikkarte und braucht den Baum für `werkzeug/gpu-probe`.
- Nur auf echter Hardware prüfbar: Treiberwechsel mit laufender NVIDIA-Karte, Firmware für UEFI und Sperrliste, Seitentasten der Maus.
