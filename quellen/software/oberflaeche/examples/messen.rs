// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Misst das echte Fenster auf der Grafikkarte: Zeit je Bild und Rechenzeit beim Rollen, Seitenwechsel, Dialog und im Leerlauf.
//! Läuft in `werkzeug/gpu-probe` (siehe test/messen.sh). ICED_PRESENT_MODE=immediate löst das Zeichnen vom Takt des Bildschirms.
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Task, Theme, Vector, advanced::{self, Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, widget::{Operation, Tree, tree}}, window};
use std::{cell::RefCell, sync::Arc, time::{Duration, Instant}};
use suisoftware::{app::{Daten, Laden, Message, Seite}, bus::Ruf, umgebung::Aussehen};
use kern::{flatpak::Eintrag, katalog::Bereich};

type El<'a> = Element<'a, Message>;
fn cpu() -> f64 { let u = rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime); u.tv_sec as f64 * 1e3 + u.tv_nsec as f64 / 1e6 }

/// Nur der Faden, der zeichnet: Logos lesen andere
fn faden() -> f64 { let u = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime); u.tv_sec as f64 * 1e3 + u.tv_nsec as f64 / 1e6 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Szene { Warten, Rollen(&'static str), Seiten, Dialog, Leerlauf(&'static str), Ende }
const PLAN: &[(Szene, f32)] = &[(Szene::Warten, 2.5), (Szene::Rollen("Entdecken"), 3.0), (Szene::Rollen("Installiert"), 3.0), (Szene::Rollen("Bereich, lange Liste"), 5.0), (Szene::Rollen("Updates"), 3.0), (Szene::Seiten, 5.0), (Szene::Dialog, 3.0), (Szene::Leerlauf("Updates"), 6.0), (Szene::Leerlauf("Entdecken"), 10.0), (Szene::Ende, 0.0)];
struct Mess { i: usize, seit: Instant, cpu: f64, bilder: Vec<f32>, innen: Vec<f32>, rechnen: Vec<f32>, cpu_vorher: f64, start: Option<Instant>, vorher: Option<Instant>, schritt: u32, letzte: Instant }
thread_local!(static M: RefCell<Mess> = RefCell::new(Mess { i: 0, seit: Instant::now(), cpu: 0.0, bilder: vec![], innen: vec![], rechnen: vec![], cpu_vorher: 0.0, start: None, vorher: None, schritt: 0, letzte: Instant::now() }));

fn bericht(s: Szene, m: &Mess) {
    let st = |v: &[f32]| { let mut v = v.to_vec(); v.sort_by(f32::total_cmp); if v.is_empty() { return "–".to_string() } format!("Mittel {:.2}, 95 % {:.2}, 99 % {:.2}, max {:.2} ms", v.iter().sum::<f32>() / v.len() as f32, v[v.len() * 95 / 100], v[v.len() * 99 / 100], v[v.len() - 1]) };
    let (n, t) = (m.bilder.len().max(1), m.seit.elapsed().as_secs_f64());
    let c = cpu() - m.cpu;
    println!("{s:?}: {} Bilder in {t:.1} s | Abstand {} | update+draw {} | Zeichenfaden je Bild {} (alle Fäden {:.2}), {:.1} % eines Kerns", m.bilder.len(), st(&m.bilder), st(&m.innen), st(&m.rechnen), c / n as f64, c / t / 10.0);
}
struct Messer<'a>(El<'a>);
impl Widget<Message, Theme, Renderer> for Messer<'_> {
    fn tag(&self) -> tree::Tag { tree::Tag::stateless() }
    fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.0)] }
    fn diff(&self, t: &mut Tree) { t.diff_children(std::slice::from_ref(&self.0)) }
    fn size(&self) -> Size<Length> { self.0.as_widget().size() }
    fn layout(&mut self, t: &mut Tree, r: &Renderer, g: &layout::Limits) -> layout::Node { self.0.as_widget_mut().layout(&mut t.children[0], r, g) }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &Renderer, o: &mut dyn Operation) { self.0.as_widget_mut().operate(&mut t.children[0], l, r, o) }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &Renderer) -> advanced::mouse::Interaction { self.0.as_widget().mouse_interaction(&t.children[0], l, c, v, r) }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &Renderer, v: &Rectangle, d: Vector) -> Option<overlay::Element<'b, Message, Theme, Renderer>> { self.0.as_widget_mut().overlay(&mut t.children[0], l, r, v, d) }
    fn draw(&self, t: &Tree, r: &mut Renderer, th: &Theme, st: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) {
        self.0.as_widget().draw(&t.children[0], r, th, st, l, c, v);
        M.with_borrow_mut(|m| if let Some(s) = m.start.take() { m.innen.push(s.elapsed().as_secs_f32() * 1e3) });
    }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, z: mouse::Cursor, r: &Renderer, c: &mut dyn Clipboard, s: &mut Shell<'_, Message>, v: &Rectangle) {
        let bild = matches!(e, Event::Window(window::Event::RedrawRequested(_)));
        if bild { M.with_borrow_mut(|m| { let j = Instant::now(); m.start = Some(j); if let Some(x) = m.vorher.replace(j) { m.bilder.push((j - x).as_secs_f32() * 1e3); m.rechnen.push((faden() - m.cpu_vorher) as f32) } m.cpu_vorher = faden() }) }
        self.0.as_widget_mut().update(&mut t.children[0], e, l, z, r, c, s, v);
        if !bild { return }
        M.with_borrow_mut(|m| {
            let (szene, dauer) = PLAN[m.i];
            if m.seit.elapsed().as_secs_f32() > dauer {
                if szene != Szene::Warten { bericht(szene, m) }
                m.i += 1;
                match PLAN[m.i].0 {
                    Szene::Ende => {
                        let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
                        println!("Fenster {:.0} x {:.0}, Speicher: {}", l.bounds().width, l.bounds().height, s.lines().filter(|z| z.starts_with("VmHWM") || z.starts_with("VmRSS")).collect::<Vec<_>>().join(" "));
                        std::process::exit(0)
                    }
                    Szene::Rollen(w) | Szene::Leerlauf(w) => s.publish(Message::Zu(match w { "Entdecken" => Seite::Entdecken, "Installiert" => Seite::Installiert, "Updates" => Seite::Updates, _ => Seite::Bereich(Bereich::Technik) })),
                    _ => {}
                }
                (m.seit, m.cpu, m.schritt, m.vorher, m.letzte) = (Instant::now(), cpu(), 0, None, Instant::now());
                m.bilder.clear(); m.rechnen.clear(); m.innen.clear();
                s.request_redraw();
                return
            }
            match szene {
                Szene::Leerlauf(_) | Szene::Warten => { s.request_redraw_at(m.seit + Duration::from_secs_f32(dauer + 0.02)); }
                _ => s.request_redraw(),
            }
            // Ein Rädchen alle 60 ms, die lange Liste nur abwärts
            if let Szene::Rollen(w) = szene && m.letzte.elapsed() > Duration::from_millis(60) {
                m.letzte = Instant::now(); m.schritt += 1;
                let y = if !w.contains("lange") && (m.schritt / 12) % 2 == 1 { 1.0 } else { -1.0 };
                let zeiger = mouse::Cursor::Available(iced::Point::new(l.bounds().width * 0.6, l.bounds().height * 0.6));
                self.0.as_widget_mut().update(&mut t.children[0], &Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y } }), l, zeiger, r, c, s, v);
            }
            if matches!(szene, Szene::Seiten | Szene::Dialog) && m.letzte.elapsed() > Duration::from_millis(350) {
                m.letzte = Instant::now(); m.schritt += 1;
                s.publish(if szene == Szene::Dialog { if m.schritt % 2 == 1 { Message::Neustart } else { Message::DialogZu } } else { Message::Zu([Seite::Kategorien, Seite::Installiert, Seite::Entdecken, Seite::Updates, Seite::Sui, Seite::Bereich(Bereich::Spiele)][m.schritt as usize % 6].clone()) });
            }
        });
    }
}
fn ansicht(l: &Laden, _: window::Id) -> El<'_> { Element::new(Messer(l.ansicht())) }
fn daten() -> Daten {
    let b = std::fs::read(std::env::var("KATALOG").expect("KATALOG")).expect("Katalog");
    let mut k: kern::katalog::Katalog = serde_json::from_slice(&b).expect("Katalog lesbar");
    let ort = std::env::var("BILDER").unwrap_or_default();
    for x in k.apps.iter_mut().flat_map(|a| &mut a.angebote) { x.bild = x.bild.take().map(|p| format!("{ort}{}", p.display()).into()); }
    // Jede zwölfte App gilt als installiert
    let da = k.apps.iter().step_by(12).flat_map(|a| a.angebote.first()).map(|x| (x.paket.clone(), "1.0".to_string())).collect();
    let mut d = Daten::aus(k, da, (0..12).map(|i| Eintrag { kennung: format!("org.a.B{i}"), name: format!("App {i}"), version: "1.0".into(), ..Default::default() }).collect());
    d.geprueft = Some(std::time::SystemTime::now());
    d
}
fn main() -> iced::Result {
    if let Some(p) = std::env::args().nth(1) { std::fs::write(p, serde_json::to_vec(&kern::katalog::laden("de", None)).expect("Katalog")).expect("schreiben"); return Ok(()) }
    suisoftware::stil::schriften((std::env::var("SCHRIFTART").unwrap_or_default(), String::new()));
    let text = std::env::var("TEXT").ok().and_then(|t| t.parse().ok()).unwrap_or(1.0);
    iced::daemon(move || {
        let (mut l, t) = Laden::start(Ruf::Zeigen);
        l.aussehen = Aussehen { dunkel: false, design: "suissetux", symbole: Default::default(), tempo: 1.0, text, erinnern: true };
        let u = l.update(Message::Gelesen(Arc::new(daten()), true));
        println!("{} Apps, {} installiert", l.daten.katalog.apps.len(), l.daten.da.len());
        let gross = l.fenster.map(|f| window::maximize(f, true)).unwrap_or(Task::none());
        (l, Task::batch([t, gross, u]))
    }, |l: &mut Laden, m: Message| match m {
        // Der Baum enthält keinen Katalog: Unserer bleibt
        Message::Gelesen(..) => Task::none(),
        m => l.update(m),
    }, ansicht).title(Laden::titel).theme(|l: &Laden, _| Some(l.thema())).scale_factor(|l: &Laden, _| l.aussehen.text).subscription(Laden::subscription).default_font(*suisoftware::stil::SCHRIFT).antialiasing(true).run()
}
