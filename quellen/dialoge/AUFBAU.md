# suidialog: eigene Dialogfenster

Ein Programm (`/usr/bin/suidialog`, Paket `suissetux-dialoge`) für alle kleinen Fenster. Die Aufgabe bestimmt der Name, unter dem es läuft, oder das erste Wort.

| Aufgabe | Aufruf | Einbau | Rückfall |
|---|---|---|---|
| Passwortabfrage (polkit) | `suidialog agent`, zeigt `suidialog karte` | `suissetux-polkit.service` in `suissetux-sitzung.target.wants` | `OnFailure=plasma-polkit-agent.service` |
| `kdialog`, `zenity` | `/usr/lib/suissetux/dialoge/…` | PATH der Sitzung (`environment.d/99-suissetux-dialoge.conf`) | gleiches Programm in `/usr/bin` |
| Programm antwortet nicht | `kwin_killer_helper` | KWin sucht zuerst im PATH | Original in `libexec` |
| Fenster ohne Rahmen, Vollbild | `kwin_dialog_helper`, nur vom eigenen KWin gerufen (ab 6.8) | PATH | keiner; ohne Anzeige bleibt die Änderung bestehen |
| GnuPG | `suidialog-pinentry` | Alternativen `pinentry`, `pinentry-x11` (95) | `pinentry-qt`, ohne Anzeige das Terminal |
| SSH, Git | `suidialog-askpass` | Alternative `ssh-askpass` (60) | SSH fragt im Terminal |
| «Weitere in Discover suchen» | `plasma-discover` | PATH | echtes Discover, wenn installiert |
| Netzlaufwerk verbinden | `suissetux-netzlaufwerk [adresse]` | App im Startmenü, Rechtsklick in Dolphin | Adresse direkt in Dolphin |
| «Über …» der eigenen Apps | `suidialog ueber <kennung>` | – | – |
| Bildschirm freigeben | `daten/qml`, `portal/` | nur für das Portal von KDE | – |

## Quellen (`src`)
- **Grundlage:** `main.rs` (Verteiler), `fenster.rs` (Verbindung zu KWin), `baukasten.rs`, `dialog.rs` (Dialog als Daten), `feld.rs` (Textfeld), `text.rs`, `texte.rs`.
- **Nachbauten:** `kd.rs` (kdialog), `ze.rs` (zenity), `fortschritt.rs`, `portal.rs` (Dateiauswahl), `toeter.rs`, `rahmenlos.rs`.
- **Passwort:** `polkit.rs`, `helfer.rs` (Gespräch mit `polkit-agent-helper-1`), `karte.rs`, `pin.rs`, `wer.rs` (wer fragt), `satz.rs` (übersetzt Sätze, die Debian nur englisch liefert).
- **Netzlaufwerk:** `netz.rs` (Fenster), `suche.rs` (Computer finden), `smb.rs` (Adresse, Prüfung, Zugang).
- `portal/`: kleine Bibliothek, nur für `plasma-xdg-desktop-portal-kde`. `daten/qml`: zwei QML-Module, die es sonst nur mit der ganzen Plasma-Oberfläche gäbe.

## Entscheide und Fallstricke
- **PATH:** Die Datei muss `99-suissetux…` heissen. `99-environment.conf` liest `/etc/environment` und setzt PATH neu; was vorher kommt, geht verloren.
- **Nie beide Agenten, nie keiner:** `suissetux-polkit.service` hat bewusst kein `Restart=`. Nach einem Ausfall gilt bis zur nächsten Anmeldung der Agent von KDE. Nur `KillSignal=SIGUSR1` gilt als sauberes Ende.
- **Die Karte ist ein eigener Prozess** und wird vorgewärmt. Stürzt sie ab, kommt sofort eine neue. Beim zweiten Mal endet der Agent mit Fehler und KDE übernimmt.
- **Das Passwort bleibt im Kartenprozess.** Er spricht selbst mit polkit, überschreibt danach den Speicher und ist gegen Auslesen gesperrt.
- **Befehl hinter `pkexec`:** polkit gibt die Einzelheiten nicht weiter. Die Karte liest sie aus `/proc/<pid>/cmdline` und nimmt sie nur, wenn sie zum Satz von polkit passen.
- **Unbekanntes geht unverändert ans Original** (Kalender, Farbwahl, `--dontagain` und so weiter).
- **Bildschirm freigeben:** Der Ersatz für `org.kde.taskmanager` zeigt Symbole statt Vorschaubilder. `portal/` ist nötig, weil das Portal von Debian 13 das Protokoll des neueren KWin nicht verträgt; bei einem neueren Portal prüfen, ob sie weg kann.

### Netzlaufwerk
- Gesucht wird fünf Sekunden über WS-Discovery (Windows, viele NAS) und Avahi (Linux, Mac, NAS). Computer, die nur SSH anbieten, stehen zuunterst.
- Die Adresse wird vorher mit `libsmbclient` geprüft (wie KIO, erst bei Bedarf geladen). Darum sagen Fehlermeldungen, woran es liegt. Eingehängt wird nichts.
- **Der Benutzername gehört in die Adresse** (`smb://name@server/freigabe`), das Passwort nie. Ohne Namen versucht KIO es mit dem angemeldeten Benutzer und fragt nochmals.
- «Passwort merken» ist aus. Der Passwortdienst von KDE legt den Zugang trotzdem in die Brieftasche; `hinterlegen` stellt dort darum sofort den alten Zustand her. Im Speicher bleibt er bis zur Abmeldung.
- `wsdd2` auf manchen NAS stürzt ab, wenn die erste HTTP-Zeile gestückelt ankommt: Anfrage immer in einem Stück senden.

## Bauen und prüfen
- `./bauen test`. Mit `BILDER=<Ordner> ./bauen test` entstehen Bilder aller Fenster, hell und dunkel.
- Paket: `pakete/bauen.sh suissetux-dialoge`.
- Neue Texte in `src/texte.rs` (vier Sprachen), ein Test meldet fehlende.
- In der VM nach jeder Änderung am Agenten: eine Passwortfrage beantworten, den Agenten hart beenden und prüfen, dass der von KDE übernimmt.

## Grenzen
- Kein Anschluss an Bildschirmleser. Ausweg: `systemctl --user mask suissetux-polkit`, dann gilt der Agent von KDE.
- Keine Vorschaubilder beim Freigeben des Bildschirms.
