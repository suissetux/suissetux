// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! „Bildschirm freigeben“ mit dem Portal von Debian 13 (Plasma 6.3) und unserem neueren KWin.
//!
//! Das Portal bestellt die Aufnahme in der Fassung, die der Desktop anbietet, statt in der, die es selbst kennt. Ab Fassung 6 schickt KWin eine Nachricht mehr;
//! das Portal kennt sie nicht, und die Verbindung bricht beim Anklicken des Bildschirms ab. Diese kleine Bibliothek steht nur vor dem Portal
//! (`plasma-xdg-desktop-portal-kde.service.d`) und nennt ihm höchstens die Fassung 5. Alles andere reicht sie unverändert weiter; ein neueres Portal braucht sie nicht mehr.
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::OnceLock;

type Zeiger = *mut c_void;
type Neu = unsafe extern "C" fn(Zeiger, Zeiger, u32, *const c_char, u32);
type Weg = unsafe extern "C" fn(Zeiger, Zeiger, u32);
type Anmelden = unsafe extern "C" fn(Zeiger, *const c_void, Zeiger) -> c_int;
type Klasse = unsafe extern "C" fn(Zeiger) -> *const c_char;

unsafe extern "C" {
    fn dlsym(buch: Zeiger, name: *const c_char) -> Zeiger;
    fn unsetenv(name: *const c_char) -> c_int;
}
/// RTLD_NEXT: die nächste Bibliothek nach dieser, also das echte libwayland
const NAECHSTE: Zeiger = -1_isize as Zeiger;

/// Aufbau wie `wl_registry_listener` aus dem Wayland-Protokoll
#[repr(C)]
struct Hoerer {
    neu: Neu,
    weg: Weg,
}
/// Wer eigentlich zuhört
struct Auftrag {
    hoerer: *const Hoerer,
    daten: Zeiger,
}
static HOERER: Hoerer = Hoerer { neu, weg };

fn fassung(name: &CStr, angeboten: u32) -> u32 {
    if name == c"zkde_screencast_unstable_v1" { angeboten.min(5) } else { angeboten }
}

// SAFETY (beide): `daten` ist der Auftrag aus `wl_proxy_add_listener`, der nie freigegeben wird; der Name kommt von libwayland und endet mit 0
unsafe extern "C" fn neu(daten: Zeiger, liste: Zeiger, nr: u32, name: *const c_char, version: u32) {
    unsafe {
        let a = &*(daten as *const Auftrag);
        ((*a.hoerer).neu)(a.daten, liste, nr, name, if name.is_null() { version } else { fassung(CStr::from_ptr(name), version) })
    }
}
unsafe extern "C" fn weg(daten: Zeiger, liste: Zeiger, nr: u32) {
    unsafe {
        let a = &*(daten as *const Auftrag);
        ((*a.hoerer).weg)(a.daten, liste, nr)
    }
}

fn echt() -> Option<(Anmelden, Klasse)> {
    static ECHT: OnceLock<Option<(Anmelden, Klasse)>> = OnceLock::new();
    // SAFETY: Die Unterschriften entsprechen wayland-client-core.h; ein fehlendes Symbol ergibt None
    *ECHT.get_or_init(|| unsafe {
        let (a, k) = (dlsym(NAECHSTE, c"wl_proxy_add_listener".as_ptr()), dlsym(NAECHSTE, c"wl_proxy_get_class".as_ptr()));
        if a.is_null() || k.is_null() { None } else { Some((std::mem::transmute::<Zeiger, Anmelden>(a), std::mem::transmute::<Zeiger, Klasse>(k))) }
    })
}

/// Steht im Portal vor der gleichnamigen Funktion von libwayland-client
///
/// # Safety
/// Wie dort: `objekt` ist ein gültiges Objekt, `hoerer` die Liste seiner Empfänger
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wl_proxy_add_listener(objekt: Zeiger, hoerer: *const c_void, daten: Zeiger) -> c_int {
    let Some((anmelden, klasse)) = echt() else { return -1 };
    unsafe {
        let k = klasse(objekt);
        if hoerer.is_null() || k.is_null() || CStr::from_ptr(k) != c"wl_registry" {
            return anmelden(objekt, hoerer, daten);
        }
        // Lebt so lange wie das Portal; davon gibt es nur eine Handvoll
        let auftrag = Box::into_raw(Box::new(Auftrag { hoerer: hoerer as *const Hoerer, daten }));
        let r = anmelden(objekt, &raw const HOERER as *const c_void, auftrag as Zeiger);
        if r != 0 {
            drop(Box::from_raw(auftrag));
        }
        r
    }
}

/// Programme, die das Portal startet, erben diese Bibliothek nicht
extern "C" fn anfang() {
    unsafe { unsetenv(c"LD_PRELOAD".as_ptr()) };
}
#[used]
#[unsafe(link_section = ".init_array")]
static ANFANG: extern "C" fn() = anfang;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nur_die_aufnahme_wird_gedeckelt() {
        assert_eq!((fassung(c"zkde_screencast_unstable_v1", 6), fassung(c"zkde_screencast_unstable_v1", 4), fassung(c"wl_compositor", 6)), (5, 4, 6));
    }
    #[test]
    fn reicht_alles_weiter() {
        unsafe extern "C" fn n(d: Zeiger, _: Zeiger, nr: u32, _: *const c_char, v: u32) {
            unsafe { (*(d as *mut Vec<(u32, u32)>)).push((nr, v)) }
        }
        unsafe extern "C" fn w(d: Zeiger, _: Zeiger, nr: u32) {
            unsafe { (*(d as *mut Vec<(u32, u32)>)).push((nr, 0)) }
        }
        let mut v: Vec<(u32, u32)> = vec![];
        let h = Hoerer { neu: n, weg: w };
        let a = Auftrag { hoerer: &h, daten: &raw mut v as Zeiger };
        let d = &raw const a as Zeiger;
        unsafe {
            neu(d, std::ptr::null_mut(), 7, c"zkde_screencast_unstable_v1".as_ptr(), 9);
            neu(d, std::ptr::null_mut(), 8, c"wl_seat".as_ptr(), 9);
            weg(d, std::ptr::null_mut(), 7);
        }
        assert_eq!(v, [(7, 5), (8, 9), (7, 0)]);
    }
}
