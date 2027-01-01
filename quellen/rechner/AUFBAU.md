# Sui-Calc: Aufbau

Taschenrechner mit den Funktionen und dem Grössenverhalten des Rechners von Windows 11. Programm, App-ID und Starter heissen `suicalc`, das Paket `suissetux-rechner`.

## Quellen (`src`)
- **Rechnen:** `zahl.rs` (genaue Brüche, 32 Stellen gezeigt), `rechenwerk.rs` (Tastenlogik), `funktion.rs` (Formeln der Grafik, Nullstellen, Schnittpunkte), `einheiten.rs`, `datum.rs`, `format.rs` (Zahlen nach Region).
- **Kurse:** `kurse.rs` holt die Tageskurse der EZB, nur auf der Seite Währung und nur, wenn der Stand mindestens vier Stunden alt ist (nach einem Fehler zehn Minuten). Ablage: `~/.local/share/suissetux/suicalc/kurse.json`.
- **Oberfläche:** `app.rs` (Zustand), `ansicht.rs` (Seiten), `mass.rs` (alle Masse), `teile.rs` (Bausteine), `grafik.rs` (Zeichenfläche), `tasten.rs` (Tastatur), `halt.rs` (Knöpfe mit Tastatur), `rollen.rs` (weiches Rollen), `stil.rs`, `zeichen.rs`, `texte.rs` (vier Sprachen), `kwin.rs` (im Vordergrund halten).
- **Gemerkt** wird in `~/.config/suissetux/suicalc.json` (`konfig.rs`): Seite, Grösse, Speicher, Einheiten, Funktionen. Der Verlauf bleibt mit Absicht nicht erhalten, wie bei Windows.

## Grössenverhalten (`mass.rs`)
Alle Umschaltpunkte, Zeilenanteile und Schriftstufen stehen nur hier; `ansicht.rs` fragt nach. Die Masse stammen aus dem quelloffenen Windows-Rechner (nur gelesen, kein Code übernommen). Dort zählt die Fensterhöhe samt Titelleiste von 32 Punkten, hier nur der Inhalt.
- Kleinstes Fenster 320 × 468. Verlauf und Speicher stehen ab 560 Breite daneben, sonst als Blatt genau über den Tasten.
- Grafik: ab 800 Bild und Liste nebeneinander, darunter mit Umschalter. Umrechner: quer, sobald das Fenster mindestens so breit wie hoch ist. Datum: ab 480 grössere Schrift.
- Tasten haben vier Schriftstufen nach ihrer Fläche, die Anzeige drei nach der Fensterhöhe. Lange Zahlen schrumpfen stufenlos.
- Kleine Ansicht: beim ersten Mal 320 × 400, nachher die letzte Grösse. Ist sie niedriger, fallen zuerst % und die Reihe mit 1/x weg.

## Fallstricke
- **Fenstergrösse:** `window::resize` von iced lässt unter Wayland das Bild verzerrt zurück. Die kleine Ansicht setzt die Grösse darum über ein KWin-Skript. Antwortet KWin nicht, verschwindet der Knopf.
- **Textgrösse:** iced meldet einen neuen Massstab nicht als neue Fenstergrösse. `App::textgroesse` rechnet selbst um und lässt KWin das Fenster vergrössern, wenn der Platz nicht reicht. Über 160 % (`TEXT_MAX`) wächst Sui-Calc nicht weiter, sonst passte das kleinste Fenster nicht auf Bildschirme mit 768 Punkten Höhe. `min_size` beim Öffnen rechnet ohne Massstab, `set_min_size` mit.
- **Ziffernblock:** Mit NumLock steht in `key` zum Beispiel «Delete», das Zeichen nur in `modified_key`.
- **Bewegungen:** `App::laeuft` muss auch den Anteil 0 mitzählen, sonst beginnt eine Bewegung nie.
- **Grafik:** `Zug` lässt Punkte auf fast gerader Strecke weg. `sprung` trennt Polstellen und Stufen von steilen Kurven.
- **Alte Bildreste ohne Grafikkarte:** gelöst in der gemeinsamen Kopie `kalender/fremd/iced_tiny_skia`. Beim Wechsel der iced-Fassung nachsehen, ob das noch gilt.

## Bauen und prüfen
- `./bauen check`, `./bauen test`, `./bauen build --release`. Paket: `pakete/bauen.sh suissetux-rechner`.
- `./bauen test --test oberflaeche` zeichnet jede Seite hell und dunkel, klein und breit nach `arbeit/bilder-rechner/alle`. Andere Sprache: `LC_ALL=fr_CH.UTF-8 LANG=fr_CH.UTF-8` davor.
- `./bauen test --test groessen` legt alle Seiten über viele Fenstergrössen aus und meldet, was abgeschnitten ist, sich überdeckt oder hinausragt. **Nach jeder Änderung an Massen laufen lassen.** Bilder an den Umschaltpunkten: `NUR="Standard,Bits" BILDER=<Ordner> ./bauen test --test groessen bilder -- --ignored`.
- `ICED_TEST_BACKEND=tiny-skia ./bauen run --release --example leistung zeichnen` misst Aufbau und Zeichnen bei 5120 × 2160 ohne Fenster (`wgpu` für die Grafikkarte).
- Fehlende Übersetzungen meldet ein Test.
