# Angepasste Bibliotheken

Beide werden in `Cargo.toml` unter `[patch.crates-io]` eingesetzt. Bei neuen Fassungen prüfen, ob die
Änderung noch nötig ist, sonst Ordner und Eintrag entfernen.

- `softbuffer` (Kopie von 0.4.8, MIT/Apache-2.0): `src/backends/wayland/buffer.rs` meldet die Bildpuffer
  als `Argb8888` statt `Xrgb8888`. Ohne das wäre die Übersicht schwarz statt durchsichtig.
- `iced_tiny_skia` (Kopie von 0.14.1, MIT): `src/engine.rs` begrenzt Schatten auf den neu gezeichneten
  Bereich, `src/layer.rs` zählt den Schatten zum veränderten Bereich. Ohne das wird der Schatten bei jedem
  Teilbild dunkler. Stellen sind mit „SuisseTux“ gekennzeichnet.
  Seit 28.12.2026 dazu, damit die Übersicht auch auf 5120x2160 flüssig ist: Zeichnen in Streifen auf bis zu
  8 Fäden, Rechteckmasken nur wo nötig, Schatten direkt und ohne Verdecktes gerechnet, nur der veränderte
  Bereich geht an KWin (`present_with_damage`). Das Bild bleibt gleich.
  `src/text.rs` rundet die Höhe der Zeilen in allen Streifen gleich (`INS_PLUS`), sonst wären Buchstaben an der
  Streifengrenze um eine Bildzeile gestreckt. `bild_malen` schneidet ab, was über dem
  Streifen liegt (tiny-skia rundet negative Lagen falsch). Test: `crates/mk-ui/tests/streifen.rs`.
- `iced_tiny_skia`, `src/window/compositor.rs` (29.12.2026): meldet dem Fensterverwalter den Unterschied zum **zuletzt gezeigten** Bild. Vorher blieb ohne Grafikkarte ein altes Bild stehen, wenn die Maus auf einen Knopf und gleich wieder weg ging.
- `iced_tiny_skia`, `src/primitive.rs` (29.12.2026): zählt die Dicke eines Strichs zum veränderten Bereich. Vorher blieben ohne Grafikkarte Reste vom Rand stehen, etwa beim Ring in Sui-Systeminfo. Test im selben File: `quellen/systeminfo/bauen test -p iced_tiny_skia`.
- `iced_tiny_skia`, `src/window/compositor.rs` (30.12.2026): meldet immer mindestens einen Bildpunkt als verändert. KWin ab 6.8 gibt sonst den vorigen Puffer nicht frei, und das Fenster hängt für immer.
