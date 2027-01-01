// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Eingebettete Unterschrift (GnuPG) eines AppImage. Nur wenige Hersteller unterschreiben; wer es einmal tat, muss es bei jeder neuen Fassung mit
//! demselben Schlüssel tun. Unterschrieben ist die Prüfsumme der Datei, in der die Abschnitte mit Schlüssel und Unterschrift leer sind.
use crate::lesen::{abschnitt, hex, kopf};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, os::unix::fs::DirBuilderExt, path::Path, process::{Command, Stdio}};

fn summen(p: &Path) -> Option<[String; 2]> {
    let mut f = File::open(p).ok()?; let k = kopf(&f).ok()?;
    let weg: Vec<(u64, u64)> = [".sha256_sig", ".sig_key"].iter().filter_map(|n| k.teile.get(*n)).map(|(o, l)| (*o, o + l)).collect();
    // Die Werkzeuge der AppImage-Leute füllen mit Nullen, ältere lassen die Abschnitte aus: Beides gilt
    let (mut null, mut ohne) = (Sha256::new(), Sha256::new()); let (mut b, mut ort) = (vec![0u8; 1 << 16], 0u64);
    loop {
        let n = f.read(&mut b).ok()?; if n == 0 { break }
        let mut bleibt: Vec<u8> = Vec::with_capacity(n);
        for (i, x) in b[..n].iter_mut().enumerate() { let o = ort + i as u64; if o < weg.iter().map(|w| w.1).max().unwrap_or(0) && weg.iter().any(|(a, e)| (*a..*e).contains(&o)) { *x = 0 } else { bleibt.push(*x) } }
        null.update(&b[..n]); ohne.update(&bleibt); ort += n as u64;
    }
    Some([hex(&null.finalize()), hex(&ohne.finalize())])
}
/// Fingerabdruck des Schlüssels, wenn die Unterschrift gilt
pub fn schluessel(p: &Path) -> Option<String> {
    let f = File::open(p).ok()?; let k = kopf(&f).ok()?; let (s, u) = (abschnitt(&f, &k.teile, ".sig_key"), abschnitt(&f, &k.teile, ".sha256_sig"));
    if s.is_empty() || u.is_empty() { return None }
    let o = std::env::temp_dir().join(format!("suisoftware-gpg-{}-{:x}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos()));
    std::fs::DirBuilder::new().mode(0o700).create(&o).ok()?;
    let r = (|| {
        let (ks, ku, kd) = (o.join("schluessel"), o.join("unterschrift"), o.join("summe")); std::fs::write(&ks, s).ok()?; std::fs::write(&ku, u).ok()?;
        let gpg = || { let mut c = Command::new("/usr/bin/gpg"); c.args(["--batch", "--no-tty", "--no-autostart", "--homedir"]).arg(&o).stdin(Stdio::null()).stderr(Stdio::null()); c };
        if !gpg().arg("--import").arg(&ks).stdout(Stdio::null()).status().ok()?.success() { return None }
        summen(p)?.iter().find_map(|h| {
            std::fs::write(&kd, h).ok()?; let a = gpg().args(["--status-fd", "1", "--verify"]).arg(&ku).arg(&kd).output().ok()?; if !a.status.success() { return None }
            String::from_utf8_lossy(&a.stdout).lines().find_map(|z| z.strip_prefix("[GNUPG:] VALIDSIG ")).and_then(|z| z.split(' ').next_back()).filter(|f| f.len() >= 40 && f.bytes().all(|b| b.is_ascii_hexdigit())).map(String::from)
        })
    })();
    let _ = std::fs::remove_dir_all(&o); r
}
