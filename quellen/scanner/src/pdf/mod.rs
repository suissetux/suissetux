// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben. Beruht auf NAPS2, siehe daten/copyright.
//! PDF schreiben: ein Bild je Seite, darüber unsichtbar der erkannte Text, Angaben, Verschlüsselung und PDF/A.
//! Nachgebildet nach PdfExporter, PdfAHelper und GlyphlessFont aus NAPS2.Sdk/Pdf.
pub mod jbig2; pub mod lesen;
use crate::{bild::{Art, Bild, Herkunft}, ocr::Text}; use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream, StringFormat}; use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Norm { #[default] Normal, A1b, A2b, A3b, A3u }
impl Norm { pub const ALLE: [Norm; 5] = [Norm::Normal, Norm::A1b, Norm::A2b, Norm::A3b, Norm::A3u]; pub fn name(self) -> &'static str { ["Standard", "PDF/A-1b", "PDF/A-2b", "PDF/A-3b", "PDF/A-3u"][self as usize] } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Angaben { pub titel: String, pub autor: String, pub thema: String, pub stichworte: String }
impl Default for Angaben { fn default() -> Self { Self { titel: String::new(), autor: String::new(), thema: String::new(), stichworte: String::new() } } }

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schutz { pub an: bool, pub oeffnen: String, pub besitzer: String, pub drucken: bool, pub drucken_voll: bool, pub aendern: bool, pub zusammenstellen: bool, pub kopieren: bool, pub hilfe: bool, pub anmerkungen: bool, pub formulare: bool }
impl Default for Schutz { fn default() -> Self { Self { an: false, oeffnen: String::new(), besitzer: String::new(), drucken: true, drucken_voll: true, aendern: true, zusammenstellen: true, kopieren: true, hilfe: true, anmerkungen: true, formulare: true } } }
/// Passwörter dürfen in keiner Meldung und keinem Protokoll landen
impl std::fmt::Debug for Schutz { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.debug_struct("Schutz").field("an", &self.an).finish_non_exhaustive() } }

/// Fertig gepacktes Seitenbild
pub struct Kodiert { pub b: usize, pub h: usize, pub dpi: (f32, f32), kanaele: usize, bits: i64, filter: &'static str, vorhersage: bool, daten: Vec<u8> }
pub enum Inhalt { Bild(Kodiert), Pdf(Vec<u8>) }
/// Eine Seite; `masse` ist die beim Scannen verlangte Seitengrösse in Zoll
pub struct Blatt { pub inhalt: Inhalt, pub masse: Option<(f64, f64)>, pub text: Option<std::sync::Arc<Text>> }

/// Kopf einer JPEG-Datei: Breite, Höhe, Kanäle, „Baseline“
pub fn jpeg_kopf(d: &[u8]) -> Option<(usize, usize, usize, bool)> {
    if !d.starts_with(&[0xff, 0xd8]) { return None } let mut i = 2;
    while i + 9 < d.len() { if d[i] != 0xff { return None } let m = d[i + 1]; if m == 0xff { i += 1; continue } if (0xd0..=0xd8).contains(&m) || m == 1 { i += 2; continue } let n = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize; if matches!(m, 0xc0..=0xcf) && !matches!(m, 0xc4 | 0xc8 | 0xcc) { return Some((u16::from_be_bytes([d[i + 7], d[i + 8]]) as usize, u16::from_be_bytes([d[i + 5], d[i + 6]]) as usize, *d.get(i + 9)? as usize, m == 0xc0)) } if m == 0xda { return None } i += 2 + n }
    None
}
/// Unveränderte JPEG-Datei ohne neues Kodieren übernehmen. Farbprofile mit vier Kanälen gehen den Umweg über Bildpunkte
pub fn jpeg_direkt(d: Vec<u8>) -> Result<Kodiert, Vec<u8>> { match jpeg_kopf(&d) { Some((b, h, k @ (1 | 3), true)) if b > 0 && h > 0 => Ok(Kodiert { b, h, dpi: crate::bild::aufloesung(&d), kanaele: k, bits: 8, filter: "DCTDecode", vorhersage: false, daten: d }), _ => Err(d) } }

/// Auflösung im Kopf einer JPEG-Datei eintragen, das Bild bleibt unberührt
pub fn jpeg_mit_dpi(mut d: Vec<u8>, dpi: (f32, f32)) -> Vec<u8> { let z = |x: f32| (x.round().clamp(1., 65535.) as u16).to_be_bytes(); let (x, y) = (z(dpi.0), z(dpi.1)); if !d.starts_with(&[0xff, 0xd8]) { return d } if d.len() > 18 && d[2..4] == [0xff, 0xe0] && &d[6..11] == b"JFIF\0" { d[13] = 1; d[14..16].copy_from_slice(&x); d[16..18].copy_from_slice(&y) } else { let k = [0xff, 0xe0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 1, x[0], x[1], y[0], y[1], 0, 0]; d.splice(2..2, k); } d }

/// Bild packen: Schwarzweiss als JBIG2 (oder Flate), Verlustfreies als Flate, sonst JPEG; bei unbekannter Herkunft das
/// Kleinere (ImageExportHelper)
pub fn kodieren(i: Bild, guete: u8, verlustfrei: bool, jbig2: bool) -> Result<Kodiert, String> {
    let art = i.inhalt(); let (b, h, dpi) = (i.b, i.h, i.dpi); let neu = |kanaele, bits, filter, vorhersage, daten| Kodiert { b, h, dpi, kanaele, bits, filter, vorhersage, daten };
    if art == Art::Sw { let i = i.zu_sw(0); return Ok(if jbig2 { neu(1, 1, "JBIG2Decode", false, jbig2::kodieren(&i)) } else { neu(1, 1, "FlateDecode", true, idat(&i.png()?)) }) }
    let i = if i.k == 4 { i.zu_farbe() } else if art == Art::Grau { i.zu_grau() } else { i }; let k = i.k; let flate = || Ok::<_, String>(neu(k, 8, "FlateDecode", true, idat(&i.png()?))); let jpeg = || Ok::<_, String>(neu(k, 8, "DCTDecode", false, i.jpeg(guete)?));
    if verlustfrei || art == Art::Deckkraft || matches!(i.herkunft, Herkunft::Png | Herkunft::Bmp) { return flate() } if i.herkunft == Herkunft::Jpeg { return jpeg() }
    let (a, c) = (flate()?, jpeg()?); Ok(if a.daten.len() <= c.daten.len() { a } else { c })
}
/// Der Datenteil einer PNG-Datei ist schon das, was PDF als Flate mit Zeilenvorhersage kennt
fn idat(p: &[u8]) -> Vec<u8> { let mut v = vec![]; let mut i = 8; while i + 8 <= p.len() { let n = u32::from_be_bytes(p[i..i + 4].try_into().unwrap()) as usize; if &p[i + 4..i + 8] == b"IDAT" { v.extend(&p[i + 8..i + 8 + n]) } i += 12 + n } v }

/// Text als PDF-Zeichenkette: Latein direkt, sonst UTF-16
fn wort(t: &str) -> Object { if t.is_ascii() { Object::string_literal(t) } else { Object::String([0xfe, 0xff].into_iter().chain(t.encode_utf16().flat_map(u16::to_be_bytes)).collect(), StringFormat::Hexadecimal) } }
fn zahl(x: f64) -> Object { if x.fract() == 0. { Object::Integer(x as i64) } else { Object::Real(x) } }
fn kurz(x: f64) -> String { let s = format!("{:.2}", x); let s = s.trim_end_matches('0').trim_end_matches('.'); if s == "-0" { "0".into() } else { s.into() } }

pub struct Schreiber { d: Document, seiten: Vec<Object>, baum: ObjectId, schrift: Option<ObjectId>, norm: Norm }
impl Schreiber {
    pub fn neu(norm: Norm) -> Self { let mut d = Document::with_version(if matches!(norm, Norm::A2b | Norm::A3b | Norm::A3u) { "1.7" } else { "1.4" }); d.reference_table.cross_reference_type = lopdf::xref::XrefType::CrossReferenceTable; let baum = d.new_object_id(); Self { d, seiten: vec![], baum, schrift: None, norm } }
    pub fn seite(&mut self, b: Blatt) -> Result<(), String> { match b.inhalt { Inhalt::Bild(k) => { self.bildseite(k, b.masse, b.text.as_deref()); Ok(()) } Inhalt::Pdf(p) => self.pdfseite(&p, b.text.as_deref()) } }
    fn bildseite(&mut self, k: Kodiert, masse: Option<(f64, f64)>, text: Option<&Text>) {
        let (dx, dy) = (k.dpi.0 as f64, k.dpi.1 as f64); let (mut b, mut h) = if dx > 0. && dy > 0. { (k.b as f64 * 72. / dx, k.h as f64 * 72. / dy) } else { (k.b as f64 * 0.75, k.h as f64 * 0.75) };
        if let Some((mb, mh)) = masse { if (dx - k.b as f64 / mb).abs() <= 1. && (dy - k.h as f64 / mh).abs() <= 1. { (b, h) = (mb * 72., mh * 72.) } }
        let r = |x: f64| (x * 1000.).round_ties_even() / 1000.; let (b, h) = (r(b), r(h));
        let mut a = dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => k.b as i64, "Height" => k.h as i64, "ColorSpace" => if k.kanaele == 1 { "DeviceGray" } else { "DeviceRGB" }, "BitsPerComponent" => k.bits, "Filter" => k.filter };
        if k.vorhersage { a.set("DecodeParms", dictionary! { "Predictor" => 15, "Colors" => k.kanaele as i64, "BitsPerComponent" => k.bits, "Columns" => k.b as i64 }) } if self.norm != Norm::Normal { a.set("Interpolate", false) }
        let bild = self.d.add_object(Stream::new(a, k.daten).with_compression(false)); let mut inhalt = String::new(); let mut mittel = dictionary! { "XObject" => dictionary! { "I" => bild } };
        // Der Text liegt unter dem Bild und ist unsichtbar
        if let Some(t) = text { mittel.set("Font", dictionary! { "FGlyphless" => self.schrift() }); inhalt = textebene(t, b, h) }
        inhalt += &format!("q {b} 0 0 {h} 0 0 cm /I Do Q\n"); let i = self.d.add_object(Stream::new(Dictionary::new(), inhalt.into_bytes()));
        let s = self.d.add_object(dictionary! { "Type" => "Page", "Parent" => self.baum, "MediaBox" => vec![0.into(), 0.into(), zahl(b), zahl(h)], "Contents" => i, "Resources" => mittel }); self.seiten.push(s.into());
    }
    /// Seite aus einem anderen PDF unverändert übernehmen
    fn pdfseite(&mut self, p: &[u8], text: Option<&Text>) -> Result<(), String> {
        let mut q = lesen::laden(p, None).map_err(|e| e.to_string())?; let id = q.page_iter().next().ok_or(crate::texte::t("PDF ohne Seite"))?; let geerbt = lesen::geerbt(&q, id); let kasten = lesen::kasten(&q, id);
        q.renumber_objects_with(self.d.max_id + 1); let id = q.page_iter().next().ok_or(crate::texte::t("PDF ohne Seite"))?; let max = q.max_id; let mut s = q.get_dictionary(id).map_err(|e| e.to_string())?.clone();
        for k in geerbt { if !s.has(k) { if let Some(v) = lesen::erbe(&q, id, k) { s.set(k, v) } } } s.set("Parent", self.baum); s.remove(b"StructParents"); s.remove(b"B");
        // Nur, was die Seite braucht
        let mut offen = verweise(&Object::Dictionary(s.clone())); let mut da = std::collections::HashSet::new(); while let Some(o) = offen.pop() { if o == id || o == self.baum || !da.insert(o) { continue } if let Some(v) = q.objects.remove(&o) { offen.extend(verweise(&v)); self.d.objects.insert(o, v); } }
        self.d.max_id = self.d.max_id.max(max);
        if let Some(t) = text {
            let (x, y, b, h, w) = kasten; let (ab, ah) = if w % 180 == 0 { (b, h) } else { (h, b) }; let m = match w { 90 => format!("0 1 -1 0 {} {}", x + b, y), 180 => format!("-1 0 0 -1 {} {}", x + b, y + h), 270 => format!("0 -1 1 0 {} {}", x, y + h), _ => format!("1 0 0 1 {x} {y}") };
            let schrift = self.schrift(); let vorn = self.d.add_object(Stream::new(Dictionary::new(), format!("q {m} cm {}Q\nq\n", textebene(t, ab, ah)).into_bytes())); let hinten = self.d.add_object(Stream::new(Dictionary::new(), b"\nQ\n".to_vec()));
            let alt = match s.get(b"Contents") { Ok(Object::Array(a)) => a.clone(), Ok(Object::Reference(r)) => match self.d.get_object(*r) { Ok(Object::Array(a)) => a.clone(), _ => vec![(*r).into()] }, _ => vec![] }; s.set("Contents", [vec![vorn.into()], alt, vec![hinten.into()]].concat());
            let mut r = s.get(b"Resources").ok().and_then(|r| self.d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok()).cloned().unwrap_or_default(); let mut f = r.get(b"Font").ok().and_then(|r| self.d.dereference(r).ok()).and_then(|r| r.1.as_dict().ok()).cloned().unwrap_or_default(); f.set("FGlyphless", schrift); r.set("Font", f); s.set("Resources", r);
        }
        let n = self.d.add_object(s); self.seiten.push(n.into()); Ok(())
    }
    /// Schrift ohne sichtbare Zeichen: jedes Zeichen ist ein leeres Rechteck, der Text selbst steht in der Zuordnung
    fn schrift(&mut self) -> ObjectId {
        if let Some(s) = self.schrift { return s } let d = &mut self.d; let pack = |d: &mut Document, mut w: Dictionary, v: Vec<u8>| { let mut s = Stream::new(std::mem::take(&mut w), v); let _ = s.compress(); d.add_object(s) };
        let datei = include_bytes!("../../daten/GlyphlessFont.ttf"); let f = pack(d, dictionary! { "Length1" => datei.len() as i64 }, datei.to_vec()); let gid = pack(d, Dictionary::new(), [0u8, 1].repeat(65536));
        let b = d.add_object(dictionary! { "Type" => "FontDescriptor", "FontName" => "GlyphLessFont", "Flags" => 5, "FontBBox" => vec![0.into(), 0.into(), 500.into(), 1000.into()], "ItalicAngle" => 0, "Ascent" => 1000, "Descent" => -1, "CapHeight" => 1000, "StemV" => 80, "FontFile2" => f });
        let c = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "GlyphLessFont", "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"), "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 }, "FontDescriptor" => b, "DW" => 500, "CIDToGIDMap" => gid });
        let reihen: String = (0..256).collect::<Vec<i32>>().chunks(100).map(|z| format!("{} beginbfrange\n{}endbfrange\n", z.len(), z.iter().map(|h| format!("<{h:02X}00> <{h:02X}FF> <{h:02X}00>\n")).collect::<String>())).collect();
        let u = pack(d, Dictionary::new(), format!("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{reihen}endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n").into_bytes());
        let s = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "GlyphLessFont", "Encoding" => "Identity-H", "DescendantFonts" => vec![c.into()], "ToUnicode" => u }); self.schrift = Some(s); s
    }
    pub fn fertig(mut self, a: &Angaben, s: &Schutz) -> Result<Vec<u8>, String> {
        // Lieber gar nicht als unverschlüsselt
        if s.an && s.oeffnen.is_empty() && s.besitzer.is_empty() { return Err(crate::texte::t("Die Verschlüsselung ist eingeschaltet, aber es fehlt ein Passwort.").into()) }
        let jetzt = chrono::Local::now(); let zone = jetzt.format("%:z").to_string(); let datum = format!("D:{}{}'{}'", jetzt.format("%Y%m%d%H%M%S"), &zone[..3], &zone[4..]); let n = self.seiten.len() as i64; let programm = format!("Sui-Scanner {}", env!("CARGO_PKG_VERSION"));
        self.d.set_object(self.baum, dictionary! { "Type" => "Pages", "Kids" => std::mem::take(&mut self.seiten), "Count" => n }); let mut k = dictionary! { "Type" => "Catalog", "Pages" => self.baum };
        let mut info = dictionary! { "Creator" => wort("Sui-Scanner"), "Producer" => wort(&programm), "CreationDate" => wort(&datum), "ModDate" => wort(&datum) }; for (n, v) in [("Title", &a.titel), ("Author", &a.autor), ("Subject", &a.thema), ("Keywords", &a.stichworte)] { if !v.is_empty() { info.set(n, wort(v)) } }
        if self.norm != Norm::Normal {
            let icc = { let mut s = Stream::new(dictionary! { "N" => 3, "Alternate" => "DeviceRGB" }, srgb()); let _ = s.compress(); self.d.add_object(s) };
            k.set("OutputIntents", vec![Object::Dictionary(dictionary! { "Type" => "OutputIntent", "S" => "GTS_PDFA1", "OutputConditionIdentifier" => Object::string_literal("sRGB IEC61966-2.1"), "Info" => Object::string_literal("sRGB IEC61966-2.1"), "DestOutputProfile" => icc })]);
            let m = self.d.add_object(Stream::new(dictionary! { "Type" => "Metadata", "Subtype" => "XML" }, xmp(a, self.norm, &programm, &jetzt.format("%Y-%m-%dT%H:%M:%S%:z").to_string()).into_bytes()).with_compression(false)); k.set("Metadata", m);
        }
        let k = self.d.add_object(k); let info = self.d.add_object(info); self.d.trailer.set("Root", k); self.d.trailer.set("Info", info);
        let kennung = { use sha2::Digest; let mut h = sha2::Sha256::new(); h.update(datum.as_bytes()); h.update(jetzt.timestamp_nanos_opt().unwrap_or(0).to_le_bytes()); h.update(std::process::id().to_le_bytes()); h.update(n.to_le_bytes()); h.finalize()[..16].to_vec() }; let w = Object::String(kennung, StringFormat::Hexadecimal); self.d.trailer.set("ID", vec![w.clone(), w]);
        for o in self.d.objects.values_mut() { if let Object::Stream(s) = o { if s.allows_compression && s.filters().is_err() { let _ = s.compress(); } } }
        if s.an {
            use lopdf::{EncryptionState, EncryptionVersion, Permissions as P, encryption::crypt_filters::{Aes256CryptFilter, CryptFilter}}; let mut r = P::empty(); for (ja, p) in [(s.drucken, P::PRINTABLE), (s.drucken_voll, P::PRINTABLE_IN_HIGH_QUALITY), (s.aendern, P::MODIFIABLE), (s.zusammenstellen, P::ASSEMBLABLE), (s.kopieren, P::COPYABLE), (s.hilfe, P::COPYABLE_FOR_ACCESSIBILITY), (s.anmerkungen, P::ANNOTABLE), (s.formulare, P::FILLABLE)] { if ja { r |= p } }
            let besitzer = if s.besitzer.is_empty() { &s.oeffnen } else { &s.besitzer }; // AES mit 256 Bit (PDF 2.0), zufälliger Schlüssel je Datei. RC4 aus NAPS2 gilt als unsicher
            let mut schluessel = [0u8; 32]; let mut da = 0; while da < 32 { da += rustix::rand::getrandom(&mut schluessel[da..], rustix::rand::GetRandomFlags::empty()).map_err(|e| e.to_string())? }
            let filter: std::sync::Arc<dyn CryptFilter> = std::sync::Arc::new(Aes256CryptFilter); self.d.version = "2.0".into();
            let z = EncryptionState::try_from(EncryptionVersion::V5 { encrypt_metadata: true, crypt_filters: [(b"StdCF".to_vec(), filter)].into(), file_encryption_key: &schluessel, stream_filter: b"StdCF".to_vec(), string_filter: b"StdCF".to_vec(), owner_password: besitzer, user_password: &s.oeffnen, permissions: r }).map_err(|e| e.to_string())?; self.d.encrypt(&z).map_err(|e| e.to_string())?;
        }
        let mut v = vec![]; self.d.save_to(&mut v).map_err(|e| e.to_string())?; Ok(v)
    }
}
fn verweise(o: &Object) -> Vec<ObjectId> { match o { Object::Reference(r) => vec![*r], Object::Array(a) => a.iter().flat_map(verweise).collect(), Object::Dictionary(d) => d.iter().filter(|(k, _)| *k != b"Parent").flat_map(|(_, v)| verweise(v)).collect(), Object::Stream(s) => s.dict.iter().flat_map(|(_, v)| verweise(v)).collect(), _ => vec![] } }

fn cjk(s: &str) -> bool { ["chi", "jpn", "kor"].iter().any(|k| s.starts_with(k)) }
/// Wörter an ihre Stelle setzen: Schriftgrösse = Höhe über der Grundlinie, Breite über die waagrechte Streckung
fn textebene(t: &Text, b: f64, h: f64) -> String {
    let (fx, fy) = (b / t.b.max(1) as f64, h / t.h.max(1) as f64); let mut s = String::from("q BT 3 Tr\n"); let r = |x: f64| (x * 100.).round_ties_even() / 100.; let (mut letzte, mut lx, mut ly) = (f64::NAN, 0., 0.);
    for z in &t.zeilen {
        let mut g = (z.grund - z.y) as f64 * fy; if g <= 0. { g = z.h as f64 * fy } if g <= 0. { continue } let g = r(g); if g <= 0. { continue } let leer = !cjk(&z.sprache);
        for w in &z.woerter {
            if w.text.is_empty() || z.gross > 100. && matches!(w.text.as_str(), "-" | "_") { continue } let mut text: String = if w.rtl { w.text.chars().rev().collect() } else { w.text.clone() }; let x = w.x as f64 * fx; let mut breit = w.b as f64 * fx; let n = |t: &str| t.encode_utf16().count() as f64;
            if let Some(q) = z.woerter.iter().filter(|q| q.x > w.x).map(|q| q.x).min() { breit = q as f64 * fx - x; if leer { text.push(' ') } } else if leer { breit *= (n(&text) + 1.) / n(&text); text.push(' ') } if breit <= 0. { continue }
            if g != letzte { s += &format!("/FGlyphless {} Tf ", kurz(g)); letzte = g } let (px, py) = (r(x), r(h - w.grund as f64 * fy));
            s += &format!("{} Tz {} {} Td <{}> Tj\n", kurz(100. * breit / (n(&text) * g * 0.5)), kurz(px - lx), kurz(py - ly), text.encode_utf16().map(|c| format!("{c:04X}")).collect::<String>()); (lx, ly) = (px, py);
        }
    }
    s + "ET Q\n"
}

fn xml(t: &str) -> String { t.chars().filter(|c| !c.is_control()).map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), c => c.to_string() }).collect() }
fn xmp(a: &Angaben, n: Norm, programm: &str, zeit: &str) -> String {
    let (teil, stufe) = match n { Norm::A1b => (1, "B"), Norm::A2b => (2, "B"), Norm::A3b => (3, "B"), _ => (3, "U") }; let feld = |ja: &str, n: &str, art: &str, sp: &str| if ja.is_empty() { String::new() } else { format!("   <dc:{n}><rdf:{art}><rdf:li{sp}>{}</rdf:li></rdf:{art}></dc:{n}>\n", xml(ja)) }; let sp = " xml:lang=\"x-default\"";
    let worte = if a.stichworte.is_empty() { String::new() } else { format!("\n    pdf:Keywords=\"{}\"", xml(&a.stichworte)) };
    format!("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"\n    dc:format=\"application/pdf\"{worte}\n    pdf:Producer=\"{}\"\n    xmp:CreateDate=\"{zeit}\"\n    xmp:ModifyDate=\"{zeit}\"\n    xmp:CreatorTool=\"Sui-Scanner\"\n    pdfaid:part=\"{teil}\"\n    pdfaid:conformance=\"{stufe}\">\n{}{}{}  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n{}<?xpacket end=\"w\"?>", xml(programm), feld(&a.titel, "title", "Alt", sp), feld(&a.autor, "creator", "Seq", ""), feld(&a.thema, "description", "Alt", sp), (" ".repeat(99) + "\n").repeat(20))
}
/// Kleines sRGB-Farbprofil (ICC 2.1), selbst zusammengesetzt aus den Zahlen der Norm IEC 61966-2-1
pub fn srgb() -> Vec<u8> {
    let f = |x: f64| ((x * 65536.).round() as i32).to_be_bytes(); let xyz = |v: [f64; 3]| [b"XYZ \0\0\0\0".to_vec(), f(v[0]).to_vec(), f(v[1]).to_vec(), f(v[2]).to_vec()].concat();
    let name = b"sRGB IEC61966-2.1\0"; let desc = [b"desc\0\0\0\0", &(name.len() as u32).to_be_bytes()[..], name, &[0; 78]].concat(); let recht = b"text\0\0\0\0Public Domain\0".to_vec();
    let kurve = [b"curv\0\0\0\0".to_vec(), 1024u32.to_be_bytes().to_vec(), (0..1024).flat_map(|i| { let x = i as f64 / 1023.; let l = if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }; ((l * 65535.).round() as u16).to_be_bytes() }).collect()].concat();
    let teile: Vec<(&[u8; 4], Vec<u8>)> = vec![(b"desc", desc), (b"cprt", recht), (b"wtpt", xyz([0.9642, 1., 0.8249])), (b"rXYZ", xyz([0.4360747, 0.2225045, 0.0139322])), (b"gXYZ", xyz([0.3850649, 0.7168786, 0.0971045])), (b"bXYZ", xyz([0.1430804, 0.0606169, 0.7141733])), (b"rTRC", kurve)];
    let anzahl = teile.len() + 2; let mut ort = 128 + 4 + anzahl * 12; let (mut tafel, mut daten) = (vec![], vec![]); let mut letzte = (0, 0);
    for (n, d) in &teile { tafel.extend(*n); tafel.extend((ort as u32).to_be_bytes()); tafel.extend((d.len() as u32).to_be_bytes()); letzte = (ort, d.len()); daten.extend(d); while daten.len() % 4 != 0 { daten.push(0) } ort = 128 + 4 + anzahl * 12 + daten.len() }
    for n in [b"gTRC", b"bTRC"] { tafel.extend(n); tafel.extend((letzte.0 as u32).to_be_bytes()); tafel.extend((letzte.1 as u32).to_be_bytes()) }
    let mut k = vec![0u8; 128]; k[..4].copy_from_slice(&(ort as u32).to_be_bytes()); k[8..12].copy_from_slice(&[2, 0x10, 0, 0]); k[12..24].copy_from_slice(b"mntrRGB XYZ "); for (i, v) in [2026u16, 1, 1, 0, 0, 0].iter().enumerate() { k[24 + i * 2..26 + i * 2].copy_from_slice(&v.to_be_bytes()) } k[36..40].copy_from_slice(b"acsp"); for (i, v) in [0.9642, 1., 0.8249].iter().enumerate() { k[68 + i * 4..72 + i * 4].copy_from_slice(&f(*v)) }
    [k, (anzahl as u32).to_be_bytes().to_vec(), tafel, daten].concat()
}

#[cfg(test)]
mod tests {
    use super::*; use crate::{ablage::Zwischen, bild::tests::seite}; use std::{process::Command, sync::Arc};
    fn da(p: &str) -> bool { Command::new(p).arg("-v").output().is_ok() }
    fn blatt(k: Kodiert) -> Blatt { Blatt { inhalt: Inhalt::Bild(k), masse: None, text: None } }
    fn bilder() -> Vec<Bild> { let f = seite(620, 877).dpi(150., 150.); vec![f.clone(), f.clone().zu_grau(), f.zu_sw(0)] }
    fn zeichne(d: &[u8], nr: usize, dpi: u32) -> Bild { let z = Zwischen::neu("test").unwrap(); let p = z.pfad().join("a.pdf"); std::fs::write(&p, d).unwrap(); let o = z.pfad().join("o"); assert!(Command::new("pdftoppm").args(["-png", "-singlefile", "-f", &nr.to_string(), "-r", &dpi.to_string()]).arg(&p).arg(&o).status().unwrap().success()); Bild::datei(&o.with_extension("png")).unwrap() }
    fn info(d: &[u8], mehr: &[&str]) -> String { let z = Zwischen::neu("test").unwrap(); let p = z.pfad().join("a.pdf"); std::fs::write(&p, d).unwrap(); let o = Command::new("pdfinfo").args(mehr).arg(&p).output().unwrap(); String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned() }
    /// Beim Zeichnen mischt poppler Nachbarpunkte, darum nur ungefähr gleich
    fn aehnlich(a: &Bild, b: &Bild) -> bool { a.b.abs_diff(b.b) <= 1 && a.h.abs_diff(b.h) <= 1 && { let (a, b) = (a.clone().zu_farbe().groesse(10, 10), b.clone().zu_farbe().groesse(10, 10)); a.px.iter().zip(&b.px).all(|(x, y)| x.abs_diff(*y) < 14) } }
    fn pdfimages(d: &[u8]) -> Vec<Bild> { let z = Zwischen::neu("test").unwrap(); let p = z.pfad().join("a.pdf"); std::fs::write(&p, d).unwrap(); assert!(Command::new("pdfimages").arg("-png").arg(&p).arg(z.pfad().join("o")).status().unwrap().success()); (0..).map_while(|n| Bild::datei(&z.pfad().join(format!("o-{n:03}.png"))).ok()).collect() }
    #[test] fn bilder_punktgenau() {
        for jbig in [true, false] {
            let mut s = Schreiber::neu(Norm::Normal); for i in bilder() { s.seite(blatt(kodieren(i, 75, true, jbig).unwrap())).unwrap() } let d = s.fertig(&Angaben::default(), &Schutz::default()).unwrap(); let q = lesen::laden(&d, None).unwrap(); assert_eq!(q.get_pages().len(), 3);
            for (n, i) in bilder().into_iter().enumerate() {
                if da("pdftoppm") { assert!(aehnlich(&zeichne(&d, n + 1, 150), &i), "Seite {n}, jbig2 {jbig}"); assert_eq!(pdfimages(&d)[n].clone().zu_farbe().px, i.clone().zu_farbe().px) }
                match lesen::seite(&q, n).unwrap().seite { lesen::Seite::Bild { quelle: lesen::Quelle::Bild(b), dpi, .. } => { assert_eq!(b.px, i.px); assert_eq!(dpi, (150., 150.)) } lesen::Seite::Pdf(p) if n == 2 && jbig => { let z = Zwischen::neu("test").unwrap(); let f = z.pfad().join("s.pdf"); std::fs::write(&f, p).unwrap(); let b = lesen::zeichnen(&f).unwrap(); assert_eq!((b.b, b.h, b.inhalt()), (620, 877, Art::Sw)); assert_eq!(b.zu_sw(0).px, i.px) } _ => panic!("Seite {n}") }
            }
        }
    }
    #[test] fn jbig2_wirres_muster() {
        let mut i = Bild::neu(333, 211, 1); let mut z = 1u32; for p in &mut i.px { z = z.wrapping_mul(1103515245).wrapping_add(12345); *p = if (z >> 16) % 3 == 0 { 0 } else { 255 } } i.dpi = (72., 72.); let mut s = Schreiber::neu(Norm::Normal); s.seite(blatt(kodieren(i.clone(), 75, false, true).unwrap())).unwrap(); let d = s.fertig(&Angaben::default(), &Schutz::default()).unwrap(); if da("pdftoppm") { assert_eq!(pdfimages(&d)[0].clone().zu_grau().px, i.px) }
        let gross = seite(2480, 3508).zu_sw(0); let k = kodieren(gross.clone(), 75, false, true).unwrap(); assert!(k.daten.len() < idat(&gross.png().unwrap()).len());
    }
    #[test] fn jpeg_bleibt_unberuehrt() {
        let j = bilder()[0].jpeg(80).unwrap(); assert_eq!(jpeg_kopf(&j), Some((620, 877, 3, true))); let mut s = Schreiber::neu(Norm::Normal); s.seite(Blatt { inhalt: Inhalt::Bild(jpeg_direkt(j.clone()).ok().unwrap()), masse: Some((210. / 25.4 * 0.5, 297. / 25.4 * 0.5)), text: None }).unwrap(); let d = s.fertig(&Angaben::default(), &Schutz::default()).unwrap(); let q = lesen::laden(&d, None).unwrap();
        let lesen::Seite::Bild { quelle: lesen::Quelle::Jpeg(z), .. } = lesen::seite(&q, 0).unwrap().seite else { panic!() }; assert_eq!(z, j); let (_, _, b, h, _) = lesen::kasten(&q, q.page_iter().next().unwrap()); assert!((b - 297.638).abs() < 0.01 && (h - 420.945).abs() < 0.01, "{b} {h}");
    }
    #[test] fn angaben_text_und_schutz() {
        let mut s = Schreiber::neu(Norm::Normal); s.seite(Blatt { inhalt: Inhalt::Bild(kodieren(bilder()[1].clone(), 75, false, true).unwrap()), masse: None, text: Some(Arc::new(crate::ocr::hocr(crate::ocr::tests::HOCR).unwrap())) }).unwrap();
        let a = Angaben { titel: "Prüfung & <Zürich>".into(), autor: "Ich".into(), thema: "T".into(), stichworte: "a b".into() }; let geheim = Schutz { an: true, oeffnen: "Übung".into(), besitzer: "chef".into(), drucken: false, ..Default::default() }; let d = s.fertig(&a, &geheim).unwrap();
        assert_eq!(lesen::laden(&d, None).err(), Some(lesen::Fehler::Passwort)); assert_eq!(lesen::laden(&d, Some("falsch")).err(), Some(lesen::Fehler::Passwort)); assert!(lesen::laden(&d, Some("Übung")).is_ok()); assert!(lesen::laden(&d, Some("chef")).is_ok()); assert!(!format!("{geheim:?}").contains("chef"));
        if !da("pdfinfo") { return } assert!(info(&d, &[]).contains("Incorrect password")); let i = info(&d, &["-opw", "chef"]); for t in ["Prüfung & <Zürich>", "Ich", "print:no", "copy:yes", "AES-256", "PDF version:     2.0"] { assert!(i.contains(t), "{t}: {i}") }
        let z = Zwischen::neu("test").unwrap(); let p = z.pfad().join("a.pdf"); std::fs::write(&p, &d).unwrap(); let t = Command::new("pdftotext").args(["-opw", "chef"]).arg(&p).arg("-").output().unwrap(); let t = String::from_utf8_lossy(&t.stdout); assert!(t.contains("Grüezi Schweiz"), "{t}"); assert!(t.contains('א'), "{t}");
    }
    #[test] fn nie_still_unverschluesselt() { let f = |s: &Schutz| { let mut p = Schreiber::neu(Norm::Normal); p.seite(blatt(kodieren(bilder()[2].clone(), 75, false, true).unwrap())).unwrap(); p.fertig(&Angaben::default(), s) }; let an = Schutz { an: true, ..Default::default() }; assert!(f(&an).is_err()); assert!(f(&Schutz { besitzer: "chef".into(), ..an }).is_ok()); assert!(f(&Schutz::default()).is_ok()) }
    #[test] fn pdf_a() {
        for n in Norm::ALLE { let mut s = Schreiber::neu(n); for i in bilder() { s.seite(Blatt { inhalt: Inhalt::Bild(kodieren(i, 75, false, true).unwrap()), masse: None, text: Some(Arc::new(crate::ocr::hocr(crate::ocr::tests::HOCR).unwrap())) }).unwrap() } let d = s.fertig(&Angaben { titel: "Ä".into(), ..Default::default() }, &Schutz::default()).unwrap(); if da("pdfinfo") { let i = info(&d, &[]); assert!(!i.contains("Error"), "{i}"); assert!(i.contains(if n as u8 >= 2 { "PDF version:     1.7" } else { "PDF version:     1.4" }), "{i}"); let m = info(&d, &["-meta"]); if n != Norm::Normal { let (t, k) = n.name()[6..].split_at(1); assert!(m.contains(&format!("pdfaid:part=\"{t}\"")) && m.contains(&format!("pdfaid:conformance=\"{}\"", k.to_uppercase())), "{m}") } } let q = lesen::laden(&d, None).unwrap(); assert_eq!(q.catalog().unwrap().has(b"OutputIntents"), n != Norm::Normal); }
        let p = srgb(); assert_eq!(u32::from_be_bytes(p[..4].try_into().unwrap()) as usize, p.len());
    }
    #[test] fn seiten_aus_pdf_bleiben_pdf() {
        // Eine gezeichnete Seite, gedreht, mit geerbten Angaben
        let mut d = Document::with_version("1.5"); let baum = d.new_object_id(); let f = d.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" }); let c = d.add_object(Stream::new(Dictionary::new(), b"BT /F 40 Tf 50 100 Td (Hallo) Tj ET 1 0 0 rg 0 0 40 40 re f".to_vec())); let s = d.add_object(dictionary! { "Type" => "Page", "Parent" => baum, "Contents" => c }); let s2 = d.add_object(dictionary! { "Type" => "Page", "Parent" => baum, "Contents" => c, "Rotate" => 0 });
        d.set_object(baum, dictionary! { "Type" => "Pages", "Kids" => vec![s.into(), s2.into()], "Count" => 2, "MediaBox" => vec![0.into(), 0.into(), 300.into(), 200.into()], "Rotate" => 90, "Resources" => dictionary! { "Font" => dictionary! { "F" => f } } }); let k = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => baum }); d.trailer.set("Root", k); let mut v = vec![]; d.save_to(&mut v).unwrap();
        let q = lesen::laden(&v, None).unwrap(); let e = lesen::seite(&q, 0).unwrap(); assert!((e.zoll.0 - 200. / 72.).abs() < 1e-6); let lesen::Seite::Pdf(p) = e.seite else { panic!() }; assert!(p.len() < v.len()); if !da("pdftoppm") { return }
        assert_eq!(zeichne(&p, 1, 72).px, zeichne(&v, 1, 72).px); let mut s = Schreiber::neu(Norm::Normal); let t = Arc::new(Text { b: 200, h: 300, zeilen: vec![crate::ocr::Zeile { x: 10, y: 10, b: 100, h: 20, grund: 28, gross: 10., sprache: "deu".into(), woerter: vec![crate::ocr::Wort { x: 10, y: 10, b: 100, h: 20, grund: 28, text: "Zusatz".into(), rtl: false }] }] });
        s.seite(Blatt { inhalt: Inhalt::Pdf(p.clone()), masse: None, text: Some(t) }).unwrap(); s.seite(blatt(kodieren(bilder()[0].clone(), 75, true, true).unwrap())).unwrap(); s.seite(Blatt { inhalt: Inhalt::Pdf(p.clone()), masse: None, text: None }).unwrap(); let z = s.fertig(&Angaben::default(), &Schutz::default()).unwrap(); for n in [1, 3] { assert_eq!(zeichne(&z, n, 72).px, zeichne(&v, 1, 72).px) } assert!(aehnlich(&zeichne(&z, 2, 150), &bilder()[0]));
        let o = Zwischen::neu("test").unwrap(); let f = o.pfad().join("e.pdf"); std::fs::write(&f, &p).unwrap(); let b = lesen::zeichnen(&f).unwrap(); assert_eq!((b.b, b.h, b.dpi), (834, 1250, (300., 300.))); assert!(lesen::hat_text(&f)); std::fs::write(&f, &z).unwrap(); let t = Command::new("pdftotext").args(["-bbox"]).arg(&f).arg("-").output().unwrap(); let t = String::from_utf8_lossy(&t.stdout).into_owned(); let w = t.lines().find(|l| l.contains("Zusatz")).unwrap(); let x: f64 = w.split("xMin=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap(); assert!((x - 10.).abs() < 1., "{w}");
    }
    #[test] fn kein_pdf() { assert!(lesen::laden(b"%PDF-1.4 kaputt", None).is_err()); assert!(lesen::ist_pdf(b"\xef\xbb\xbf%PDF-1.7")); assert!(!lesen::ist_pdf(b"PNG")) }
}
