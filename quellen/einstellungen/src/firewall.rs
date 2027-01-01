// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Firewall (ufw): die zwei kleinen Programme mit Rechten und alles, was sie und die Oberfläche teilen.
//!
//! `firewall-stand` liest nur und läuft ohne Passwort für den, der am PC sitzt. `firewall` ändert und verlangt das Passwort. Beide nehmen
//! nur geprüfte Einzelwerte an, nie einen Befehl für ufw: Ports, Adressen und Namen werden hier zerlegt und neu zusammengesetzt.
use protokoll::HEIMNETZE;
use serde::{Deserialize, Serialize};
use std::{net::IpAddr, process::{Command, ExitCode, Stdio}};
pub const STAND: &str = "/usr/lib/suissetux/firewall-stand"; pub const AENDERN: &str = "/usr/lib/suissetux/firewall";
const UFW: &str = "/usr/sbin/ufw";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Politik { #[default] Abweisen, Erlauben }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protokoll { #[default] Beide, Tcp, Udp }
impl Protokoll { pub const ALLE: [Self; 3] = [Self::Beide, Self::Tcp, Self::Udp]; pub fn wort(self) -> &'static str { match self { Self::Beide => "beide", Self::Tcp => "tcp", Self::Udp => "udp" } } fn aus(s: &str) -> Option<Self> { Self::ALLE.into_iter().find(|p| p.wort() == s) } }
/// Eine Regel, wie ufw sie nennt. `zeile` ist der genaue Wortlaut, daran wird sie beim Entfernen wiedererkannt
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Regel { pub zeile: String, pub erlaubt: bool, pub hinaus: bool, pub proto: Protokoll, /// leer: alle
    pub ports: String, /// leer: von überall
    pub adresse: String, pub name: String, /// Mehr, als sich hier darstellen lässt (Anschluss, weitergeleitet …)
    pub besonders: bool }
/// Programm, das auf Verbindungen wartet
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Horcher { pub port: u16, pub udp: bool, pub programm: String, pub offen: Offen }
/// Wer mit den jetzigen Regeln dorthin kommt: niemand, nur bestimmte Adressen, alle
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Offen { #[default] Nein, Teils, Ja }
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Firewall { pub an: bool, pub herein: Politik, pub hinaus: Politik, pub protokoll: bool, pub regeln: Vec<Regel>, pub horcher: Vec<Horcher> }

/// Dienste mit eigenem Schalter: Name, Erklärung, Ports. `heim`: nur aus dem eigenen Netz
pub struct Dienst { pub kennung: &'static str, pub name: &'static str, pub wozu: &'static str, pub ports: &'static [(&'static str, Protokoll)], pub heim: bool }
pub const DIENSTE: [Dienst; 7] = [
    Dienst { kennung: "kdeconnect", name: "KDE Connect", wozu: "Handy und PC verbinden", ports: &[("1714:1764", Protokoll::Tcp), ("1714:1764", Protokoll::Udp)], heim: true },
    Dienst { kennung: "steam", name: "Steam Remote Play", wozu: "Spiele auf andere Geräte im Haus übertragen", ports: &[("27036:27037", Protokoll::Tcp), ("27031:27036", Protokoll::Udp)], heim: true },
    Dienst { kennung: "dateien", name: "Dateifreigabe (Samba)", wozu: "Ordner dieses PCs im Netzwerk teilen", ports: &[("139,445", Protokoll::Tcp), ("137,138", Protokoll::Udp)], heim: true },
    Dienst { kennung: "ssh", name: "Fernzugriff (SSH)", wozu: "Diesen PC von einem anderen aus steuern", ports: &[("22", Protokoll::Tcp)], heim: true },
    Dienst { kennung: "rdp", name: "Bildschirm teilen (RDP)", wozu: "Den Desktop aus der Ferne sehen", ports: &[("3389", Protokoll::Tcp)], heim: true },
    Dienst { kennung: "scanner", name: "Sui-Scanner", wozu: "Freigegebene Scanner im Haus nutzen", ports: &[("9801:9890,9901:9990", Protokoll::Tcp)], heim: true },
    Dienst { kennung: "web", name: "Webserver", wozu: "Webseiten von diesem PC aus anbieten, auch für das Internet", ports: &[("80,443", Protokoll::Tcp)], heim: false },
];
impl Dienst {
    /// Auch Regeln ohne Adresse zählen: So richtete es die Installation früher ein
    fn passt(&self, r: &Regel) -> bool { r.erlaubt && !r.hinaus && !r.besonders && (r.adresse.is_empty() || self.heim && HEIMNETZE.contains(&r.adresse.as_str())) && self.ports.iter().any(|(p, a)| *p == r.ports && *a == r.proto) }
    pub fn an(&self, f: &Firewall) -> bool { self.ports.iter().all(|(p, a)| { let da = |n: &str| f.regeln.iter().any(|r| self.passt(r) && r.ports == *p && r.proto == *a && r.adresse == n); da("") || self.heim && HEIMNETZE.iter().all(|n| da(n)) }) }
    /// Eingeschaltet und doch ganz oder teilweise zu: Bei ufw zählt die erste passende Regel, und davor steht eine Sperre. Regeln für IPv6 ordnet ufw getrennt, ihre Stelle in der Liste sagt darüber nichts
    pub fn gesperrt(&self, f: &Firewall) -> bool {
        let anfang = |r: &Regel| r.ports.split(',').filter_map(|t| t.split(':').next()?.parse::<u16>().ok()).collect::<Vec<_>>();
        let davor = |s: &Regel, r: &Regel| { let udp = r.proto == Protokoll::Udp; !s.erlaubt && !s.hinaus && !s.besonders && (s.adresse.is_empty() || s.adresse == r.adresse) && anfang(r).into_iter().chain(anfang(s)).any(|p| trifft(s, p, udp) && trifft(r, p, udp)) };
        self.an(f) && f.regeln.iter().enumerate().any(|(i, r)| self.passt(r) && !r.adresse.contains(':') && f.regeln[..i].iter().any(|s| davor(s, r)))
    }
    fn netze(&self) -> &'static [&'static str] { if self.heim { &HEIMNETZE } else { &[""] } }
    fn regeln(&self) -> Vec<Regel> { self.ports.iter().flat_map(|(p, a)| self.netze().iter().map(move |n| Regel { zeile: format!("ufw allow from {n} to any port {p} proto {}", a.wort()), erlaubt: true, proto: *a, ports: (*p).into(), adresse: (*n).into(), name: self.name.into(), ..Default::default() })).collect() }
}
impl Firewall {
    /// Wie es nach dem Auftrag aussieht, bis neu gelesen ist
    pub fn vorweg(&mut self, a: &Auftrag) {
        match a { Auftrag::An(b) => self.an = *b, Auftrag::Herein(p) => self.herein = *p, Auftrag::Hinaus(p) => self.hinaus = *p, Auftrag::Protokoll(b) => self.protokoll = *b, Auftrag::Weg(z) => self.regeln.retain(|r| r.zeile != *z), Auftrag::Neu { .. } | Auftrag::AbWerk => {}
            Auftrag::Dienst(k, an) => if let Some(d) = DIENSTE.iter().find(|d| d.kennung == k) { self.regeln.retain(|r| !d.passt(r)); if *an { self.regeln.extend(d.regeln()) } } }
    }
}
/// Regeln, die zu keinem Schalter gehören
pub fn eigene(f: &Firewall) -> impl Iterator<Item = &Regel> { f.regeln.iter().filter(|r| !DIENSTE.iter().any(|d| d.an(f) && d.passt(r))) }

// ------------------------------------------------------------------ Eingaben prüfen
/// `22`, `80,443` oder `1714:1764`; höchstens 15 Angaben wie bei ufw. Gibt die bereinigte Form zurück
pub fn ports(s: &str) -> Option<String> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().replace('-', ":"); if s.is_empty() || s.len() > 90 { return None } let zahl = |z: &str| z.parse::<u16>().ok().filter(|n| *n > 0 && z.bytes().all(|b| b.is_ascii_digit()));
    let v: Option<Vec<String>> = s.split(',').map(|t| match t.split_once(':') { None => zahl(t).map(|n| n.to_string()), Some((a, b)) => { let (a, b) = (zahl(a)?, zahl(b)?); (a < b).then(|| format!("{a}:{b}")) } }).collect(); v.filter(|v| v.len() <= 15).map(|v| v.join(","))
}
/// Einzelne Adresse oder ein Netz wie `192.168.1.0/24`
pub fn adresse(s: &str) -> Option<String> { let s = s.trim(); let (a, n) = s.split_once('/').map_or((s, None), |(a, n)| (a, Some(n))); let ip: IpAddr = a.parse().ok()?; match n { None => Some(ip.to_string()), Some(n) => { let n: u8 = n.parse().ok()?; (n <= if ip.is_ipv4() { 32 } else { 128 }).then(|| format!("{ip}/{n}")) } } }
/// Bezeichnung einer Regel; ufw verträgt darin keine Anführungszeichen
pub fn name(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric() || " -_.,()+".contains(*c)).take(40).collect::<String>().trim().trim_start_matches('-').trim().into() }
/// Neue Regel als Worte für ufw. Mehrere Ports brauchen genau ein Protokoll, darum bei „Beide“ zwei Regeln. Eine Sperre kommt nach vorn: Die erste passende Regel zählt, hinten ginge ihr jede ältere Erlaubnis vor
fn regel(erlaubt: bool, hinaus: bool, proto: Protokoll, ports: &str, von: &str, name: &str) -> Vec<Vec<String>> {
    let arten: &[Protokoll] = if proto == Protokoll::Beide && ports.contains([',', ':']) { &[Protokoll::Tcp, Protokoll::Udp] } else { std::slice::from_ref(&proto) };
    arten.iter().map(|p| { let mut v: Vec<String> = if erlaubt { vec!["allow".into()] } else { vec!["prepend".into(), "deny".into()] }; v.push(if hinaus { "out" } else { "in" }.into()); if *p != Protokoll::Beide { v.extend(["proto".into(), p.wort().into()]) }
        let any = || "any".to_string(); let a = if von.is_empty() { any() } else { von.into() }; let (quelle, ziel) = if hinaus { (any(), a) } else { (a, any()) }; v.extend(["from".into(), quelle, "to".into(), ziel]);
        if !ports.is_empty() { v.extend(["port".into(), ports.into()]) } if !name.is_empty() { v.extend(["comment".into(), name.into()]) } v }).collect()
}

// ------------------------------------------------------------------ Ausgaben von ufw lesen
/// Zerlegt eine Zeile; ufw setzt nur Bezeichnungen in Anführungszeichen
fn worte(z: &str) -> Vec<String> { let mut v = vec![]; let mut w = String::new(); let (mut in_text, mut da) = (false, false); for c in z.chars() { match c { '\'' => { in_text = !in_text; da = true } c if c.is_whitespace() && !in_text => if da { v.push(std::mem::take(&mut w)); da = false }, c => { w.push(c); da = true } } } if da { v.push(w) } v }
/// Zeile aus `ufw show added`, zum Beispiel `ufw allow 1714:1764/tcp`
pub fn lesen(z: &str) -> Option<Regel> {
    let w = worte(z.strip_prefix("ufw ")?); let mut i = 0; let mut r = Regel { zeile: z.trim().into(), ..Default::default() }; let hat = |i: usize, s: &str| w.get(i).is_some_and(|x| x == s);
    if hat(i, "route") { r.besonders = true; i += 1 } match w.get(i)?.as_str() { "allow" | "limit" => r.erlaubt = true, "deny" | "reject" => {} _ => return None } if hat(i, "limit") { r.besonders = true } i += 1;
    while let Some(x) = w.get(i) {
        let nach = w.get(i + 1).cloned().unwrap_or_default(); i += 1;
        match x.as_str() { "in" => {} "out" => r.hinaus = true, "on" => { r.besonders = true; i += 1 } "log" | "log-all" => {} "proto" => { match Protokoll::aus(&nach) { Some(p) => r.proto = p, None => r.besonders = true } i += 1 } "comment" => { r.name = nach; i += 1 }
            "from" | "to" => { i += 1; let gegenueber = (x == "from") != r.hinaus; if nach != "any" { if gegenueber { r.adresse = nach } else { r.besonders = true } } if hat(i, "port") { let p = w.get(i + 1).cloned().unwrap_or_default(); if x == "to" { r.ports = p } else { r.besonders = true } i += 2 } else if hat(i, "app") { r.ports = w.get(i + 1).cloned().unwrap_or_default(); r.besonders = true; i += 2 } }
            // Kurzform `22/tcp` oder der Name eines Profils
            s => { let (p, a) = s.split_once('/').map_or((s, None), |(p, a)| (p, Some(a))); if let Some(p) = ports(p) { r.ports = p; r.proto = a.and_then(Protokoll::aus).unwrap_or_default() } else { r.ports = s.into(); r.besonders = true } } }
    }
    Some(r)
}
/// Betrifft die Regel diesen Port?
fn trifft(r: &Regel, port: u16, udp: bool) -> bool { let art = match r.proto { Protokoll::Beide => true, Protokoll::Tcp => !udp, Protokoll::Udp => udp }; art && (r.ports.is_empty() || r.ports.split(',').any(|t| match t.split_once(':') { Some((a, b)) => a.parse::<u16>().is_ok_and(|a| a <= port) && b.parse::<u16>().is_ok_and(|b| port <= b), None => t.parse() == Ok(port) })) }
/// Wie ufw: Die erste passende Regel zählt, sonst die Vorgabe. Was wir nicht ganz verstehen, gilt nie als Schutz: lieber einmal zu viel gewarnt
fn kommt_durch(f: &Firewall, port: u16, udp: bool) -> Offen {
    if !f.an { return Offen::Ja } let mut o = Offen::Nein;
    for r in f.regeln.iter().filter(|r| !r.hinaus && !r.zeile.starts_with("ufw route")) {
        if r.besonders { if r.erlaubt && (trifft(r, port, udp) || !r.ports.is_empty() && ports(&r.ports).is_none()) { o = Offen::Ja } continue }
        if !trifft(r, port, udp) { continue } match (r.erlaubt, r.adresse.is_empty()) { (true, true) => return Offen::Ja, (true, false) => if o == Offen::Nein { o = Offen::Teils }, (false, true) => return o, (false, false) => {} }
    }
    if f.herein == Politik::Erlauben { Offen::Ja } else { o }
}
/// Ausgabe von `ss -Htulpn`; was nur dieser PC selbst erreicht, zählt nicht
fn horcher(t: &str) -> Vec<Horcher> {
    let mut v: Vec<Horcher> = t.lines().filter_map(|z| { let w: Vec<&str> = z.split_whitespace().collect(); let udp = match *w.first()? { "udp" => true, "tcp" => false, _ => return None }; let (a, p) = w.get(4)?.rsplit_once(':')?; let a = a.split('%').next()?.trim_matches(['[', ']']); if a.parse::<IpAddr>().is_ok_and(|i| i.is_loopback() || matches!(i, IpAddr::V6(x) if x.to_ipv4_mapped().is_some_and(|y| y.is_loopback()))) || w[4].contains("%lo:") { return None }
        let programm = z.split_once("((\"").and_then(|x| x.1.split('"').next()).unwrap_or("").chars().filter(|c| !c.is_control()).take(40).collect(); Some(Horcher { port: p.parse().ok()?, udp, programm, offen: Offen::Nein }) }).collect();
    v.sort_by(|a, b| (a.programm.to_lowercase(), a.port, a.udp).cmp(&(b.programm.to_lowercase(), b.port, b.udp))); v.dedup(); v
}

// ------------------------------------------------------------------ Mit Rechten
/// Nur diese Umgebung: pkexec räumt zwar selbst auf, darauf verlassen wir uns nicht
fn befehl(p: &str, a: &[&str]) -> Command { let mut k = Command::new(p); k.args(a).env_clear().env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin").env("LC_ALL", "C.UTF-8").current_dir("/").stdin(Stdio::null()); k }
fn ausgabe(p: &str, a: &[&str]) -> Option<String> { let o = befehl(p, a).stderr(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned()) }
fn aus_datei(p: &str, k: &str) -> String { std::fs::read_to_string(p).unwrap_or_default().lines().find_map(|z| z.trim().strip_prefix(k).and_then(|z| z.strip_prefix('=')).map(|w| w.trim().trim_matches('"').to_ascii_lowercase())).unwrap_or_default() }
fn regeln() -> Vec<Regel> { ausgabe(UFW, &["show", "added"]).unwrap_or_default().lines().filter_map(lesen).collect() }
fn stand() -> Firewall {
    let p = |k| if aus_datei("/etc/default/ufw", k) == "accept" { Politik::Erlauben } else { Politik::Abweisen };
    let mut f = Firewall { an: aus_datei("/etc/ufw/ufw.conf", "ENABLED") == "yes", herein: p("DEFAULT_INPUT_POLICY"), hinaus: p("DEFAULT_OUTPUT_POLICY"), protokoll: !matches!(aus_datei("/etc/ufw/ufw.conf", "LOGLEVEL").as_str(), "off" | ""), regeln: regeln(), horcher: vec![] };
    let mut h = horcher(&ausgabe("/usr/bin/ss", &["-Htulpn"]).unwrap_or_default()); for x in &mut h { x.offen = kommt_durch(&f, x.port, x.udp) } f.horcher = h; f
}
/// `firewall-stand`: ohne Angaben, gibt den Stand als JSON aus
pub fn haupt_stand() -> ExitCode { if std::env::args().len() > 1 { return ExitCode::from(2) } match serde_json::to_string(&stand()) { Ok(s) => { println!("{s}"); ExitCode::SUCCESS } Err(_) => ExitCode::FAILURE } }

/// Was `firewall` tun kann; die Oberfläche baut daraus die Angaben, das Programm liest sie zurück
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Auftrag { An(bool), Herein(Politik), Hinaus(Politik), Protokoll(bool), Dienst(String, bool), Neu { erlaubt: bool, hinaus: bool, proto: Protokoll, ports: String, adresse: String, name: String }, Weg(String), AbWerk }
impl Auftrag {
    pub fn worte(&self) -> Vec<String> {
        let an = |b: bool| if b { "an" } else { "aus" }.to_string(); let p = |p: &Politik| if *p == Politik::Erlauben { "erlauben" } else { "abweisen" }.to_string(); let s = |x: &str| x.to_string();
        match self { Self::An(b) => vec![s("schalten"), an(*b)], Self::Herein(x) => vec![s("herein"), p(x)], Self::Hinaus(x) => vec![s("hinaus"), p(x)], Self::Protokoll(b) => vec![s("protokoll"), an(*b)], Self::Dienst(k, b) => vec![s("dienst"), k.clone(), an(*b)], Self::Weg(z) => vec![s("weg"), z.clone()], Self::AbWerk => vec![s("ab-werk")],
            Self::Neu { erlaubt, hinaus, proto, ports, adresse, name } => vec![s("neu"), s(if *erlaubt { "erlauben" } else { "abweisen" }), s(if *hinaus { "hinaus" } else { "herein" }), s(proto.wort()), format!("p={ports}"), format!("a={adresse}"), format!("n={name}")] }
    }
    pub fn aus(w: &[String]) -> Option<Self> {
        let an = |s: &str| match s { "an" => Some(true), "aus" => Some(false), _ => None }; let p = |s: &str| match s { "erlauben" => Some(Politik::Erlauben), "abweisen" => Some(Politik::Abweisen), _ => None }; let w: Vec<&str> = w.iter().map(String::as_str).collect();
        Some(match w[..] { ["schalten", b] => Self::An(an(b)?), ["herein", x] => Self::Herein(p(x)?), ["hinaus", x] => Self::Hinaus(p(x)?), ["protokoll", b] => Self::Protokoll(an(b)?), ["dienst", k, b] => Self::Dienst(DIENSTE.iter().find(|d| d.kennung == k)?.kennung.into(), an(b)?), ["weg", z] => Self::Weg(z.into()), ["ab-werk"] => Self::AbWerk,
            ["neu", e, r, a, po, ad, n] => { let roh = po.strip_prefix("p=")?; let po = if roh.is_empty() { String::new() } else { ports(roh)? }; let roh = ad.strip_prefix("a=")?; let ad = if roh.is_empty() { String::new() } else { adresse(roh)? }; if po.is_empty() && ad.is_empty() { return None }
                Self::Neu { erlaubt: p(e)? == Politik::Erlauben, hinaus: match r { "hinaus" => true, "herein" => false, _ => return None }, proto: Protokoll::aus(a)?, ports: po, adresse: ad, name: name(n.strip_prefix("n=")?) } }
            _ => return None })
    }
}
fn ufw(a: &[&str]) -> bool { befehl(UFW, a).stdout(Stdio::null()).status().is_ok_and(|s| s.success()) }
fn ufw_sagt(a: &[&str]) -> Option<String> { let o = befehl(UFW, a).stderr(Stdio::inherit()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned()) }
/// Gibt es dieselbe Regel schon, auch als Erlaubnis, lässt ufw `prepend` aus und meldet trotzdem Erfolg. Dann wird sie zuerst an ihrer Stelle zur Sperre, geht weg und kommt nach vorn
fn anlegen(v: Vec<Vec<String>>, ufw: &dyn Fn(&[&str]) -> Option<String>) -> bool {
    v.iter().all(|r| { let r: Vec<&str> = r.iter().map(String::as_str).collect(); let Some(t) = ufw(&r) else { return false }; if r[0] != "prepend" || !t.contains("Skipping") { return true }
        let hinten = &r[1..]; let mut weg = vec!["--force", "delete"]; weg.extend(hinten.iter().take_while(|w| **w != "comment"));
        // Lieber hinten als gar nicht gesperrt
        ufw(hinten).is_some() && ufw(&weg).is_some() && (ufw(&r).is_some() || { ufw(hinten); false }) })
}
/// Entfernt genau diese Regel. Die Bezeichnung gehört nicht zur Regel selbst
fn entfernen(r: &Regel) -> bool { let mut w = worte(r.zeile.strip_prefix("ufw ").unwrap_or("")); if let Some(i) = w.iter().position(|x| x == "comment") { w.truncate(i) } let route = w.first().is_some_and(|x| x == "route"); if route { w.remove(0); } let mut a = vec!["--force"]; if route { a.push("route") } a.push("delete"); a.extend(w.iter().map(String::as_str)); ufw(&a) }
fn ausfuehren(a: &Auftrag) -> bool {
    let politik = |p: &Politik| if *p == Politik::Erlauben { "allow" } else { "deny" };
    match a { Auftrag::An(true) => ufw(&["--force", "enable"]) && befehl("/usr/bin/systemctl", &["--quiet", "enable", "ufw.service"]).status().is_ok_and(|s| s.success()), Auftrag::An(false) => ufw(&["disable"]), Auftrag::Herein(p) => ufw(&["default", politik(p), "incoming"]), Auftrag::Hinaus(p) => ufw(&["default", politik(p), "outgoing"]), Auftrag::Protokoll(b) => ufw(&["logging", if *b { "low" } else { "off" }]),
        Auftrag::Dienst(k, an) => { let Some(d) = DIENSTE.iter().find(|d| d.kennung == k) else { return false }; if *an { anlegen(d.ports.iter().flat_map(|(p, a)| d.netze().iter().flat_map(move |n| regel(true, false, *a, p, n, d.name))).collect(), &ufw_sagt) } else { regeln().iter().filter(|r| d.passt(r)).all(entfernen) } }
        Auftrag::Neu { erlaubt, hinaus, proto, ports, adresse, name } => anlegen(regel(*erlaubt, *hinaus, *proto, ports, adresse, name), &ufw_sagt),
        Auftrag::Weg(z) => regeln().iter().find(|r| r.zeile == *z).is_none_or(entfernen),
        // Zuerst zu, dann aufräumen: Zwischendurch darf nichts offen stehen. Geht ein Schritt schief, folgen die andern trotzdem
        Auftrag::AbWerk => { let mut gut = ufw(&["default", "deny", "incoming"]) & ufw(&["default", "allow", "outgoing"]); for r in regeln() { gut &= entfernen(&r) } gut & ausfuehren(&Auftrag::Dienst("kdeconnect".into(), true)) & ausfuehren(&Auftrag::An(true)) } }
}
pub fn haupt() -> ExitCode { let w: Vec<String> = std::env::args().skip(1).collect(); let Some(a) = Auftrag::aus(&w) else { eprintln!("Aufruf: siehe Einstellungen, Seite Firewall"); return ExitCode::from(2) }; if ausfuehren(&a) { ExitCode::SUCCESS } else { ExitCode::FAILURE } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn eingaben() {
        for (e, a) in [("22", Some("22")), (" 80, 443 ", Some("80,443")), ("1714-1764", Some("1714:1764")), ("0", None), ("65536", None), ("9:3", None), ("22/tcp", None), ("", None), ("a", None), ("+5", None), ("1,,2", None), ("-1", None)] { assert_eq!(ports(e).as_deref(), a, "{e}") }
        for (e, a) in [("192.168.1.0/24", Some("192.168.1.0/24")), ("fe80::1", Some("fe80::1")), ("10.0.0.1/33", None), ("any", None), ("--force", None), ("1.2.3.4 port 22", None)] { assert_eq!(adresse(e).as_deref(), a, "{e}") }
        assert_eq!(name("Mein 'Spiel' \"x\"; $(a)\n"), "Mein Spiel x (a)"); assert_eq!(name("--force"), "force");
    }
    #[test] fn regeln_von_ufw() {
        let r = lesen("ufw allow 1714:1764/tcp").unwrap(); assert!(r.erlaubt && !r.hinaus && !r.besonders); assert_eq!((r.ports.as_str(), r.proto), ("1714:1764", Protokoll::Tcp));
        let r = lesen("ufw allow from 192.168.1.0/24 to any port 22 proto tcp comment 'Mein Laptop'").unwrap(); assert_eq!((r.adresse.as_str(), r.ports.as_str(), r.name.as_str(), r.besonders), ("192.168.1.0/24", "22", "Mein Laptop", false));
        let r = lesen("ufw deny out to 1.2.3.4").unwrap(); assert!(!r.erlaubt && r.hinaus && !r.besonders); assert_eq!(r.adresse, "1.2.3.4");
        for z in ["ufw allow in on eth0 to any port 80", "ufw route allow in on a out on b", "ufw limit 22/tcp", "ufw allow OpenSSH", "ufw allow from any port 5 to any"] { assert!(lesen(z).unwrap().besonders, "{z}") } assert!(lesen("Added user rules (see 'ufw status' for running firewall):").is_none() && lesen("ufw").is_none() && lesen("(None)").is_none());
    }
    #[test] fn auftraege_hin_und_zurueck() {
        let neu = Auftrag::Neu { erlaubt: true, hinaus: false, proto: Protokoll::Udp, ports: "5000:5010".into(), adresse: "10.0.0.0/8".into(), name: "Spiel".into() };
        for a in [Auftrag::An(true), Auftrag::Herein(Politik::Abweisen), Auftrag::Hinaus(Politik::Erlauben), Auftrag::Protokoll(false), Auftrag::Dienst("steam".into(), true), Auftrag::Weg("ufw allow 22/tcp".into()), Auftrag::AbWerk, neu] { assert_eq!(Auftrag::aus(&a.worte()), Some(a)) }
        let w = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>(); for v in [&["neu", "erlauben", "herein", "tcp", "p=22 from any", "a=", "n="][..], &["neu", "erlauben", "herein", "tcp", "p=", "a=", "n="], &["neu", "erlauben", "herein", "icmp", "p=2", "a=", "n="], &["dienst", "x", "an"], &["schalten", "an", "mehr"], &[]] { assert_eq!(Auftrag::aus(&w(v)), None, "{v:?}") }
        assert_eq!(regel(true, false, Protokoll::Beide, "80,443", "", "").len(), 2); assert_eq!(regel(false, true, Protokoll::Beide, "", "1.2.3.4", "x"), [w(&["prepend", "deny", "out", "from", "any", "to", "1.2.3.4", "comment", "x"])]);
    }
    #[test] fn wer_kommt_durch() {
        let mut f = Firewall { an: true, regeln: vec![lesen("ufw allow 1714:1764/udp").unwrap(), lesen("ufw deny 80").unwrap(), lesen("ufw allow 80/tcp").unwrap()], ..Default::default() }; let k = |f: &Firewall, p, u| kommt_durch(f, p, u); assert_eq!([k(&f, 1716, true), k(&f, 1716, false), k(&f, 22, false), k(&f, 80, false)], [Offen::Ja, Offen::Nein, Offen::Nein, Offen::Nein]); f.herein = Politik::Erlauben; assert_eq!([k(&f, 22, false), k(&f, 80, false)], [Offen::Ja, Offen::Nein]); f.an = false; assert_eq!(k(&f, 80, false), Offen::Ja);
        // Nur bestimmte Adressen; fremde Profile gelten als offen, eine Sperre für einen einzelnen Anschluss nicht als Schutz
        let g = |z: &[&str]| Firewall { an: true, regeln: z.iter().filter_map(|z| lesen(z)).collect(), ..Default::default() }; assert_eq!(k(&g(&["ufw allow from 10.0.0.0/8 to any port 22 proto tcp"]), 22, false), Offen::Teils); assert_eq!(k(&g(&["ufw allow OpenSSH"]), 22, false), Offen::Ja); assert_eq!(k(&g(&["ufw deny in on eth1", "ufw allow 22"]), 22, false), Offen::Ja); assert_eq!(k(&g(&["ufw deny 22", "ufw allow 22"]), 22, false), Offen::Nein);
        let t = "udp   UNCONN 0      0            0.0.0.0:5353      0.0.0.0:*    users:((\"avahi-daemon\",pid=9,fd=12))\ntcp   LISTEN 0      4096       127.0.0.1:631       0.0.0.0:*    users:((\"cupsd\",pid=1,fd=7))\ntcp LISTEN 0 1 [::1]:631 [::]:*\nudp UNCONN 0 0 127.0.0.53%lo:53 0.0.0.0:*\ntcp LISTEN 0 50 *:1716 *:* users:((\"kdeconnectd\",pid=2,fd=3))\nudp UNCONN 0 0 [fe80::1]%eth0:546 [::]:*\ntcp LISTEN 0 1 [::ffff:127.0.0.1]:63342 *:*\n";
        let h = horcher(t); assert_eq!(h.iter().map(|x| (x.port, x.udp, x.programm.as_str())).collect::<Vec<_>>(), [(546, true, ""), (5353, true, "avahi-daemon"), (1716, false, "kdeconnectd")]);
    }
    /// Nachgestelltes ufw: `deny` ersetzt dieselbe Regel an ihrer Stelle, `prepend` lässt sie aus und meldet Erfolg (nachgelesen in ufw 0.36.2)
    #[test] fn sperren_gehen_vor() {
        let liste = std::cell::RefCell::new(Vec::<String>::new()); let kern = |z: &str| z.split_once(' ').unwrap().1.split(" comment ").next().unwrap().to_owned();
        let nachgestellt = |a: &[&str]| -> Option<String> { let (vorn, weg) = (a[0] == "prepend", a[0] == "--force"); let neu = a[if weg { 2 } else { vorn as usize }..].join(" "); let mut l = liste.borrow_mut(); let da = l.iter().position(|z| kern(z) == kern(&neu));
            Some(match da { Some(i) if weg => { l.remove(i); "Rule deleted" } Some(_) if vorn => "Skipping inserting existing rule", Some(i) => { l[i] = neu; "Rule updated" } None if weg => "Could not delete non-existent rule", None if vorn => { l.insert(0, neu); "Rule inserted" } None => { l.push(neu); "Rule added" } }.into()) };
        let neu = |erlaubt, ports: &str, von: &str, name: &str| assert!(anlegen(regel(erlaubt, false, Protokoll::Tcp, ports, von, name), &nachgestellt)); let stand = || Firewall { an: true, regeln: liste.borrow().iter().map(|z| lesen(&format!("ufw {z}")).unwrap()).collect(), ..Default::default() };
        // Ein einzelnes Gerät sperren, obwohl sein Netz schon erlaubt ist
        neu(true, "22", "192.168.0.0/16", ""); neu(false, "", "192.168.1.50", ""); let f = stand(); assert!(!f.regeln[0].erlaubt && f.regeln[0].adresse == "192.168.1.50" && f.regeln.len() == 2);
        // Dieselbe Regel gibt es schon als Erlaubnis, und eine weitere Erlaubnis steht davor
        liste.borrow_mut().clear(); neu(true, "", "", "Alles"); neu(true, "80", "", ""); neu(false, "80", "", "Zu"); let f = stand(); assert_eq!((f.regeln.len(), f.regeln[0].erlaubt, f.regeln[0].name.as_str()), (2, false, "Zu")); assert_eq!(kommt_durch(&f, 80, false), Offen::Nein);
        // Scheitert ufw, heisst es nicht „gesperrt“
        assert!(!anlegen(regel(false, false, Protokoll::Tcp, "80", "", ""), &|_| None));
    }
    #[test] fn schalter_hinter_einer_sperre() {
        let f = |davor: &str, d: &Dienst| { let mut f = Firewall { an: true, regeln: lesen(davor).into_iter().collect(), ..Default::default() }; f.vorweg(&Auftrag::Dienst(d.kennung.into(), true)); assert!(d.an(&f)); f }; let (kde, ssh, web) = (&DIENSTE[0], &DIENSTE[3], &DIENSTE[6]);
        for (z, d) in [("ufw deny 22", ssh), ("ufw deny 22/tcp", ssh), ("ufw deny from 192.168.0.0/16", ssh), ("ufw reject 1:1023/tcp", ssh), ("ufw deny 1720/udp", kde), ("ufw deny 443", web)] { assert!(d.gesperrt(&f(z, d)), "{z}") }
        for (z, d) in [("ufw deny 23", ssh), ("ufw deny 22/udp", ssh), ("ufw deny out 22", ssh), ("ufw deny from 192.168.1.50", ssh), ("ufw allow 22", ssh), ("ufw deny 1765", kde)] { assert!(!d.gesperrt(&f(z, d)), "{z}") }
        let mut danach = f("", ssh); danach.regeln.push(lesen("ufw deny 22").unwrap()); assert!(!ssh.gesperrt(&danach));
    }
    #[test] fn schalter_und_eigene() { let mut f = Firewall { an: true, regeln: vec![lesen("ufw allow 1714:1764/tcp").unwrap()], ..Default::default() }; assert!(!DIENSTE[0].an(&f)); assert_eq!(eigene(&f).count(), 1); f.regeln.push(lesen("ufw allow 1714:1764/udp comment 'KDE Connect'").unwrap()); assert!(DIENSTE[0].an(&f)); assert_eq!(eigene(&f).count(), 0);
        for d in &DIENSTE { let mut f = Firewall { an: true, ..Default::default() }; f.vorweg(&Auftrag::Dienst(d.kennung.into(), true)); assert!(d.an(&f) && eigene(&f).count() == 0, "{}", d.name); for r in &f.regeln { let l = lesen(&r.zeile).unwrap(); if d.heim { assert_eq!((l.adresse.as_str(), l.ports.as_str(), l.proto, l.besonders), (r.adresse.as_str(), r.ports.as_str(), r.proto, false)) } } f.regeln.pop(); assert!(!d.an(&f)); f.vorweg(&Auftrag::Dienst(d.kennung.into(), false)); assert!(f.regeln.is_empty()) }
    }
}
