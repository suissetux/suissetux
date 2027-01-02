// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hell/Dunkel, Hintergrund, Nachtlicht und Animationen gehören dem Desktop: gleiche Datei, gleicher Weg wie die Schnelleinstellungen
use super::*;
use kern::einstellungen::Einstellungen;
/// Grundgrösse der Schrift in Punkt, als es die früheren Stufen gab
const GRUND: f64 = 11.0;
/// Startmenü: Punkte für klein, mittel, gross
pub const MENUE: [(Symbolgroesse, u32); 3] = [(Symbolgroesse::Klein, 36), (Symbolgroesse::Mittel, 48), (Symbolgroesse::Gross, 64)];

/// Nur die genannten Felder ändern: Der Desktop und andere Programme schreiben in dieselbe Datei, und was wir nicht kennen, bleibt stehen. `a.b.c` meint das Feld `c` der Gruppe `b` in `a`
pub fn mit_feldern(text: &str, felder: &[(&str, toml::Value)]) -> Option<String> {
    let mut t: toml::Table = toml::from_str(text).ok()?;
    for (k, w) in felder { let mut hier = &mut t; let mut teile = k.split('.').peekable(); while let Some(k) = teile.next() { if teile.peek().is_none() { hier.insert(k.into(), w.clone()); break } hier = hier.entry(k).or_insert_with(|| toml::Table::new().into()).as_table_mut()?; } }
    toml::to_string_pretty(&t).ok()
}
/// Der Desktop liest die Datei nach jeder Änderung selbst neu
fn schreiben(felder: &[(&str, toml::Value)]) -> Result<(), Fehler> {
    // Legt eine beschädigte Datei zur Seite, statt sie zu überschreiben
    let d = Einstellungen::datei(); let _sperre = kern::einstellungen::sperren(&d); Einstellungen::laden(); let alt = kern::lesen_oder_leer(&d)?; let neu = mit_feldern(&alt, felder).ok_or("desktop.toml")?; if neu != alt { kern::sicher_schreiben(&d, &neu)? } Ok(())
}
async fn farben() -> Result<(), Fehler> { laufen(&["suissetux-schale", "--thema"]).await?; melden_farben().await }
pub async fn dunkel(an: bool) -> Result<(), Fehler> { schreiben(&[("thema", if an { "dunkel" } else { "hell" }.into())])?; farben().await }
/// Farben, Fensterrahmen und, wenn gewünscht, das Hintergrundbild. Fehlen die Bilder, bleibt das bisherige
pub async fn design(id: &str) -> Result<(), Fehler> { let mut v: Vec<(&str, toml::Value)> = vec![("design", id.into())]; let e = Einstellungen::laden(); if e.design_bild { v.extend(designbild(&e, id)) } schreiben(&v)?; farben().await }
fn designbild(e: &Einstellungen, id: &str) -> Vec<(&'static str, toml::Value)> { kern::hintergrund::beim_wechsel(&e.hintergrund, &e.hintergrund_dunkel, id).map(|[h, d]| vec![("hintergrund", h.into()), ("hintergrund_dunkel", d.into())]).unwrap_or_default() }
/// Eingeschaltet kommt gleich das Bild zum Design; ausgeschaltet bleibt das Bild, wie es ist
pub fn design_bild(an: bool) -> Result<(), Fehler> { let mut v = vec![("design_bild", an.into())]; if an { let e = Einstellungen::laden(); v.extend(designbild(&e, &e.design)) } schreiben(&v) }
pub async fn symbolsatz(s: ::symbole::Satz) -> Result<(), Fehler> { schreiben(&[("symbolsatz", s.id().into())])?; farben().await }
pub async fn ordnerfarbe(f: Option<::symbole::Farbe>) -> Result<(), Fehler> { schreiben(&[("ordnerfarbe", f.map_or(::symbole::PASSEND, |f| f.id()).into())])?; farben().await }
pub async fn nachtlicht(an: bool) -> Result<(), Fehler> { schreiben(&[("nachtlicht", an.into())])?; farben().await }
/// Bild für hell und dunkel, `dunkel` leer = dasselbe; beide leer = die gezeichneten Berge
pub fn hintergrund(hell: &str, dunkel: &str) -> Result<(), Fehler> { schreiben(&[("hintergrund", hell.into()), ("hintergrund_dunkel", dunkel.into())]) }
pub fn klaenge(k: &kern::einstellungen::Klaenge) -> Result<(), Fehler> { schreiben(&[("klaenge.an", k.an.into()), ("klaenge.anmelden", k.anmelden.into()), ("klaenge.geraete", k.geraete.into()), ("klaenge.mitteilungen", k.mitteilungen.into()), ("klaenge.laut", (k.laut as i64).into())]) }
/// Leiste und Startmenü gehören zusammen: Wer die Symbole umstellt, stellt das Startmenü gleich mit um; danach geht es auch einzeln
fn lage(l: Lage) -> toml::Value { match l { Lage::Links => "links", Lage::Mitte => "mitte", Lage::Rechts => "rechts" }.into() }
pub fn leistenlage(l: Lage) -> Result<(), Fehler> { schreiben(&[("leiste_lage", lage(l)), ("menue.lage", lage(l))]) }
pub fn schweben(an: bool) -> Result<(), Fehler> { schreiben(&[("leiste_schwebend", an.into())]) }
/// Für `suieinstellungen --setzen <was>`
pub fn setzen(was: &str) -> Result<(), Fehler> {
    match was {
        "dunkel" | "hell" => tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(dunkel(was == "dunkel")),
        "leiste-links" => leistenlage(Lage::Links), "leiste-mitte" => leistenlage(Lage::Mitte), "leiste-schwebend" => schweben(true), "leiste-am-rand" => schweben(false),
        _ => Err(format!("„{was}“ gibt es nicht").into()),
    }
}
pub fn menuelage(l: Lage) -> Result<(), Fehler> { schreiben(&[("menue.lage", lage(l))]) }
/// 0 = passend zu den Symbolen
pub fn leistenhoehe(n: u32) -> Result<(), Fehler> { let (u, o) = Einstellungen::LEISTE_HOEHE; schreiben(&[("leiste_hoehe", (if n == 0 { 0 } else { n.clamp(u, o) } as i64).into())]) }
pub async fn titelleiste(an: bool) -> Result<(), Fehler> { schreiben(&[("titelleiste_schwarz", an.into())])?; farben().await }
/// 0 = Standard
pub async fn titelhoehe(n: u32) -> Result<(), Fehler> { let (u, o) = Einstellungen::TITEL_HOEHE; schreiben(&[("titel_hoehe", (if n == 0 { 0 } else { n.clamp(u, o) } as i64).into())])?; farben().await }
pub async fn glas(an: bool) -> Result<(), Fehler> { schreiben(&[("glas", an.into())])?; farben().await }
/// Kann KWin auf diesem Rechner weichzeichnen? Ohne Antwort nehmen wir es an; der Desktop bleibt deckend, bis es wirklich geht
async fn weich() -> bool {
    let Ok(c) = sitzung().await else { return true }; let a = tokio::time::timeout(Duration::from_secs(2), c.call_method(Some("org.kde.KWin"), "/Effects", Some("org.kde.kwin.Effects"), "isEffectSupported", &("blur",))).await; !matches!(&a, Ok(Ok(m)) if m.body().deserialize::<bool>().is_ok_and(|ja| !ja))
}
pub fn uebersicht(an: bool) -> Result<(), Fehler> { schreiben(&[("terminal_uebersicht", an.into())]) }
pub fn erinnern(an: bool) -> Result<(), Fehler> { schreiben(&[("update_erinnerung", an.into())]) }
pub fn drucker_anbieten(an: bool) -> Result<(), Fehler> { schreiben(&[("drucker_anbieten", an.into())]) }
pub fn toner_erinnern(an: bool) -> Result<(), Fehler> { schreiben(&[("toner_erinnerung", an.into())]) }
/// So klingt es: über den gewählten Ausgang, mit der eingestellten Lautstärke
pub async fn klangprobe(k: kern::klaenge::Klang, ausgang: &str) -> Result<(), Fehler> {
    let laut = Einstellungen::laden().klaenge.laut.max(5); let b = kern::klaenge::befehl(k, laut, ausgang).ok_or("Klang fehlt")?;
    tokio::time::timeout(std::time::Duration::from_secs(8), laufen(&b.iter().map(String::as_str).collect::<Vec<_>>())).await??; Ok(())
}
async fn melden_farben() -> Result<(), Fehler> {
    let c = sitzung().await?;
    // Gleiche Reihenfolge wie in der Desktop-Oberfläche: Erst mit Symbole (4) kennt ein Programm den neuen Namen des Symbolthemas, mit „iconChanged“ lädt es neu, mit Farben (0) und Stil (2) zeichnet es sich neu
    let melden = async |a: i32| { let _ = c.emit_signal(None::<&str>, "/KGlobalSettings", "org.kde.KGlobalSettings", "notifyChange", &(a, 0i32)).await; };
    melden(4).await; let _ = c.emit_signal(None::<&str>, "/KIconLoader", "org.kde.KIconLoader", "iconChanged", &(0i32,)).await; for a in [0, 2] { melden(a).await }
    for (p, g, k) in [("/kdeglobals", "General", vec!["ColorScheme"]), ("/kdeglobals", "Icons", vec!["Theme"]), ("/kwinrc", "NightColor", vec!["Active", "Mode"]), ("/kwinrc", "Plugins", vec!["blurEnabled"])] { let m: HashMap<&str, Vec<Vec<u8>>> = HashMap::from([(g, k.iter().map(|k| k.as_bytes().to_vec()).collect())]); c.emit_signal(None::<&str>, p, "org.kde.kconfig.notify", "ConfigChanged", &(m,)).await?; }
    kwin_neu().await
}
pub async fn lesen() -> Aussehen {
    let e = Einstellungen::laden(); let bilder = tokio::task::spawn_blocking(|| hintergrund::sammeln(std::path::Path::new(hintergrund::ORDNER), kern::sprache::kuerzel())).await.unwrap_or_default();
    let designbilder = kern::designs::ALLE.iter().map(|d| kern::hintergrund::klein(std::path::Path::new(hintergrund::ORDNER), d.id)).collect();
    let titelzeile = { let e = e.clone(); tokio::task::spawn_blocking(move || schriften::titelzeile(&e)).await.unwrap_or(16.0) };
    Aussehen { dunkel: e.dunkel(), design: kern::designs::finden(&e.design).id.into(), design_bild: e.design_bild, designbilder, klaenge: e.klaenge.clone(), erinnern: e.update_erinnerung, tempo: e.tempo(), text: e.textgroesse.clamp(90, 200), leiste: e.leiste_symbole, desktop: e.desktop.groesse, menue: e.menue.symbol, info: e.infobereich_symbole, leistenhoehe: e.leiste_hoehe, schwebend: e.leiste_schwebend, leistenlage: e.leiste_lage, menuelage: e.menue.lage, titelleiste: e.titelleiste_schwarz, uebersicht: e.terminal_uebersicht, titelhoehe: e.titel_hoehe, titelzeile, glas: e.glas, symbolsatz: e.symbolsatz, ordnerfarbe: e.ordnerfarbe, weich: weich().await, dateien: schriften::dateien(), schriften: e.schriften, menue_schrift: e.menue.schrift, bild: e.hintergrund, bild_dunkel: e.hintergrund_dunkel, bilder,
        zeiger: { let n = kde_lesen("kcminputrc", "Mouse", "cursorTheme").unwrap_or(ZEIGER[0].into()); ZEIGER.iter().position(|z| *z == n).map(|i| i as u8) }, zeigergroesse: zeigerstufe(kde_lesen("kcminputrc", "Mouse", "cursorSize").as_deref()) }
}
/// Dunkel (Standard), weiss, blau, violett, orange: aus dem Paket suissetux-zeiger
pub const ZEIGER: [&str; 5] = ["suissetux-zeiger", "suissetux-zeiger-weiss", "suissetux-zeiger-blau", "suissetux-zeiger-violett", "suissetux-zeiger-orange"];
pub const ZEIGERGROESSEN: [u32; 3] = [24, 36, 48];
fn zeigerstufe(w: Option<&str>) -> u8 { let p: u32 = w.and_then(|w| w.parse().ok()).unwrap_or(24); (0..3).min_by_key(|i| ZEIGERGROESSEN[*i].abs_diff(p)).unwrap_or(0) as u8 }
/// KWin zeichnet den Zeiger für fast alle Programme; GTK liest zusätzlich seine eigene Datei
pub async fn zeiger(kde_feld: &str, gtk_feld: &str, w: String) -> Result<(), Fehler> {
    kde("kcminputrc", &[("Mouse", kde_feld, &w)]).await?;
    for v in ["gtk-3.0", "gtk-4.0"] { let d = kern::konfig_ordner().join(v).join("settings.ini"); let a = kern::lesen_oder_leer(&d)?; kern::sicher_schreiben(&d, &kern::ini::setzen(&a, "Settings", gtk_feld, &w))? }
    // 5 = Mauszeiger geändert
    sitzung().await?.emit_signal(None::<&str>, "/KGlobalSettings", "org.kde.KGlobalSettings", "notifyChange", &(5i32, 0i32)).await?; kwin_neu().await
}
/// Nur annehmen, was der Desktop auch zeichnen kann
pub async fn bild(p: &str, ziel: kern::hintergrund::Ziel) -> Result<(), Fehler> { let q = p.to_string(); tokio::task::spawn_blocking(move || hintergrund::vorschau(&q)).await?.ok_or("kein lesbares Bild")?; let e = Einstellungen::laden(); let [h, d] = kern::hintergrund::einsetzen(ziel, [&e.hintergrund, &e.hintergrund_dunkel], p, ""); hintergrund(&h, &d) }

/// Eine Einstellung für alles: Desktop und eigene Programme lesen `desktop.toml`, KDE-Programme und Fenstertitel ihre Schriften aus kdeglobals,
/// GTK, Firefox und Thunderbird den Textfaktor von GSettings (Flatpak-Apps über das Portal)
pub async fn textgroesse(p: u32) -> Result<(), Fehler> { schreiben(&[("textgroesse", (p.clamp(90, 200) as i64).into())])?; schriften::anwenden().await }
/// Die früheren Stufen der Schriftgrösse (10, 13, 15 Punkt) einmal als Textgrösse übernehmen; `None`, wenn nichts zu tun ist
fn frueher(desktop: &str, font: Option<&str>) -> Option<u32> {
    if toml::from_str::<toml::Table>(desktop).ok()?.contains_key("textgroesse") { return None } let p: f64 = font?.split(',').nth(1)?.parse().ok()?; let t = ((p / GRUND * 20.0).round() as u32 * 5).clamp(90, 200); (t != 100).then_some(t)
}
pub async fn uebernehmen() -> Result<(), Fehler> { let d = std::fs::read_to_string(Einstellungen::datei()).unwrap_or_default(); match frueher(&d, kde_lesen("kdeglobals", "General", "font").as_deref()) { Some(p) => textgroesse(p).await, None => Ok(()) } }
fn symbolfeld(o: Ort, g: Symbolgroesse) -> (&'static str, toml::Value) {
    let name = match g { Symbolgroesse::Klein => "klein", Symbolgroesse::Mittel => "mittel", Symbolgroesse::Gross => "gross" };
    match o { Ort::Leiste => ("leiste_symbole", name.into()), Ort::Info => ("infobereich_symbole", name.into()), Ort::Desktop | Ort::Dateien => ("desktop.groesse", name.into()), Ort::Menue => ("menue.symbol", (MENUE.iter().find(|m| m.0 == g).map_or(48, |m| m.1) as i64).into()) }
}
pub async fn symbole(o: Ort, g: Symbolgroesse) -> Result<(), Fehler> { if o == Ort::Dateien { schriften::dateien_setzen(g).await } else { schreiben(&[symbolfeld(o, g)]) } }
fn groessenfeld(o: Schriftort) -> String { if o == Schriftort::Menue { "menue.schrift".into() } else { format!("schriften.{}.groesse", o.feld()) } }
/// Taskleiste, Startmenü und Desktop lesen die Datei selbst; für Programme kommen deren eigene Dateien dazu
pub async fn schriftart(o: Schriftort, art: &str) -> Result<(), Fehler> { schreiben(&[(&format!("schriften.{}.art", o.feld()), art.into())])?; if o.programme() { schriften::anwenden().await? } Ok(()) }
pub async fn schriftgroesse(o: Schriftort, p: u32) -> Result<(), Fehler> { let (u, m) = o.grenzen(); schreiben(&[(&groessenfeld(o), (p.clamp(u, m) as i64).into())])?; if o.programme() { schriften::anwenden().await? } Ok(()) }
/// Nur, was auf der Seite „Schrift und Symbole“ steht; Textgrösse und alles andere bleibt
fn ab_werk() -> Vec<(String, toml::Value)> {
    let mut v: Vec<(String, toml::Value)> = Schriftort::ALLE.iter().flat_map(|o| [(format!("schriften.{}.art", o.feld()), "".into()), (groessenfeld(*o), 100i64.into())]).collect();
    v.extend([Ort::Leiste, Ort::Info, Ort::Menue, Ort::Desktop].map(|o| { let (k, w) = symbolfeld(o, Symbolgroesse::Mittel); (k.to_string(), w) })); v.extend([("leiste_hoehe".into(), 0i64.into()), ("leiste_schwebend".into(), false.into()), ("leiste_lage".into(), lage(Lage::Mitte)), ("menue.lage".into(), lage(Lage::Mitte))]); v
}
pub async fn schriften_ab_werk() -> Result<(), Fehler> { schreiben(&ab_werk().iter().map(|(k, w)| (k.as_str(), w.clone())).collect::<Vec<_>>())?; if schriften::dateien() != Some(Symbolgroesse::Mittel) { schriften::dateien_setzen(Symbolgroesse::Mittel).await? } schriften::anwenden().await }
/// Gleiches Tempo überall: KWin und KDE-Programme lesen den Faktor aus kdeglobals, Desktop und eigene Programme `desktop.toml`. Beim Ausschalten bleibt das letzte Tempo gemerkt
pub async fn tempo(t: Tempo) -> Result<(), Fehler> {
    let mut f = vec![("animationen", (t != Tempo::Aus).into())]; if t != Tempo::Aus { f.push(("tempo", t.name().into())) } schreiben(&f)?;
    kde("kdeglobals", &[("KDE", "AnimationDurationFactor", &t.faktor().to_string())]).await?; sitzung().await?.emit_signal(None::<&str>, "/KGlobalSettings", "org.kde.KGlobalSettings", "notifyChange", &(3i32, 0i32)).await?; kwin_neu().await
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn fremde_felder_bleiben() { let t = mit_feldern("thema = \"hell\"\nneu_von_morgen = 7\n[wetter]\nan = true\n", &[("thema", "dunkel".into())]).unwrap(); let e: Einstellungen = toml::from_str(&t).unwrap(); assert!(e.dunkel() && e.wetter.an && t.contains("neu_von_morgen = 7")); assert!(mit_feldern("kaputt = =", &[]).is_none()); }
    /// Die Schale liest genau diese Felder
    #[test] fn symbole_und_tempo_kommen_an() {
        let mut t = "[menue]\nspalten = 7\n".to_string(); for o in [Ort::Leiste, Ort::Desktop, Ort::Menue] { t = mit_feldern(&t, &[symbolfeld(o, Symbolgroesse::Gross)]).unwrap() } let e: Einstellungen = toml::from_str(&t).unwrap(); assert_eq!((e.leiste_symbole, e.desktop.groesse, e.menue.symbol, e.menue.spalten), (Symbolgroesse::Gross, Symbolgroesse::Gross, 64, 7));
        for w in Tempo::ALLE { let e: Einstellungen = toml::from_str(&mit_feldern("", &[("animationen", (w != Tempo::Aus).into()), ("tempo", w.name().into())]).unwrap()).unwrap(); assert_eq!(e.tempo(), w) } assert_eq!(Tempo::ALLE.map(|t| t.faktor().to_string()), ["0", "0.25", "0.5", "1", "1.5"]);
    }
    #[test] fn zeigerstufen() { assert_eq!([None, Some("24"), Some("32"), Some("48"), Some("96"), Some("x")].map(zeigerstufe), [0, 0, 1, 2, 2, 0]); }
    #[test] fn ab_werk_nur_diese_seite() {
        let t = "textgroesse = 150\nleiste = [\"vlc\"]\nleiste_hoehe = 90\nleiste_lage = \"links\"\ninfobereich_symbole = \"gross\"\n[schriften.leiste]\nart = \"X\"\ngroesse = 120\n[menue]\nschrift = 130\nspalten = 7\nsymbol = 64\n"; let w = ab_werk(); let e: Einstellungen = toml::from_str(&mit_feldern(t, &w.iter().map(|(k, w)| (k.as_str(), w.clone())).collect::<Vec<_>>()).unwrap()).unwrap();
        assert_eq!((&e.schriften, e.menue.schrift, e.menue.symbol, e.infobereich_symbole), (&Schriften::default(), 100, 48, Symbolgroesse::Mittel)); assert_eq!((e.leiste_hoehe, e.leiste_lage, e.menue.lage), (0, Lage::Mitte, Lage::Mitte)); assert_eq!((e.textgroesse, e.menue.spalten, e.leiste), (150, 7, vec!["vlc".to_string()]));
    }
    #[test] fn alte_schriftgroesse_uebernehmen() { assert_eq!([Some("Figtree,10,-1"), Some("Figtree,11,-1"), Some("Figtree,13,-1"), Some("Figtree,15,-1"), None].map(|f| frueher("thema = \"hell\"", f)), [Some(90), None, Some(120), Some(135), None]); assert_eq!(frueher("textgroesse = 100", Some("Figtree,15,-1")), None); } }
