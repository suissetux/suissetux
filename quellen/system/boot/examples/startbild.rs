// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! startbild <bilderordner> <breite> <hoehe> <ziel.png>: Startbild für das Installationsmedium.  SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../src/startbild.rs"] #[allow(dead_code)] mod startbild;
use std::path::Path;
fn main() { let a: Vec<String> = std::env::args().skip(1).collect(); let z = |i: usize| a[i].parse().expect("Zahl"); startbild::speichern(&startbild::zeichnen(Path::new(&a[0]), z(1), z(2)).unwrap(), (z(1), z(2)), Path::new(&a[3])).unwrap(); }
