// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Nur für Tests in der VM: schickt eine Anfrage (JSON von der Standardeingabe) an den Installationsdienst und gibt alle Antworten aus.
use std::io::{BufRead, BufReader, Read, Write};
fn main() -> std::io::Result<()> {
    let mut t = String::new(); std::io::stdin().read_to_string(&mut t)?;
    let mut a: protokoll::Anfrage = serde_json::from_str(&t).map_err(std::io::Error::other)?;
    // Zustimmen wie der Benutzer in der Oberfläche; mit OHNE_HINWEISE=1 muss der Dienst ablehnen
    if let protokoll::Anfrage::Installieren(i) = &mut a && std::env::var_os("OHNE_HINWEISE").is_none() { i.hinweise = herkunft::fassung() }
    let mut s = std::os::unix::net::UnixStream::connect(protokoll::SOCKEL)?; serde_json::to_writer(&mut s, &a)?; s.write_all(b"\n")?;
    for z in BufReader::new(s).lines() { let z = z?; println!("{z}"); if z.starts_with("{\"Fehler\"") { std::process::exit(1) } }
    Ok(())
}
