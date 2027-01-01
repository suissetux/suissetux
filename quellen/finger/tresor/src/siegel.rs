// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Passwort versiegeln und öffnen mit systemd-creds
use crate::geheim::Geheim;
use crate::{helfer, ordner};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::Path;

const CREDS: &str = "/usr/bin/systemd-creds";
const TPM: &str = "/sys/class/tpmrm/tpmrm0";

pub fn oeffnen(uid: u32, g: &mut Geheim) -> bool {
    g.loeschen();
    let p = gemein::siegel(uid);
    if ordner(gemein::ABLAGE).is_none() { return false }
    if !fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0) { return false }
    let Some(p) = p.to_str() else { return false };
    let Some(n) = helfer::ausfuehren(&[CREDS, "decrypt", "--newline=no", &format!("--name=suissetux-finger-{uid}"), p, "-"], b"", Some(g.puffer())) else { g.loeschen(); return false };
    if !g.setze_laenge(n) { g.loeschen(); return false }
    true
}

/// Was aus dem Passwort wurde
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Abgelegt { Versiegelt, /// Es liegt bewusst nirgends: Der Finger meldet an, gespeicherte Passwörter öffnet erst das Passwort
    Ohne, Nein }

/// Darf der Finger dieses Konto anmelden, obwohl kein Passwort abgelegt ist? Nur, wo das Laufwerk offen ist und `versiegeln` es so vermerkt hat, also nach einer Anmeldung mit Passwort.
pub fn nur_finger(uid: u32) -> bool {
    ordner(gemein::ABLAGE).is_some() && fs::symlink_metadata(gemein::siegel(uid)).is_err() && !gemein::verschluesselt()
        && fs::symlink_metadata(gemein::ohne(uid)).is_ok_and(|m| m.is_file() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0)
}

/// Welcher Schlüssel schützt das Passwort? Der des Systems liegt als Datei auf dem Laufwerk: Allein genügt er nur, wenn das Laufwerk verschlüsselt ist.
/// Ohne Verschlüsselung und ohne TPM könnte jeder, der das Laufwerk ausbaut, das Passwort lesen. Dann wird es nicht abgelegt.
fn schluessel(tpm: bool, verschluesselt: bool) -> Option<&'static [&'static str]> { if tpm { Some(&["--with-key=host+tpm2", "--tpm2-pcrs=7"]) } else if verschluesselt { Some(&["--with-key=host"]) } else { None } }

pub fn versiegeln(uid: u32, geheim: &[u8]) -> Abgelegt {
    let _ = fs::DirBuilder::new().mode(0o700).create(gemein::ABLAGE);
    let Some(ablage) = ordner(gemein::ABLAGE) else { return Abgelegt::Nein };
    let (ziel, ohne, krypt) = (gemein::siegel(uid), gemein::ohne(uid), gemein::verschluesselt()); let neu = ziel.with_extension("cred.neu");
    let (Some(neu_t), name) = (neu.to_str(), format!("--name=suissetux-finger-{uid}")) else { return Abgelegt::Nein };
    let _ = fs::remove_file(&neu);
    let gut = schluessel(Path::new(TPM).exists(), krypt).is_some_and(|k| {
        let mut a = vec![CREDS, "encrypt", &name]; a.extend(k); a.extend(["-", neu_t]);
        helfer::ausfuehren(&a, geheim, None).is_some() && fs::set_permissions(&neu, fs::Permissions::from_mode(0o600)).is_ok() && fs::rename(&neu, &ziel).is_ok()
    });
    if !gut { let _ = fs::remove_file(&neu); let _ = fs::remove_file(&ziel); } // lieber keines als ein veraltetes
    let r = if gut || krypt { let _ = fs::remove_file(&ohne); if gut { Abgelegt::Versiegelt } else { Abgelegt::Nein } } else if ohne.is_file() || gemein::schreibe(&ohne, "Kein Passwort abgelegt\n").is_ok() { Abgelegt::Ohne } else { Abgelegt::Nein };
    let _ = ablage.sync_all();
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn schluesselwahl() { assert_eq!(schluessel(false, false), None, "nie lesbar auf einem offenen Laufwerk"); assert_eq!(schluessel(false, true), Some(&["--with-key=host"][..])); for k in [true, false] { assert_eq!(schluessel(true, k).unwrap()[0], "--with-key=host+tpm2") } }
}
