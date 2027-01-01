// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Schnelleinstellungen mit Mitteilungen, dazu die Seiten für WLAN, Bluetooth und Ton
use super::*;
use crate::{aktion::{Aktion, Seite}, baukasten::{Regler, zeichen as zei}, daten::{Ende, Mitteilung}};
use kern::{sprache::tf, t};
pub const BREITE: f32 = 420.0;
pub(super) const P: f32 = 22.0;

/// Breite für den Titel: Im Verlauf steht rechts daneben noch die Uhrzeit, darunter darf er nie geraten
fn titelbreite(m: &mut Maler, z: &Zustand, n: &Mitteilung, b: f32, klein: bool) -> f32 { let uhr = n.zeit.filter(|_| klein).map_or(0.0, |w| m.l.mittel.textbreite(&z.format.uhr(&w), &Stil::neu(12.0, 400, m.f.matt)).ceil() + 10.0); b - 104.0 - uhr }
/// Der Titel bricht um, statt abgeschnitten zu werden: allein auf drei Zeilen, mit Text darunter auf zwei
fn titelzeilen(n: &Mitteilung) -> usize { if n.text.is_empty() { 3 } else { 2 } }
/// Was der Titel über seine erste Zeile hinaus braucht
fn titelplus(m: &mut Maler, z: &Zustand, n: &Mitteilung, b: f32, klein: bool) -> f32 { let tb = titelbreite(m, z, n, b, klein); (m.l.mittel.absatzhoehe(&n.titel, &Stil::neu(14.5, 600, m.f.tinte), tb, titelzeilen(n)) - 18.0).max(0.0) }
pub fn mitteilung(m: &mut Maler, z: &Zustand, n: &Mitteilung, r: Rechteck, klein: bool) {
    let f = m.f; let id = format!("mt{}:{}", if klein { "" } else { "p" }, n.id);
    let u = m.ueber(&id, r); /* Die aufpoppende Karte hat Fläche und Rand schon, wie jede andere Karte des Desktops */ if klein { m.l.rund(r, 14.0, f.karte.misch(f.sanft, 0.5 * u)) } /* Dringendes, etwa die Warnung eines Virenscanners, ist am roten Rand sofort zu erkennen */ if n.dringend { m.l.rahmen(r, 14.0, 2.0, f.signal()) } else if klein { m.l.rahmen(r, 14.0, 1.0, f.linie) }
    /* Führt sie nirgends hin, ist sie mit dem Klick gelesen und erledigt */ let haupt = n.aktionen.iter().find(|a| a.0 == "default"); m.zone(&id, r, if haupt.is_some() { Aktion::MitteilungAktion(n.id, "default".into()) } else { Aktion::MitteilungZu(n.id) });
    bildsymbol(m, z, n.bild.is_some().then_some(format!("mt:{}", n.id)).as_deref(), &n.symbol, &n.app, r.x + 16.0, r.y + 16.0, 34.0);
    let (x, b) = (r.x + 64.0, r.b - 64.0 - 40.0);
    let (tb, plus) = (titelbreite(m, z, n, r.b, klein), titelplus(m, z, n, r.b, klein)); m.l.absatz(&n.titel, x, r.y + 15.0, tb, titelzeilen(n), &Stil::neu(14.5, 600, f.tinte)); let h = plus + m.l.absatz(&n.text, x, r.y + 34.0 + plus, r.b - 80.0, if klein { 2 } else { 4 }, &Stil::neu(13.0, 400, f.matt));
    if klein && let Some(w) = n.zeit { m.l.text(&z.format.uhr(&w), r.x + r.b - 40.0, r.y + 24.0, &Stil::neu(12.0, 400, f.matt).rechts()); }
    m.strichknopf(&format!("{id}#zu"), Rechteck::neu(r.x + r.b - 35.0, r.y + 10.0, 26.0, 26.0), zei::ZU, 13.0, f.matt, t("Schliessen"), Aktion::MitteilungZu(n.id));
    let k: Vec<_> = n.aktionen.iter().filter(|a| a.0 != "default" && !a.1.is_empty()).take(3).collect(); let mut kx = x;
    for (i, (a, s)) in k.iter().enumerate() {
        let kb = (m.l.mittel.textbreite(s, &Stil::neu(13.5, 500, f.tinte)).ceil() + 26.0).min(b); if kx + kb > r.x + r.b - 14.0 { break }
        m.textknopf(&format!("{id}#{a}"), Rechteck::neu(kx, r.y + 42.0 + h, kb, 32.0), s, i == 0, Aktion::MitteilungAktion(n.id, a.clone())); kx += kb + 8.0;
    }
}
pub fn mitteilungshoehe(m: &mut Maler, z: &Zustand, n: &Mitteilung, b: f32, klein: bool) -> f32 {
    let h = titelplus(m, z, n, b, klein) + if n.text.is_empty() { 0.0 } else { m.l.mittel.absatzhoehe(&n.text, &Stil::neu(13.0, 400, m.f.matt), b - 80.0, if klein { 2 } else { 4 }) };
    let k = if n.aktionen.iter().any(|a| a.0 != "default" && !a.1.is_empty()) { 40.0 } else { 0.0 }; (34.0 + h + 14.0 + k).max(66.0)
}
fn kachel(m: &mut Maler, id: &str, r: Rechteck, d: &str, text: &str, an: bool, a: Aktion, mehr: Option<Aktion>) {
    let f = m.f; let v = m.weich.wert(&format!("{id}#an"), if an { 1.0 } else { 0.0 }, if an { 1.0 } else { 0.0 }); let u = m.ueber(id, r); let druck = if m.gedrueckt == Some(id) { 0.14 } else { 0.0 };
    m.l.rund(r, 14.0, f.karte.misch(f.sanft, u).misch(f.akzent.misch(f.tinte, 0.12 * u), v).misch(f.tinte, druck)); m.l.rahmen(r, 14.0, 1.0, f.linie.misch(f.link, v));
    if m.fokus == Some(id) { m.l.rahmen(Rechteck::neu(r.x - 3.0, r.y - 3.0, r.b + 6.0, r.h + 6.0), 17.0, 2.0, f.link) }
    let c = f.tinte.misch(f.auf, v); let mx = r.x + r.b / 2.0; m.l.strich(d, mx - 11.0, r.y + 20.0, 22.0, 2.0, c);
    m.l.text(text, mx, r.y + 60.0, &Stil::neu(13.5, 500, c).mitte().breit(r.b - 12.0)); m.zone(id, r, a);
    if let Some(a) = mehr { let k = Rechteck::neu(r.x + r.b - 32.0, r.y + 6.0, 26.0, 26.0); let mid = format!("{id}#mehr"); let u = m.ueber(&mid, k); m.l.rund(k, 7.0, c.deck(0.16 * u)); if m.fokus == Some(&mid) { m.l.rahmen(k, 7.0, 2.0, c) } m.l.strich(zei::RECHTS, k.x + 6.0, k.y + 6.0, 14.0, 2.4, c); m.zone(&mid, k, a); }
}
/// `rb`, `h`: Masse der Fläche. Die Karte liegt unten rechts und ist so hoch wie nötig.
pub fn schnell(m: &mut Maler, z: &Zustand, rb: f32, h: f32) {
    let (x0, unten) = (rb - z.einst.kartenrand(LUFT) - BREITE, h - LUFT); let hoechst = h - LUFT - RAND.min(h * 0.05).max(LUFT);
    match z.seite { Seite::Energie => return energie(m, z, x0, unten, hoechst), Seite::Verbunden => return verbunden(m, z, x0, unten, hoechst), Seite::Vpn => return vpn(m, z, x0, unten, hoechst), Seite::Drucker => return super::geraetekarten::drucker(m, z, x0, unten, hoechst), Seite::Handy => return super::geraetekarten::handy(m, z, x0, unten, hoechst), _ => {} }
    if z.seite != Seite::Haupt { return seite(m, z, x0, unten, hoechst.min(560.0)) }
    let f = m.f; let b = BREITE - 2.0 * P;
    let mut regler = vec![]; if let Some(v) = z.hell { regler.push((zei::SONNE, v, false, Regler::Helligkeit)) } if z.ton.da { regler.push((tonzeichen(z), z.ton.laut, z.ton.stumm, Regler::Ton)) }
    let n = &z.netz;
    let einst = |s: &str| Some(Aktion::Befehl(vec!["suieinstellungen".into(), s.into()]));
    let kabel = (if n.kabel_verbindet { t("Verbindet …") } else { t("Netzwerk") }.to_string(), "k:kabel", if n.kabel || n.kabel_verbindet { zei::KABEL } else { zei::KEIN_NETZ }, n.kabel || n.kabel_verbindet, Aktion::KabelUm, einst("internet"));
    let bt = z.bt.geraete.iter().find(|g| g.verbunden).map(|g| g.name.clone()).unwrap_or_else(|| t("Bluetooth").into());
    // Steckt neben dem WLAN auch ein Kabel, hat jedes seine eigene Kachel
    let mut v = vec![]; if n.aus || n.kabel_geraet && n.kabel_steckt || !n.wlan_geraet { v.push(kabel) }
    if n.wlan_geraet { v.push((n.wlan.as_ref().map(|w| w.0.clone()).unwrap_or_else(|| t("WLAN").into()), "k:netz", zei::WLAN, n.wlan_an, Aktion::WlanUm, Some(Aktion::Schnell(Seite::Wlan)))) }
    if let Some(e) = n.vpn.first() { let laeuft = e.stand != kern::vpn::Stand::Aus; v.push((if laeuft { e.name.clone() } else { "VPN".into() }, "k:vpn", zei::VPN, laeuft, Aktion::VpnUm, Some(Aktion::Schnell(Seite::Vpn)))) }
    if z.bt.da { v.push((bt, "k:bt", zei::BLUETOOTH, z.bt.an, Aktion::BluetoothUm, Some(Aktion::Schnell(Seite::Bluetooth)))) }
    v.push((t("Nicht stören").into(), "k:ruhe", zei::RUHE, z.einst.nicht_stoeren, Aktion::RuheUm, None));
    if let Some(an) = z.flug() { v.push((t("Flugmodus").into(), "k:flug", zei::FLUG, an, Aktion::FlugUm, None)) }
    v.push((t("Dunkel").into(), "k:dunkel", zei::HALB, z.einst.dunkel(), Aktion::DunkelUm, None)); v.push((t("Nachtlicht").into(), "k:nacht", zei::SONNE, z.einst.nachtlicht, Aktion::NachtUm, None));
    // Nur wer ein VPN hat, bekommt bei Bedarf eine dritte Reihe; sonst bleibt alles, wie es war
    let platz = if v.len() > 6 && !n.vpn.is_empty() { 9 } else { 6 }; let reihen = (platz / 3) as f32;
    if v.len() < platz { v.push((t("Bildschirmfoto").into(), "k:foto", zei::KAMERA, false, Aktion::Befehl(vec!["spectacle".into()]), None)) }
    if v.len() < platz { v.push((t("Mikrofon").into(), "k:mikro", zei::MIKRO, z.ton.mikro && !z.ton.mikro_stumm, Aktion::MikroUm, None)) }
    // Abstand zwischen der letzten Mitteilung und der nächsten Überschrift
    let luft = if z.verlauf.is_empty() { 0.0 } else { 10.0 }; let fest = luft + 22.0 + 30.0 + 32.0 + reihen * 96.0 + regler.len() as f32 * 44.0 + 18.0 + 62.0;
    let hoehen: Vec<f32> = z.verlauf.iter().map(|n| mitteilungshoehe(m, z, n, b, true)).collect(); let inhalt = hoehen.iter().map(|h| h + 8.0).sum::<f32>();
    let mh = if hoehen.is_empty() { 34.0 } else { inhalt.min(hoechst - fest).max(80.0) };
    // Auf einem kleinen Bildschirm ist alles zusammen höher als der Platz: Dann rollt die ganze Karte
    let ganz = fest + mh; let k = Rechteck::neu(x0, unten - ganz.min(hoechst), BREITE, ganz.min(hoechst)); m.karte(k, 16.0); m.grundieren(k, 16.0); let innen = Rechteck::neu(k.x, k.y + 6.0, k.b, k.h - 12.0);
    m.rollbar_wenn(ganz > hoechst + 0.5, "schnellkarte", innen, |m| {
        let x = k.x + P; let mut y = k.y + 22.0;
        m.text(t("Mitteilungen"), x, y + 10.0, 16.0, 600, f.tinte);
        if !hoehen.is_empty() { let s = t("Alle löschen"); let kb = m.l.mittel.textbreite(s, &Stil::neu(13.5, 500, f.tinte)).ceil() + 20.0; let r = Rechteck::neu(x + b - kb + 10.0, y - 5.0, kb, 30.0); m.knopf("leeren", r, 7.0, Aktion::MitteilungenLeeren); m.l.text(s, r.x + kb / 2.0, y + 10.0, &Stil::neu(13.5, 500, f.link).mitte()); }
        y += 34.0;
        if hoehen.is_empty() { m.text(t("Keine neuen Mitteilungen"), x, y + 6.0, 13.5, 400, f.matt); }
        else { /* Der Rollbalken steht neben den Karten */ m.rollbar("mitteilungen", Rechteck::neu(x, y, b + 11.0, mh - 4.0), |m| { let mut yy = y; for (n, h) in z.verlauf.iter().zip(&hoehen) { mitteilung(m, z, n, Rechteck::neu(x, yy, b, *h), true); yy += h + 8.0 } inhalt - 8.0 }) }
        y = k.y + 52.0 + mh + luft; m.text(t("Schnelleinstellungen"), x, y + 12.0, 16.0, 600, f.tinte); y += 34.0;
        let kb = (b - 20.0) / 3.0; for (i, (s, id, d, an, a, mehr)) in v.into_iter().take(platz).enumerate() { kachel(m, id, Rechteck::neu(x + (i % 3) as f32 * (kb + 10.0), y + (i / 3) as f32 * 94.0, kb, 84.0), d, &s, an, a, mehr) }
        y += reihen * 96.0;
        for (d, w, matt, was) in regler {
            let ton = was == Regler::Ton;
            if ton { m.strichknopf("stumm", Rechteck::neu(x - 8.0, y + 4.0, 36.0, 36.0), d, 20.0, f.tinte, t("Stumm"), Aktion::StummUm) } else { m.l.strich(d, x, y + 12.0, 20.0, 2.0, f.tinte) }
            m.regler(if ton { "r:ton" } else { "r:hell" }, Rechteck::neu(x + 38.0, y + 6.0, b - 38.0 - if ton { 36.0 } else { 0.0 }, 32.0), w, matt, was);
            if ton { m.strichknopf("ausgabe", Rechteck::neu(x + b - 28.0, y + 6.0, 32.0, 32.0), zei::RECHTS, 14.0, f.tinte, t("Ausgabe"), Aktion::Schnell(Seite::Ton)) } y += 44.0;
        }
        y += 12.0; m.l.rund(Rechteck::neu(x, y, b, 1.0), 0.0, f.linie); y += 9.0;
        let s = z.akku.as_ref().map(|a| { let p = tf(if a.laedt { "Akku {} %, wird geladen" } else { "Akku {} %" }, &a.prozent.to_string()); if a.minuten > 0 && !a.laedt { format!("{p}, {}", tf("noch etwa {}", &format!("{}:{:02} h", a.minuten / 60, a.minuten % 60))) } else { p } }).unwrap_or_else(|| z.format.datum_lang(z.jetzt.date_naive()));
        m.l.text(&s, x, y + 22.0, &Stil::neu(13.5, 400, f.matt).breit(b - 100.0));
        m.strichknopf("s:aus", Rechteck::neu(x + b - 38.0, y, 44.0, 44.0), zei::AUS, 20.0, f.tinte, t("Ausschalten"), Aktion::Fragen(Ende::Aus)); m.strichknopf("s:sperren", Rechteck::neu(x + b - 86.0, y, 44.0, 44.0), zei::SCHLOSS, 20.0, f.tinte, t("Sperren"), Aktion::Sperren); ganz - 12.0
    });
}
/// Dauer in Worten; 0 heisst nie
pub fn dauer(m: u32) -> String { match m { 0 => t("Nie").into(), 1 => t("1 Minute").into(), 60 => t("1 Stunde").into(), m if m % 60 == 0 => tf("{} Stunden", &(m / 60).to_string()), m => tf("{} Minuten", &m.to_string()) } }
/// Name ohne passende App: wenigstens gross geschrieben
fn gross(n: &str) -> String { let mut c = n.chars(); c.next().map(|a| a.to_uppercase().chain(c).collect()).unwrap_or_default() }
/// Karte unten rechts mit Titel und „Zurück“; liefert die linke Kante des Inhalts
pub(super) fn kopf(m: &mut Maler, k: Rechteck, titel: &str) -> f32 { m.karte(k, 16.0); let x = k.x + P; m.strichknopf("zurueck", Rechteck::neu(x - 8.0, k.y + 16.0, 36.0, 36.0), zei::LINKS, 18.0, m.f.tinte, t("Zurück"), Aktion::Schnell(Seite::Haupt)); m.text(titel, x + 38.0, k.y + 34.0, 16.0, 600, m.f.tinte); x }
/// Letzte Zeile einer Karte: führt in die Einstellungen
pub(super) fn einstellzeile(m: &mut Maler, x: f32, y: f32, b: f32, text: &str, seite: &str) {
    let f = m.f; m.l.rund(Rechteck::neu(x, y, b, 1.0), 0.0, f.linie); let r = Rechteck::neu(x - 8.0, y + 8.0, b + 16.0, 42.0); m.knopf("einst", r, 9.0, Aktion::Befehl(vec!["suieinstellungen".into(), seite.into()]));
    m.l.strich(zei::STELLEN, x, r.y + 11.0, 20.0, 2.0, f.tinte); m.l.text(text, x + 32.0, r.y + 21.0, &Stil::neu(14.0, 500, f.tinte).breit(b - 60.0)); m.l.strich(zei::RECHTS, x + b - 16.0, r.y + 13.0, 16.0, 2.2, f.matt);
}
/// Energie: blockieren, was eingestellt ist, wer blockiert, und die Leistung
fn energie(m: &mut Maler, z: &Zustand, x0: f32, unten: f32, hoechst: f32) {
    let f = m.f; let b = BREITE - 2.0 * P; let e = &z.energie; let durch: Vec<_> = e.durch.iter().take(4).collect(); let mut zeilen = vec![("Bildschirm abdunkeln nach", e.zeiten.dunkler), ("Bildschirm aus nach", e.zeiten.aus)]; if e.kann_standby { zeilen.push(("Standby nach", e.zeiten.standby)) }
    let stufen: Vec<_> = [("power-saver", "Sparen"), ("balanced", "Ausgewogen"), ("performance", "Höchste")].into_iter().filter(|s| e.leistungen.iter().any(|l| l == s.0)).collect(); let lh = if stufen.len() > 1 { 78.0 } else { 0.0 };
    let unter = t(if e.blockiert { "Bildschirm und PC bleiben an, bis Sie es ausschalten oder sich abmelden" } else { "Zum Beispiel für einen langen Download" }); let us = Stil::neu(12.5, 400, f.matt); let uh = m.l.mittel.absatzhoehe(unter, &us, b - 70.0, 2);
    let inhalt = 30.0 + uh + 12.0 + durch.len() as f32 * 48.0 + 9.0 + zeilen.len() as f32 * 32.0 + 6.0 + lh; let sicht = inhalt.min(hoechst - 126.0); let h = 126.0 + sicht; let k = Rechteck::neu(x0, unten - h, BREITE, h); let x = kopf(m, k, t("Energie"));
    m.rollbar_wenn(inhalt > sicht + 0.5, "energie", Rechteck::neu(x - 8.0, k.y + 62.0, b + 20.0, sicht + 4.0), |m| {
        let mut y = k.y + 66.0;
        let r = Rechteck::neu(x - 8.0, y - 4.0, b + 16.0, 30.0 + uh + 8.0); m.knopf("blockieren", r, 9.0, Aktion::Blockieren); m.l.text(t("Energiesparen blockieren"), x, y + 11.0, &Stil::neu(14.5, 600, f.tinte).breit(b - 66.0)); m.l.absatz(unter, x, y + 25.0, b - 70.0, 2, &us); m.schalter("blockieren", x + b - 42.0, r.y + r.h / 2.0, e.blockiert); y += 30.0 + uh + 12.0;
        for (n, g) in durch { let a = kern::apps::zu_fenster(&z.apps, n); let name = a.map(|a| a.name.clone()).unwrap_or_else(|| gross(n)); let sy = a.map(crate::zustand::symbol).unwrap_or_else(|| n.clone()); appsymbol(m, &sy, &name, x, y + 6.0, 30.0); m.l.text(&tf("{} blockiert gerade", &name), x + 42.0, y + if g.is_empty() { 21.0 } else { 13.0 }, &Stil::neu(13.5, 500, f.tinte).breit(b - 42.0)); m.l.text(g, x + 42.0, y + 31.0, &Stil::neu(12.5, 400, f.matt).breit(b - 42.0)); y += 48.0 }
        m.l.rund(Rechteck::neu(x, y, b, 1.0), 0.0, f.linie); y += 9.0;
        for (s, v) in zeilen { m.l.text(t(s), x, y + 16.0, &Stil::neu(13.5, 400, f.matt).breit(b * 0.66)); m.l.text(&dauer(v), x + b, y + 16.0, &Stil::neu(13.5, 500, if e.blockiert { f.matt } else { f.tinte }).rechts()); y += 32.0 } y += 6.0;
        if lh > 0.0 { m.l.text(t("Leistung"), x, y + 12.0, &Stil::neu(14.5, 600, f.tinte)); let kb = (b - 8.0 * (stufen.len() as f32 - 1.0)) / stufen.len() as f32; for (i, (s, n)) in stufen.iter().enumerate() { m.textknopf(&format!("l:{s}"), Rechteck::neu(x + i as f32 * (kb + 8.0), y + 28.0, kb, 36.0), t(n), e.leistung == *s, Aktion::Leistung(s.to_string())) } }
        inhalt + 4.0
    });
    einstellzeile(m, x, k.y + h - 58.0, b, t("Energie-Einstellungen"), "energie");
}
/// Akkustand als Balken in passender Farbe, rechts die Zahl
pub(super) fn akkubalken(m: &mut Maler, id: &str, a: u8, laedt: bool, x: f32, y: f32, b: f32) {
    use kern::energie::{Fuellung, fuellung}; let f = m.f; let farbe = match fuellung(a) { Fuellung::Gut => Farbe::hex(if f.dunkel { 0x4CC38A } else { 0x1E9E63 }), Fuellung::Mittel => Farbe::hex(if f.dunkel { 0xF5B14C } else { 0xE58A0F }), Fuellung::Knapp => f.rot }; let v = m.weich.wert(&format!("akku:{id}"), 0.0, a.min(100) as f32 / 100.0);
    let r = Rechteck::neu(x, y, b - if laedt { 74.0 } else { 54.0 }, 10.0); m.l.rund(r, 5.0, f.linie); if a > 0 { m.l.rund(Rechteck::neu(r.x, r.y, (r.b * v).max(10.0), r.h), 5.0, farbe) } if laedt { m.l.strich(zei::BLITZ, r.x + r.b + 9.0, y - 3.0, 16.0, 2.2, farbe) } m.l.text(&format!("{a} %"), x + b, y + 5.0, &Stil::neu(14.0, 600, f.tinte).rechts());
}
/// Verbundene Bluetooth-Geräte: farbiges Bild, voller Name und der Akku als Balken in passender Farbe
fn verbunden(m: &mut Maler, z: &Zustand, x0: f32, unten: f32, hoechst: f32) {
    let f = m.f; let b = BREITE - 2.0 * P; let ns = Stil::neu(14.5, 600, f.tinte); let tb = m.l.mittel.textbreite(t("Trennen"), &Stil::neu(13.5, 500, f.tinte)).ceil() + 26.0;
    let g: Vec<_> = z.bt.geraete.iter().filter(|g| g.verbunden).map(|g| (g, m.l.mittel.absatzhoehe(&g.name, &ns, b - 72.0 - tb, 2).max(28.0))).collect(); let inhalt = g.iter().map(|g| g.1 + 58.0).sum::<f32>().max(44.0); let sicht = inhalt.min(hoechst - 136.0);
    let h = 66.0 + sicht + 70.0; let k = Rechteck::neu(x0, unten - h, BREITE, h); let x = kopf(m, k, t("Verbundene Geräte")); let y0 = k.y + 66.0;
    if g.is_empty() { m.text(t("Kein Gerät verbunden"), x, y0 + 18.0, 13.5, 400, f.matt); }
    m.rollbar("verbunden", Rechteck::neu(x, y0, b + 11.0, sicht), |m| { let mut y = y0; for (g, nh) in &g {
        m.l.symbol(g.art.bild(), x, y + 4.0, 46.0); m.l.absatz(&g.name, x + 62.0, y + 3.0, b - 72.0 - tb, 2, &ns); m.textknopf(&format!("trenn:{}", g.pfad), Rechteck::neu(x + b - tb, y, tb, 30.0), t("Trennen"), false, Aktion::BtVerbinden(g.pfad.clone(), false)); let yb = y + nh + 16.0;
        match g.akku {
            Some(a) => akkubalken(m, &g.pfad, a, false, x + 62.0, yb, b - 62.0),
            None => { m.l.text(t("Dieses Gerät meldet keinen Akkustand"), x + 62.0, yb + 5.0, &Stil::neu(12.5, 400, f.matt).breit(b - 62.0)); }
        } y += nh + 58.0 } inhalt - 8.0 });
    einstellzeile(m, x, k.y + h - 58.0, b, t("Bluetooth-Einstellungen"), "bluetooth");
}
/// Alle VPN: eigene zum Ein- und Ausschalten, dazu jedes, das ein anderes Programm aufgebaut hat
fn vpn(m: &mut Maler, z: &Zustand, x0: f32, unten: f32, hoechst: f32) {
    use kern::vpn::Stand; let f = m.f; let b = BREITE - 2.0 * P; let ks = Stil::neu(13.5, 500, f.tinte); let ns = Stil::neu(14.5, 600, f.tinte); let us = Stil::neu(12.5, 400, f.matt);
    let zeilen: Vec<_> = z.netz.vpn.iter().map(|v| {
        let app = v.anbieter().and_then(|a| a.app(&z.apps)); let an = v.stand != Stand::Aus;
        // Was wir nicht selbst trennen können, öffnet das Programm des Anbieters
        let knopf = if !an { Some(("Verbinden", Aktion::Vpn(v.schluessel().into(), true))) } else if v.trennbar() { Some(("Trennen", Aktion::Vpn(v.schluessel().into(), false))) } else { app.map(|a| ("Öffnen", Aktion::Starten(a.id.clone(), None))) };
        let kb = knopf.as_ref().map_or(0.0, |k| m.l.mittel.textbreite(t(k.0), &ks).ceil() + 26.0); let mehr = app.filter(|_| knopf.as_ref().is_none_or(|k| k.0 != "Öffnen")); let tb = b - 62.0 - kb - if kb > 0.0 { 10.0 } else { 0.0 } - if mehr.is_some() { 36.0 } else { 0.0 };
        let mut unter = t(match v.stand { Stand::An => "Verbunden", Stand::Verbindet => "Verbindet …", Stand::Aus => "Getrennt" }).to_string(); if an && let Some(a) = v.anbieter().filter(|a| !v.name.contains(a.name)) { unter = format!("{unter} · {}", a.name) } if knopf.is_none() { unter = format!("{unter} · {}", t("Trennen geht nur in dem Programm, das es verbunden hat")) }
        let (nh, uh) = (m.l.mittel.absatzhoehe(&v.name, &ns, tb, 2), m.l.mittel.absatzhoehe(&unter, &us, tb, 3)); (v, app, knopf, kb, mehr, tb, unter, nh, (nh + uh + 22.0).max(60.0)) }).collect();
    let inhalt = zeilen.iter().map(|z| z.8).sum::<f32>().max(44.0); let sicht = inhalt.min(hoechst - 136.0); let h = 66.0 + sicht + 70.0; let k = Rechteck::neu(x0, unten - h, BREITE, h); let x = kopf(m, k, "VPN"); let y0 = k.y + 66.0;
    if zeilen.is_empty() { m.text(t("Kein VPN eingerichtet"), x, y0 + 18.0, 13.5, 400, f.matt); }
    m.rollbar("vpnliste", Rechteck::neu(x, y0, b + 11.0, sicht), |m| { let mut y = y0; for (v, app, knopf, kb, mehr, tb, unter, nh, hoch) in &zeilen {
        let deck = if v.stand == Stand::An { 1.0 } else { 0.45 }; if !app.is_some_and(|a| m.l.symbol_deck(&crate::zustand::symbol(a), x, y + 4.0, 42.0, deck)) { m.l.symbol_deck(":vpn", x, y + 4.0, 42.0, deck); }
        m.l.absatz(&v.name, x + 62.0, y + 5.0, *tb, 2, &ns); m.l.absatz(unter, x + 62.0, y + 6.0 + nh, *tb, 3, &us); let id = v.schluessel();
        if let Some((s, a)) = knopf { m.textknopf(&format!("vpn:{id}"), Rechteck::neu(x + b - kb, y + 8.0, *kb, 32.0), t(s), false, a.clone()) }
        if let Some(a) = mehr { m.strichknopf(&format!("vpnapp:{id}"), Rechteck::neu(x + b - kb - 38.0, y + 8.0, 32.0, 32.0), zei::AUF, 16.0, f.tinte, &tf("{} öffnen", &a.name), Aktion::Starten(a.id.clone(), None)) }
        y += hoch } inhalt });
    einstellzeile(m, x, k.y + h - 58.0, b, t("VPN-Einstellungen"), "vpn");
}
fn seite(m: &mut Maler, z: &Zustand, x0: f32, unten: f32, h: f32) {
    // Netze kommen und gehen, die Karte bleibt darum gleich hoch; die anderen passen sich dem Inhalt an
    let h = match z.seite { Seite::Wlan => h, Seite::Bluetooth => h.min(130.0 + 52.0 * z.bt.geraete.len().max(1) as f32), _ => h.min(130.0 + 52.0 * z.ton.ausgaben.len().max(1) as f32) };
    let f = m.f; let b = BREITE - 2.0 * P; let k = Rechteck::neu(x0, unten - h, BREITE, h); m.karte(k, 16.0); let x = k.x + P;
    m.strichknopf("zurueck", Rechteck::neu(x - 8.0, k.y + 16.0, 36.0, 36.0), zei::LINKS, 18.0, f.tinte, t("Zurück"), Aktion::Schnell(Seite::Haupt));
    let (titel, an) = match z.seite { Seite::Wlan => ("WLAN", Some((z.netz.wlan_an, Aktion::WlanUm))), Seite::Bluetooth => ("Bluetooth", Some((z.bt.an, Aktion::BluetoothUm))), _ => ("Ausgabe", None) };
    m.text(t(titel), x + 38.0, k.y + 34.0, 16.0, 600, f.tinte); if let Some((v, a)) = an { let r = Rechteck::neu(x + b - 46.0, k.y + 18.0, 52.0, 32.0); m.knopf("seite", r, 10.0, a); m.schalter("seite", r.x + 6.0, r.y + 16.0, v) }
    let (text, ziel) = match z.seite { Seite::Wlan => ("Internet-Einstellungen", "internet"), Seite::Bluetooth => ("Bluetooth-Einstellungen", "bluetooth"), _ => ("Weitere Ton-Einstellungen", "ton") };
    einstellzeile(m, x, k.y + h - 58.0, b, t(text), ziel);
    let r = Rechteck::neu(x - 6.0, k.y + 64.0, b + 12.0, h - 130.0);
    m.rollbar("seite", r, |m| {
        let mut y = r.y; let x = r.x; let b = r.b;
        let zeile = |m: &mut Maler, y: f32, id: &str, d: &str, s: &str, u: &str, an: bool, a: Aktion| {
            let r = Rechteck::neu(x, y, b, 50.0); if an { m.l.rund(r, 9.0, f.sanft) } m.knopf(id, r, 9.0, a);
            m.l.strich(d, x + 14.0, y + 15.0, 20.0, 2.0, if an { f.link } else { f.tinte }); m.l.text(s, x + 48.0, if u.is_empty() { y + 25.0 } else { y + 16.5 }, &Stil::neu(14.0, 500, f.tinte).breit(b - 96.0)); m.l.text(u, x + 48.0, y + 34.5, &Stil::neu(12.5, 400, f.matt).breit(b - 96.0));
            if an { m.l.strich(zei::HAKEN, x + b - 34.0, y + 16.0, 18.0, 2.2, f.link) }
        };
        match z.seite {
            Seite::Wlan => {
                if z.netz.netze.is_empty() { m.text(t("Keine Netze in der Nähe"), x + 14.0, y + 20.0, 13.5, 400, f.matt); return 40.0 }
                for w in &z.netz.netze {
                    let offen = z.wlan_wahl.as_deref() == Some(&w.name);
                    let u = if w.aktiv { t(if z.netz.verbindet { "Verbindet …" } else { "Verbunden" }) } else if offen && !z.netz_fehler.is_empty() { &z.netz_fehler } else { t(if w.gesichert { "Gesichert" } else { "Offen" }) };
                    zeile(m, y, &format!("netz:{}", w.name), if w.staerke >= 60 { zei::WLAN } else if w.staerke >= 30 { zei::WLAN2 } else { zei::WLAN1 }, &w.name, u, w.aktiv, if w.aktiv { Aktion::WlanTrennen } else { Aktion::WlanWahl(w.name.clone()) }); y += 52.0;
                    if offen && w.gesichert && !w.aktiv && !w.firma { m.feld(Rechteck::neu(x + 6.0, y + 2.0, b - 12.0, 42.0), &z.wlan_wort, t("Passwort eingeben und Enter drücken"), zei::SCHLOSS); y += 54.0 }
                }
            }
            Seite::Bluetooth => {
                if z.bt.geraete.is_empty() { m.text(t("Keine gekoppelten Geräte"), x + 14.0, y + 20.0, 13.5, 400, f.matt); return 40.0 }
                for g in &z.bt.geraete { let u = if g.verbunden { g.akku.map(|a| tf("Akku {} %", &a.to_string())).unwrap_or_else(|| t("Verbunden").into()) } else { t("Nicht verbunden").into() }; zeile(m, y, &format!("bt:{}", g.pfad), g.art.zeichen(), &g.name, &u, g.verbunden, Aktion::BtVerbinden(g.pfad.clone(), !g.verbunden)); y += 52.0 }
            }
            _ => for (n, s, an) in &z.ton.ausgaben { zeile(m, y, &format!("aus:{n}"), zei::TON1, s, "", *an, Aktion::Ausgabe(n.clone())); y += 52.0 },
        }
        y - r.y
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{baukasten::{Farben, Weich}, daten::*};
    use std::collections::HashMap;
    fn zeichnen(z: &Zustand, m: &mut malen::Mittel, (b, h): (f32, f32), s: f32, was: impl FnOnce(&mut Maler)) -> (malen::Pixmap, Vec<crate::baukasten::Zone>) {
        zeichnen_auf(z, m, (b, h), s, true, was)
    }
    /// Ohne `grund` bleibt durchsichtig, was niemand bemalt
    fn zeichnen_auf(z: &Zustand, m: &mut malen::Mittel, (b, h): (f32, f32), s: f32, grund: bool, was: impl FnOnce(&mut Maler)) -> (malen::Pixmap, Vec<crate::baukasten::Zone>) {
        let mut p = malen::Pixmap::new((b * s) as u32, (h * s) as u32).unwrap(); let (mut zonen, mut karten, mut marken, mut rollen, mut weich) = (vec![], vec![], HashMap::new(), HashMap::new(), Weich::default()); weich.beginn(std::time::Duration::ZERO, 0.0); let f = if z.glas { Farben::glas(&z.einst) } else { Farben::von(&z.einst) };
        { let mut l = malen::Leinwand::bild_neu(p.as_mut(), s, m, (0.0, 0.0)); if grund { l.fuellen(f.bg) } was(&mut Maler { l: &mut l, f, zonen: &mut zonen, weich: &mut weich, rollen: &mut rollen, maus: None, gedrueckt: None, fokus: None, zo: (0.0, 0.0), schnitt: None, karten: &mut karten, marken: &mut marken }); } (p, zonen)
    }
    fn beispiel() -> Zustand {
        let mut z = Zustand::neu(); z.einst = Default::default(); let g = |pfad: &str, name: &str, art, verbunden, akku| BtGeraet { pfad: pfad.into(), name: name.into(), art, verbunden, akku }; use kern::btart::Art::*;
        z.bt = Bluetooth { da: true, an: true, geraete: vec![g("/1", "Bose QuietComfort", Kopfhoerer, true, Some(82)), g("/2", "Xbox Wireless Controller", Spiel, true, Some(38)), g("/3", "MX Master 3S", Maus, true, Some(12)), g("/4", "Kleiner Lautsprecher im Wohnzimmer mit langem Namen", Lautsprecher, true, None), g("/5", "Pixel 9", Handy, false, None)] };
        z.energie = Energie { zeiten: kern::energie::Zeiten { dunkler: 5, aus: 10, standby: 60 }, kann_standby: true, blockiert: false, durch: vec![("firefox".into(), "Video wird abgespielt".into())], leistung: "balanced".into(), leistungen: ["power-saver", "balanced", "performance"].map(String::from).to_vec() }; z.ton.da = true; z.ton.laut = 0.7; z.ton.ausgaben = vec![("a".into(), "Lautsprecher".into(), true), ("b".into(), "Bose QuietComfort".into(), false), ("c".into(), "HDMI, Bildschirm".into(), false)]; z.netz.kabel = true;
        use druckstand::{Auftrag, Drucker, Stand, Tinte}; let tn = |n: &str, f: [u8; 3], stand| Tinte { name: n.into(), farbe: Some(f), stand, stoff: druckstand::Stoff::Toner };
        z.drucker = vec![Drucker { kennung: "a".into(), name: "Brother MFC-L2960DW".into(), adresse: "usb://x".into(), standard: true, stand: Stand::Druckt, tinte: vec![tn("Schwarzer Toner", [0, 0, 0], 62)], auftraege: vec![Auftrag { nr: 4, titel: "Offerte Muster AG.odt".into(), laeuft: true }, Auftrag { nr: 5, titel: "Eine sehr lange Rechnung mit einem Namen, der nicht auf eine Zeile passt.pdf".into(), laeuft: false }], ..Default::default() },
            Drucker { kennung: "b".into(), name: "Epson EcoTank ET-2850 im Büro".into(), adresse: "ipp://x".into(), grund: Some("Kein Papier"), tinte: vec![tn("Schwarz", [0, 0, 0], 80), tn("Cyan", [0, 174, 239], 45), tn("Magenta", [236, 0, 140], 8), tn("Gelb", [255, 221, 0], 66)], ..Default::default() },
            Drucker { kennung: "c".into(), name: "HP LaserJet".into(), adresse: "socket://x".into(), weg: true, ..Default::default() }];
        z.handys = vec![crate::daten::Handy { kennung: "h1".into(), name: "Pixel 9".into(), akku: Some(78), laedt: true, dateien: true, teilen: true, klingeln: true }, crate::daten::Handy { kennung: "h2".into(), name: "Tablet".into(), akku: Some(14), dateien: true, teilen: true, ..Default::default() }]; z
    }
    /// Rechts unten steht das Energiezeichen nur, wenn etwas eingestellt ist, und jedes verbundene Gerät genau einmal
    #[test] fn leiste_zeigt_energie_und_geraete() {
        let mut m = malen::Mittel::neu(); let mut z = beispiel(); let ids = |z: &Zustand, m: &mut malen::Mittel| zeichnen(z, m, (1600.0, 48.0), 1.0, |m| super::super::leiste::leiste(m, z, 1600.0, true, false)).1.into_iter().map(|z| z.id).collect::<Vec<_>>();
        let v = ids(&z, &mut m); assert!(v.contains(&"energie".into())); assert_eq!(v.iter().filter(|i| i.starts_with("btg:")).cloned().collect::<Vec<_>>(), ["btg:/1", "btg:/2", "btg:/3", "btg:/4"]);
        z.energie.zeiten = Default::default(); z.bt.geraete.iter_mut().for_each(|g| g.verbunden = false); let v = ids(&z, &mut m); assert!(!v.iter().any(|i| i == "energie" || i.starts_with("btg:"))); z.energie.blockiert = true; assert!(ids(&z, &mut m).contains(&"energie".into()));
    }
    /// Auf schmalen Bildschirmen liegt die Reihe der Apps nie unter dem Infobereich, und jede App bleibt erreichbar
    #[test] fn leiste_hat_platz() {
        let mut m = malen::Mittel::neu(); for lage in [kern::einstellungen::Lage::Mitte, kern::einstellungen::Lage::Links] { for b in [800.0f32, 1024.0, 1280.0, 1920.0] { for n in [0usize, 5, 12, 25, 60] {
            let mut z = beispiel(); z.einst.leiste_lage = lage; z.einst.leiste.clear(); z.fenster = (0..n).map(|i| crate::zustand::Fenster { uuid: format!("u{i}"), kennung: format!("prog{i}"), titel: format!("Programm {i}"), ..Default::default() }).collect(); let alle = z.leiste().len(); assert_eq!(alle, n);
            let zonen = zeichnen(&z, &mut m, (b, 48.0), 1.0, |m| super::super::leiste::leiste(m, &z, b, true, false)).1; let info = zonen.iter().filter(|q| ["energie", "drucker", "uhr"].contains(&q.id.as_str()) || ["btg:", "handy:"].iter().any(|a| q.id.starts_with(a))).map(|q| q.r.x).fold(f32::MAX, f32::min);
            let reihe: Vec<_> = zonen.iter().filter(|q| q.id == "start" || q.id == "weitere" || q.id.starts_with("app:")).collect(); for q in &reihe { assert!(q.r.x >= 0.0 && q.r.x + q.r.b <= info, "{b} {n} {}: {:?} {info}", q.id, q.r); assert!(q.r.b >= 25.0) }
            let apps = reihe.iter().filter(|q| q.id.starts_with("app:")).count(); let rest = reihe.iter().find_map(|q| if let Aktion::LeisteRest(v) = &q.links { Some(v.len()) } else { None }).unwrap_or(0); assert_eq!(apps + rest, n); if b > 1900.0 && n < 13 { assert_eq!(rest, 0) }
            // Solange der Platz reicht, steht die Reihe in der Mitte
            if b > 1900.0 && n == 5 && lage == kern::einstellungen::Lage::Mitte { let (a, e) = (reihe.iter().map(|q| q.r.x).fold(f32::MAX, f32::min), reihe.iter().map(|q| q.r.x + q.r.b).fold(0.0, f32::max)); assert!(((a + e) / 2.0 - b / 2.0).abs() < 2.0) }
        } } }
    }
    /// Auf kleinen Bildschirmen ragen die Karten oben nie hinaus; was nicht passt, lässt sich rollen
    #[test] fn karten_passen_auf_kleine_bildschirme() {
        let mut m = malen::Mittel::neu(); for h in [420.0f32, 528.0, 566.0, 720.0, 1032.0] { for s in [Seite::Haupt, Seite::Energie] { for v in [0, 1, 9] {
            let mut z = beispiel(); z.seite = s; z.hell = Some(0.5); z.energie.durch = (0..4).map(|i| (format!("prog{i}"), "Grund".into())).collect(); z.verlauf = (0..v).map(|i| Mitteilung { id: i, app: "Test".into(), titel: "Mitteilung".into(), text: "Ein Satz dazu".into(), ..Default::default() }).collect();
            let (b, mut karten) = (1000.0, vec![]); zeichnen(&z, &mut m, (b, h), 1.0, |m| { schnell(m, &z, b, h); karten = m.karten.clone() }); let k = karten[0]; assert!(k.y >= 0.0 && k.y + k.h <= h, "{h} {v}: {k:?}")
        } } }
    }
    /// Die Frage nach offenen Updates passt in jeder Sprache auf ihre Fläche, alle drei Knöpfe stehen nebeneinander. Mit SUISSETUX_BILDER=<Ordner> entstehen Bilder.
    #[test] fn frage_mit_updates() {
        use {crate::{ansicht::karten, daten::{Ende, Updatestand}, zustand::Frage}, kern::sprache::{kuerzel, tf}}; let mut mi = malen::Mittel::neu(); let ordner = std::env::var_os("SUISSETUX_BILDER").map(std::path::PathBuf::from); let (b, h) = (karten::FRAGE.0 + 60.0, karten::FRAGE.1 + 60.0);
        let dauer = match kuerzel() { "fr" => "environ 12 minutes", "it" => "circa 12 minuti", "en" => "about 12 minutes", _ => "etwa 12 Minuten" }; let namen = ["Linux-Kernel", "LibreOffice Writer und Calc", "NVIDIA-Grafiktreiber"];
        for (n, ende, zahl, passwort, dunkel, glas) in [("aus", Ende::Aus, 23, false, false, false), ("neustart", Ende::Neustart, 1, true, false, true), ("lang", Ende::Aus, 123, true, true, false)] {
            mi.symbole_neu(dunkel); let mut z = beispiel(); z.glas = glas; z.einst.thema = if dunkel { kern::einstellungen::Thema::Dunkel } else { kern::einstellungen::Thema::Hell }; z.frage = Some(Frage { updates: Some(Updatestand { zahl, namen: namen.iter().take(zahl as usize).map(|s| s.to_string()).collect(), sofort: true, laden: 1, umfang: "1,2 GB".into(), dauer: dauer.into(), passwort, ..Default::default() }), ..Frage::neu(ende) });
            let (p, zonen) = zeichnen(&z, &mut mi, (b, h), 2.0, |m| karten::frage(m, &z, b, h)); let r = |id: &str| zonen.iter().find(|q| q.id == id).unwrap_or_else(|| panic!("{n}: {id}")).r; let (ja, nein, ab) = (r("ja"), r("nein"), r("abbrechen"));
            assert!(ab.x + ab.b < nein.x && nein.x + nein.b < ja.x && ja.x + ja.b <= b - 30.0 && ja.y + ja.h <= h - 30.0, "{n} {ab:?} {nein:?} {ja:?}"); assert!(tf("Dauert {}", dauer).contains("12")); if let Some(o) = &ordner { p.save_png(o.join(format!("frage-{n}-{}.png", kuerzel()))).unwrap() }
        }
    }
    /// Die Glocke bleibt, solange Mitteilungen offen sind, auch wenn sie gelesen sind und bei „Nicht stören“
    #[test] fn glocke_bis_erledigt() {
        let mut m = malen::Mittel::neu(); let mut z = beispiel(); let da = |z: &Zustand, m: &mut malen::Mittel| zeichnen(z, m, (1600.0, 48.0), 1.0, |m| super::super::leiste::leiste(m, z, 1600.0, true, false)).1.into_iter().find(|z| z.id == "glocke").map(|z| z.hinweis);
        z.verlauf.clear(); z.ungelesen = true; assert!(da(&z, &mut m).is_none()); z.ungelesen = false; z.verlauf = vec![Mitteilung { id: 1, titel: "x".into(), ..Default::default() }]; assert_eq!(da(&z, &mut m).as_deref(), Some(t("1 offene Mitteilung")));
        z.einst.nicht_stoeren = true; z.verlauf.push(Mitteilung { id: 2, ..Default::default() }); assert_eq!(da(&z, &mut m).unwrap(), kern::sprache::tf("{} offene Mitteilungen", "2"));
    }
    /// Der Drucker steht rechts unten nur, solange er da ist oder ein Auftrag auf ihn wartet
    #[test] fn drucker_nur_wenn_er_da_ist() {
        let mut m = malen::Mittel::neu(); let mut z = beispiel(); let da = |z: &Zustand, m: &mut malen::Mittel| zeichnen(z, m, (1600.0, 48.0), 1.0, |m| super::super::leiste::leiste(m, z, 1600.0, true, false)).1.into_iter().find(|z| z.id == "drucker"); let zo = da(&z, &mut m).unwrap(); assert_eq!((zo.links, zo.rechts), (Aktion::DruckerZeigen("a".into()), Aktion::Schnell(Seite::Drucker))); assert_eq!(zo.hinweis, "Brother MFC-L2960DW · Druckt gerade\nEpson EcoTank ET-2850 im Büro · Kein Papier");
        z.drucker.iter_mut().for_each(|d| d.weg = true); assert!(da(&z, &mut m).is_some()); z.drucker[0].auftraege.clear(); assert!(da(&z, &mut m).is_none()); z.drucker = vec![druckstand::Drucker { adresse: "cups-pdf:/".into(), ..Default::default() }]; assert!(da(&z, &mut m).is_none());
    }
    /// Uhr mit Wochentag passt in jede Leiste und jede Schriftgrösse
    #[test] fn uhr_in_jeder_leiste() {
        use chrono::TimeZone; let mut mi = malen::Mittel::neu();
        for hoehe in [36, 0, 120] { for gross in [100, 200] {
            let mut z = beispiel(); z.jetzt = chrono::Local.with_ymd_and_hms(2026, 12, 30, 20, 48, 0).unwrap(); z.einst.leiste_hoehe = hoehe; z.einst.schriften.leiste.groesse = gross; let h = super::super::leiste::hoehe(&z.einst);
            let (_, zonen) = zeichnen(&z, &mut mi, (1000.0, h), 1.0, |m| super::super::leiste::leiste(m, &z, 1000.0, true, false)); let r = |id: &str| zonen.iter().find(|q| q.id == id).unwrap().r; let u = r("uhr"); assert!(u.x > 600.0 && u.x + u.b <= 1000.0 && u.y + u.h <= h && r("zustand").x + r("zustand").b <= u.x + 2.5, "{hoehe} {gross}");
        } }
    }
    /// Schwebend: rundum Luft und runde Ecken, alle Knöpfe innerhalb; am Rand angelegt wieder über die ganze Breite. Mit SUISSETUX_BILDER=<Ordner> entstehen Bilder.
    #[test] fn schwebende_leiste() {
        let mut mi = malen::Mittel::neu(); let ordner = std::env::var_os("SUISSETUX_BILDER").map(std::path::PathBuf::from); let (b, h) = (1600.0, 200.0);
        for glas in [false, true] { for dunkel in [false, true] { for lage in [kern::einstellungen::Lage::Mitte, kern::einstellungen::Lage::Links] { for angelegt in [false, true] {
            mi.symbole_neu(dunkel); let mut z = beispiel(); z.glas = glas; z.einst.leiste_schwebend = true; z.einst.leiste_lage = lage; z.einst.thema = if dunkel { kern::einstellungen::Thema::Dunkel } else { kern::einstellungen::Thema::Hell }; let s = super::super::leiste::hoehe(&z.einst); assert_eq!(s, z.einst.leiste_hoch() + 14.0);
            let (l, zonen) = zeichnen_auf(&z, &mut mi, (b, s), 1.0, false, |m| super::super::leiste::leiste(m, &z, b, true, angelegt)); let (seite, oben, unten) = if angelegt { (0.0, 14.0, 0.0) } else { (15.0, 0.0, 14.0) };
            for q in zonen.iter().filter(|q| q.id != "leer") { assert!(q.r.x >= seite + 2.0 && q.r.x + q.r.b <= b - seite - 2.0 && q.r.y >= oben + 2.0 && q.r.y + q.r.h <= s - unten - 1.0, "{} {:?}", q.id, q.r) }
            let px = |x: u32, y: u32| l.pixel(x, y).unwrap().alpha(); assert_eq!(px(2, 20) > 100, angelegt, "links frei"); assert_eq!(px(800, s as u32 - 2) > 100, angelegt, "unten frei"); assert_eq!(px(800, 8) < 100, angelegt, "angelegt liegt die Luft oben, beim Fenster"); assert!(px(800, 20) > 100);
            if let Some(o) = &ordner { let mut p = zeichnen(&z, &mut mi, (b, h), 1.0, |m| super::super::leiste::hintergrund(m, &z, b, h)).0; p.draw_pixmap(0, (h - s) as i32, l.as_ref(), &Default::default(), Default::default(), None); p.save_png(o.join(format!("schwebend-{}{}{}{}.png", if glas { "glas-" } else { "" }, if dunkel { "dunkel" } else { "hell" }, if lage == kern::einstellungen::Lage::Links { "-links" } else { "" }, if angelegt { "-angelegt" } else { "" }))).unwrap() }
        } } } }
    }
    /// Die Karten passen auch auf einen kleinen Bildschirm; alle Knöpfe liegen darin. Mit SUISSETUX_BILDER=<Ordner> entstehen Bilder.
    #[test] fn karten_unten_rechts() {
        let mut mi = malen::Mittel::neu(); let ordner = std::env::var_os("SUISSETUX_BILDER").map(std::path::PathBuf::from);
        for dunkel in [false, true] { mi.symbole_neu(dunkel); for (n, seite, blockiert) in [("energie", Seite::Energie, false), ("energie-blockiert", Seite::Energie, true), ("geraete", Seite::Verbunden, false), ("ton", Seite::Ton, false), ("drucker", Seite::Drucker, false), ("handy", Seite::Handy, false), ("handy-trennen", Seite::Handy, true), ("haupt", Seite::Haupt, false)] { for (b, h) in [(1000.0, 700.0), (800.0, 480.0)] {
            let mut z = beispiel(); z.einst.thema = if dunkel { kern::einstellungen::Thema::Dunkel } else { kern::einstellungen::Thema::Hell }; z.seite = seite; z.energie.blockiert = blockiert; if n == "handy-trennen" { z.handys.truncate(1); z.handy_weg = Some("h1".into()) } z.offen = Some(crate::flaeche::Art::Schnell);
            let (p, zonen) = zeichnen(&z, &mut mi, (b, h), 2.0, |m| { schnell(m, &z, b, h - 48.0); m.l.ausschnitt(Rechteck::neu(0.0, h - 48.0, b, 48.0), 0.0, |_| ()); });
            for q in &zonen { assert!(q.r.x >= 0.0 && q.r.x + q.r.b <= b + 0.5 && q.voll.y > -400.0, "{n}: {}", q.id) } if seite != Seite::Haupt { assert!(zonen.iter().any(|q| q.id == "einst" && q.r.y + q.r.h <= h - 48.0), "{n}") }
            if let Some(o) = ordner.as_ref().filter(|_| b == 1000.0) { let (l, _) = zeichnen(&z, &mut mi, (b, 48.0), 2.0, |m| super::super::leiste::leiste(m, &z, b, true, false)); let d = if dunkel { "dunkel" } else { "hell" }; p.save_png(o.join(format!("{d}-{n}.png"))).unwrap(); l.save_png(o.join(format!("{d}-{n}-leiste.png"))).unwrap() }
        } } }
    }
    /// Die Farben des gewählten Designs: Karten und Kontextmenüs mit 2 Punkten Rand in dessen Farbe. Mit SUISSETUX_BILDER=<Ordner> entstehen Bilder.
    #[test] fn im_design() {
        let mut mi = malen::Mittel::neu(); let ordner = std::env::var_os("SUISSETUX_BILDER").map(std::path::PathBuf::from);
        for (id, dunkel) in [("suissetux", false), ("indigo", false), ("kupfer", true), ("arena", true)] {
            mi.symbole_neu(dunkel); let mut z = beispiel(); z.einst.design = id.into(); z.einst.hintergrund = String::new(); z.einst.hintergrund_dunkel = String::new(); z.einst.thema = if dunkel { kern::einstellungen::Thema::Dunkel } else { kern::einstellungen::Thema::Hell }; z.offen = Some(crate::flaeche::Art::Schnell);
            let f = Farben::von(&z.einst); assert_eq!((f.dick, f.rand == f.linie), if id == "suissetux" { (1.0, true) } else { (2.0, false) }); let (b, h) = (1000.0, 700.0);
            let (p, _) = zeichnen(&z, &mut mi, (b, h), 2.0, |m| { super::super::leiste::hintergrund(m, &z, b, h); m.l.ausschnitt(Rechteck::neu(0.0, h - 48.0, b, 48.0), 0.0, |_| ()); schnell(m, &z, b, h - 48.0); });
            if let Some(o) = &ordner { let (l, _) = zeichnen(&z, &mut mi, (b, 48.0), 2.0, |m| super::super::leiste::leiste(m, &z, b, true, false)); p.save_png(o.join(format!("design-{id}.png"))).unwrap(); l.save_png(o.join(format!("design-{id}-leiste.png"))).unwrap() }
        }
    }
    /// Symbolsatz und Ordnerfarbe wechseln in laufenden Flächen, ohne dass jemand die Bilder von Hand neu lädt. Mit SUISSETUX_BILDER=<Ordner> entstehen Bilder; das Symbolthema kommt aus XDG_DATA_DIRS.
    #[test] fn symbolsatz_wechselt_sofort() {
        use kern::{apps::App, schreibtisch::{Art as T, Eintrag}, symbole}; let mut mi = malen::Mittel::neu(); let ordner = std::env::var_os("SUISSETUX_BILDER").map(std::path::PathBuf::from); let mut alle = vec![];
        for (satz, farbe, design, dunkel) in [("kiesel", "design", "suissetux", false), ("kiesel", "design", "suissetux", true), ("kiesel", "gelb", "graphit", false), ("kiesel", "design", "smaragd", true), ("kiesel", "design", "rose", false), ("klassisch", "design", "suissetux", false)] {
            let mut z = beispiel(); (z.einst.symbolsatz, z.einst.ordnerfarbe, z.einst.design) = (satz.into(), farbe.into(), design.into()); z.einst.thema = if dunkel { kern::einstellungen::Thema::Dunkel } else { kern::einstellungen::Thema::Hell }; z.benutzer = "Alex Muster".into();
            // Das Wetter gehört zum Startmenü: Diese Bilder zeigen den Desktop so, wie ihn jeder zuerst sieht
            let heute = z.jetzt.date_naive(); z.einst.wetter.ort = Some(kern::wetter::Ort { name: "Bern".into(), ..Default::default() });
            z.wetter = Some(kern::wetter::Lage { jetzt: 4.0, jetzt_code: 2, tag: true, stand: z.jetzt.timestamp(), tage: [(2, 6.0, -1.0), (1, 7.0, 0.0), (0, 8.0, 1.0), (3, 6.0, 2.0), (61, 5.0, 2.0), (71, 2.0, -2.0), (3, 3.0, -3.0), (1, 5.0, -2.0), (0, 6.0, -1.0)].iter().enumerate().map(|(i, &(code, hoch, tief))| kern::wetter::Tag { datum: heute + chrono::Days::new(i as u64), code, hoch, tief }).collect() });
            if let Some([h, d]) = std::env::var_os("SUISSETUX_HINTERGRUND").and_then(|o| { let v = [format!("{design}-hell.jpg"), format!("{design}-dunkel.jpg")].map(|n| std::path::Path::new(&o).join(n)); v.iter().all(|p| p.is_file()).then(|| v.map(|p| p.display().to_string())) }) { (z.einst.hintergrund, z.einst.hintergrund_dunkel) = (h, d) } else { z.einst.hintergrund = String::new(); z.einst.hintergrund_dunkel = String::new() }
            let app = |id: &str, name: &str, symbol: &str, k: &str| App { id: id.into(), name: name.into(), symbol: symbol.into(), exec: "x".into(), kategorien: vec![k.into()], ..Default::default() };
            z.apps = vec![app("suieinstellungen", "Einstellungen", "suieinstellungen", "Settings"), app("suisoftware", "Sui-Software", "suisoftware", "System"), app("org.kde.dolphin", "Dateien", "system-file-manager", "System"), app("suicalendar", "Kalender", "suicalendar", "Office"), app("suiscanner", "Sui-Scanner", "suiscanner", "Graphics"), app("suicalc", "Sui-Calc", "suicalc", "Utility"), app("suisysteminfo", "Sui-Systeminfo", "suisysteminfo", "System"), app("org.kde.kate", "Kate", "org.kde.kate", "Utility"), app("org.kde.konsole", "Konsole", "org.kde.konsole", "System"), app("org.kde.gwenview", "Bilder", "gwenview", "Graphics"), app("org.kde.okular", "Okular", "okular", "Office"), app("suissetux-netzlaufwerk", "Netzlaufwerk", "suissetux-netzlaufwerk", "Network")];
            z.einst.start = z.apps.iter().map(|a| a.id.clone()).collect(); z.einst.leiste = ["suieinstellungen", "suisoftware", "org.kde.dolphin", "suicalendar", "org.kde.konsole"].map(String::from).to_vec();
            let (b, h) = (1600.0, 900.0); let e = |id: &str, name: &str, symbol: &str, art| Eintrag { id: id.into(), pfad: format!("/x/{name}").into(), name: name.into(), symbol: symbol.into(), art, groesse: 0, zeit: 0, verknuepft: false };
            z.tisch.eintraege = vec![e(":rechner", "Arbeitsplatz", "computer", T::Rechner), e(":heim", "Alex Muster", "user-home", T::Heim), e(":korb", "Papierkorb", "user-trash", T::Papierkorb), e("a", "Ferien 2026", "folder", T::Ordner), e("b", "Musik", "folder-music", T::Ordner), e(":platte", "Sicherung", "drive-harddisk-external", T::Laufwerk), e("c", "Offerte Muster AG.odt", "application-vnd.oasis.opendocument.text", T::Datei), e("d", "Budget.xlsx", "application-vnd.openxmlformats-officedocument.spreadsheetml.sheet", T::Datei), e("f", "Anleitung.pdf", "application-pdf", T::Datei), e("g", "Notizen.txt", "text-plain", T::Datei)];
            z.tisch.voll = true; z.tisch.raster = kern::schreibtisch::Raster::neu(z.einst.desktop.groesse, 1.0, b, h - 56.0); z.tisch.plaetze = (0..10).map(|i| (i / 6, i % 6)).collect(); symbole::setzen(z.einst.symbolwahl());
            let (grund, _) = zeichnen(&z, &mut mi, (b, h), 1.5, |m| super::super::leiste::hintergrund(m, &z, b, h)); let grund = std::sync::Arc::new(grund);
            let (tisch, _) = zeichnen(&z, &mut mi, (b, h), 1.5, |m| { let f = m.f; m.l.foto(&grund, Rechteck::neu(0.0, 0.0, b, h), 0.0); super::super::tisch::zeichnen(m.l, f, &z, &grund, 0.0, h); });
            let mut bild = tisch; let (leiste, _) = zeichnen(&z, &mut mi, (b, 56.0), 1.5, |m| super::super::leiste::leiste(m, &z, b, true, false)); let mass = super::super::start::masse(&z, (b, h)); let mut menue = malen::Pixmap::new((mass.0 * 1.5) as u32, (mass.1 * 1.5) as u32).unwrap();
            { let (mut zonen, mut karten, mut marken, mut rollen, mut weich) = (vec![], vec![], HashMap::new(), HashMap::new(), Weich::default()); weich.beginn(std::time::Duration::ZERO, 0.0); let mut l = malen::Leinwand::bild_neu(menue.as_mut(), 1.5, &mut mi, (0.0, 0.0)); super::super::start::start(&mut Maler { l: &mut l, f: Farben::von(&z.einst), zonen: &mut zonen, weich: &mut weich, rollen: &mut rollen, maus: None, gedrueckt: None, fokus: None, zo: (0.0, 0.0), schnitt: None, karten: &mut karten, marken: &mut marken }, &z, mass, (b, h)); }
            assert!(super::super::start::karten(&z, mass, (b, h)).0.is_some(), "Wetter fehlt im Startmenü"); alle.push(bild.data().to_vec());
            if let Some(o) = &ordner {
                let (leiste, menue) = (std::sync::Arc::new(leiste), std::sync::Arc::new(menue)); { let mut l = malen::Leinwand::bild_neu(bild.as_mut(), 1.5, &mut mi, (0.0, 0.0)); l.foto(&leiste, Rechteck::neu(0.0, h - 56.0, b, 56.0), 0.0); l.foto(&menue, Rechteck::neu((b - mass.0) / 2.0, h - 56.0 - mass.1, mass.0, mass.1), 0.0); }
                bild.save_png(o.join(format!("desktop-{satz}-{design}{}{}.png", if farbe == "design" { "" } else { "-gelb" }, if dunkel { "-dunkel" } else { "" }))).unwrap()
            }
        }
        symbole::setzen(Default::default()); for i in 0..alle.len() { for j in 0..i { assert_ne!(alle[i], alle[j], "{i} {j}") } }
    }
    #[test] fn dauer_in_worten() { assert_eq!([0, 1, 10, 60, 120, 90].map(dauer), ["Nie", "1 Minute", "10 Minuten", "1 Stunde", "2 Stunden", "90 Minuten"]) }
}
