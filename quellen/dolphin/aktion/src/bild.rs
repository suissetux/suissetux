// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Hintergrund festlegen und Bilder drehen
use crate::texte::{fehler, t as text, tf};
use std::{io::Write, os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt}, path::Path};
/// Schreibt das Bild in die Einstellungen des Desktops. Alles andere in der Datei bleibt.
pub fn hintergrund(datei: &Path) -> Result<(), String> { hintergrund_in(&kern::einstellungen::Einstellungen::datei(), datei) }
fn hintergrund_in(toml: &Path, datei: &Path) -> Result<(), String> {
    let _sperre = kern::einstellungen::sperren(toml); let p = std::path::absolute(datei).map_err(|e| fehler(&e))?; let p = p.to_str().ok_or_else(|| tf("Unerwarteter Fehler ({})", "UTF-8"))?;
    let mut t: toml::Table = match std::fs::read_to_string(toml) { Ok(x) => x.parse().map_err(|_| crate::texte::t("Die Einstellungsdatei des Desktops ist beschädigt.").to_string())?, Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(), Err(e) => return Err(fehler(&e)) };
    for k in ["hintergrund", "hintergrund_dunkel"] { t.insert(k.into(), p.into()); }
    kern::sicher_schreiben(toml, &toml::to_string_pretty(&t).map_err(|_| tf("Unerwarteter Fehler ({})", "TOML"))?).map_err(|e| fehler(&e))
}
/// Dreht nach rechts. JPEG: nur die Exif-Ausrichtung ändert sich, die Bilddaten bleiben Byte für Byte gleich. PNG: verlustfrei neu geschrieben.
pub fn drehen(datei: &Path) -> Result<(), String> {
    let p = std::fs::canonicalize(datei).map_err(|e| fehler(&e))?; let d = std::fs::read(&p).map_err(|e| fehler(&e))?;
    let neu = if d.starts_with(b"\xff\xd8") { jpeg(&d)? } else if d.starts_with(b"\x89PNG") { png(&d)? } else { return Err(crate::texte::t("Das geht mit dieser Auswahl nicht.").into()) };
    // Erst prüfen, ob sich das Ergebnis lesen lässt, dann tauschen
    image::ImageReader::new(std::io::Cursor::new(&neu)).with_guessed_format().map_err(|e| fehler(&e))?.into_dimensions().map_err(kaputt)?;
    ersetzen(&p, &neu).map_err(|e| fehler(&e))
}
/// Tauscht den Inhalt in einem Schritt. Rechte und eigene Merkmale (Schlagworte, Sterne) bleiben.
pub fn ersetzen(p: &Path, d: &[u8]) -> std::io::Result<()> {
    let m = std::fs::metadata(p)?; let o = p.parent().ok_or(std::io::ErrorKind::InvalidInput)?; let z = o.join(format!(".suissetux-{}-{}", std::process::id(), m.ino()));
    let tun = || -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&z)?; f.write_all(d)?; f.set_permissions(std::fs::Permissions::from_mode(m.mode() & 0o7777))?;
        let mut l = vec![0u8; 65536]; if let Ok(n) = rustix::fs::listxattr(p, &mut l[..]) { for k in l[..n].split(|b| *b == 0).filter(|k| k.starts_with(b"user.")) { let mut w = vec![0u8; 65536]; if let Ok(k) = std::ffi::CString::new(k) { if let Ok(n) = rustix::fs::getxattr(p, &k, &mut w[..]) { let _ = rustix::fs::setxattr(&z, &k, &w[..n], rustix::fs::XattrFlags::empty()); } } } }
        f.sync_all()?; std::fs::rename(&z, p)
    };
    tun().inspect_err(|_| { let _ = std::fs::remove_file(&z); })
}
fn png(d: &[u8]) -> Result<Vec<u8>, String> {
    use image::{ImageDecoder, ImageEncoder}; let f = kaputt;
    if d.windows(4).take(4096).any(|w| w == b"acTL") { return Err(crate::texte::t("Bewegte Bilder lassen sich hier nicht drehen.").into()) }
    let mut l = image::codecs::png::PngDecoder::new(std::io::Cursor::new(d)).map_err(f)?; let farbe = l.icc_profile().ok().flatten();
    let b = image::DynamicImage::from_decoder(l).map_err(f)?.rotate90(); let mut aus = vec![];
    let mut s = image::codecs::png::PngEncoder::new_with_quality(&mut aus, image::codecs::png::CompressionType::Default, image::codecs::png::FilterType::Adaptive); if let Some(i) = farbe { let _ = s.set_icc_profile(i); }
    b.write_with_encoder(s).map_err(f)?; Ok(aus)
}
fn rechts(o: u16) -> u16 { match o { 6 => 3, 3 => 8, 8 => 1, 2 => 7, 7 => 4, 4 => 5, 5 => 2, _ => 6 } }
fn kaputt(e: impl std::fmt::Display) -> String { eprintln!("{e}"); text("Das Bild ist beschädigt.").into() }
fn jpeg(d: &[u8]) -> Result<Vec<u8>, String> {
    // Abschnitte bis zu den Bilddaten durchgehen
    let (mut i, mut nach) = (2usize, 2usize);
    while i + 4 <= d.len() && d[i] == 0xff {
        if d[i + 1] == 0xff { i += 1; continue } let m = d[i + 1]; if m == 0xda || m == 0xd9 { break }
        let l = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize; let ende = i + 2 + l; if l < 2 || ende > d.len() { return Err(kaputt("JPEG")) }
        if m == 0xe1 && d[i + 4..ende].starts_with(b"Exif\0\0") {
            let neu = tiff(&d[i + 10..ende]).ok_or_else(|| kaputt("Exif"))?; let laenge = u16::try_from(neu.len() + 8).map_err(kaputt)?;
            return Ok([&d[..i + 2], &laenge.to_be_bytes(), b"Exif\0\0", &neu, &d[ende..]].concat())
        }
        if m == 0xe0 { nach = ende } i = ende;
    }
    // Noch keine Exif-Angaben: ein kleiner Abschnitt mit nur der Ausrichtung
    let t: &[u8] = &[b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0];
    Ok([&d[..nach], &[0xff, 0xe1], &(t.len() as u16 + 8).to_be_bytes(), b"Exif\0\0", t, &d[nach..]].concat())
}
/// Ändert die Ausrichtung in den Exif-Daten oder trägt sie ein
fn tiff(t: &[u8]) -> Option<Vec<u8>> {
    let gross = match t.get(..4)? { [b'M', b'M', 0, 42] => true, [b'I', b'I', 42, 0] => false, _ => return None };
    let r16 = |o: usize| t.get(o..o + 2).map(|b| if gross { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) });
    let r32 = |o: usize| t.get(o..o + 4).map(|b| if gross { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } as usize);
    let w16 = |v: u16| if gross { v.to_be_bytes() } else { v.to_le_bytes() }; let w32 = |v: u32| if gross { v.to_be_bytes() } else { v.to_le_bytes() };
    let v = r32(4)?; let n = r16(v)? as usize; let ende = v + 2 + n * 12; let mut aus = t.to_vec();
    for k in 0..n { let e = v + 2 + k * 12; if r16(e)? == 0x0112 { let neu = w16(rechts(r16(e + 8)?)); aus.get_mut(e + 8..e + 10)?.copy_from_slice(&neu); return Some(aus) } }
    // Liste um einen Eintrag länger ans Ende kopieren; Verweise in ihr gelten weiter, weil sie vom Anfang an zählen
    if aus.len() % 2 == 1 { aus.push(0) } let ort = aus.len() as u32; let mut e: Vec<&[u8]> = t.get(v + 2..ende)?.chunks(12).collect();
    let neu = [&w16(0x0112)[..], &w16(3), &w32(1), &w16(6), &[0, 0]].concat(); let platz = e.iter().take_while(|x| (if gross { u16::from_be_bytes([x[0], x[1]]) } else { u16::from_le_bytes([x[0], x[1]]) }) < 0x0112).count(); e.insert(platz, &neu);
    aus.extend(w16(n as u16 + 1)); for x in e { aus.extend(x) } aus.extend(t.get(ende..ende + 4).unwrap_or(&[0; 4])); aus[4..8].copy_from_slice(&w32(ort)); Some(aus)
}
/// Ausrichtung eines JPEG-Bilds (1 bis 8)
pub fn ausrichtung(d: &[u8]) -> image::metadata::Orientation {
    use image::ImageDecoder; image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(d)).ok().and_then(|mut l| l.orientation().ok()).unwrap_or(image::metadata::Orientation::NoTransforms)
}
#[cfg(test)]
mod tests {
    use super::*; use crate::art; use image::metadata::Orientation as O;
    fn probe() -> image::RgbImage { image::RgbImage::from_fn(6, 4, |x, y| image::Rgb([x as u8 * 40, y as u8 * 60, 9])) }
    fn als(b: &image::DynamicImage, f: image::ImageFormat) -> Vec<u8> { let mut v = std::io::Cursor::new(vec![]); b.write_to(&mut v, f).unwrap(); v.into_inner() }
    #[test] fn jpeg_verlustfrei_im_kreis() {
        let a = als(&probe().into(), image::ImageFormat::Jpeg); let mut d = a.clone(); let daten = |d: &[u8]| { let i = d.windows(2).position(|w| w == [0xff, 0xda]).unwrap(); d[i..].to_vec() };
        for soll in [O::Rotate90, O::Rotate180, O::Rotate270, O::NoTransforms, O::Rotate90] { d = jpeg(&d).unwrap(); assert_eq!(ausrichtung(&d), soll); assert_eq!(daten(&d), daten(&a)); image::load_from_memory(&d).unwrap(); }
    }
    #[test] fn exif_ohne_ausrichtung() {
        // Exif mit anderem Eintrag (0x0132 danach, 0x010f davor), beide Schreibweisen
        for gross in [true, false] {
            let w16 = |v: u16| if gross { v.to_be_bytes() } else { v.to_le_bytes() }; let w32 = |v: u32| if gross { v.to_be_bytes() } else { v.to_le_bytes() };
            let t = [if gross { &b"MM"[..] } else { b"II" }, &w16(42), &w32(8), &w16(2), &w16(0x010f), &w16(2), &w32(2), b"A\0\0\0", &w16(0x0132), &w16(2), &w32(2), b"B\0\0\0", &w32(0)].concat();
            let a = als(&probe().into(), image::ImageFormat::Jpeg); let l = (t.len() as u16 + 8).to_be_bytes(); let d = [&a[..2], &[0xff, 0xe1], &l, b"Exif\0\0", &t, &a[2..]].concat();
            assert_eq!(ausrichtung(&d), O::NoTransforms); let d = jpeg(&d).unwrap(); assert_eq!(ausrichtung(&d), O::Rotate90); assert_eq!(ausrichtung(&jpeg(&d).unwrap()), O::Rotate180);
        }
        assert!(tiff(b"MM\0\x2a\0\0\xff\xff").is_none()); assert!(jpeg(b"\xff\xd8\xff\xe1\xff\xff").is_err());
    }
    #[test] fn png_16bit_und_hintergrund() {
        let z = art::Zwischen::neu().unwrap(); let p = z.0.join("ä b.png"); let b = image::ImageBuffer::<image::Rgba<u16>, _>::from_fn(3, 2, |x, y| image::Rgba([x as u16 * 999, y as u16 * 777, 5, 65535])); std::fs::write(&p, als(&b.clone().into(), image::ImageFormat::Png)).unwrap(); std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o640)).unwrap();
        let k = z.0.join("k.png"); std::os::unix::fs::symlink(&p, &k).unwrap(); drehen(&k).unwrap(); assert!(std::fs::symlink_metadata(&k).unwrap().is_symlink());
        let n = image::open(&p).unwrap(); assert_eq!((n.width(), n.height(), n.color()), (2, 3, image::ColorType::Rgba16)); assert_eq!(n.to_rgba16().get_pixel(1, 0), b.get_pixel(0, 0)); assert_eq!(std::fs::metadata(&p).unwrap().mode() & 0o777, 0o640);
        let t = z.0.join("s/desktop.toml"); std::fs::create_dir(z.0.join("s")).unwrap(); std::fs::write(&t, "thema = \"dunkel\"\nfremd = 7\n[wetter]\nan = true\n").unwrap(); hintergrund_in(&t, &p).unwrap(); let x: toml::Table = std::fs::read_to_string(&t).unwrap().parse().unwrap();
        assert_eq!(x["hintergrund"].as_str(), p.to_str()); assert_eq!(x["hintergrund_dunkel"].as_str(), p.to_str()); assert!(x["fremd"].as_integer() == Some(7) && x["wetter"]["an"].as_bool() == Some(true) && x["thema"].as_str() == Some("dunkel"));
        std::fs::write(&t, "kaputt = [").unwrap(); assert!(hintergrund_in(&t, &p).is_err()); assert_eq!(std::fs::read_to_string(&t).unwrap(), "kaputt = [");
        std::fs::write(z.0.join("x.jpg"), "kein Bild").unwrap(); assert!(drehen(&z.0.join("x.jpg")).is_err()); assert_eq!(std::fs::read(z.0.join("x.jpg")).unwrap(), b"kein Bild"); assert_eq!(std::fs::read_dir(&z.0).unwrap().count(), 4);
    }
}
