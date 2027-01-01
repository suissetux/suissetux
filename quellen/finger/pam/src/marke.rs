// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Marke des Startdienstes: einmalig, kurzlebig, nur für diesen Benutzer. Sie wird in jedem Fall gelöscht.
use std::ffi::CString;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;

pub fn einloesen(uid: u32) -> bool { tresor::ordner(gemein::LAUF).is_some_and(|d| einloesen_in(&d, uid)) }

fn einloesen_in(d: &File, uid: u32) -> bool {
    let (Ok(marke), Ok(konf)) = (CString::new(gemein::MARKE), CString::new(gemein::ANMELDUNG)) else { return false };
    let f = unsafe { libc::openat(d.as_raw_fd(), marke.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC) };
    let f = (f >= 0).then(|| File::from(unsafe { OwnedFd::from_raw_fd(f) }));
    // Nur wer die Marke selbst entfernt hat, darf sie verwenden: So gilt sie auch bei zwei gleichzeitigen Anmeldungen nur einmal
    let weg = unsafe { libc::unlinkat(d.as_raw_fd(), marke.as_ptr(), 0) } == 0;
    unsafe { libc::unlinkat(d.as_raw_fd(), konf.as_ptr(), 0); }
    let Some(f) = f else { return false }; if !weg { return false }
    let Ok(m) = f.metadata() else { return false };
    if !m.is_file() || m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0 { return false }
    let mut t = Vec::with_capacity(64); if f.take(64).read_to_end(&mut t).is_err() { return false }
    gemein::seit_start().is_some_and(|jetzt| gemein::marke_gut(&t, uid, jetzt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tresor::ordner;
    use std::os::unix::fs::{PermissionsExt, symlink};
    #[test] fn einmal() {
        let o = std::env::temp_dir().join(format!("suissetux-marke-{}", std::process::id())); let _ = fs::remove_dir_all(&o); fs::create_dir(&o).unwrap();
        let s = o.to_str().unwrap(); fs::set_permissions(&o, fs::Permissions::from_mode(0o755)).unwrap(); assert!(ordner(s).is_none());
        fs::set_permissions(&o, fs::Permissions::from_mode(0o700)).unwrap(); let d = ordner(s).unwrap();
        let v = o.with_extension("verweis"); let _ = fs::remove_file(&v); symlink(&o, &v).unwrap(); assert!(ordner(v.to_str().unwrap()).is_none()); fs::remove_file(&v).unwrap();
        let (m, k) = (o.join("marke"), o.join("anmeldung.conf"));
        let lege = |t: &str, r: u32| { fs::write(&m, t).unwrap(); fs::set_permissions(&m, fs::Permissions::from_mode(r)).unwrap(); fs::write(&k, "x").unwrap() };
        let gut = || gemein::marke_schreiben(7, gemein::seit_start().unwrap());
        assert!(!einloesen_in(&d, 7)); lege(&gut(), 0o600); assert!(einloesen_in(&d, 7)); assert!(!m.exists() && !k.exists()); assert!(!einloesen_in(&d, 7));
        lege(&gut(), 0o600); assert!(!einloesen_in(&d, 8)); assert!(!m.exists()); lege(&gut(), 0o644); assert!(!einloesen_in(&d, 7)); assert!(!m.exists());
        lege(&gut(), 0o600); fs::rename(&m, o.join("m2")).unwrap(); symlink("m2", &m).unwrap(); assert!(!einloesen_in(&d, 7)); assert!(fs::symlink_metadata(&m).is_err());
        lege("", 0o600); assert!(!einloesen_in(&d, 7)); lege(&format!("{}{}", gut(), " ".repeat(99)), 0o600); assert!(!einloesen_in(&d, 7));
        fs::create_dir(&m).unwrap(); assert!(!einloesen_in(&d, 7)); fs::remove_dir_all(&o).unwrap();
    }
}
