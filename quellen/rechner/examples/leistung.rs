// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Misst ohne Fenster, wie lange ein Bild bei 5120x2160 im Programm braucht: `ICED_TEST_BACKEND=tiny-skia ./bauen run --release --example leistung`
//! Mit dem Wort „zeichnen“ dahinter samt Zeichnen und Zurücklesen des ganzen Bildes; so auch mit `ICED_TEST_BACKEND=wgpu` für die Grafikkarte.
use iced::{Point, Size, mouse, window}; use iced_test::Simulator; use std::time::Instant; use suicalc::{app::{App, Message}, einheiten::Gebiet, konfig::{Konfig, Kurve, Seite}, kurse::Kurse, stil};
fn sim(a: &App) -> Simulator<'_, Message> { Simulator::with_size(iced::Settings { default_font: stil::schrift(), ..Default::default() }, a.groesse, a.ganz()) }
fn mitte(mut v: Vec<f64>) -> String { v.sort_by(f64::total_cmp); format!("{:6.2} ms, längstes {:6.2} ms", v[v.len() / 2], v[v.len() - 1]) }
fn main() {
    let gross = Size::new(5120.0, 2100.0);
    for (name, s) in [("Standard", Seite::Standard), ("Wissenschaftlich", Seite::Wissenschaftlich), ("Programmierer", Seite::Programmierer), ("Länge", Seite::Konverter(Gebiet::Laenge)), ("Grafik", Seite::Grafik)] {
        let mut a = App::neu(Konfig { seite: s, kurven: ["2sin(x)", "x²-4", "1/x", "tan(x)"].map(|t| Kurve { text: t.into(), an: true }).to_vec(), ..Default::default() }, Kurse::default()); a.groesse = gross; let (mut rechnen, mut bauen) = (vec![], vec![]);
        for i in 0..40 {
            let p = Point::new(1500.0 + (i % 20) as f32 * 30.0, 900.0); let t = Instant::now();
            let m: Vec<Message> = { let mut u = sim(&a); u.point_at(p); u.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position: p }), iced::Event::Window(window::Event::RedrawRequested(Instant::now()))]); u.into_messages().collect() }; bauen.push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now(); for m in m { let _ = a.update(m); } if s == Seite::Grafik { let _ = a.update(Message::Schwenk(if i % 20 < 10 { 30.0 } else { -30.0 }, 0.0)); } rechnen.push(t.elapsed().as_secs_f64() * 1e3);
        }
        if std::env::args().any(|a| a == "zeichnen") {
            a.groesse = Size::new(2560.0, 1050.0); /* der Prüfstand zeichnet in doppelter Auflösung */ let t = a.f.thema(); let mut u = sim(&a); let mut v = vec![]; for i in 0..14 { u.point_at(Point::new(300.0 + i as f32 * 130.0, 450.0)); let z = Instant::now(); let _ = u.snapshot(&t); v.push(z.elapsed().as_secs_f64() * 1e3) } println!("{name:17} Zeichnen und Zurücklesen {}", mitte(v.split_off(4)));
        }
        println!("{name:17} Aufbau {}   Rechnen {}", mitte(bauen), mitte(rechnen));
    }
}
