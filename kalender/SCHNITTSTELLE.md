# SuiCalendar: Schnittstelle für Leiste und andere Programme

Stand: 27.12.2026

## Für die Leistenuhr: ein Aufruf genügt

Klick auf die Uhr ruft `TogglePopup` auf. Läuft SuiCalendar noch nicht, startet D-Bus die Übersicht selbst.

```
Bus            Sitzungsbus
Name           org.suissetux.Calendar
Pfad           /org/suissetux/Calendar
Schnittstelle  org.suissetux.Calendar1
```

```bash
busctl --user call org.suissetux.Calendar /org/suissetux/Calendar org.suissetux.Calendar1 TogglePopup
```

Die Leiste soll den Aufruf nicht blockierend machen. Der erste Aufruf nach der Anmeldung braucht rund 0,2 s, weitere rund 0,02 s.
Fehlt das Paket, antwortet der Bus mit `ServiceUnknown`; dann zeigt die Leiste ihre eigene Karte.

## Methoden

| Methode | Angabe | Wirkung |
|---|---|---|
| `TogglePopup` | – | Übersicht ein- oder ausblenden |
| `TogglePopupAbove` | `u` Punkte | dasselbe; so viel Luft lässt die schwebende Taskleiste gerade unter sich (angelegt 0) |
| `ShowPopup` | `s` JJJJ-MM-TT oder leer | Übersicht mit diesem Tag zeigen (leer = heute) |
| `HidePopup` | – | Übersicht ausblenden |
| `ShowMain` | – | Hauptfenster zeigen |
| `ShowDate` | `s` JJJJ-MM-TT | Hauptfenster bei diesem Tag |
| `ShowItem` | `s` Kennung | Eintrag öffnen |
| `ShowOccurrence` | `s` Kennung, `s` Beginn (RFC 3339 oder JJJJ-MM-TT) | Ein bestimmtes Vorkommen einer Serie öffnen |
| `NewEvent` | – | Editor für einen neuen Termin |
| `NewEventAt` | `s` JJJJ-MM-TT oder JJJJ-MM-TTThh:mm | wie oben, mit Beginn |
| `NewTask` | – | Editor für eine neue Aufgabe |
| `NewTaskAt` | `s` JJJJ-MM-TT oder JJJJ-MM-TTThh:mm | wie oben, mit Fälligkeit |
| `ShowSettings` | – | Einstellungen |
| `OpenUri` | `s` Datei (.ics) oder webcal-Link | Zum Import oder Abonnieren vorlegen; importiert nichts von selbst |

Ungültige Angaben ergeben `org.freedesktop.DBus.Error.InvalidArgs`. Ist im Hauptfenster gerade ein Editor
offen, verwirft kein Befehl die Eingaben; es erscheint nur ein Hinweis.

## Kommandozeile

```
suicalendar                              Hauptfenster
suicalendar --popup                      Übersicht ein-/ausblenden
suicalendar --popup --datum 2027-02-14   Übersicht mit diesem Tag
suicalendar --datum 2027-02-14           Hauptfenster bei diesem Tag
suicalendar --neu [--datum 2027-02-14]   Neuer Termin
suicalendar --aufgabe                    Neue Aufgabe
suicalendar --einstellungen              Einstellungen
suicalendar --item KENNUNG               Eintrag öffnen
suicalendar datei.ics | webcal://…       Import oder Abonnement vorlegen
suicalendar --hintergrund                Übersicht bereithalten, nichts zeigen (für systemd)
```

Unbekannte Angaben: Hilfe und Ende mit Code 2.

## Lage und Verhalten der Übersicht

- Layer-Shell-Fläche auf der Ebene *Overlay*, auf dem aktiven Bildschirm. Sie achtet den Platz, den die Leiste
  reserviert (`exclusive_zone`), und sitzt 12 px darüber und 12 px vom rechten Rand. Die Leistenhöhe ist also nirgends fest eingetragen.
- Schliessen: Esc, Klick daneben, ×, erneutes `TogglePopup`. ←/→ blättern, `t` springt zu heute.
- Ein Klick auf die Leiste erreicht die Leiste. Verliert die Übersicht dabei den Fokus, schliesst sie von selbst; ein
  `TogglePopup` innert 0,4 s danach zählt zum selben Klick und öffnet sie nicht wieder.
- Hell/dunkel folgt `~/.config/suissetux/desktop.toml` (`thema`).

## Prozesse und Dienste

| D-Bus-Name | Programm | systemd-Benutzerdienst | Läuft |
|---|---|---|---|
| `org.suissetux.Calendar` | `suicalendar --hintergrund` | `suicalendar-uebersicht` | ab dem ersten Aufruf |
| `org.suissetux.Calendar.Window` | `suicalendar` | `suicalendar-fenster` | solange das Fenster offen ist |
| `org.suissetux.Calendar.Dienst` | `suicalendar-dienst` | `suicalendar-dienst` | ab der Anmeldung (Erinnerungen, Abgleich) |

`org.suissetux.Calendar.Window` ist intern: immer `org.suissetux.Calendar` ansprechen.
Voraussetzung in der Sitzung: `WAYLAND_DISPLAY` steht in der Aktivierungsumgebung von D-Bus/systemd, und
`graphical-session.target` wird erreicht (macht `suissetux-sitzung.target`).
