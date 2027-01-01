// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! SDDM leitet die Meldungen der Sitzung in eine Datei im persönlichen Ordner. Lässt sie sich nicht schreiben, darf das die Anmeldung nicht verhindern
use std::{fs, process::{Command, Stdio}};

#[test] fn meldungen_ohne_platz_brechen_nichts_ab() {
    let o = std::env::temp_dir().join(format!("sitzung-voll-{}", std::process::id())); fs::create_dir_all(&o).unwrap(); let voll = || Stdio::from(fs::OpenOptions::new().write(true).open("/dev/full").unwrap());
    // Ohne Verbindung zu D-Bus endet die Sitzung gleich, aber erst nach mehreren Meldungen
    let r = Command::new(env!("CARGO_BIN_EXE_suissetux-sitzung")).env_clear().env("HOME", &o).env("XDG_RUNTIME_DIR", &o).env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nichts").env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nichts").stdin(Stdio::null()).stdout(voll()).stderr(voll()).status().unwrap();
    fs::remove_dir_all(&o).unwrap(); assert_eq!(r.code(), Some(0), "abgebrochen: {r}");
}
