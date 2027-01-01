// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Eigene Bausteine: `Halt` ist ein Knopf, den man auch mit der Tastatur erreicht (die von iced sind es nicht),
//! `Schalter` gleitet beim Umlegen.
use iced::advanced::{Clipboard, Layout, Shell, Widget, layout, mouse, overlay, renderer, widget::{Operation, Tree, operation, tree}};
use iced::time::{Duration, Instant};
use iced::{Border, Color, Element, Event, Length, Padding, Rectangle, Shadow, Size, Theme, Vector, keyboard::{self, key::Named}, touch, widget::Id, window};
type R = iced::Renderer;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zustand { pub drueber: bool, pub gedrueckt: bool }
#[derive(Clone, Copy, Debug)]
pub struct Aussehen { pub grund: Color, pub linie: Color, pub text: Color, pub radius: f32 }
/// Wo der Knopf im Fenster steht: Der Inhalt eines Rollbereichs zählt ab dessen Anfang, `v` ist der sichtbare Ausschnitt
fn im_fenster(b: Rectangle, v: &Rectangle) -> Rectangle { Rectangle { y: b.y - v.y, ..b } }
type Auf<'a, M> = Box<dyn Fn(Rectangle) -> M + 'a>;
pub struct Halt<'a, M> {
    inhalt: Element<'a, M>, druck: Option<Auf<'a, M>>, links: Option<M>, rechts: Option<M>, fokus: bool, maus: bool, kennung: Option<Id>,
    breite: Length, hoehe: Length, rand: Padding, stil: Box<dyn Fn(Zustand) -> Aussehen + 'a>, ring: Color, zuletzt: Option<Zustand>,
}
#[derive(Default)]
struct Lage { gedrueckt: bool, fokus: bool, /// Der Ring erscheint nur nach einer Taste, nicht nach einem Mausklick
    taste: bool }
impl operation::Focusable for Lage { fn is_focused(&self) -> bool { self.fokus } fn focus(&mut self) { self.fokus = true; self.taste = true } fn unfocus(&mut self) { self.fokus = false } }

impl<'a, M> Halt<'a, M> {
    pub fn neu(inhalt: impl Into<Element<'a, M>>, stil: impl Fn(Zustand) -> Aussehen + 'a, ring: Color) -> Self {
        let inhalt = inhalt.into(); let g = inhalt.as_widget().size_hint(); Self { inhalt, druck: None, links: None, rechts: None, fokus: true, maus: true, kennung: None, breite: g.width.fluid(), hoehe: g.height.fluid(), rand: Padding::ZERO, stil: Box::new(stil), ring, zuletzt: None }
    }
    pub fn druck(mut self, m: M) -> Self where M: Clone + 'a { self.druck = Some(Box::new(move |_| m.clone())); self }
    pub fn druck_vielleicht(self, m: Option<M>) -> Self where M: Clone + 'a { match m { Some(m) => self.druck(m), None => self } }
    /// Die Nachricht erfährt, wo der Knopf steht (für Auswahllisten)
    pub fn druck_mit(mut self, f: impl Fn(Rectangle) -> M + 'a) -> Self { self.druck = Some(Box::new(f)); self }
    pub fn pfeile(mut self, links: Option<M>, rechts: Option<M>) -> Self { (self.links, self.rechts) = (links, rechts); self }
    pub fn fokus(mut self, an: bool) -> Self { self.fokus = an; self }
    /// Nur Tastatur: Der Inhalt nimmt die Maus selbst an
    pub fn ohne_maus(mut self) -> Self { self.maus = false; self }
    pub fn kennung(mut self, k: &'static str) -> Self { self.kennung = Some(Id::new(k)); self }
    pub fn breite(mut self, b: impl Into<Length>) -> Self { self.breite = b.into(); self }
    pub fn hoehe(mut self, h: impl Into<Length>) -> Self { self.hoehe = h.into(); self }
    pub fn rand(mut self, p: impl Into<Padding>) -> Self { self.rand = p.into(); self }
    fn klickbar(&self) -> bool { self.maus && self.druck.is_some() }
    fn erreichbar(&self) -> bool { self.fokus && (self.druck.is_some() || self.links.is_some() || self.rechts.is_some()) }
}
impl<'a, M: Clone + 'a> Widget<M, Theme, R> for Halt<'a, M> {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Lage>() }
    fn state(&self) -> tree::State { tree::State::new(Lage::default()) }
    fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.inhalt)] }
    fn diff(&self, t: &mut Tree) { t.diff_children(std::slice::from_ref(&self.inhalt)) }
    fn size(&self) -> Size<Length> { Size { width: self.breite, height: self.hoehe } }
    fn layout(&mut self, t: &mut Tree, r: &R, l: &layout::Limits) -> layout::Node { layout::padded(l, self.breite, self.hoehe, self.rand, |l| self.inhalt.as_widget_mut().layout(&mut t.children[0], r, l)) }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &R, o: &mut dyn Operation) {
        if self.erreichbar() { o.focusable(self.kennung.as_ref(), l.bounds(), t.state.downcast_mut::<Lage>()) } o.container(None, l.bounds());
        o.traverse(&mut |o| self.inhalt.as_widget_mut().operate(&mut t.children[0], l.children().next().unwrap(), r, o));
    }
    fn update(&mut self, t: &mut Tree, e: &Event, l: Layout<'_>, c: mouse::Cursor, r: &R, cb: &mut dyn Clipboard, s: &mut Shell<'_, M>, v: &Rectangle) {
        // Der Regler von iced nimmt ↑ und ↓ schon, wenn nur der Zeiger darüber steht, meldet aber kein Ende: Der Wert stünde da und gälte nicht. Ausgewählte Regler bedient weiter unten dieser Rahmen mit allen vier Pfeilen
        if self.maus || !matches!(e, Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(Named::ArrowUp | Named::ArrowDown), .. })) { self.inhalt.as_widget_mut().update(&mut t.children[0], e, l.children().next().unwrap(), c, r, cb, s, v) }
        let lage = t.state.downcast_mut::<Lage>(); let drueber = c.is_over(l.bounds());
        if matches!(e, Event::Mouse(mouse::Event::ButtonPressed(_)) | Event::Touch(touch::Event::FingerPressed { .. })) && lage.fokus { lage.taste = false; if !drueber { lage.fokus = false } s.request_redraw() }
        if s.is_event_captured() { return }
        match e {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) | Event::Touch(touch::Event::FingerPressed { .. }) if self.klickbar() && drueber => { lage.gedrueckt = true; s.capture_event() }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) | Event::Touch(touch::Event::FingerLifted { .. }) if lage.gedrueckt => { lage.gedrueckt = false; if drueber && let Some(d) = &self.druck { s.publish(d(im_fenster(l.bounds(), v))) } s.capture_event() }
            Event::Touch(touch::Event::FingerLost { .. }) => lage.gedrueckt = false,
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(k), modifiers, .. }) if lage.fokus && self.erreichbar() && !modifiers.alt() && !modifiers.command() => {
                let m = match k { Named::Enter | Named::Space => self.druck.as_ref().map(|d| d(im_fenster(l.bounds(), v))), Named::ArrowLeft | Named::ArrowDown => self.links.clone(), Named::ArrowRight | Named::ArrowUp => self.rechts.clone(), _ => None };
                if let Some(m) = m { lage.taste = true; s.publish(m); s.capture_event() }
            }
            _ => {}
        }
        let z = Zustand { drueber: drueber && self.klickbar(), gedrueckt: lage.gedrueckt };
        if let Event::Window(window::Event::RedrawRequested(_)) = e { self.zuletzt = Some(z) } else if self.zuletzt.is_some_and(|a| a != z) { s.request_redraw() }
    }
    fn draw(&self, t: &Tree, r: &mut R, th: &Theme, _: &renderer::Style, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle) {
        use iced::advanced::Renderer as _;
        let a = (self.stil)(self.zuletzt.unwrap_or_default()); let b = l.bounds();
        if a.grund.a > 0.0 || a.linie.a > 0.0 { r.fill_quad(renderer::Quad { bounds: b, border: Border { color: a.linie, width: if a.linie.a > 0.0 { 1.0 } else { 0.0 }, radius: a.radius.into() }, shadow: Shadow::default(), snap: true }, a.grund) }
        self.inhalt.as_widget().draw(&t.children[0], r, th, &renderer::Style { text_color: a.text }, l.children().next().unwrap(), c, v);
        let lage = t.state.downcast_ref::<Lage>();
        if lage.fokus && lage.taste && self.erreichbar() { r.fill_quad(renderer::Quad { bounds: b.expand(2.0), border: Border { color: self.ring, width: 2.0, radius: (a.radius + 2.0).into() }, shadow: Shadow::default(), snap: true }, Color::TRANSPARENT) }
    }
    fn mouse_interaction(&self, t: &Tree, l: Layout<'_>, c: mouse::Cursor, v: &Rectangle, r: &R) -> mouse::Interaction {
        let i = self.inhalt.as_widget().mouse_interaction(&t.children[0], l.children().next().unwrap(), c, v, r); if i != mouse::Interaction::None { i } else if self.klickbar() && c.is_over(l.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::None }
    }
    fn overlay<'b>(&'b mut self, t: &'b mut Tree, l: Layout<'b>, r: &R, v: &Rectangle, tr: Vector) -> Option<overlay::Element<'b, M, Theme, R>> { self.inhalt.as_widget_mut().overlay(&mut t.children[0], l.children().next().unwrap(), r, v, tr) }
}
impl<'a, M: Clone + 'a> From<Halt<'a, M>> for Element<'a, M> { fn from(h: Halt<'a, M>) -> Self { Element::new(h) } }

/// Schiebeschalter 46×26, nur die Zeichnung; angeklickt wird die Hülle. `tempo`: Faktor der Animationen, 0 = aus
pub struct Schalter { pub an: bool, pub farben: crate::stil::Farben, pub tempo: f32 }
struct Lauf { an: bool, seit: Option<Instant>, t: f32 }
const DAUER: Duration = Duration::from_millis(150);
impl<M> Widget<M, Theme, R> for Schalter {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Lauf>() }
    fn state(&self) -> tree::State { tree::State::new(Lauf { an: self.an, seit: None, t: 1.0 }) }
    fn size(&self) -> Size<Length> { Size::new(Length::Fixed(46.0), Length::Fixed(26.0)) }
    fn layout(&mut self, _: &mut Tree, _: &R, _: &layout::Limits) -> layout::Node { layout::Node::new(Size::new(46.0, 26.0)) }
    fn update(&mut self, t: &mut Tree, e: &Event, _: Layout<'_>, _: mouse::Cursor, _: &R, _: &mut dyn Clipboard, s: &mut Shell<'_, M>, _: &Rectangle) {
        let l = t.state.downcast_mut::<Lauf>(); if l.an != self.an { l.an = self.an; if self.tempo > 0.0 { l.seit = Some(Instant::now()); l.t = 0.0 } else { l.t = 1.0 } s.request_redraw() }
        if let (Event::Window(window::Event::RedrawRequested(jetzt)), Some(seit)) = (e, l.seit) { let x = (jetzt.saturating_duration_since(seit).as_secs_f32() / (DAUER.as_secs_f32() * self.tempo.max(0.01))).min(1.0); l.t = 1.0 - (1.0 - x).powi(3); if x < 1.0 { s.request_redraw() } else { l.seit = None } }
    }
    fn draw(&self, t: &Tree, r: &mut R, _: &Theme, _: &renderer::Style, l: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        use iced::advanced::Renderer as _;
        let z = t.state.downcast_ref::<Lauf>(); let x = if z.an == self.an { z.t } else { 0.0 }; let x = if self.an { x } else { 1.0 - x }; let (b, f) = (l.bounds(), self.farben);
        let mut q = |b: Rectangle, c: Color| r.fill_quad(renderer::Quad { bounds: b, border: Border { color: Color::TRANSPARENT, width: 0.0, radius: (b.height / 2.0).into() }, shadow: Shadow::default(), snap: false }, c);
        q(b, crate::stil::misch(f.aus, f.akzent, x)); q(Rectangle::new(iced::Point::new(b.x + 3.0 + 20.0 * x, b.y + 3.0), Size::new(20.0, 20.0)), crate::stil::deck(if f.dunkel && self.an { f.auf } else { Color::WHITE }, f.da));
    }
}
impl<'a, M: 'a> From<Schalter> for Element<'a, M> { fn from(s: Schalter) -> Self { Element::new(s) } }

/// Kennung der Zeile, die nach der Suche aufleuchtet
pub const HERVOR: &str = "hervor";
/// Rollt die gesuchte Zeile ins Bild; meldet nichts, solange es sie noch nicht gibt
/// Nie weiter als bis zum Ende der Seite: iced merkt sich sonst die zu grosse Zahl, und kommt später eine Zeile dazu, rutscht alles unter der Maus weg
pub fn hervor_zeigen(rollen: &'static str) -> impl Operation<f32> {
    struct Suche { rollen: Id, zeile: Id, kasten: Option<Rectangle>, y: f32, ende: f32, ziel: Option<f32> }
    impl Operation<f32> for Suche {
        fn traverse(&mut self, o: &mut dyn FnMut(&mut dyn Operation<f32>)) { o(self) }
        fn scrollable(&mut self, id: Option<&Id>, b: Rectangle, inhalt: Rectangle, v: Vector, _: &mut dyn operation::Scrollable) { if id == Some(&self.rollen) { self.kasten = Some(b); self.y = v.y; self.ende = (inhalt.height - b.height).max(0.0) } }
        fn container(&mut self, id: Option<&Id>, b: Rectangle) { if id == Some(&self.zeile) && let Some(k) = self.kasten { let (o, u) = (b.y - k.y, b.y - k.y + b.height); self.ziel = Some(if o < self.y || u > self.y + k.height { (o - k.height * 0.3).clamp(0.0, self.ende) } else { self.y }) } }
        fn finish(&self) -> operation::Outcome<f32> { self.ziel.map_or(operation::Outcome::None, operation::Outcome::Some) }
    }
    Suche { rollen: Id::new(rollen), zeile: Id::new(HERVOR), kasten: None, y: 0.0, ende: 0.0, ziel: None }
}
/// Rollt nur so weit, dass das Element mit dem Fokus ganz zu sehen ist
pub fn fokus_zeigen(rollen: &'static str) -> impl Operation<f32> {
    struct Suche { rollen: Id, kasten: Option<Rectangle>, y: f32, ende: f32, ziel: Option<f32> }
    impl Operation<f32> for Suche {
        fn traverse(&mut self, o: &mut dyn FnMut(&mut dyn Operation<f32>)) { o(self) }
        fn scrollable(&mut self, id: Option<&Id>, b: Rectangle, inhalt: Rectangle, v: Vector, _: &mut dyn operation::Scrollable) { if id == Some(&self.rollen) { self.kasten = Some(b); self.y = v.y; self.ende = (inhalt.height - b.height).max(0.0) } }
        fn focusable(&mut self, _: Option<&Id>, b: Rectangle, s: &mut dyn operation::Focusable) {
            let Some(k) = self.kasten else { return }; if !s.is_focused() || b.x < k.x || b.x >= k.x + k.width { return }
            let (o, u) = (b.y - k.y - 60.0, b.y + b.height - k.y + 60.0); if o < self.y { self.ziel = Some(o.max(0.0)) } else if u > self.y + k.height { self.ziel = Some((u - k.height).min(self.ende)) }
        }
        fn finish(&self) -> operation::Outcome<f32> { self.ziel.map_or(operation::Outcome::None, operation::Outcome::Some) }
    }
    Suche { rollen: Id::new(rollen), kasten: None, y: 0.0, ende: 0.0, ziel: None }
}
