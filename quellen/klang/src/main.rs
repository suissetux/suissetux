// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-klang <zielordner>: schreibt das Klangthema „suissetux“ (WAV-Dateien und die üblichen Namen als Verweise)
use std::{fs, os::unix::fs::symlink, path::Path};
fn main() -> std::io::Result<()> {
    let Some(ziel) = std::env::args().nth(1) else { eprintln!("suissetux-klang <zielordner>"); std::process::exit(2) };
    let stereo = Path::new(&ziel).join("stereo"); fs::create_dir_all(&stereo)?;
    for (n, alias) in klang::ALIAS {
        let b = klang::klang(n).expect("Klang fehlt"); fs::write(stereo.join(format!("{n}.wav")), b.wav())?; println!("{n}: {:.2} s", b.sekunden());
        for a in alias { let p = stereo.join(format!("{a}.wav")); let _ = fs::remove_file(&p); symlink(format!("{n}.wav"), p)? }
    }
    fs::write(Path::new(&ziel).join("index.theme"), "[Sound Theme]\nName=SuisseTux\nComment=Klänge von SuisseTux\nInherits=freedesktop\nDirectories=stereo\n\n[stereo]\nOutputProfile=stereo\n")
}
