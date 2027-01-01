// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Taskleiste
use super::*;
use crate::{aktion::{Aktion, Seite}, baukasten::zeichen as zei, flaeche::Art};
/// Höhe des Streifens am unteren Rand: die Leiste und, wenn sie schwebt, die Luft darunter
pub fn hoehe(e: &kern::einstellungen::Einstellungen) -> f32 { e.leiste_streifen() }
/// Schriftfaktor der Leiste; Uhrzeit und Datum müssen übereinander Platz haben
fn schrift(e: &kern::einstellungen::Einstellungen) -> f32 { e.schriften.leiste.faktor().min((e.leiste_hoch() - 8.0) / 35.1) }
/// Symbole rechts in der Leiste
fn infomass(e: &kern::einstellungen::Einstellungen) -> f32 { use kern::einstellungen::Symbolgroesse::*; (match e.infobereich_symbole { Klein => 18.0f32, Mittel => 21.0, Gross => 27.0 }).min(e.leiste_hoch() - 20.0) }
pub fn symbolmass(e: &kern::einstellungen::Einstellungen) -> f32 { e.leiste_symbolmass() as f32 }

pub fn hintergrund(m: &mut Maler, z: &Zustand, b: f32, h: f32) {
    let datei = if m.f.dunkel && !z.einst.hintergrund_dunkel.is_empty() { &z.einst.hintergrund_dunkel } else { &z.einst.hintergrund };
    m.zone("grund", Rechteck::neu(0.0, 0.0, b, h), Aktion::Nichts).rechts = Aktion::GrundMenue;
    let Some((pb, ph)) = m.l.pm().map(|p| (p.width(), p.height())) else { return };
    // Gibt es das gewählte Bild nicht mehr, kommt das Bild ab Werk
    let laden = |d: &str| malen::bilddatei(&kern::hintergrund::passend(std::path::Path::new(d), pb, ph), pb, ph); if !datei.is_empty() && let Some(p) = laden(datei).or_else(|| laden(kern::hintergrund::STANDARD[usize::from(m.f.dunkel)])) { m.l.foto(&std::sync::Arc::new(p), Rechteck::neu(0.0, 0.0, b, h), 0.0); return }
    m.l.fuellen(m.f.bg);
    let svg = kern::designs::landschaft::svg(m.f.berge.map(|f| u32::from_be_bytes([0, f.r, f.g, f.b])));
    // Höhe wächst mit der Breite, höchstens gut sechs Zehntel des Schirms
    let bh = (pb as f32 * 560.0 / 1440.0).min(ph as f32 * 0.622); if let Some(p) = m.l.pm() { malen::svg_flaeche(p, &svg, 0.0, ph as f32 - bh, pb as f32, bh) }
}
/// Kleiner farbiger Punkt an der Ecke eines Symbols
fn punkt(m: &mut Maler, x: f32, y: f32, farbe: Farbe) { m.l.kreis(x, y, 4.5, m.f.voll); m.l.kreis(x, y, 3.2, farbe) }
/// So viele Laufwerke stehen einzeln in der Leiste; sind es mehr, kommt der Rest hinter ein gemeinsames Symbol
pub fn laufwerkszahl(z: &Zustand) -> usize { let n = z.sticks.iter().filter(|s| s.zeigen()).count(); if n > 6 { 5 } else { n } }
/// `hier`: Das offene Menü gehört zu diesem Bildschirm (nur dort leuchtet sein Knopf)
/// `angelegt`: Ein Fenster reicht bis zur schwebenden Leiste, sie liegt deshalb am Rand an
pub fn leiste(m: &mut Maler, z: &Zustand, breite: f32, hier: bool, angelegt: bool) {
    // `mi`: Mitte der Knöpfe, `kh`: ihre Höhe
    let f = m.f; let streifen = hoehe(&z.einst); let ziel = if z.einst.leiste_schwebend && !angelegt { 1.0 } else { 0.0 }; let frei = m.weich.wert("schweben", ziel, ziel); let (unten, seite) = kern::einstellungen::Einstellungen::SCHWEBEN; let (seite, b) = (seite * frei, breite - seite * frei);
    // Gleich hoch, ob sie schwebt oder anliegt. Angelegt rutscht sie an den Rand; die Luft liegt dann über ihr und gehört dem Fenster
    let hoch = z.einst.leiste_hoch(); let y0 = (streifen - hoch - unten * frei).max(0.0); let mi = y0 + hoch / 2.0 + 1.0; let kh = z.einst.leiste_hoch() - 8.0; let oben = mi - kh / 2.0; let gs = symbolmass(&z.einst); let (fs, im) = (schrift(&z.einst), infomass(&z.einst));
    let flaeche = if angelegt { Rechteck::neu(0.0, streifen - hoch, breite, hoch) } else { Rechteck::neu(0.0, 0.0, breite, streifen) }; m.karten.push(flaeche);
    if frei > 0.01 { let q = Rechteck::neu(seite, y0 + 1.0, b - seite, hoch - 1.0); let r = 16.0 * frei; m.l.schatten(q, r, 2.0, 7.0, Farbe::hex(0).deck(if f.dunkel { 0.4 } else { 0.16 } * frei)); m.scheibe(q, r, f.karte) }
    else if let Some(g) = f.glas { m.l.glas(Rechteck::neu(0.0, y0, b, hoch), 0.0, g.ton); m.l.rund(Rechteck::neu(0.0, y0, b, 1.0), 0.0, g.licht[1]) } else { m.l.rund(Rechteck::neu(0.0, y0, b, hoch), 0.0, f.karte); m.l.rund(Rechteck::neu(0.0, y0, b, 1.0), 0.0, f.linie) }
    m.zone("leer", flaeche, Aktion::Nichts).rechts = Aktion::LeerMenue;
    // Rechts: Uhr, Zustand, Infobereich
    let ru = uhr(m, z, b, mi, kh, fs, hier && z.offen == Some(Art::Kalender));
    let mut n: Vec<&str> = vec![];
    if z.einst.nicht_stoeren { n.push(zei::RUHE) }
    n.push(netzzeichen(z)); if z.ton.da { n.push(tonzeichen(z)) }
    let bn = n.len() as f32 * im + (n.len() as f32 - 1.0) * 14.0 + if z.akku.is_some() { im + 16.0 } else { 0.0 } + 16.0;
    let rn = Rechteck::neu(ru.x - bn + 2.0, oben, bn, kh);
    if hier && z.offen == Some(Art::Schnell) && !matches!(z.seite, Seite::Energie | Seite::Verbunden | Seite::Vpn | Seite::Drucker | Seite::Handy) { m.l.rund(rn, 8.0, f.sanft) }
    m.knopf("zustand", rn, 8.0, Aktion::Schnell(Seite::Haupt));
    let mut x = rn.x + 8.0;
    for d in n { m.l.strich(d, x, mi - im / 2.0, im, 2.2, f.tinte); x += im + 14.0 }
    if let Some(a) = &z.akku { akku(m, a, x, mi - im / 2.0 - 1.0, im + 2.0, f.tinte) }
    let mut x = rn.x - 2.0; let bg = (im + 5.0).min(kh - 8.0);
    // Glocke: steht da, solange Mitteilungen offen sind, auch bei „Nicht stören“. Erst wer sie anklickt, erledigt oder löscht, nimmt sie weg; der Punkt zeigt Neues.
    if !z.verlauf.is_empty() {
        x -= im + 14.0; let r = Rechteck::neu(x, mi - im / 2.0 - 7.0, im + 14.0, im + 14.0); m.knopf("glocke", r, 7.0, Aktion::Schnell(Seite::Haupt)); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Schnell(Seite::Haupt);
        zo.hinweis = match z.verlauf.len() { 1 => kern::t("1 offene Mitteilung").into(), n => kern::sprache::tf("{} offene Mitteilungen", &n.to_string()) };
        m.l.strich(zei::GLOCKE, x + 7.0, mi - im / 2.0, im, 2.2, f.link); if z.ungelesen { punkt(m, x + 7.0 + im - 3.0, mi - im / 2.0 + 3.0, f.signal()) }
    }
    // VPN: farbiges Schild, solange eines verbunden ist, egal mit welchem Programm; blass, während es sich verbindet
    let vpn: Vec<&kern::vpn::Vpn> = z.netz.vpn.iter().filter(|v| v.stand != kern::vpn::Stand::Aus).collect(); if let Some(v) = vpn.first() {
        x -= bg + 10.0; let r = Rechteck::neu(x, mi - bg / 2.0 - 5.0, bg + 10.0, bg + 10.0); if hier && z.offen == Some(Art::Schnell) && z.seite == Seite::Vpn { m.l.rund(r, 7.0, f.sanft) }
        let an = v.stand == kern::vpn::Stand::An; m.knopf("vpn", r, 7.0, Aktion::Schnell(Seite::Vpn)); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Schnell(Seite::Vpn);
        zo.hinweis = if an { kern::sprache::tf("VPN verbunden: {}", &vpn.iter().filter(|v| v.stand == kern::vpn::Stand::An).map(|v| v.name.as_str()).collect::<Vec<_>>().join(", ")) } else { format!("{} · {}", v.name, kern::t("Verbindet …")) };
        m.l.symbol_deck(":vpn", x + 5.0, mi - bg / 2.0, bg, if an { 1.0 } else { 0.45 });
    }
    // Energie: nur, wenn etwas eingestellt ist, das man blockieren könnte. Blockiert wird mit der farbigen Tasse sichtbar.
    if z.energie.zeiten.etwas() || z.energie.blockiert {
        x -= im + 14.0; let r = Rechteck::neu(x, mi - im / 2.0 - 7.0, im + 14.0, im + 14.0); if hier && z.offen == Some(Art::Schnell) && z.seite == Seite::Energie { m.l.rund(r, 7.0, f.sanft) }
        m.knopf("energie", r, 7.0, Aktion::Schnell(Seite::Energie)); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Schnell(Seite::Energie); zo.mitte = Aktion::Blockieren; zo.hinweis = kern::t(if z.energie.blockiert { "Energiesparen ist blockiert" } else { "Energie" }).into();
        m.l.strich(if z.energie.blockiert { zei::TASSE } else { zei::BLITZ }, x + 7.0, mi - im / 2.0, im, 2.2, if z.energie.blockiert { f.link } else { f.tinte });
    }
    // Verbundene Bluetooth-Geräte, solange sie verbunden sind: farbig und etwas grösser, damit man die Art erkennt
    for g in z.bt.geraete.iter().filter(|g| g.verbunden).take(5) {
        x -= bg + 10.0; let r = Rechteck::neu(x, mi - bg / 2.0 - 5.0, bg + 10.0, bg + 10.0); if hier && z.offen == Some(Art::Schnell) && z.seite == Seite::Verbunden { m.l.rund(r, 7.0, f.sanft) }
        m.knopf(&format!("btg:{}", g.pfad), r, 7.0, Aktion::Schnell(Seite::Verbunden)); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Schnell(Seite::Verbunden); zo.hinweis = match g.akku { Some(a) => format!("{} · {a} %", g.name), None => g.name.clone() };
        m.l.symbol(g.art.bild(), x + 5.0, mi - bg / 2.0, bg); if g.akku.is_some_and(|a| a < 20) { punkt(m, x + bg + 2.0, mi + bg / 2.0 - 2.0, f.signal()) }
    }
    // Gekoppelte Handys, solange sie erreichbar sind
    for h in z.handys.iter().take(3) {
        x -= bg + 10.0; let r = Rechteck::neu(x, mi - bg / 2.0 - 5.0, bg + 10.0, bg + 10.0); if hier && z.offen == Some(Art::Schnell) && z.seite == Seite::Handy { m.l.rund(r, 7.0, f.sanft) }
        m.knopf(&format!("handy:{}", h.kennung), r, 7.0, Aktion::Schnell(Seite::Handy)); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Schnell(Seite::Handy); zo.hinweis = match h.akku { Some(a) => format!("{} · {a} %", h.name), None => h.name.clone() };
        m.l.symbol(":bt-handy", x + 5.0, mi - bg / 2.0, bg); if h.akku.is_some_and(|a| a < 20) && !h.laedt { punkt(m, x + bg + 2.0, mi + bg / 2.0 - 2.0, f.signal()) }
    }
    // Drucker: solange einer eingeschaltet ist, oder wenn ein Auftrag auf einen ausgeschalteten wartet. Klick: zum Drucker; Rechtsklick: Zustand, Toner und Aufträge.
    if let Some(d) = super::geraetekarten::drucker_in_leiste(z) {
        x -= bg + 10.0; let r = Rechteck::neu(x, mi - bg / 2.0 - 5.0, bg + 10.0, bg + 10.0); if hier && z.offen == Some(Art::Schnell) && z.seite == Seite::Drucker { m.l.rund(r, 7.0, f.sanft) }
        m.knopf("drucker", r, 7.0, Aktion::DruckerZeigen(d.kennung.clone())); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Schnell(Seite::Drucker); zo.hinweis = z.drucker.iter().filter(|d| d.geraet() && (!d.weg && !d.offen || !d.auftraege.is_empty())).map(|d| super::geraetekarten::kurz(f, d)).collect::<Vec<_>>().join("\n");
        m.l.symbol_deck(":bt-drucker", x + 5.0, mi - bg / 2.0, bg, if d.weg { 0.5 } else { 1.0 }); let (sx, sy) = (x + bg + 2.0, mi + bg / 2.0 - 2.0);
        if z.drucker.iter().any(|d| crate::dienste::drucker::stoerung(d).is_some_and(|_| !d.weg || !d.auftraege.is_empty())) { punkt(m, sx, sy, f.signal()) } else if z.drucker.iter().any(|d| d.stand == druckstand::Stand::Druckt && !d.auftraege.is_empty()) { punkt(m, sx, sy, f.akzent) }
    }
    // Nur zu sehen, wenn etwas darin ist
    if z.ablage_da || !z.ablage.is_empty() {
        x -= im + 14.0; let r = Rechteck::neu(x, mi - im / 2.0 - 7.0, im + 14.0, im + 14.0); if hier && z.offen == Some(Art::Ablage) { m.l.rund(r, 7.0, f.sanft) } m.knopf("ablage", r, 7.0, Aktion::Ablage); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Ablage; zo.hinweis = kern::t("Zwischenablage").into();
        m.l.strich(zei::EINFUEGEN, x + 7.0, mi - im / 2.0, im, 2.2, f.tinte);
    }
    // Laufwerke: jedes mit dem farbigen Bild seiner Art. Ein Klick zeigt „Öffnen“ und „Sicher auswerfen“.
    let zahl = laufwerkszahl(z); let mut lw: Vec<(&str, &str, String)> = z.sticks.iter().filter(|s| s.zeigen()).map(|s| (s.kennung.as_str(), s.art.symbol(), if s.orte.is_empty() { format!("{} · {}", s.name, kern::t("gesperrt")) } else { s.name.clone() })).collect();
    if lw.len() > zahl { let rest = lw.split_off(zahl); lw.push(("", "drive-multidisk", rest.into_iter().map(|r| r.2).collect::<Vec<_>>().join(", "))) }
    for (k, bild, name) in lw.into_iter().rev() {
        x -= bg + 10.0; let r = Rechteck::neu(x, mi - bg / 2.0 - 5.0, bg + 10.0, bg + 10.0); m.knopf(&format!("lw:{k}"), r, 7.0, Aktion::Laufwerk(k.into())); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::Laufwerk(k.into()); zo.hinweis = name; m.l.symbol(bild, x + 5.0, mi - bg / 2.0, bg);
    }
    for i in z.infos.iter().take(8) {
        x -= im + 14.0; let r = Rechteck::neu(x, mi - im / 2.0 - 7.0, im + 14.0, im + 14.0); let id = format!("info:{}", i.id);
        m.knopf(&id, r, 7.0, if i.nur_menue { Aktion::InfoMenue(i.id.clone()) } else { Aktion::InfoKlick(i.id.clone()) });
        let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::InfoMenue(i.id.clone()); zo.mitte = Aktion::InfoMitte(i.id.clone()); zo.hinweis = i.titel.clone();
        infosymbol(m, z, i, x + 7.0, mi - im / 2.0, im);
    }
    // Mitte: Start und Apps
    let e = &z.einst.menue; let kt = Stil::neu(14.0 * fs, 500, f.tinte); let tb = if e.knopftext.is_empty() { 0.0 } else { m.l.mittel.textbreite(&e.knopftext, &kt).min(160.0).ceil() + 12.0 };
    // Beim Ziehen steht die App schon an der neuen Stelle; aus dem Startmenü kommt sie als Platzhalter dazu
    let mut l = z.leiste(); let mut geist = None;
    if let Some(q) = z.leistenzug.as_ref() && let Some(i) = l.iter().position(|a| a.id == q.id) { let a = l.remove(i); if !q.weg { l.insert(q.platz.min(l.len()), a) } }
    else if let Some(q) = &z.start.zug && hier && let crate::zustand::Ziel::Leiste(p) = q.ziel { let a = l.iter().position(|a| a.id == q.id).map(|i| l.remove(i)).unwrap_or_else(|| crate::zustand::Leistenapp { id: q.id.clone(), name: q.name.clone(), symbol: q.symbol.clone(), ..Default::default() }); l.insert(p.min(l.len()), a); geist = Some(q.id.clone()) }
    let n = l.len() as f32 + 1.0; let breit = gs + 22.0;
    // Links hat die Reihe den ganzen Platz bis zum Infobereich, mittig nur so viel, dass sie in der Mitte bleibt
    let links = z.einst.leiste_lage == kern::einstellungen::Lage::Links; let platz = if links { (x - 24.0 - seite).max(breite * 0.3) } else { (breite - 2.0 * (breite - x + 12.0)).max(breite * 0.3) } - tb; let schritt = (platz / n).clamp(ENG, breit);
    // Reicht es in der Mitte nicht, rückt die Reihe nach links, aber nie unter den Infobereich. Was auch so nicht passt, kommt hinter ein gemeinsames Symbol
    let voll = (x - 24.0 - seite - tb).max(4.0 * ENG); let (schritt, n, rest) = einpassen(&mut l, n, schritt, voll, breit); let k = schritt - 4.0;
    let x0 = if links { 12.0 + seite } else { ((breite - n * schritt - tb + 4.0) / 2.0).min(x - 12.0 - n * schritt - tb).max(12.0 + seite).round() }; let mut x = m.weich.wert("start#x", x0, x0);
    let r = Rechteck::neu(x, oben, k + tb, kh);
    if hier && z.offen == Some(Art::Start) { m.l.rund(r, 8.0, f.sanft) }
    let u = m.knopf("start", r, 8.0, Aktion::Start); { let zo = m.zonen.last_mut().unwrap(); zo.hinweis = kern::t("Start").into(); zo.rechts = Aktion::StartknopfMenue }
    let g = (e.knopfgroesse as f32 * gs / 30.0).min(k - 4.0).min(kh - 4.0); let (sx, sy) = (x + (k - g) / 2.0, mi - g / 2.0 - (1.6 * u).round()); if e.knopfsymbol.is_empty() || !m.l.symbol(&e.knopfsymbol, sx, sy, g) { m.l.symbol(if m.f.dunkel { ":start-dunkel" } else { ":start" }, sx, sy, g); }
    if tb > 0.0 { m.l.text(&e.knopftext, x + k, mi, &kt.breit(tb - 10.0)); x += tb } let _ = x; let anfang = x0 + tb + schritt; let g = gs.min(k - 2.0);
    let marke = Rechteck::neu(anfang, 0.0, l.len() as f32 * schritt, streifen); m.marke("leiste", marke, l.len().max(1), schritt, hoch, l.len());
    let gezogen = z.leistenzug.as_ref().filter(|q| !q.weg).map(|q| q.id.as_str());
    // Die gezogene App zuletzt, damit sie über den anderen liegt
    for (i, a) in l.iter().enumerate().filter(|(_, a)| Some(a.id.as_str()) != gezogen).chain(l.iter().enumerate().filter(|(_, a)| Some(a.id.as_str()) == gezogen)) {
        let id = format!("app:{}", a.id); let soll = anfang + i as f32 * schritt; let fest = Some(a.id.as_str()) == gezogen; let gx = m.weich.wert(&format!("{id}#x"), soll, soll);
        let x = if let Some(q) = z.leistenzug.as_ref().filter(|_| fest) { (q.x - q.griff).clamp(anfang - schritt * 0.4, (anfang + (l.len() as f32 - 0.6) * schritt).max(anfang)) } else { gx }; let r = Rechteck::neu(x, oben, k, kh); let matt = if geist.as_ref() == Some(&a.id) { 0.55 } else { 1.0 };
        if fest { m.l.schatten(r, 8.0, 3.0, 14.0, Farbe::hex(0).deck(0.22)); m.l.rund(r, 8.0, f.voll); m.l.rahmen(r, 8.0, 1.0, f.linie) } else if matt < 1.0 { m.l.rund(r, 8.0, f.akzent.deck(0.16)) }
        let an = m.weich.wert(&format!("{id}#aktiv"), 0.0, if a.aktiv { 1.0 } else { 0.0 });
        m.l.rund(r, 8.0, f.sanft.deck(an)); if a.ruft { m.l.rund(r, 8.0, Farbe::hex(0xF4A259).deck(0.35)) }
        let u = m.knopf(&id, r, 8.0, Aktion::LeisteKlick(a.id.clone()));
        let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::LeisteMenue(a.id.clone()); zo.mitte = Aktion::NeuesFenster(a.id.clone()); zo.hinweis = a.name.clone();
        // Kleiner Hüpfer beim Starten
        let h = z.gestartet.get(&a.id).map(|n| { let v = m.weich.wert(&format!("{id}#h{n}"), 1.0, 0.0); (v * std::f32::consts::PI).sin() * 7.0 }).unwrap_or(0.0); let sy = mi - g / 2.0 - (1.6 * u + h).round();
        leistensymbol(m, z, a, x + (k - g) / 2.0, sy, g, matt);
        // Anzeigestrich: breit = aktiv, Punkt = läuft, zwei Punkte = mehrere Fenster
        let ziel = if a.aktiv { 18.0 } else if a.fenster.is_empty() { 0.0 } else { 6.0 };
        let b1 = m.weich.wert(&format!("{id}#strich"), 0.0, ziel); let b2 = m.weich.wert(&format!("{id}#mehr"), 0.0, if a.fenster.len() > 1 { 6.0 } else { 0.0 });
        let ganz = b1 + if b2 > 0.5 { b2 + 3.0 } else { 0.0 }; let sx = x + (k - ganz) / 2.0; let y = mi + kh / 2.0 - 5.0;
        if b1 > 0.5 { m.l.rund(Rechteck::neu(sx, y, b1, 3.0), 1.5, f.link) }
        if b2 > 0.5 { m.l.rund(Rechteck::neu(sx + b1 + 3.0, y, b2, 3.0), 1.5, f.link.deck(0.6)) }
    }
    if !rest.is_empty() {
        let x = anfang + l.len() as f32 * schritt; let r = Rechteck::neu(x, oben, k, kh); if rest.iter().any(|a| a.aktiv) { m.l.rund(r, 8.0, f.sanft) } if rest.iter().any(|a| a.ruft) { m.l.rund(r, 8.0, Farbe::hex(0xF4A259).deck(0.35)) } let ids: Vec<String> = rest.iter().map(|a| a.id.clone()).collect();
        m.knopf("weitere", r, 8.0, Aktion::LeisteRest(ids.clone())); let zo = m.zonen.last_mut().unwrap(); zo.rechts = Aktion::LeisteRest(ids); zo.hinweis = rest.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "); for i in -1..=1 { m.l.kreis(x + k / 2.0 + i as f32 * 6.0, mi, 2.0, f.tinte) }
    }
}
/// Schmaler werden die Plätze in der Taskleiste nicht, sonst trifft man sie nicht mehr
const ENG: f32 = 30.0;
/// Breite je Platz, Zahl der Plätze (mit dem Startknopf) und die Apps, die nicht mehr passen. `n`: gewünschte Plätze, `voll`: Platz bis zum Infobereich
fn einpassen(l: &mut Vec<crate::zustand::Leistenapp>, n: f32, schritt: f32, voll: f32, breit: f32) -> (f32, f32, Vec<crate::zustand::Leistenapp>) {
    if n * schritt <= voll { return (schritt, n, vec![]) } if n * ENG <= voll { return ((voll / n).clamp(ENG, breit), n, vec![]) }
    // Startknopf und Sammelsymbol brauchen auch je einen Platz
    let passen = (voll / ENG).floor().max(3.0); let rest = l.split_off((passen as usize - 2).min(l.len())); (ENG, l.len() as f32 + 2.0, rest)
}
/// Uhrzeit betont, darunter „Di, 29.12.2026“ (gewählt am 29.12.2026); ein Klick öffnet den Kalender. Gibt die Fläche des Knopfs zurück.
fn uhr(m: &mut Maler, z: &Zustand, b: f32, mi: f32, kh: f32, fs: f32, offen: bool) -> Rechteck {
    let f = m.f; let d = z.jetzt.date_naive(); let (zeit, datum) = (z.format.uhr(&z.jetzt), format!("{}, {}", z.format.wochentag_kurz(d), z.format.datum(d)));
    let (gross, klein) = (Stil::neu(18.0 * fs, 600, f.tinte), Stil::neu(13.0 * fs, 400, f.matt)); let u = m.l.mittel.textbreite(&zeit, &gross).max(m.l.mittel.textbreite(&datum, &klein)).ceil();
    let r = Rechteck::neu(b - 28.0 - u, mi - kh / 2.0, u + 16.0, kh); if offen { m.l.rund(r, 8.0, f.sanft) } m.knopf("uhr", r, 8.0, Aktion::Kalender);
    m.l.text(&zeit, b - 20.0, mi - 9.0 * fs, &gross.rechts()); m.l.text(&datum, b - 20.0, mi + 10.5 * fs, &klein.rechts()); r
}
/// Symbol eines Knopfs: das der App, sonst ein passender Ersatz. Der Buchstabe bleibt nur, wenn es wirklich nichts gibt.
fn leistensymbol(m: &mut Maler, z: &Zustand, a: &crate::zustand::Leistenapp, x: f32, y: f32, g: f32, deck: f32) {
    for s in std::iter::once(&a.symbol).chain(&a.ersatz).filter(|s| !s.is_empty()) {
        if s.starts_with("fen:") { if let Some(b) = z.bilder.get(s) { m.l.foto(b, Rechteck::neu(x, y, g, g), 0.0); return } } else if m.l.symbol_deck(s, x, y, g, deck) { return }
    }
    appsymbol(m, "", &a.name, x, y, g)
}
fn infosymbol(m: &mut Maler, z: &Zustand, i: &crate::daten::Info, x: f32, y: f32, g: f32) {
    if let Some(b) = z.bilder.get(&format!("info:{}", i.id)) { m.l.foto(b, Rechteck::neu(x, y, g, g), 0.0); return }
    if !i.ordner.is_empty() { for e in ["svg", "png"] { let p = format!("{}/{}.{e}", i.ordner, i.symbol); if m.l.symbol(&p, x, y, g) { return } } }
    appsymbol(m, &i.symbol, &i.titel, x, y, g)
}
