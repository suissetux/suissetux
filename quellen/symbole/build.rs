// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Macht aus `bilder/<satz>/<gruppe>/*.svg` die Tabellen für lib.rs. Eine Gruppe ist nur dabei, wenn das Programm ihr Merkmal einschaltet
use std::{env, fs, path::Path};
const GRUPPEN: [&str; 8] = ["dialoge", "einstellungen", "kalender", "rechner", "scanner", "schale", "systeminfo", "thema"];
fn main() {
    let hier = env::var("CARGO_MANIFEST_DIR").unwrap(); let mut aus = String::new(); println!("cargo::rerun-if-changed=build.rs");
    for satz in ["kiesel", "klassisch"] {
        let mut v = vec![];
        for g in GRUPPEN.iter().filter(|g| env::var_os(format!("CARGO_FEATURE_{}", g.to_uppercase())).is_some()) {
            let o = Path::new(&hier).join("bilder").join(satz).join(g); println!("cargo::rerun-if-changed={}", o.display());
            for d in fs::read_dir(&o).unwrap_or_else(|e| panic!("{}: {e}", o.display())) {
                let n = d.unwrap().file_name().into_string().unwrap(); let Some(k) = n.strip_suffix(".svg") else { continue };
                println!("cargo::rerun-if-changed={}", o.join(&n).display()); v.push((format!("{g}/{k}"), format!("/bilder/{satz}/{g}/{n}")));
            }
        }
        v.sort(); aus += &format!("static {}: &[(&str, &[u8])] = &[\n", satz.to_uppercase());
        for (k, p) in v { aus += &format!("    ({k:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {p:?}))),\n") }
        aus += "];\n";
    }
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("bilder.rs"), aus).unwrap();
}
