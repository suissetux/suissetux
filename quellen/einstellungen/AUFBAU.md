# Einstellungen (`suieinstellungen`): Aufbau

Die Einstellungen von SuisseTux. Programm `suieinstellungen [seite]`, Paket `suissetux-einstellungen`. Neun Bereiche mit Unterseiten: einfache Worte, je Zeile ein Bedienelement, kein «Mehr», keine toten Schalter, keine Verweise auf KDE-Module.

## Quellen (`src`)
- **Gerüst:** `daten.rs` (Seiten, Aufrufnamen, Zustände, `Tat` = alles, was etwas ändert), `app.rs` (Ablauf), `seiten.rs` (Seiten und Dialoge), `teile.rs` (Zeilen, Karten, Bedienelemente), `halt.rs` (Knöpfe mit Tastatur), `rollen.rs` (weiches Rollen), `stil.rs`, `zeichen.rs`, `suche.rs`, `texte.rs`.
- **Eigene Seiten:** `netzseite.rs`, `benutzerseite.rs`, `druckseite.rs`, `firewallseite.rs`, `standseite.rs` (Wiederherstellung), `schutzzeilen.rs`.
- **Logik ohne Oberfläche:** `netz.rs`, `benutzer.rs`, `firewall.rs`, `finger.rs`, `umstellen.rs` (Sprache), `farbprofil.rs`, `handy.rs`, `kamera.rs`, `gesicht.rs`.
- **Zugang zum System:** `dienste/`. In `mod.rs` stehen `lesen` je Bereich, `beobachten` und `tun`. `waechter.rs` meldet geänderte Dateien über inotify.
- **Programme mit Rechten:** `bin/`, aufgerufen über pkexec. Jedes nimmt nur geprüfte Einzelwerte an. Die Regeln dazu stehen in `daten/org.suissetux.einstellungen.policy`.
- **KWin-Effekt** `daten/effekt` (Kontrast und Gamma bei HDR), C++, weil KWin nur das zulässt. Er wird mit dem eigenen KWin gebaut (`quellen/kwin/bauen.sh`) und passt nur zu genau dieser Fassung.
- **Verwandte Ordner:** `quellen/finger`, `quellen/schutzstand`, `quellen/schale/druckstand`, `quellen/symbole`, `quellen/kwinwahl`.

Die App läuft als Benutzer. Systemänderungen gehen über vorhandene D-Bus-Dienste mit polkit oder über die kleinen Programme, nie über ein eigenes setuid.

## Neue Zeile oder Seite
1. Zustand und `Tat` in `daten.rs`, Lesen und Ausführen in `dienste/`, Zeile in `seiten.rs`.
2. Texte in allen vier Sprachen in `texte.rs`, ein Test meldet fehlende. Alltagsworte in `suche.rs`.
3. Aufrufname in `Seite::aus`. Soll eine Zeile aufleuchten, auch in `Seite::stelle`.
4. Bild hell und dunkel in `tests/oberflaeche.rs`.
5. Geht etwas auf diesem Gerät nicht, steht der Grund da oder die Zeile fehlt. Nie ein Schalter ohne Wirkung.

## Entscheide mit Grund
- **Nichts doppelt speichern:** Die App schreibt dieselben Dateien wie KDE und der Desktop (`kxkbrc`, `powerdevilrc`, `kdeglobals`, `desktop.toml`). `aussehen.rs` ändert nur einzelne Felder; der Desktop liest die Datei selbst neu.
- **Bildschirm:** Gelesen wird mit `kscreen-doctor -j`, Farbkraft und Spitzenhelligkeit stehen nur in `-o`. Nie direkt aufrufen, immer über `kwinwahl`, damit die Fassung zum laufenden KWin passt. `hdr`, `vrrPolicy` und `brightness` erscheinen nur, wenn der Bildschirm es kann.
- **VRR** wird nur geschrieben, wenn der Benutzer es wählt (`Tat::Vrr`). Alle anderen Befehle lassen es weg (Tests `vrr_nur_auf_wunsch`, `variable_bildrate_nur_auf_wunsch`).
- **Kontrast und Gamma ohne HDR:** `farbprofil.rs` schreibt ein ICC-Profil mit Kurve `vcgt` nach `~/.local/share/suissetux/farbprofile`, die Werte stehen im Dateinamen. 100/100 heisst kein Profil, damit Direct Scanout bleibt. Bei HDR lässt KWin das Profil weg, dort rechnet der Effekt (`dienste/bild.rs`). Fremde Profile bleiben unberührt.
- **Kontrast und Schärfe im Monitor:** `dienste/ddc.rs`, über das Bildschirmkabel.
- **Heikles** kehrt nach 15 Sekunden zurück, auch wenn die App abstürzt: eigener Wächterprozess (`--waechter`), nach einem Abbruch der Sitzung `--rueckweg`.
- **Schriften:** Punktgrösse = Grundgrösse × Textgrösse × Bereich. Bei GTK ohne Textgrösse, die steht in `text-scaling-factor`. Der Zeichner nimmt eine Schrift nur in genau passender Stärke; `schriften.rs` (`staerken`) ergänzt die fehlenden.
- **Zeichnen über die Grafikkarte** (wgpu), ohne sie von selbst über den Prozessor (tiny-skia). Das kostet etwas Startzeit und Speicher, bewegt sich aber bei hohen Auflösungen flüssig.
- **Sprache:** Der Wechsel läuft in `suissetux-sprache.service` weiter, auch wenn die App schliesst. Fortschritt in `/run/suissetux-sprache/stand`. Region bleibt getrennt, Wochentage und Monate folgen der Sprache. Die Paketliste (`umstellen::pakete`, `sprachhilfen`) muss gleich bleiben wie im Installer; `tests/sprachpakete.rs` vergleicht.
- **Handy:** KDE Connect teilt ab Werk alles Kopierte. `handy-vorgabe` schreibt darum je Gerät «aus», bevor gekoppelt wird. Die Wahl des Benutzers bleibt, solange das Gerät gekoppelt ist.

## Fallstricke
- **Zahlen vom D-Bus** immer mit Typ lesen (`let x: u32 = wert(…)`). Ohne Typ nimmt Rust `i32`, und `wert` gibt still nichts zurück.
- **Meldung unten** liegt in `view()` in einer festen Ebene. Fehlt sie, verschiebt sich der Dialog im Stapel, das Feld verliert den Fokus, und ein getipptes Passwort landet im falschen Feld.
- **Netz ändern:** `Update` ohne alle Passwörter löscht die fehlenden. Scheitert `GetSecrets`, wird abgebrochen. `Reapply` beachtet Passwörter nicht, mit neuem Passwort darum immer neu verbinden. Nie `Managed=false` setzen, daraus findet der Benutzer nicht mehr heraus.
- **Passwörter** nur in `Geheim` und über stdin, nie in Meldungen oder auf der Befehlszeile.
- **Kennungen fremder Geräte** werden Teil eines Pfads: immer zuerst `kennung_ok`. `isAutoShareDisabled` von KDE Connect meldet immer «true»; massgebend ist die Datei.
- **Programme mit Rechten** glauben nur `PKEXEC_UID`, nie einer Angabe von aussen.
- **Laufwerkspasswort je Benutzer:** zuerst der neue LUKS2-Platz, dann der alte weg, nie der letzte. Freigegeben wird nur ein Platz mit unserem Token.
- **«Dateien behalten»** beim Entfernen eines Kontos folgt keinen Verweisen.
- **Kamera:** nur an, solange das Bild zu sehen ist. Vorschau gespiegelt, gespeichert ungespiegelt.
- **Tastatur:** nur `~/.config/kxkbrc` ändern, nie `/etc/default/keyboard`. Diese Datei gilt auch für die Passwortabfrage beim Start: Aussperrgefahr.
- **Schutzstand** (`quellen/schutzstand`): Ein laufender Dienst beweist keinen Echtzeitschutz. Was nicht belegt ist, heisst «Nicht feststellbar». Nie Lizenz- oder Zugangsdaten eines Schutzprogramms lesen.
- **Regler:** Solange eine Änderung läuft, nur die letzte nachschicken.
- **Zeichenketten** nie nach Bytes schneiden.
- `suissetux-portals.conf` gehört der Schale; hier noch einmal ausgeliefert, gäbe es einen Dateikonflikt.

## Bauen und prüfen
- `./bauen check`, `./bauen test`. Paket: `pakete/bauen.sh suissetux-einstellungen`. Fehlt dabei ein Programm aus `arbeit/kapsel/nachtrag`, zuerst `werkzeug/kapsel-bauen system`.
- Bilder aller Seiten: `./bauen test --test oberflaeche` und `--test netzseiten`, Ausgabe in `arbeit/bilder-einstellungen`.
- `tests/netzdienst.rs` stellt NetworkManager auf einem eigenen `dbus-daemon` nach. **Dort nie `flug(false)` oder `proxy::setzen` aufrufen:** Sie wirken auf den echten PC.
- Tempo messen: `./bauen build --release --example messlauf --features messlauf`, danach in `werkzeug/gpu-probe` starten. Schalter: `RAD` rollt von selbst, `KLEIN` kleines Fenster, `ECHT` mit den wirklichen Diensten, `ENDE` Dauer, `AB` erstes gezähltes Bild. `TUN=1` führt echte Änderungen aus, nur in der Messumgebung.
- Schutzstand: `cargo test` in `quellen/schutzstand`, Bilder mit `schutzstand_anzeigen`.
- In der VM Programme mit `systemd-run --user` starten. Über ssh gehören sie nicht zur Sitzung am Bildschirm, dann sagt pkexec «Not authorized».
- Kamera in der VM: `modprobe vivid` (YUYV) oder `v4l2loopback` mit `ffmpeg … -c:v mjpeg` (MJPG). HDR gibt es in der VM nicht, dort hilft eine Attrappe von `kscreen-doctor`.
- Nur auf echter Hardware prüfbar: HDR, Schärfe und Kontrast am Monitor, WLAN samt Hotspot, Firmennetz, Mobilfunk, Wake-on-LAN, Kamera, Fingersensor mit eigenem Speicher, Handy, Touchpad.

## Bewusst nicht dabei
OpenVPN einrichten (ein vorhandenes lässt sich einschalten), PPPoE, WLAN-Region (der Kern nimmt sie vom Sender), Tastenkürzel, Zeitplan für das Nachtlicht, Schalter für AppArmor, «Symbolleisten» bei den Schriften (KDE liest diese Angabe nicht mehr).
