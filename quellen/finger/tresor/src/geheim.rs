// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Speicher für das Passwort: eine eigene Seite, die nie ausgelagert und nie in Absturzabbilder geschrieben wird. Beim Verlassen mit Nullen überschrieben, auch nach einem Fehler.
use zeroize::Zeroize;

pub const MAX: usize = 1024;
const SEITE: usize = 4096;

pub struct Geheim { seite: *mut u8, laenge: usize }
impl Geheim {
    pub fn neu() -> Option<Geheim> {
        let s = unsafe { libc::mmap(std::ptr::null_mut(), SEITE, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
        if s == libc::MAP_FAILED { return None }
        // Wie bisher: Gelingt das Festhalten nicht (Speichergrenze), geht es trotzdem weiter
        unsafe { libc::mlock(s, SEITE); libc::madvise(s, SEITE, libc::MADV_DONTDUMP); libc::madvise(s, SEITE, libc::MADV_DONTFORK); }
        Some(Geheim { seite: s.cast(), laenge: 0 })
    }
    /// Platz zum Füllen: eins mehr als erlaubt, damit zu lange Antworten auffallen. Der Rest der Seite bleibt null.
    pub fn puffer(&mut self) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(self.seite, MAX + 1) } }
    pub fn setze_laenge(&mut self, n: usize) -> bool { let gut = n <= MAX; self.laenge = if gut { n } else { 0 }; gut }
    pub fn bytes(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.seite, self.laenge) } }
    pub fn leer(&self) -> bool { self.laenge == 0 }
    pub fn zeiger(&self) -> *const u8 { self.seite }
    pub fn loeschen(&mut self) { self.laenge = 0; unsafe { std::slice::from_raw_parts_mut(self.seite, SEITE) }.zeroize() }
}
impl Drop for Geheim { fn drop(&mut self) { self.loeschen(); unsafe { libc::munmap(self.seite.cast(), SEITE); } } }

/// Vergleich, dessen Dauer nichts über den Inhalt verrät
pub fn gleich(a: &[u8], b: &[u8]) -> bool {
    let mut d = u8::from(a.len() != b.len());
    for (x, y) in a.iter().zip(b) { d = std::hint::black_box(d | (x ^ y)) }
    d == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn vergleich() { assert!(gleich(b"", b"") && gleich(b"abc", b"abc")); for (a, b) in [(&b"abc"[..], &b"abd"[..]), (b"abc", b"ab"), (b"", b"a"), (b"a", b"")] { assert!(!gleich(a, b)) } }
    #[test] fn speicher() {
        let mut g = Geheim::neu().unwrap(); assert!(g.leer()); g.puffer()[..3].copy_from_slice(b"abc"); assert!(g.setze_laenge(3)); assert_eq!(g.bytes(), b"abc");
        assert!(!g.setze_laenge(MAX + 1) && g.leer()); g.puffer()[..3].copy_from_slice(b"abc"); g.loeschen(); assert!(g.puffer().iter().all(|b| *b == 0));
    }
}
