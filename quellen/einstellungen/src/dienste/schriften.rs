// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Schriftart und Grösse je Bereich, dazu die Symbole in „Dateien“. Massgebend ist immer `desktop.toml`: Aus Textgrösse und Bereichen
//! werden alle Werte für KDE- und GTK-Programme zusammen neu gerechnet, darum kann keine Einstellung die andere überschreiben.
use super::*;
use kern::einstellungen::Einstellungen;
use std::sync::OnceLock;

static ALLE: OnceLock<Vec<Schriftart>> = OnceLock::new();
/// Installierte Schriften nach Namen, ohne reine Zeichen- und Symbolschriften. Liest beim ersten Mal jede Datei kurz an, darum nur neben der Oberfläche aufrufen
pub fn alle() -> &'static [Schriftart] {
    ALLE.get_or_init(|| {
        // Dieselbe Liste, aus der iced zeichnet; kopiert, damit das Fenster nicht warten muss
        let zeichner = || iced::advanced::graphics::text::font_system().write().unwrap_or_else(|e| e.into_inner());
        let mut db = zeichner().raw().db().clone(); let v = sammeln(&mut db); let neu = staerken(&db, &v); let mut z = zeichner(); let db = z.raw().db_mut(); for f in neu { db.push_face_info(f); } v
    })
}
fn sammeln(db: &mut fontdb::Database) -> Vec<Schriftart> {
    let mut v: HashMap<String, (fontdb::ID, u16)> = HashMap::new();
    for g in db.faces().filter(|g| g.style == fontdb::Style::Normal) { let Some((n, _)) = g.families.first() else { continue }; if n.starts_with('.') || n.contains([',', '"', '\'', '\n']) { continue }
        // Von jeder Familie die gewöhnlichste Stärke
        let ab = g.weight.0.abs_diff(400); let x = v.entry(n.clone()).or_insert((g.id, ab)); if ab < x.1 { *x = (g.id, ab) } }
    let mut v: Vec<Schriftart> = v.into_iter().filter_map(|(name, x)| { let fest = db.with_face_data(x.0, pruefen)??; Some(Schriftart { name, fest }) }).collect(); v.sort_by_cached_key(|s| kern::suche::schlicht(&s.name)); v
}
/// Der Zeichner nimmt eine Schrift nur, wenn es sie in genau der verlangten Stärke gibt, sonst eine ganz andere. Viele haben nur 400 und 700,
/// veränderliche melden nur ihre Grundstärke. Darum bekommt jede Familie die fehlenden Stärken als Verweis auf die nächstliegende Datei
fn staerken(db: &fontdb::Database, v: &[Schriftart]) -> Vec<fontdb::FaceInfo> {
    let namen: std::collections::HashSet<&str> = v.iter().map(|s| s.name.as_str()).collect(); let mut da: HashMap<&str, Vec<&fontdb::FaceInfo>> = HashMap::new();
    for g in db.faces().filter(|g| g.style == fontdb::Style::Normal && g.stretch == fontdb::Stretch::Normal) { if let Some((n, _)) = g.families.first() && namen.contains(n.as_str()) { da.entry(n).or_default().push(g) } }
    da.values().flat_map(|g| [400u16, 500, 600, 700].into_iter().filter(|w| !g.iter().any(|x| x.weight.0 == *w)).filter_map(|w| g.iter().min_by_key(|x| x.weight.0.abs_diff(w)).map(|x| fontdb::FaceInfo { weight: fontdb::Weight(w), ..(*x).clone() }))).collect()
}
/// `None`: keine Schrift für unsere Sprachen. Sonst, ob jedes Zeichen gleich breit ist; das Kennzeichen in der Datei fehlt zum Beispiel bei Monaspace.
/// Bilderschriften wie D050000L geben sich als gewöhnliche aus; ein Akzent macht den Buchstaben dort aber nicht höher
fn pruefen(d: &[u8], i: u32) -> Option<bool> { let f = ttf_parser::Face::parse(d, i).ok()?; let hoch = |c| f.glyph_index(c).and_then(|g| f.glyph_bounding_box(g)).map(|r| r.y_max); let echt = [('e', 'é'), ('a', 'ä'), ('O', 'Ö')].iter().all(|(o, m)| hoch(*o).is_some() && hoch(*m) > hoch(*o));
    // Panose-Familie 5: Bilder und Zeichen, zum Beispiel Standard Symbols PS
    let bilder = f.raw_face().table(ttf_parser::Tag::from_bytes(b"OS/2")).and_then(|o| o.get(32)) == Some(&5);
    (echt && !bilder && "AZaz09äéß".chars().all(|c| f.glyph_index(c).is_some())).then(|| { let mut w = "iMW0.l".chars().map(|c| f.glyph_index(c).and_then(|g| f.glyph_hor_advance(g))); let a = w.next().flatten(); a.is_some() && w.all(|x| x == a) }) }
pub fn finden(name: &str) -> Option<&'static Schriftart> { alle().iter().find(|s| s.name == name) }

const GRUND: f64 = 10.0; const KLEINSTE: f64 = 8.0;
/// Auf halbe Punkte gerundet
fn punkte(grund: f64, faktor: f64) -> f64 { (grund * faktor * 2.0).round() / 2.0 }
/// Name, wie ihn Qt und GTK bekommen: gewählt, wenn es ihn noch gibt, sonst der Standard
fn art<'a>(o: Schriftort, s: &'a Schrift, da: &impl Fn(&str) -> bool) -> &'a str { if s.art.is_empty() || !da(&s.art) { match o { Schriftort::Code => "Monaspace Neon Var", _ => o.standard() } } else { &s.art } }
/// kdeglobals: Punkte = Grundgrösse × Textgrösse × Grösse des Bereichs
fn kde_werte(e: &Einstellungen, da: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str, String)> {
    use Schriftort::*; [("General", "font", Programme, GRUND), ("General", "menuFont", Programme, GRUND), ("General", "toolBarFont", Programme, GRUND), ("General", "smallestReadableFont", Programme, KLEINSTE), ("General", "fixed", Code, GRUND), ("WM", "activeFont", Titel, GRUND)].into_iter().map(|(g, k, o, p)| {
        let s = o.aus(&e.schriften); (g, k, format!("{},{},-1,5,{},0,0,0,0,0,0,0,0,0,0,1", art(o, s, &da), punkte(p, (e.text() * s.faktor()) as f64), if o == Titel { 500 } else { 400 })) }).collect()
}
/// So hoch ist eine Zeile der Titelschrift in Punkten des Bildschirms, wie Qt sie misst (Ober- und Unterlänge, je aufgerundet). Danach richtet sich, wie niedrig ein Fenstertitel werden darf
pub fn titelzeile(e: &Einstellungen) -> f32 {
    let s = Schriftort::Titel.aus(&e.schriften); let name = if finden(&s.art).is_some() { s.art.as_str() } else { Schriftort::Titel.standard() }; let px = (punkte(GRUND, (e.text() * s.faktor()) as f64) * 96.0 / 72.0) as f32;
    let db = iced::advanced::graphics::text::font_system().write().unwrap_or_else(|e| e.into_inner()).raw().db().clone(); let id = db.query(&fontdb::Query { families: &[fontdb::Family::Name(name)], weight: fontdb::Weight(500), ..Default::default() });
    let mass = id.and_then(|id| db.with_face_data(id, |d, i| ttf_parser::Face::parse(d, i).ok().map(|f| { let k = px / f.units_per_em() as f32; (f.ascender() as f32 * k).ceil() + (-(f.descender() as f32) * k).ceil() }))).flatten(); mass.unwrap_or((px * 1.25).ceil())
}
/// GTK: ohne die Textgrösse, denn die steht schon als `text-scaling-factor` in GSettings und zählte sonst doppelt
fn gtk_werte(e: &Einstellungen, da: impl Fn(&str) -> bool) -> [String; 2] { [Schriftort::Programme, Schriftort::Code].map(|o| { let s = o.aus(&e.schriften); format!("{} {}", art(o, s, &da), punkte(GRUND, s.faktor() as f64)) }) }
const GTK: [&str; 2] = ["Figtree 10", "Monaspace Neon Var 10"];
/// Schreibt alle Schriften für Programme neu und meldet es den laufenden
pub async fn anwenden() -> Result<(), Fehler> {
    let (e, gtk, w) = tokio::task::spawn_blocking(|| { let e = Einstellungen::laden(); let da = |n: &str| finden(n).is_some(); let (g, w) = (gtk_werte(&e, da), kde_werte(&e, da)); (e, g, w) }).await?;
    kde("kdeglobals", &w.iter().map(|(g, k, v)| (*g, *k, v.as_str())).collect::<Vec<_>>()).await?;
    for v in ["gtk-3.0", "gtk-4.0"] { let d = kern::konfig_ordner().join(v).join("settings.ini"); let a = kern::lesen_oder_leer(&d)?; if kern::ini::lesen(&a, "Settings", "gtk-font-name").unwrap_or(GTK[0]) != gtk[0] { kern::sicher_schreiben(&d, &kern::ini::setzen(&a, "Settings", "gtk-font-name", &gtk[0]))? } }
    let faktor = e.text().to_string(); for (k, w, standard) in [("text-scaling-factor", faktor.as_str(), "1"), ("font-name", &gtk[0], GTK[0]), ("monospace-font-name", &gtk[1], GTK[1])] {
        let g = "org.gnome.desktop.interface"; if let Err(e) = if w == standard { laufen(&["gsettings", "reset", g, k]).await } else { laufen(&["gsettings", "set", g, k, w]).await } { eprintln!("{k} für GTK: {e}") } }
    if let Some(f) = w.iter().find(|w| w.1 == "fixed") { konsole(&f.2)? }
    // 1 = Schrift geändert. Plasma 6 und KWin hören nur noch auf „refreshFonts“; ohne das bliebe die alte Titelschrift bis zur nächsten Anmeldung stehen
    let c = sitzung().await?; c.emit_signal(None::<&str>, "/KGlobalSettings", "org.kde.KGlobalSettings", "notifyChange", &(1i32, 0i32)).await?;
    c.emit_signal(None::<&str>, "/KDEPlatformTheme", "org.kde.KDEPlatformTheme", "refreshFonts", &()).await?; kwin_neu().await
}
/// Das Terminal nimmt von sich aus die Festbreitenschrift des Systems. Nur wenn im Standardprofil eine eigene steht, ziehen wir sie nach
fn konsole(font: &str) -> Result<(), Fehler> {
    let Some(n) = kde_lesen("konsolerc", "Desktop Entry", "DefaultProfile").filter(|n| !n.is_empty() && !n.contains('/')) else { return Ok(()) };
    let d = kern::heim_ordner().join(".local/share/konsole").join(n); let Ok(alt) = std::fs::read_to_string(&d) else { return Ok(()) }; if let Some(neu) = profil(&alt, font) { kern::sicher_schreiben(&d, &neu)? } Ok(())
}
fn profil(alt: &str, font: &str) -> Option<String> { let jetzt = kern::ini::lesen(alt, "Appearance", "Font")?; (jetzt != font).then(|| kern::ini::setzen(alt, "Appearance", "Font", font)) }

/// Dolphin, je Ansicht (Symbol, Vorschaubild): Stufen, die auch sein eigener Regler kennt. „Mittel“ ist seine Vorgabe
const DATEIEN: [(&str, [(u32, u32); 3]); 3] = [("IconsMode", [(22, 48), (32, 64), (48, 96)]), ("CompactMode", [(16, 32), (16, 48), (32, 64)]), ("DetailsMode", [(16, 32), (16, 48), (32, 64)])];
const STUFEN: [Symbolgroesse; 3] = [Symbolgroesse::Klein, Symbolgroesse::Mittel, Symbolgroesse::Gross];
/// `None`: In Dolphin selbst anders eingestellt
pub fn dateien() -> Option<Symbolgroesse> { stufe(|g, k| kde_lesen("dolphinrc", g, k)) }
fn stufe(wert: impl Fn(&str, &str) -> Option<String>) -> Option<Symbolgroesse> {
    let z = |g: &str, k: &str, sonst: u32| wert(g, k).and_then(|w| w.parse().ok()).unwrap_or(sonst); (0..3).find(|i| DATEIEN.iter().all(|(g, s)| (z(g, "IconSize", s[1].0), z(g, "PreviewSize", s[1].1)) == s[*i])).map(|i| STUFEN[i])
}
/// Ein offenes Dolphin behält seine Grösse; beim nächsten Öffnen gilt die neue
pub async fn dateien_setzen(g: Symbolgroesse) -> Result<(), Fehler> {
    let i = STUFEN.iter().position(|s| *s == g).unwrap_or(1); let w: Vec<(&str, &str, String)> = DATEIEN.iter().flat_map(|(o, s)| [(*o, "IconSize", s[i].0.to_string()), (*o, "PreviewSize", s[i].1.to_string())]).collect(); kde("dolphinrc", &w.iter().map(|(g, k, w)| (*g, *k, w.as_str())).collect::<Vec<_>>()).await
}
#[cfg(test)]
mod tests { use super::*;
    fn e(t: &str) -> Einstellungen { toml::from_str(t).unwrap() }
    /// Textgrösse und Bereich zählen zusammen, egal in welcher Reihenfolge sie geändert werden; GTK bekommt die Textgrösse nur einmal
    #[test] fn groessen_zaehlen_zusammen() {
        let x = e("textgroesse = 150\n[schriften.programme]\nart = \"Noto Sans\"\ngroesse = 120\n[schriften.titel]\ngroesse = 80\n[schriften.code]\nart = \"Fehlt Mono\"\n"); let da = |n: &str| n == "Noto Sans"; let w = kde_werte(&x, da); let z = |k: &str| w.iter().find(|w| w.1 == k).unwrap().2.clone();
        assert_eq!(z("font"), "Noto Sans,18,-1,5,400,0,0,0,0,0,0,0,0,0,0,1"); assert!(z("menuFont") == z("font") && z("toolBarFont") == z("font")); assert!(z("smallestReadableFont").starts_with("Noto Sans,14.5,")); assert_eq!(z("activeFont"), "Figtree,12,-1,5,500,0,0,0,0,0,0,0,0,0,0,1"); assert!(z("fixed").starts_with("Monaspace Neon Var,15,"), "fehlende Schrift: Standard");
        assert_eq!(gtk_werte(&x, da), ["Noto Sans 12", "Monaspace Neon Var 10"]); assert_eq!(gtk_werte(&e("textgroesse = 200"), da), GTK);
    }
    /// Ab Werk genau die Werte, die das System in /etc/xdg/kdeglobals mitbringt
    #[test] fn ab_werk_wie_das_system() { let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../schale/daten/wurzel/etc/xdg/kdeglobals")).unwrap(); for (g, k, w) in kde_werte(&e(""), |_| true) { assert_eq!(kern::ini::lesen(&t, g, k), Some(w.as_str()), "{k}") } }
    #[test] fn terminalprofil() { let t = "[Appearance]\nColorScheme=Breeze\nFont=Hack,10,-1,5,50\n[General]\nName=Meins\n"; let n = profil(t, "Monaspace Neon Var,11").unwrap(); assert!(n.contains("Font=Monaspace Neon Var,11\n") && n.contains("Name=Meins") && n.contains("ColorScheme=Breeze")); assert!(profil(&n, "Monaspace Neon Var,11").is_none() && profil("[General]\nName=Ohne\n", "x").is_none()); }
    #[test] fn dolphin_stufen() {
        assert_eq!(stufe(|_, _| None), Some(Symbolgroesse::Mittel)); for (i, g) in STUFEN.into_iter().enumerate() { let w = |o: &str, k: &str| DATEIEN.iter().find(|d| d.0 == o).map(|d| if k == "IconSize" { d.1[i].0 } else { d.1[i].1 }.to_string()); assert_eq!(stufe(w), Some(g)) } assert_eq!(stufe(|g, k| (g == "IconsMode" && k == "PreviewSize").then(|| "128".into())), None);
        // Dolphin rundet auf seine Zoomstufen: 16, 22, 32, 48, 64, dann alle 16
        for (_, s) in DATEIEN { for (a, b) in s { for x in [a, b] { assert!([16, 22, 32, 48, 64].contains(&x) || x > 64 && x % 16 == 0) } } }
    }
    #[test] fn schriften_aus_dateien() {
        let mut db = fontdb::Database::new(); db.load_fonts_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../schrift")); let v = sammeln(&mut db); assert_eq!(v.iter().map(|s| (s.name.as_str(), s.fest)).collect::<Vec<_>>(), [("Figtree", false), ("Monaspace Neon Var", true)]);
        let neu = staerken(&db, &v); let mut w: Vec<u16> = neu.iter().inspect(|f| assert_eq!(f.families[0].0, "Monaspace Neon Var")).map(|f| f.weight.0).collect(); w.sort(); assert_eq!(w, [400, 500, 600, 700], "Figtree hat alle, Monaspace meldet nur 200");
    } }
