// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Scanner und Drucker im Netzwerk trotz Firewall finden. ufw ruft dieses Programm als `/etc/ufw/after.init` auf (start, stop, flush-all, status).
//!
//! Viele Geräte sucht man mit einem Rundruf: WSD (Brother, Canon, Kyocera, Ricoh, Xerox …), BJNP (Canon), ENPC (Epson), SNMP, SLP und SSDP (UPnP). Die Antwort kommt
//! dann von einer anderen Adresse als der gefragten. Für die Firewall ist sie fremd und wird verworfen, das Gerät erscheint nicht. Statt einen Bereich
//! dauernd zu öffnen, merkt sich der Kernel Adresse und Anschluss des fragenden Programms und lässt nur dorthin Antworten durch, 10 Sekunden lang.
//!
//! Ein Fehler hier darf die Firewall nie stören: Dann bleibt sie, wie sie ist, und das Programm endet trotzdem mit 0.
use std::process::{Command, Stdio};

/// WSD, BJNP, ENPC, SNMP, SLP, SSDP (UPnP) und einmalige mDNS-Fragen
const ZIELE: &str = "3702,8610:8613,3289,161,427,1900,5353"; const DAUER: &str = "10";
struct Netz { ipt: &'static str, menge: &'static str, familie: &'static str, hinein: &'static str, hinaus: &'static str, rundruf: &'static str }
const NETZE: [Netz; 2] = [
    Netz { ipt: "iptables", menge: "suissetux-suche4", familie: "inet", hinein: "ufw-before-input", hinaus: "ufw-before-output", rundruf: "MULTICAST,BROADCAST" },
    Netz { ipt: "ip6tables", menge: "suissetux-suche6", familie: "inet6", hinein: "ufw6-before-input", hinaus: "ufw6-before-output", rundruf: "MULTICAST" },
];
impl Netz {
    fn merken(&self) -> Vec<&str> { vec!["-p", "udp", "-m", "multiport", "--dports", ZIELE, "-m", "addrtype", "--dst-type", self.rundruf, "-j", "SET", "--add-set", self.menge, "src,src", "--exist"] }
    fn erlauben(&self) -> Vec<&str> { vec!["-p", "udp", "-m", "set", "--match-set", self.menge, "dst,dst", "-j", "ACCEPT"] }
    fn regel(&self, art: &str, kette: &str, r: &[&str]) -> bool { let mut a = vec!["-w", "10", art, kette]; a.extend(r); tu(self.ipt, &a) }
    fn ein(&self) -> bool {
        // Ohne IPv6 in ufw fehlen dessen Ketten
        if !tu(self.ipt, &["-w", "10", "-S", self.hinein]) { return self.familie == "inet6" }
        if !tu("ipset", &["-exist", "create", self.menge, "hash:ip,port", "family", self.familie, "timeout", DAUER, "maxelem", "1024"]) { return false }
        let gut = [(self.hinaus, self.merken()), (self.hinein, self.erlauben())].iter().all(|(k, r)| self.regel("-C", k, r) || self.regel("-I", k, r)); if !gut { self.aus() } gut
    }
    fn aus(&self) { for (k, r) in [(self.hinaus, self.merken()), (self.hinein, self.erlauben())] { while self.regel("-D", k, &r) {} } tu("ipset", &["destroy", self.menge]); }
    fn da(&self) -> bool { self.regel("-C", self.hinaus, &self.merken()) && self.regel("-C", self.hinein, &self.erlauben()) }
}
fn tu(p: &str, a: &[&str]) -> bool { Command::new(p).args(a).env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("start") => for n in &NETZE { if !n.ein() { eprintln!("suissetux-geraetesuche: {} nicht eingerichtet, die Firewall gilt unverändert", n.menge) } },
        Some("stop" | "flush-all") => NETZE.iter().for_each(Netz::aus),
        Some("status") => for n in &NETZE { println!("{}: {}", n.menge, if n.da() { "ein" } else { "aus" }) },
        _ => { eprintln!("after.init {{start|stop|flush-all|status}}"); std::process::exit(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// iptables erlaubt höchstens 15 Anschlüsse je Regel, ein Bereich zählt doppelt; Namen von Mengen höchstens 31 Zeichen
    #[test] fn grenzen() { assert!(ZIELE.split(',').map(|z| 1 + z.contains(':') as usize).sum::<usize>() <= 15); for n in &NETZE { assert!(n.menge.len() < 32); assert!(n.erlauben().contains(&"ACCEPT") && n.erlauben().contains(&n.menge), "nur mit gemerkter Adresse") } }
}
