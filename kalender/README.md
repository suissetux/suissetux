# SuiCalendar

Kalender-App von SuisseTux mit **Terminen und Aufgaben**: Nextcloud, CalDAV, Google, Abonnements und lokale Kalender, Erinnerungen auf dem Desktop und eine Übersicht über der Leistenuhr. In Rust geschrieben, für Wayland (KWin mit eigenem Desktop, kein Plasma). Deutsch, Französisch, Italienisch und Englisch.

Entstanden aus der App Mint-Kalender. Vorhandene Daten werden beim ersten Start **kopiert**, das Original bleibt unverändert.

## Entwickeln

```bash
./bauen test --workspace              # alle Tests (eigener Zielordner bau/arbeit/ziel-kalender)
./bauen build --release -p mk-ui      # Programm suicalendar
tests/e2e-dienst.sh                   # Durchlauftest des Dienstes in eigener D-Bus-Sitzung
../pakete/bauen.sh suicalendar        # Paket nach bau/arbeit/repo
```

- Schnittstelle für Leiste und Kommandozeile: [SCHNITTSTELLE.md](SCHNITTSTELLE.md)
- Texte: `crates/mk-core/src/texte.rs` · Angepasste Bibliotheken: [fremd/LIESMICH.md](fremd/LIESMICH.md)
