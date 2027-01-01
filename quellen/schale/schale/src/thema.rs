// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hell und dunkel für alle Programme: Farben und Symbole von KDE, Fensterrahmen, GTK
use kern::{designs, ini};
use std::path::Path;
const FARBEN: &str = "/usr/share/color-schemes";

fn lesen(p: &Path) -> String { std::fs::read_to_string(p).unwrap_or_default() }
/// Liess sich eine Datei nicht lesen (etwa wegen fremder Zeichen), steht zwar nichts in `alt`, aber etwas auf der Platte: Dann bleibt sie, wie sie ist.
fn schreiben(p: &Path, alt: &str, neu: &str) { if alt.is_empty() && std::fs::metadata(p).is_ok_and(|m| m.len() > 0) { return eprintln!("{} ist nicht lesbar und bleibt unverändert", p.display()) } if alt != neu && let Err(e) = kern::sicher_schreiben(p, neu) { eprintln!("{}: {e}", p.display()) } }
/// `name`: Kennung des Farbschemas, `symbole`: Name des Symbolthemas. Eine früher gewählte eigene Akzentfarbe überdeckt die des Designs, darum kommt sie weg.
pub fn kdeglobals(alt: &str, schema: &str, name: &str, symbole: &str) -> String {
    let mut t = if schema.is_empty() { alt.to_string() } else { ini::gruppen_ersetzen(alt, schema, |g| g.starts_with("[Colors:") || g.starts_with("[ColorEffects:") || g == "[WM]") };
    // Die Titelschrift steht in derselben Gruppe wie die Titelfarben; sie gehört dem Benutzer, nicht dem Farbschema
    if let Some(s) = ini::lesen(alt, "WM", "activeFont") { t = ini::setzen(&t, "WM", "activeFont", s) }
    for k in ["AccentColor", "LastUsedCustomAccentColor"] { if ini::lesen(&t, "General", k).is_some_and(|w| !w.is_empty()) { t = ini::setzen(&t, "General", k, "") } }
    t = ini::setzen(&t, "General", "ColorScheme", name); ini::setzen(&t, "Icons", "Theme", symbole)
}
pub fn kwinrc(alt: &str, nacht: bool) -> String {
    let mut t = ini::setzen(alt, "NightColor", "Active", if nacht { "true" } else { "false" }); if nacht { t = ini::setzen(&t, "NightColor", "Mode", "Constant") } t
}
/// Glas braucht den Weichzeichner von KWin. Den schalten wir nur aus, wenn wir ihn eingeschaltet haben (`[SuisseTux] Glas`): Wer ihn selbst will, behält ihn, und ohne Glas ändert sich nichts.
pub fn weichzeichner(alt: &str, glas: bool) -> String {
    let (unser, an) = (ini::lesen(alt, "SuisseTux", "Glas") == Some("true"), ini::lesen(alt, "Plugins", "blurEnabled") == Some("true"));
    if glas { if an { alt.into() } else { ini::setzen(&ini::setzen(alt, "Plugins", "blurEnabled", "true"), "SuisseTux", "Glas", "true") } } else if unser { ini::setzen(&ini::setzen(alt, "Plugins", "blurEnabled", "false"), "SuisseTux", "Glas", "false") } else { alt.into() }
}
/// Höhe der Fenstertitel und Farben für Glas. Was nie eingestellt war, wird nicht geschrieben
pub fn rahmenform(alt: &str, hoehe: u32, glas: Option<&designs::glas::Glas>) -> String {
    const G: &str = "kwin4_decoration_qml_suissetux"; let zu = |farbe: u32, deck: f32| format!("#{:02X}{farbe:06X}", (deck * 255.0).round() as u8);
    let mut v = vec![("Hoehe", if hoehe == 0 { String::new() } else { hoehe.to_string() })];
    // GlasLink bis GlasKante brauchen die Menüs der Qt- und KDE-Programme (quellen/dolphin/qt/glas.h)
    v.extend(match glas { Some(g) => [("GlasLink", zu(g.link, 1.0)), ("GlasRot", zu(g.warnung(), 1.0)), ("GlasAussen", zu(0x0A1222, g.schatten)), ("GlasKante", g.licht.map(|a| zu(0xFFFFFF, a)).join(",")), ("Glas", "ja".into()), ("GlasTon", zu(g.ton.farbe, g.ton.deck)), ("GlasWeich", zu(g.weich.farbe, g.weich.deck)), ("GlasLinie", zu(g.linie.farbe, g.linie.deck)), ("GlasLicht", zu(0xFFFFFF, (g.licht[0] + g.licht[1]) / 2.0)), ("GlasText", zu(g.text, 1.0)), ("GlasMatt", zu(g.matt, 1.0))], None => ["GlasLink", "GlasRot", "GlasAussen", "GlasKante", "Glas", "GlasTon", "GlasWeich", "GlasLinie", "GlasLicht", "GlasText", "GlasMatt"].map(|k| (k, String::new())) });
    v.iter().fold(alt.to_string(), |t, (k, w)| if w.is_empty() && ini::lesen(&t, G, k).is_none() { t } else { ini::setzen(&t, G, k, w) })
}
/// Der Fensterrahmen (quellen/rahmen) liest seine Farben hier, sobald KWin neu einliest; auch offene Fenster wechseln
pub fn auroraerc(alt: &str, dunkel: bool, schwarz: bool) -> String { const G: &str = "kwin4_decoration_qml_suissetux"; ini::setzen(&ini::setzen(alt, G, "Farben", if dunkel { "dunkel" } else { "hell" }), G, "Leiste", if schwarz { "schwarz" } else { "normal" }) }
/// Farben des Designs für den Fensterrahmen; leer heisst: wie beim Grunddesign
pub fn rahmenfarben(alt: &str, satz: Option<&designs::Satz>) -> String {
    const G: &str = "kwin4_decoration_qml_suissetux"; let w = |f: fn(&designs::Satz) -> u32| satz.map(|s| format!("#{:06X}", f(s))).unwrap_or_default();
    [("Rand", w(|s| s.rahmen)), ("RandRuhig", w(|s| s.rahmen_ruhig)), ("Titel", w(|s| s.feld)), ("Text", w(|s| s.text)), ("Matt", w(|s| s.matt)), ("Linie", w(|s| s.linie)), ("Weich", w(|s| s.weich)), ("Akzent", w(|s| s.akzent))]
        .iter().fold(alt.to_string(), |t, (k, w)| if w.is_empty() && ini::lesen(&t, G, k).is_none() { t } else { ini::setzen(&t, G, k, w) })
}
/// GTK-Programme haben kein Farbschema. Ihre Farben stehen in einer eigenen Datei neben `gtk.css`; beim Grunddesign gibt es sie nicht. Sie gilt beim nächsten Öffnen.
const GTK: &str = "@import 'suissetux-design.css';\n";
fn gtk_farben(vorlage: &str, s: &designs::Satz) -> String {
    let m = designs::misch; // Längere Namen zuerst: „RAHMEN“ und „AKZENT2“ enthalten andere
    [("AKZENT2", m(s.akzent, s.text, 0.14)), ("AKZENT", s.akzent), ("RAHMEN", s.rahmen), ("KARTE", s.karte), ("LINIE", s.linie), ("WEICH", s.weich), ("DRUCK", m(s.weich, s.akzent, 0.18)), ("FELD", s.feld), ("TEXT", s.text), ("RAND", s.rand()), ("AUF", s.auf), ("AUS", s.aus())]
        .iter().fold(vorlage.to_string(), |t, (k, w)| t.replace(k, &format!("#{w:06x}")))
}
/// Kopfleisten von GTK-Programmen gleich hoch wie die Fenstertitel. GTK misst seine Schrift selbst und macht die Leiste nie niedriger, als sie es braucht
fn gtk_titel(hoehe: u32, vier: bool) -> String {
    if hoehe == 0 { return String::new() } let knopf = (hoehe - 6).clamp(18, 34); let rand = (hoehe - knopf) / 2; // Knöpfe bleiben, wie sie sind, und werden nur kleiner, wenn der Platz fehlt
    let (leiste, titel) = if vier { ("headerbar, headerbar > windowhandle > box", "windowcontrols > button, windowcontrols > button > image") } else { ("headerbar, .titlebar:not(headerbar)", "headerbar button.titlebutton, .titlebar button.titlebutton") };
    format!("/* Höhe der Fenstertitel */\n{leiste} {{ min-height: {hoehe}px; padding-top: 0; padding-bottom: 0; }}\nheaderbar button:not(.titlebutton), headerbar entry, headerbar spinbutton {{ min-height: {}px; padding-top: 0; padding-bottom: 0; margin-top: {rand}px; margin-bottom: {rand}px; }}\n{titel} {{ min-height: {}px; padding-top: 0; padding-bottom: 0; margin-top: 0; margin-bottom: 0; }}\n", knopf - 2, (knopf - 2).min(24))
}
/// Unsere Zeile steht zuoberst, was der Benutzer selbst geschrieben hat, bleibt
pub fn gtk_css(alt: &str, design: bool) -> String { let rest = alt.replace(GTK, ""); if design { format!("{GTK}{rest}") } else { rest } }
fn gtk(o: &Path, vorlage: &str, s: Option<&designs::Satz>, titel: &str) {
    let da = s.is_some() || !titel.is_empty(); let (css, eigen) = (o.join("gtk.css"), o.join("suissetux-design.css")); if da { schreiben(&eigen, &lesen(&eigen), &(s.map(|s| gtk_farben(vorlage, s)).unwrap_or_default() + titel)) }
    let a = lesen(&css); let n = gtk_css(&a, da); if n.is_empty() && !a.is_empty() { let _ = std::fs::remove_file(&css); } else { schreiben(&css, &a, &n) } if !da { let _ = std::fs::remove_file(&eigen); }
}
/// Ab Werk steht der Name schon in /etc/xdg; geschrieben wird erst, wenn etwas anderes gewählt ist oder war
fn gtk_symbole(alt: &str, thema: &str) -> String { if thema == "suissetux" && ini::lesen(alt, "Settings", "gtk-icon-theme-name").is_none() { alt.into() } else { ini::setzen(alt, "Settings", "gtk-icon-theme-name", thema) } }
/// Tablet-Modus: der Fensterrahmen bekommt grössere Knöpfe. Liefert, ob sich etwas geändert hat
pub fn finger(an: bool) -> bool {
    let p = kern::konfig_ordner().join("auroraerc"); let a = lesen(&p); let w = if an { "ja" } else { "nein" }; let alt = ini::lesen(&a, "kwin4_decoration_qml_suissetux", "Finger"); if alt.unwrap_or("nein") == w { return false }
    schreiben(&p, &a, &ini::setzen(&a, "kwin4_decoration_qml_suissetux", "Finger", w)); true
}
/// Geschwindigkeit der Animationen für KWin und die KDE-Programme
pub fn tempo(t: kern::einstellungen::Tempo) { let p = kern::konfig_ordner().join("kdeglobals"); let a = lesen(&p); schreiben(&p, &a, &ini::setzen(&a, "KDE", "AnimationDurationFactor", &t.faktor().to_string())) }
/// Wer nie ein Design, Dunkel oder Glas gewählt hat, hat auch keine eigene Datei für den Fensterrahmen; dann gelten die Vorgaben des Systems
pub fn beim_anmelden() { let e = kern::einstellungen::Einstellungen::laden(); if kern::konfig_ordner().join("auroraerc").exists() { anwenden(&e) } else { crate::konsole::anwenden(e.dunkel()); } }
/// Schreibt alles; erst danach darf KWin neu einlesen
pub fn anwenden(e: &kern::einstellungen::Einstellungen) {
    let (dunkel, nacht) = (e.dunkel(), e.nachtlicht); crate::konsole::anwenden(dunkel);
    // Fehlt das Farbschema, bleiben alle Programme beim Grunddesign, statt halb zu wechseln
    let o = kern::konfig_ordner(); let datei = |d: &designs::Design| lesen(&Path::new(FARBEN).join(d.schema(dunkel) + ".colors")); let d = designs::finden(&e.design); let (d, schema) = match datei(d) { s if s.is_empty() => (designs::finden(designs::GRUND), datei(designs::finden(designs::GRUND))), s => (d, s) };
    let p = o.join("kdeglobals"); let a = lesen(&p); schreiben(&p, &a, &kdeglobals(&a, &schema, &d.schema(dunkel), e.symbolwahl().thema())); let p = o.join("kwinrc"); let a = lesen(&p); schreiben(&p, &a, &weichzeichner(&kwinrc(&a, nacht), e.glas));
    let p = o.join("auroraerc"); let a = lesen(&p); let form = rahmenform(&auroraerc(&a, dunkel, e.titelleiste_schwarz), e.titel_wahl(), e.glas.then(|| designs::glas::Glas::von(d.id, dunkel)).as_ref()); schreiben(&p, &a, &rahmenfarben(&form, (!d.grund()).then(|| d.satz(dunkel))));
    for v in ["gtk-3.0", "gtk-4.0"] { let p = o.join(v).join("settings.ini"); let a = lesen(&p); schreiben(&p, &a, &gtk_symbole(&ini::setzen(&a, "Settings", "gtk-application-prefer-dark-theme", if dunkel { "true" } else { "false" }), e.symbolwahl().thema())) }
    let s = (!d.grund()).then(|| d.satz(dunkel)); gtk(&o.join("gtk-3.0"), include_str!("gtk3.css"), s, &gtk_titel(e.titel_wahl(), false)); gtk(&o.join("gtk-4.0"), include_str!("gtk4.css"), s, &gtk_titel(e.titel_wahl(), true));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn farben_wechseln_und_rest_bleibt() {
        let a = "[KDE]\nSingleClick=true\n\n[Colors:View]\nalt=1\n"; let t = kdeglobals(a, "[General]\nName=x\n\n[Colors:View]\nneu=2\n", "SuisseTuxDunkel", "suissetux");
        assert!(t.contains("SingleClick=true") && t.contains("neu=2") && !t.contains("alt=1") && !t.contains("Name=x")); assert_eq!(ini::lesen(&t, "General", "ColorScheme"), Some("SuisseTuxDunkel")); let u = kdeglobals(&t, "[Colors:View]\nneu=2\n", "SuisseTuxDunkel", "suissetux-rose"); assert_eq!((ini::lesen(&t, "Icons", "Theme"), ini::lesen(&u, "Icons", "Theme")), (Some("suissetux"), Some("suissetux-rose"))); assert_eq!(kdeglobals(&u, "[Colors:View]\nneu=2\n", "SuisseTuxDunkel", "suissetux-rose"), u); assert!(!u.contains("AccentColor"));
        let w = kdeglobals("[WM]\nactiveFont=Figtree,20,-1,5,500,0,0,0,0,0,0,0,0,0,0,1\nactiveBackground=1,2,3\n", "[WM]\nactiveBackground=4,5,6\n", "SuisseTuxDunkel", "suissetux"); assert_eq!((ini::lesen(&w, "WM", "activeFont"), ini::lesen(&w, "WM", "activeBackground")), (Some("Figtree,20,-1,5,500,0,0,0,0,0,0,0,0,0,0,1"), Some("4,5,6")));
        let t = kdeglobals("[General]\nAccentColor=1,2,3\n", "", "SuisseTuxRoseHell", "suissetux-rose"); assert_eq!((ini::lesen(&t, "General", "AccentColor"), ini::lesen(&t, "General", "ColorScheme")), (Some(""), Some("SuisseTuxRoseHell")));
    }
    #[test] fn rahmen() {
        let t = auroraerc("[Andere]\nx=1\n", true, true); assert_eq!(ini::lesen(&t, "kwin4_decoration_qml_suissetux", "Leiste"), Some("schwarz")); assert_eq!(ini::lesen(&t, "kwin4_decoration_qml_suissetux", "Farben"), Some("dunkel")); assert!(t.contains("x=1"));
        let t = auroraerc(&t, false, false); assert_eq!(ini::lesen(&t, "kwin4_decoration_qml_suissetux", "Leiste"), Some("normal")); assert_eq!(ini::lesen(&t, "kwin4_decoration_qml_suissetux", "Farben"), Some("hell")); assert_eq!(t.matches("Farben").count(), 1);
    }
    #[test] fn gtk_im_design() {
        let eigene = "window { color: red; }\n"; let t = gtk_css(eigene, true); assert!(t.starts_with(GTK) && t.ends_with(eigene)); assert_eq!((gtk_css(&t, true), gtk_css(&t, false), gtk_css("", false)), (t.clone(), eigene.into(), String::new()));
        for d in &designs::ALLE[1..] { for v in [include_str!("gtk3.css"), include_str!("gtk4.css")] { let c = gtk_farben(v, &d.dunkel); let ohne = c.split("*/").nth(1).unwrap(); assert!(!ohne.chars().any(|c| c.is_ascii_uppercase()), "Name ohne Farbe: {ohne}"); assert_eq!(c.matches('{').count(), c.matches('}').count()) } }
        let o = std::env::temp_dir().join(format!("gtk-design-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); std::fs::write(o.join("gtk.css"), eigene).unwrap(); gtk(&o, include_str!("gtk3.css"), designs::eigen("rose", false), ""); assert!(lesen(&o.join("suissetux-design.css")).contains("#be1f5b") && lesen(&o.join("gtk.css")).contains("@import"));
        if let Some(z) = std::env::var_os("SUISSETUX_BILDER") { for (id, dk) in [("indigo", false), ("kupfer", true)] { for (n, v) in [("gtk3", include_str!("gtk3.css")), ("gtk4", include_str!("gtk4.css"))] { std::fs::write(Path::new(&z).join(format!("{n}-{id}.css")), gtk_farben(v, designs::eigen(id, dk).unwrap())).unwrap() } } }
        std::fs::write(o.join("fremd.css"), b"/* \xe9 */").unwrap(); schreiben(&o.join("fremd.css"), &lesen(&o.join("fremd.css")), GTK); assert_eq!(std::fs::read(o.join("fremd.css")).unwrap(), b"/* \xe9 */"); gtk(&o, "", None, &gtk_titel(30, false)); assert!(lesen(&o.join("suissetux-design.css")).contains("min-height: 30px") && lesen(&o.join("gtk.css")).starts_with(GTK)); gtk(&o, "", None, &gtk_titel(0, false)); assert!(lesen(&o.join("gtk.css")) == eigene && !o.join("suissetux-design.css").exists()); std::fs::remove_dir_all(&o).unwrap();
    }
    #[test] fn rahmen_im_design() {
        const G: &str = "kwin4_decoration_qml_suissetux"; let a = "[Andere]\nx=1\n"; assert_eq!(rahmenfarben(a, None), a, "Grunddesign schreibt nichts dazu"); let t = rahmenfarben(a, designs::eigen("indigo", false)); assert_eq!([ini::lesen(&t, G, "Rand"), ini::lesen(&t, G, "RandRuhig"), ini::lesen(&t, G, "Titel")], [Some("#8A3FFC"), Some("#E0E1F0"), Some("#F5F5FC")]);
        let t = rahmenfarben(&t, None); assert_eq!((ini::lesen(&t, G, "Rand"), ini::lesen(&t, G, "Weich")), (Some(""), Some(""))); assert!(t.contains("x=1"));
    }
    #[test] fn glas_und_hoehe() {
        const G: &str = "kwin4_decoration_qml_suissetux"; let a = "[Andere]\nx=1\n"; assert_eq!(rahmenform(a, 0, None), a, "ohne Glas und eigene Höhe schreibt sich nichts dazu");
        let g = designs::glas::Glas::von("", false); let t = rahmenform(a, 28, Some(&g)); assert_eq!(["Hoehe", "Glas", "GlasTon", "GlasText"].map(|k| ini::lesen(&t, G, k)), [Some("28"), Some("ja"), Some("#B3F6FAFF"), Some(format!("#FF{:06X}", g.text).as_str())]);
        assert_eq!(ini::lesen(&t, G, "GlasKante").map(|k| k.split(',').count()), Some(3)); assert!(["GlasLink", "GlasRot", "GlasAussen"].iter().all(|k| ini::lesen(&t, G, k).is_some_and(|w| w.len() == 9 && w.starts_with('#'))), "für die Menüs der Qt-Programme");
        let u = rahmenform(&t, 0, None); assert!(["Hoehe", "Glas", "GlasTon", "GlasMatt", "GlasKante", "GlasLink"].iter().all(|k| ini::lesen(&u, G, k) == Some("")) && u.contains("x=1"));
        // Der Weichzeichner gehört uns nur, wenn wir ihn eingeschaltet haben
        assert_eq!(weichzeichner(a, false), a); let an = weichzeichner(a, true); assert_eq!((ini::lesen(&an, "Plugins", "blurEnabled"), weichzeichner(&an, true)), (Some("true"), an.clone())); assert_eq!(ini::lesen(&weichzeichner(&an, false), "Plugins", "blurEnabled"), Some("false"));
        let selbst = "[Plugins]\nblurEnabled=true\n"; assert_eq!((weichzeichner(selbst, true), weichzeichner(selbst, false)), (selbst.to_string(), selbst.to_string())); let wieder = weichzeichner(&weichzeichner(&an, false), true); assert_eq!(ini::lesen(&wieder, "Plugins", "blurEnabled"), Some("true"));
        for vier in [false, true] { assert!(gtk_titel(0, vier).is_empty()); let c = gtk_titel(24, vier); assert_eq!(c.matches('{').count(), c.matches('}').count()); }
    }
    #[test] fn symbole_fuer_gtk() { let a = "[Settings]\nx=1\n"; assert_eq!(gtk_symbole(a, "suissetux"), a); let t = gtk_symbole(a, "suissetux-gelb"); assert_eq!(ini::lesen(&t, "Settings", "gtk-icon-theme-name"), Some("suissetux-gelb")); assert_eq!(ini::lesen(&gtk_symbole(&t, "suissetux"), "Settings", "gtk-icon-theme-name"), Some("suissetux")); }
    #[test] fn nachtlicht() { let t = kwinrc("[Plugins]\nblurEnabled=true\n", true); assert_eq!(ini::lesen(&t, "NightColor", "Active"), Some("true")); assert!(t.contains("blurEnabled=true") && !t.contains("kdecoration2")); assert_eq!(ini::lesen(&kwinrc(&t, false), "NightColor", "Active"), Some("false")); }
}
