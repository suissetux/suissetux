// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zeichnet die Grafikkarte selbst (Ende 0) oder rechnet nur der Prozessor (Ende 10)? Alles andere: nicht feststellbar (Ende 1).
//! Ohne Beschleunigung zeigt sway mit GL ein Bild an, bevor die Software-Grafik fertig ist, und es bliebe halb leer stehen. `oberflaeche` wählt dann pixman.
use std::{ffi::{CStr, CString, c_char, c_int, c_void}, fs, os::fd::AsRawFd, process::exit, ptr::{null, null_mut}};

type P = *mut c_void;
unsafe extern "C" { fn dlopen(name: *const c_char, art: c_int) -> P; fn dlsym(buch: P, name: *const c_char) -> P; }

/// Karte, an der der Bildschirm beim Start hängt, sonst die erste: dieselbe Wahl trifft sway
fn karte() -> Option<String> {
    let mut k: Vec<String> = fs::read_dir("/sys/class/drm").ok()?.flatten().filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.strip_prefix("card").is_some_and(|z| !z.is_empty() && z.bytes().all(|b| b.is_ascii_digit()))).collect();
    k.sort_by_key(|n| (n.len(), n.clone()));
    let start = |n: &String| fs::read_to_string(format!("/sys/class/drm/{n}/device/boot_vga")).is_ok_and(|t| t.trim() == "1");
    k.iter().find(|n| start(n)).or(k.first()).map(|n| format!("/dev/dri/{n}"))
}
fn software(name: &str) -> bool { let n = name.to_lowercase(); ["llvmpipe", "softpipe", "swrast", "software"].iter().any(|t| n.contains(t)) }

fn zeichner(pfad: &str) -> Option<String> {
    let geraet = fs::OpenOptions::new().read(true).write(true).open(pfad).ok()?;
    let buch = |n: &str| { let n = CString::new(n).ok()?; let b = unsafe { dlopen(n.as_ptr(), 2) }; (!b.is_null()).then_some(b) };
    let (gbm, egl, gl) = (buch("libgbm.so.1")?, buch("libEGL.so.1")?, buch("libGLESv2.so.2")?);
    // SAFETY: Die Unterschriften entsprechen den öffentlichen C-Schnittstellen von gbm, EGL 1.5 und GLES 2; jeder Zeiger wird vor dem Gebrauch geprüft
    macro_rules! ruf { ($b:expr, $n:literal, ($($t:ty),*) -> $r:ty) => {{ let z = unsafe { dlsym($b, $n.as_ptr()) }; if z.is_null() { return None } unsafe { std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(z) } }} }
    let g_neu = ruf!(gbm, c"gbm_create_device", (c_int) -> P);
    let e_anzeige = ruf!(egl, c"eglGetPlatformDisplay", (u32, P, *const isize) -> P);
    let e_start = ruf!(egl, c"eglInitialize", (P, *mut c_int, *mut c_int) -> u32);
    let e_art = ruf!(egl, c"eglBindAPI", (u32) -> u32);
    let e_umgebung = ruf!(egl, c"eglCreateContext", (P, P, P, *const c_int) -> P);
    let e_nimm = ruf!(egl, c"eglMakeCurrent", (P, P, P, P) -> u32);
    let g_text = ruf!(gl, c"glGetString", (u32) -> *const c_char);
    unsafe {
        let g = g_neu(geraet.as_raw_fd()); if g.is_null() { return None }
        let a = e_anzeige(0x31D7, g, null()); if a.is_null() || e_start(a, null_mut(), null_mut()) == 0 || e_art(0x30A0) == 0 { return None }
        // Umgebung ohne Bildformat und ohne Fläche, GLES 2, genau wie wlroots
        let u = e_umgebung(a, null_mut(), null_mut(), [0x3098, 2, 0x3038].as_ptr()); if u.is_null() || e_nimm(a, null_mut(), null_mut(), u) == 0 { return None }
        let t = g_text(0x1F01); if t.is_null() { return None }
        Some(CStr::from_ptr(t).to_string_lossy().into_owned())
    }
}

fn main() {
    let Some(k) = karte() else { println!("keine Karte"); exit(1) };
    match zeichner(&k) { Some(n) => { println!("{k}: {n}"); exit(if software(&n) { 10 } else { 0 }) } None => { println!("{k}: nicht feststellbar"); exit(1) } }
}

#[cfg(test)] mod test { use super::*;
    #[test] fn erkennt() { for n in ["llvmpipe (LLVM 19.1.7, 256 bits)", "softpipe", "Software Rasterizer"] { assert!(software(n)); }
        for n in ["AMD Radeon RX 9070 (radeonsi, navi48, LLVM 19.1.7)", "Mesa Intel(R) Arc(tm) Graphics", "NV192", "virgl (AMD)"] { assert!(!software(n)); } }
}
