// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Alles, was ein Klick oder eine Taste auslösen kann
use crate::{daten::Ende, zustand::Reiter};
use kern::{apps::Gruppe, einstellungen::{Ansicht, Einstellungen, Lage, Tempo}, wetter::Ort};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seite { Haupt, Wlan, Bluetooth, Ton, Energie, /// Verbundene Bluetooth-Geräte mit Akkustand
    Verbunden, Vpn, Drucker, Handy }
#[derive(Clone, Debug, PartialEq)]
pub enum Aktion {
    /// Drucker in den Einstellungen zeigen; Aufträge abbrechen; `Trennen` fragt beim ersten Mal nach; Dateien an Thunderbird, Handy …
    DruckerZeigen(String), DruckAbbrechen(Vec<i32>), HandyTun(String, crate::daten::Handytat), Teilen(Vec<PathBuf>),
    Nichts, Start, Schnell(Seite), Kalender, Zu,
    LeisteKlick(String), Starten(String, Option<usize>), NeuesFenster(String),
    FensterZeigen(String), FensterZu(String), FensterMini(String),
    LeisteMenue(String), StartMenue(String), GrundMenue, StartknopfMenue,
    LeisteAnheften(String, bool), StartAnheften(String, bool), /// Verknüpfung zur App auf den Desktop legen
    AufDesktop(String),
    Oeffnen(PathBuf), OrtOeffnen(String), OrtSuche, OrtWaehlen(Ort), WetterKlick,
    Fragen(Ende), Ausfuehren(Ende), /// Vorher die offenen Updates einspielen
    MitUpdates(Ende), Erzwingen(Ende), Sperren, Standby, Ruhezustand, BenutzerWechseln, BenutzerEinst,
    Tempo(Tempo), DunkelUm, RuheUm, WlanUm, KabelUm, BluetoothUm, FlugUm, NachtUm, StummUm, MikroUm,
    WlanWahl(String), WlanTrennen, BtVerbinden(String, bool), /// Ein VPN verbinden oder trennen; `VpnUm` ist die Kachel in den Schnelleinstellungen
    Vpn(String, bool), VpnUm, Ausgabe(String), Blockieren, Leistung(String),
    MitteilungZu(u32), MitteilungAktion(u32, String), MitteilungenLeeren,
    Monat(i32), InfoKlick(String), InfoMitte(String), InfoMenue(String), InfoPunkt(String, i32),
    /// Untermenü auf- oder zuklappen (Weg durch die Ebenen)
    Unter(Vec<usize>),
    // Zwischenablage; `Nehmen` fügt den Eintrag gleich ein
    Ablage, AblageNehmen(u64), AblageLoeschen(u64), AblageAnheften(u64, bool), AblageLeeren, AblageMerken,
    /// Eigenschaft eines Fensters umschalten (Zahl nach dem Protokoll), Kürzel von KWin auslösen
    FensterBit(String, u32), FensterKwin(String, &'static str),
    /// Datei mit einer bestimmten App öffnen
    MitApp(String, PathBuf), Auswerfen(PathBuf), AuswerfenGeraet(String), /// Menü zu einem Laufwerk in der Leiste; leer = die übrigen, die keinen Platz mehr hatten
    Laufwerk(String), /// Apps, die in der Taskleiste keinen Platz mehr haben
    LeisteRest(Vec<String>), LeerMenue,
    DesktopZeigen, Befehl(Vec<String>),
    // Desktop
    Tisch(Tischtun), Dateien(crate::daten::Dateitun),
    // Startmenü
    MehrAngeheftet, MehrEmpfohlen, Ansicht(Ansicht), Ordner(Option<Gruppe>), Umbenennen(bool), KategorieName(Gruppe), KategorieMenue(Gruppe), KategorieSchieben(Gruppe, i32), KategorieZeigen(Gruppe, bool), KategorienZurueck,
    /// Kategorie wechseln: zuerst fragen (nach dem Ziehen) oder gleich (aus dem Menü gewählt)
    Verschieben(String, Gruppe), VerschiebenNein, Rueckgaengig, DateiMenue(PathBuf), OrtMenue(String), Einrichten(Option<Reiter>),
    Feld(&'static str), Stufe(Wert, i32), Lage(Lage), Um(Schalter), OrtWeg(usize), OrtDazu, Startsymbol(bool), Programm(Option<String>), ProgrammSichern(bool), Programmsymbol(String), ProgrammOriginal, KategorieWahl(String), Kopieren(String),
}
/// Aktionen für die Symbole auf dem Desktop; sie gelten für die Auswahl
#[derive(Clone, Debug, PartialEq)]
pub enum Tischtun { Oeffnen, Umbenennen, Weg, Kopieren, Ausschneiden, Einfuegen, Rueck, Groesse(kern::einstellungen::Symbolgroesse), Sortieren(kern::einstellungen::Sortierung), Anordnen, Zeigen, Rechner, Heim, /** Alles neu lesen, wie F5 */ Neu }
/// Ein und Aus in „Startmenü einrichten“
#[derive(Clone, Debug, PartialEq)]
pub enum Schalter { Wetter, WetterRechts, Fahrenheit, Empfohlen, Alle, Benutzer, Orte, Knopf(&'static str), Ort(String) }
/// Zahlen in „Startmenü einrichten“
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wert { Rand, Luecke, Breite, Hoehe, Schrift, Symbol, Spalten, Reihen, KatSymbol, OrtSymbol, Zoom, EmpfAnzahl, KnopfGroesse, WetterBreite, WetterSchrift, WetterTage, WetterSymbol, WetterTagSymbol, WetterTakt }
impl Wert {
    /// Feld, kleinster und grösster Wert, Schritt, Einheit
    pub fn feld(self, e: &mut Einstellungen) -> (&mut u32, u32, u32, u32, &'static str) {
        let (m, w) = (&mut e.menue, &mut e.wetter);
        match self {
            Wert::Rand => (&mut m.rand, 0, 60, 2, ""), Wert::Luecke => (&mut m.luecke, 0, 60, 2, ""), Wert::Breite => (&mut m.breite, 460, 1600, 20, ""), Wert::Hoehe => (&mut m.hoehe, 420, 1600, 20, ""),
            Wert::Schrift => (&mut m.schrift, 70, 160, 5, " %"), Wert::Symbol => (&mut m.symbol, 24, 96, 4, ""), Wert::Spalten => (&mut m.spalten, 3, 12, 1, ""), Wert::Reihen => (&mut m.reihen, 1, 8, 1, ""),
            Wert::KatSymbol => (&mut m.kategoriesymbol, 20, 64, 4, ""), Wert::OrtSymbol => (&mut m.ortesymbol, 16, 48, 2, ""), Wert::Zoom => (&mut m.zoom, 100, 150, 5, " %"), Wert::EmpfAnzahl => (&mut m.empfohlen_anzahl, 2, 12, 2, ""), Wert::KnopfGroesse => (&mut m.knopfgroesse, 20, 44, 2, ""),
            Wert::WetterBreite => (&mut w.breite, 180, 420, 10, ""), Wert::WetterSchrift => (&mut w.schrift, 70, 160, 5, " %"), Wert::WetterTage => (&mut w.tage, 1, 8, 1, ""), Wert::WetterSymbol => (&mut w.symbol, 32, 128, 8, ""), Wert::WetterTagSymbol => (&mut w.tagsymbol, 16, 64, 4, ""), Wert::WetterTakt => (&mut w.takt, 5, 120, 5, " min"),
        }
    }
    pub fn stufe(self, e: &mut Einstellungen, n: i32) { let (v, min, max, s, _) = self.feld(e); *v = (*v as i64 + n as i64 * s as i64).clamp(min as i64, max as i64) as u32 }
}
