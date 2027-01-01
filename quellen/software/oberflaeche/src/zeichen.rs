// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Linienzeichen aus den Entwürfen und die Bilder der Empfehlungen
use kern::katalog::Bereich;

pub const STERN: &str = "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 16.900l-5.200 2.800 1-5.900L3.500 9.700l5.900-.8z";
pub const KACHELN: &str = "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z";
pub const HAKEN: &str = "M5 12.5l4.5 4.5L19 7.5";
pub const PFEIL_HOCH: &str = "M12 19V6M6 12l6-6 6 6";
pub const SCHILD: &str = "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z";
/// Zwei Gipfel: für alles, was von SuisseTux selbst kommt
/// Logo als Strichzeichen: Pinguin im Ring
pub const PINGUIN: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8.300 18.900c.2-3.900 1.700-5.300 1.800-8.400.1-2.300 1-3.700 2.700-3.700 1.300 0 2.200.8 2.500 2l2 1-2.200.6c0 2.500 1.700 4.400 2.100 7.800";
pub const LUPE: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5";
pub const ZURUECK: &str = "M15 5l-7 7 7 7";
pub const RECHTS: &str = "M9 5l7 7-7 7";
pub const UNTEN: &str = "M5 9l7 7 7-7";
pub const NEUSTART: &str = "M12 3v9M6.5 7a8 8 0 1 0 11 0";
pub const ACHTUNG: &str = "M12 4l9 16H3zM12 10v4.500M12 17.300v.1";
pub const UHR: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5.200l3.400 2";
pub const ZU: &str = "M6 6l12 12M18 6L6 18";
pub const INFO: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5.500M12 7.500v.1";
pub const WELT: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18";

/// Name des farbigen Symbols einer Kategorie, siehe [`eigenes`]
pub fn bereich(b: Bereich) -> &'static str {
    match b { Bereich::Internet => "k-internet", Bereich::Buero => "k-buero", Bereich::Grafik => "k-grafik", Bereich::Medien => "k-medien", Bereich::Spiele => "k-spiele", Bereich::Technik => "k-technik", Bereich::Lernen => "k-lernen", Bereich::System => "k-system" }
}

/// Linienzeichen als SVG in einer Farbe
pub fn linie(pfad: &str, farbe: u32, dicke: f32) -> String {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{pfad}" fill="none" stroke="#{farbe:06X}" stroke-width="{dicke}" stroke-linecap="round" stroke-linejoin="round"/></svg>"##)
}

/// Bilder 520 × 210 (schmal 300 × 210), links schräg, rechts mit runden Ecken; (Grundfarbe der Karte, Zeichnung)
pub fn empfehlung(id: &str, schmal: bool) -> (u32, String) {
    let (grund, innen) = match id {
        "org.kde.krita" => (0x16244F, r##"<path d="M70 0h450v210H0z" fill="url(#a)"/><circle cx="380" cy="96" r="24" fill="#FFF3C4"/><path d="M20 160l110-90 70 60 80-70 100 80 60-40 80 60v50H0z" fill="#3B4F8F"/><path d="M6 190c130-50 260 10 514-24v44H0z" fill="#1E2C5C"/><path d="M250 40h200v120H250z" fill="none" stroke="#fff" stroke-width="2" stroke-dasharray="7 6"/><path d="M245 35h10v10h-10zM445 35h10v10h-10zM245 155h10v10h-10zM445 155h10v10h-10z" fill="#fff"/>"##),
        "org.kde.kdenlive" => (0x2A1748, r##"<path d="M70 0h450v210H0z" fill="url(#b)"/><rect x="150" y="26" width="300" height="88" rx="4" fill="#1B0F33"/><path d="M282 48v44l38-22z" fill="#FFD263"/><g><rect x="130" y="130" width="120" height="22" rx="2.500" fill="#36BFB4"/><rect x="256" y="130" width="86" height="22" rx="2.500" fill="#F9A14A"/><rect x="348" y="130" width="130" height="22" rx="2.500" fill="#3FA0EE"/><rect x="130" y="160" width="200" height="22" rx="2.500" fill="#E777AC"/><rect x="336" y="160" width="100" height="22" rx="2.500" fill="#A680EC"/></g><path d="M300 122v70" stroke="#fff" stroke-width="2.500"/><circle cx="300" cy="122" r="5" fill="#fff"/>"##),
        // Häuserzeile aus Klangbalken, das Logo steht als Mond darüber
        "com.spotify.client" => (0x08291E, r##"<path d="M70 0h450v210H0z" fill="url(#d)"/><circle cx="376" cy="76" r="74" fill="#fff" opacity=".10"/><circle cx="376" cy="76" r="58" fill="#fff" opacity=".16"/><path d="M188 62v-22l14 -4v20" fill="none" stroke="#fff" stroke-width="2.4" stroke-linejoin="round" opacity=".9"/><ellipse cx="184" cy="62" rx="4.6" ry="3.4" fill="#fff" opacity=".9"/><ellipse cx="198" cy="56" rx="4.6" ry="3.4" fill="#fff" opacity=".9"/><path d="M268 46v-17.6l11.2 -3.2v16" fill="none" stroke="#fff" stroke-width="1.92" stroke-linejoin="round" opacity=".9"/><ellipse cx="264.8" cy="46" rx="3.68" ry="2.72" fill="#fff" opacity=".9"/><ellipse cx="276" cy="41.2" rx="3.68" ry="2.72" fill="#fff" opacity=".9"/><path d="M478 70v-19.8l12.6 -3.6v18" fill="none" stroke="#fff" stroke-width="2.16" stroke-linejoin="round" opacity=".9"/><ellipse cx="474.4" cy="70" rx="4.14" ry="3.06" fill="#fff" opacity=".9"/><ellipse cx="487" cy="64.6" rx="4.14" ry="3.06" fill="#fff" opacity=".9"/><g fill="#fff" opacity=".7"><circle cx="150" cy="34" r="1.8"/><circle cx="228" cy="24" r="1.5"/><circle cx="302" cy="22" r="1.8"/><circle cx="468" cy="26" r="1.6"/><circle cx="500" cy="98" r="1.6"/></g><path d="M0 199h520v11H0z" fill="#06261B"/><path d="M92 188h22v8h-22zM92 176h22v8h-22zM120 188h22v8h-22zM120 176h22v8h-22zM148 188h22v8h-22zM148 176h22v8h-22zM176 188h22v8h-22zM176 176h22v8h-22zM204 188h22v8h-22zM204 176h22v8h-22zM232 188h22v8h-22zM232 176h22v8h-22zM260 188h22v8h-22zM260 176h22v8h-22zM288 188h22v8h-22zM288 176h22v8h-22zM316 188h22v8h-22zM316 176h22v8h-22zM344 188h22v8h-22zM344 176h22v8h-22zM372 188h22v8h-22zM372 176h22v8h-22zM400 188h22v8h-22zM400 176h22v8h-22zM428 188h22v8h-22zM428 176h22v8h-22zM456 188h22v8h-22zM456 176h22v8h-22zM484 188h22v8h-22zM484 176h22v8h-22z" fill="#1ED9A4"/><path d="M92 164h22v8h-22zM120 164h22v8h-22zM120 152h22v8h-22zM148 164h22v8h-22zM148 152h22v8h-22zM176 164h22v8h-22zM176 152h22v8h-22zM204 164h22v8h-22zM204 152h22v8h-22zM232 164h22v8h-22zM232 152h22v8h-22zM260 164h22v8h-22zM260 152h22v8h-22zM288 164h22v8h-22zM288 152h22v8h-22zM316 164h22v8h-22zM316 152h22v8h-22zM344 164h22v8h-22zM344 152h22v8h-22zM372 164h22v8h-22zM372 152h22v8h-22zM400 164h22v8h-22zM400 152h22v8h-22zM428 164h22v8h-22zM428 152h22v8h-22zM456 164h22v8h-22zM456 152h22v8h-22zM484 164h22v8h-22z" fill="#8BE04E"/><path d="M120 140h22v8h-22zM176 140h22v8h-22zM176 128h22v8h-22zM204 140h22v8h-22zM204 128h22v8h-22zM232 140h22v8h-22zM232 128h22v8h-22zM260 140h22v8h-22zM288 140h22v8h-22zM288 128h22v8h-22zM316 140h22v8h-22zM344 140h22v8h-22zM372 140h22v8h-22zM400 140h22v8h-22zM456 140h22v8h-22zM456 128h22v8h-22z" fill="#E8E04A"/><path d="M176 116h22v8h-22zM232 116h22v8h-22zM232 104h22v8h-22zM288 116h22v8h-22z" fill="#FFB23E"/>"##),
        // Tresortür, das Logo sitzt in der Mitte; daneben hängen die Schlüssel, die man nicht mehr braucht
        "org.keepassxc.keepassxc" => (0x5E2409, r##"<path d="M70 0h450v210H0z" fill="url(#f)"/><path d="M120 26h170v7H120z" fill="#5A2508"/><path d="M152 30V52" stroke="#FFE3C2" stroke-width="2"/><g fill="none" stroke="#FFD263" stroke-width="6" stroke-linejoin="round"><circle cx="152" cy="66" r="12"/><path d="M152 78v38M152 102h11M152 113h9"/></g><path d="M204 30V72" stroke="#FFE3C2" stroke-width="2"/><g fill="none" stroke="#8FE0D2" stroke-width="6" stroke-linejoin="round"><circle cx="204" cy="86" r="12"/><path d="M204 98v46M204 130h11M204 141h9"/></g><path d="M256 30V48" stroke="#FFE3C2" stroke-width="2"/><g fill="none" stroke="#FFF3E2" stroke-width="6" stroke-linejoin="round"><circle cx="256" cy="62" r="12"/><path d="M256 74v42M256 102h11M256 113h9"/></g><circle cx="398" cy="108" r="92" fill="#3A1604" opacity=".35"/><circle cx="398" cy="104" r="90" fill="#7A3A17"/><circle cx="398" cy="104" r="66" fill="#A4521F"/><g fill="#FFD9AE"><circle cx="470.1" cy="133.8" r="5"/><circle cx="427.8" cy="176.1" r="5"/><circle cx="368.2" cy="176.1" r="5"/><circle cx="325.9" cy="133.8" r="5"/><circle cx="325.9" cy="74.2" r="5"/><circle cx="368.2" cy="31.9" r="5"/><circle cx="427.8" cy="31.9" r="5"/><circle cx="470.1" cy="74.2" r="5"/></g><g stroke="#FFD9AE" stroke-width="9" stroke-linecap="round"><path d="M437.8 127.0L453.4 136.0"/><path d="M398.0 150.0L398.0 168.0"/><path d="M358.2 127.0L342.6 136.0"/><path d="M358.2 81.0L342.6 72.0"/><path d="M398.0 58.0L398.0 40.0"/><path d="M437.8 81.0L453.4 72.0"/></g><circle cx="398" cy="104" r="50" fill="#FFF3E2"/>"##),
        // Dasselbe Foto, links blass, rechts mit dem Pinsel zum Leuchten gebracht
        "org.gimp.gimp" => (0x0A4047, r##"<path d="M70 0h450v210H0z" fill="url(#g)"/><g transform="translate(150 34) rotate(-4 105 69)"><path d="M-9-9h228v170H-9z" fill="#06363B" opacity=".35" transform="translate(4 7)"/><path d="M-9-9h228v170H-9z" fill="#fff"/><path d="M0 0h210v138H0z" fill="#CDD3D8"/><circle cx="150" cy="38" r="15" fill="#EEF1F3"/><path d="M0 104l52-52 40 38 46-52 72 66v34H0z" fill="#8D979F"/><path d="M0 120c50-18 120 12 210-10v28H0z" fill="#667079"/><g clip-path="url(#h)"><path d="M0 0h210v138H0z" fill="#FF9E6B"/><circle cx="150" cy="38" r="15" fill="#FFF1B0"/><path d="M0 104l52-52 40 38 46-52 72 66v34H0z" fill="#6B49C8"/><path d="M0 120c50-18 120 12 210-10v28H0z" fill="#1E9E7A"/></g></g><g transform="translate(258 176) rotate(-52)"><path d="M0-5c-18-3-26 4-36 10 12 4 28 6 36-1z" fill="#FF6B8B"/><rect x="0" y="-7" width="18" height="10" rx="2" fill="#DDE3E8"/><path d="M18-7h66a5 5 0 0 1 0 10H18z" fill="#FFB23E"/></g><circle cx="446" cy="106" r="62" fill="#fff" opacity=".16"/><circle cx="446" cy="106" r="50" fill="#fff" opacity=".92"/>"##),
        _ => (0x0B3A5E, r##"<path d="M70 0h450v210H0z" fill="url(#c)"/><path d="M190 140a34 34 0 0 1 6-67 52 52 0 0 1 98-16 40 40 0 0 1 56 40 24 24 0 0 1-4 43z" fill="#fff" opacity=".95"/><g fill="#1A62BD"><rect x="222" y="92" width="26" height="32" rx="2"/><rect x="256" y="92" width="26" height="32" rx="2" fill="#36BFB4"/><rect x="290" y="92" width="26" height="32" rx="2" fill="#FFD263"/></g><g fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" stroke-dasharray="2 9"><path d="M250 146v26h-70M300 146v26h110"/></g><rect x="120" y="156" width="56" height="34" rx="2.500" fill="#16244F"/><rect x="414" y="150" width="26" height="44" rx="2.500" fill="#16244F"/>"##),
    };
    let (sicht, links) = if schmal { ("220 0 300 210", "M275 0H506a14 14 0 0 1 14 14v182a14 14 0 0 1-14 14H220z") } else { ("0 0 520 210", "M0 0h506a14 14 0 0 1 14 14v182a14 14 0 0 1-14 14H0z") };
    (grund, format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{sicht}"><defs><linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1A62BD"/><stop offset="1" stop-color="#F9A14A"/></linearGradient><linearGradient id="b" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#6638BD"/><stop offset="1" stop-color="#AE3A7C"/></linearGradient><linearGradient id="c" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1878C2"/><stop offset="1" stop-color="#45BDEB"/></linearGradient><linearGradient id="d" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0B3D2C"/><stop offset="1" stop-color="#178A5A"/></linearGradient><linearGradient id="f" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#B8460F"/><stop offset="1" stop-color="#F2A03D"/></linearGradient><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#0E6E78"/><stop offset="1" stop-color="#5CC7B8"/></linearGradient><clipPath id="h"><path d="M118-2l-16 26 20 22-24 26 18 24-26 44h130V-2z"/></clipPath><clipPath id="e"><path d="{links}"/></clipPath></defs><g clip-path="url(#e)">{innen}</g></svg>"##))
}

/// Wo im Bild das Original-Logo der App steht: Abstand vom rechten Rand zur Mitte, Höhe der Mitte, Grösse. Es wird nie nachgezeichnet, sondern kommt zur Laufzeit aus dem Katalog.
pub fn empfehlung_logo(id: &str) -> Option<(f32, f32, f32)> { match id { "com.spotify.client" => Some((144.0, 76.0, 88.0)), "org.keepassxc.keepassxc" => Some((122.0, 104.0, 72.0)), "org.gimp.gimp" => Some((74.0, 106.0, 76.0)), _ => None } }

/// Eigene Bilder aus dem Desktop im gewählten Symbolsatz, damit eine App überall gleich aussieht (siehe `symbol` in quellen/schale)
pub fn eigenes(id: &str) -> Option<&'static str> {
    let s = |name: &str| std::str::from_utf8(symbole::bild("schale", name)).unwrap_or_default();
    Some(match id {
        "org.suissetux.suicalendar" => s("cal"), "suisoftware" => s("store"), "suieinstellungen" => s("set"), "suiscanner" => s("scan"),
        "org.kde.dolphin" => s("files"), "org.kde.gwenview" => s("photos"), "suicalc" | "org.kde.kcalc" => s("calc"), "org.kde.skanpage" => s("scan"), "org.kde.elisa" => s("music"), "org.kde.kamoso" => s("cam"),
        "flatpak" => s("flatpak"), "appimage" => s("appimage"), "firmware" => s("firmware"), "kernel" => s("kernel"), "grafik" => s("grafik"), "teile" => s("teile"), "glocke" => s("glocke"), "fenster" => s("fenster"),
        "k-internet" => s("k-internet"), "k-buero" => s("k-buero"), "k-grafik" => s("k-grafik"), "k-medien" => s("k-medien"), "k-spiele" => s("k-spiele"), "k-technik" => s("k-technik"), "k-lernen" => s("k-lernen"), "k-system" => s("k-system"),
        "k-suissetux" => s("k-suissetux"), "k-extras" => s("k-extras"),
        "suissetux" => include_str!("../../../Logo/SuisseTux-Symbol.svg"), "suisysteminfo" => std::str::from_utf8(symbole::bild("systeminfo", "betriebssystem")).unwrap_or_default(),
        _ => return None,
    })
}
/// Ersatz ohne Bild: farbige Kachel; den Buchstaben setzt die Ansicht darüber
pub fn kachel(id: &str) -> u32 {
    const F: [u32; 8] = [0x1A62BD, 0xC2410C, 0xAE3A7C, 0x6638BD, 0x12805F, 0x475569, 0x0E7C86, 0x8C5D36];
    F[id.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % F.len()]
}
