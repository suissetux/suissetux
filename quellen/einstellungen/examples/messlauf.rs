// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Misst die Rechenzeit je Bild mit Beispieldaten (nur für Messungen, kommt in kein Paket).
//! messlauf <seite> [hell|dunkel]; Bedienung von aussen (werkzeug/eingabe). SIGTERM beendet, vorher steht das Ergebnis auf der Ausgabe.
#[path = "../tests/beispiel/mod.rs"] mod beispiel;
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, widget::{Operation, Tree, tree}};
use iced::{Element, Event, Length, Rectangle, Size, Theme, Vector, window};
use std::{sync::Mutex, time::Instant};
use suieinstellungen::{app::{App, Message}, daten::*, stil};
type R = iced::Renderer;
static WERTE: Mutex<Vec<(Instant, f64, f64)>> = Mutex::new(Vec::new());
static RAD: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("RAD").is_some());
fn uhr(p: rustix::time::ClockId) -> f64 { let t = rustix::time::clock_gettime(p); t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6 }
struct Mess<'a>(Element<'a, Message>);
impl Widget<Message, Theme, R> for Mess<'_> {
    fn tag(&self) -> tree::Tag { self.0.as_widget().tag() }
    fn state(&self) -> tree::State { self.0.as_widget().state() }
    fn children(&self) -> Vec<Tree> { self.0.as_widget().children() }
    fn diff(&self, t: &mut Tree) { self.0.as_widget().diff(t) }
    fn size(&self) -> Size<Length> { self.0.as_widget().size() }
    fn layout(&mut self, t: &mut Tree, r: &R, l: &layout::Limits) -> layout::Node { self.0.as_widget_mut().layout(t, r, l) }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &R, o: &mut dyn Operation) { self.0.as_widget_mut().operate(t, l, r, o) }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &R, cb: &mut dyn Clipboard, s: &mut Shell<'_, Message>, v: &Rectangle) {
        if let Event::Window(window::Event::RedrawRequested(_)) = e { WERTE.lock().unwrap().push((Instant::now(), uhr(rustix::time::ClockId::ThreadCPUTime), uhr(rustix::time::ClockId::ProcessCPUTime))) }
        // RAD=1: rollt von selbst, alle sechs Bilder eine Raste, 20 abwärts und 20 aufwärts
        let c = if *RAD { mouse::Cursor::Available(iced::Point::new(l.bounds().width * 0.6, l.bounds().height * 0.6)) } else { c };
        if *RAD && matches!(e, Event::Window(window::Event::RedrawRequested(_))) { let n = WERTE.lock().unwrap().len(); s.request_redraw();
            if n % 6 == 0 { let y = if n / 120 % 2 == 0 { -1.0 } else { 1.0 }; let mut m = vec![]; let mut eigene = Shell::new(&mut m); self.0.as_widget_mut().update(t, &Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y } }), l, c, r, cb, &mut eigene, v); s.merge(eigene, |m| m) } }
        self.0.as_widget_mut().update(t, e, l, c, r, cb, s, v)
    }
    fn draw(&self, t: &Tree, r: &mut R, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) { self.0.as_widget().draw(t, r, th, st, l, c, v) }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &R) -> mouse::Interaction { self.0.as_widget().mouse_interaction(t, l, c, v, r) }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &R, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, Message, Theme, R>> { self.0.as_widget_mut().overlay(t, l, r, v, tr) }
}
fn view(a: &App) -> Element<'_, Message> { Element::new(Mess(a.view())) }
fn auswerten() {
    let v = WERTE.lock().unwrap(); let von: usize = std::env::var("AB").ok().and_then(|n| n.parse().ok()).unwrap_or(10); if v.len() < von + 3 { println!("zu wenig Bilder: {}", v.len()); return }
    let mut faden: Vec<f64> = v[von..].windows(2).map(|w| w[1].1 - w[0].1).collect(); let mut alle: Vec<f64> = v[von..].windows(2).map(|w| w[1].2 - w[0].2).collect(); let dauer = (v[v.len() - 1].0 - v[von].0).as_secs_f64();
    let mut abstand: Vec<f64> = v[von..].windows(2).map(|w| (w[1].0 - w[0].0).as_secs_f64() * 1e3).collect(); for x in [&mut faden, &mut alle, &mut abstand] { x.sort_by(f64::total_cmp) }
    let q = |x: &[f64], p: f64| x[((x.len() - 1) as f64 * p) as usize]; let z = |x: &[f64]| format!("Mitte {:5.2}  95 % {:5.2}  längstes {:6.2} ms", q(x, 0.5), q(x, 0.95), q(x, 1.0));
    println!("Bilder {} in {dauer:.2} s\n  Hauptfaden  {}\n  alle Fäden  {}\n  Abstand     {}", faden.len(), z(&faden), z(&alle), z(&abstand));
}
/// TUN=1: Taten wirklich ausführen und danach auslesen; nur in der Messumgebung, denn sie ändern den Desktop
fn taten() {
    use suieinstellungen::dienste::{self, bild}; let rt = tokio::runtime::Runtime::new().unwrap(); let datei = |n: &str| std::fs::read_to_string(kern::konfig_ordner().join(n)).unwrap_or_default(); let mal = Instant::now(); println!("{} Schriften {:?} in {:.0} ms", dienste::schriften::alle().len(), dienste::schriften::alle().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), mal.elapsed().as_secs_f64() * 1e3);
    let tun = |t: Tat| { let s = format!("{t:?}"); let j = Instant::now(); let r = rt.block_on(dienste::tun(t)); println!("{s}: {} ({:.0} ms)", r.map_or_else(|e| e.to_string(), |_| "gut".into()), j.elapsed().as_secs_f64() * 1e3) };
    for t in [Tat::Textgroesse(150), Tat::SchriftArt(Schriftort::Programme, "DejaVu Sans".into()), Tat::SchriftGroesse(Schriftort::Programme, 120), Tat::SchriftArt(Schriftort::Code, "Gibt Es Nicht".into()), Tat::SchriftGroesse(Schriftort::Menue, 130), Tat::Symbole(Ort::Info, Symbolgroesse::Gross), Tat::Symbole(Ort::Dateien, Symbolgroesse::Gross), Tat::Tempo(Tempo::Schnell)] { tun(t) }
    for n in ["kdeglobals", "suissetux/desktop.toml", "dolphinrc", "gtk-3.0/settings.ini"] { println!("--- {n}\n{}", datei(n)) } tun(Tat::SchriftenAbWerk); for n in ["kdeglobals", "suissetux/desktop.toml", "dolphinrc", "gtk-3.0/settings.ini"] { println!("--- {n}\n{}", datei(n)) }
    let da = tokio::runtime::Runtime::new().unwrap().block_on(bild::da()); println!("Effekt da: {da}"); let f = |k, g| Farbe { kontrast: k, gamma: g }; tun(Tat::Farbe { anschluss: "Virtual-0".into(), neu: f(140, 70), alt: f(100, 100), hdr: true }); println!("{:?}\n{}", bild::lesen("Virtual-0"), datei("kwinrc")); tun(Tat::Farbe { anschluss: "Virtual-0".into(), neu: f(100, 100), alt: f(140, 70), hdr: true }); println!("{}", datei("kwinrc"));
}
fn main() {
    // Der Wächter ist eine Kopie dieses Programms
    let w: Vec<String> = std::env::args().skip(1).collect(); if w.first().is_some_and(|w| w == "--waechter") { std::process::exit(suieinstellungen::dienste::anzeige::wache(&w[1..])) }
    if std::env::var_os("TUN").is_some() { return taten() }
    suieinstellungen::umgebung::einrichten();
    let a: Vec<String> = std::env::args().skip(1).collect(); let seite = a.first().and_then(|s| Seite::aus(s)).unwrap_or(Seite::Bildschirm); let dunkel = a.iter().any(|x| x == "dunkel");
    let ende: f32 = std::env::var("ENDE").ok().and_then(|n| n.parse().ok()).unwrap_or(6.0); std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs_f32(ende)); auswerten(); std::process::exit(0) });
    let fenster = iced::window::Settings { size: Size::new(1120.0, 780.0), maximized: std::env::var_os("KLEIN").is_none(), ..Default::default() };
    let mut b = iced::application(move || { /* ECHT=1: mit den wirklichen Diensten, für Start, Speicher und Leerlauf */ if std::env::var_os("ECHT").is_some() { return App::start(Some(seite), None) } let mut a = App::neu(seite); a.trocken = true; a.d = beispiel::beispiel(); beispiel::lang(&mut a.d); if dunkel { a.f = stil::Farben::neu(true); a.d.aussehen.as_mut().unwrap().dunkel = true } if seite == Seite::Aussehen { beispiel::mit_bildern(&mut a) } if std::env::var_os("LISTE").is_some() { a.schriftarten = suieinstellungen::dienste::schriften::alle(); println!("{} Schriften", a.schriftarten.len()); let _ = a.update(Message::WahlAuf(suieinstellungen::app::Feld::Schrift(Schriftort::Programme), Rectangle { x: 700.0, y: 100.0, width: 240.0, height: 38.0 })); } (a, iced::Task::none()) }, App::update, view).title(App::titel).theme(App::thema).scale_factor(App::faktor).subscription(App::subscription).default_font(stil::schrift()).antialiasing(true).window(fenster);
    for n in ["Regular", "Medium", "SemiBold", "Bold"] { if let Ok(f) = std::fs::read(format!("/probe/schrift/Figtree-{n}.ttf")) { b = b.font(f) } }
    b.run().unwrap();
}
