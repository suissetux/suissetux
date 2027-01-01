// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! VPN erkennen, gleich welches Programm es aufgebaut hat: eigene WireGuard-Datei, Firmen-VPN, Proton VPN, Mullvad, NordVPN, Tailscale …
//! Entscheidend ist das Netzwerkgerät im Kern, nicht der Name eines Anbieters. Die Liste gibt nur den schönen Namen, die App und den Befehl zum Trennen dazu.
//! Grenze: IPsec, das ohne NetworkManager und ohne eigenes Netzwerkgerät läuft, ist hier nicht zu sehen.  SPDX-License-Identifier: GPL-3.0-or-later
use std::path::{Path, PathBuf};

pub struct Anbieter { pub name: &'static str, /// So beginnt der Name des Netzwerkgeräts
    schnitt: &'static [&'static str], /// Kommt so in der Kennung der App oder im Namen der Verbindung vor (klein, ohne Leerzeichen, Punkt und Strich)
    wort: &'static str, /// Trennt ohne Verwalterrechte, falls das Programm da ist
    trennen: &'static [&'static str] }
const fn a(name: &'static str, schnitt: &'static [&'static str], wort: &'static str, trennen: &'static [&'static str]) -> Anbieter { Anbieter { name, schnitt, wort, trennen } }
const ANBIETER: [Anbieter; 18] = [
    a("Proton VPN", &["proton", "pvpn"], "protonvpn", &[]), a("Mullvad VPN", &["wg0-mullvad", "wg-mullvad", "mullvad"], "mullvadvpn", &["mullvad", "disconnect"]), a("NordVPN", &["nordlynx", "nordtun", "nordwhisper"], "nordvpn", &["nordvpn", "disconnect"]),
    a("Surfshark", &["surfshark"], "surfshark", &[]), a("ExpressVPN", &["expressvpn"], "expressvpn", &["expressvpnctl", "disconnect"]), a("Windscribe", &["windscribe", "utun420"], "windscribe", &["windscribe-cli", "disconnect"]),
    a("Private Internet Access", &["wgpia"], "piavpn", &["piactl", "disconnect"]), a("IVPN", &["wgivpn"], "ivpn", &["ivpn", "disconnect"]), a("Mozilla VPN", &["moz0"], "mozillavpn", &["mozillavpn", "deactivate"]), a("CyberGhost", &["cyberghost"], "cyberghost", &[]),
    a("Cloudflare WARP", &["CloudflareWARP"], "cloudflarewarp", &["warp-cli", "disconnect"]), a("Tailscale", &["tailscale"], "tailscale", &["tailscale", "down"]), a("ZeroTier", &["zt"], "zerotier", &[]), a("NetBird", &["wt0"], "netbird", &["netbird", "down"]),
    a("AirVPN Eddie", &["eddie", "Eddie"], "eddie", &[]), a("Cisco Secure Client", &["cscotun"], "ciscosecureclient", &[]), a("FortiClient", &["fctvpn"], "forticlient", &[]), a("GlobalProtect", &["gpd"], "globalprotect", &["globalprotect", "disconnect"]),
];
fn schlicht(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() }
/// Der Anbieter nach dem Netzwerkgerät, sonst nach dem Namen der Verbindung („ProtonVPN CH#12“)
pub fn anbieter(schnitt: &str, name: &str) -> Option<&'static Anbieter> { let n = schlicht(name); ANBIETER.iter().find(|a| !schnitt.is_empty() && a.schnitt.iter().any(|s| schnitt.starts_with(s))).or_else(|| ANBIETER.iter().find(|a| n.contains(a.wort))) }
impl Anbieter {
    pub fn app<'a>(&self, apps: &'a [crate::apps::App]) -> Option<&'a crate::apps::App> { apps.iter().find(|x| schlicht(&x.id).contains(self.wort)) }
    /// Nur Programme aus festen Ordnern des Systems, nie aus dem Suchpfad des Benutzers
    pub fn trennbefehl(&self) -> Option<(PathBuf, &'static [&'static str])> { let (p, rest) = self.trennen.split_first()?; ["/usr/bin", "/usr/local/bin", "/opt/piavpn/bin"].iter().map(|o| Path::new(o).join(p)).find(|p| p.is_file()).map(|p| (p, rest)) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stand { #[default] Aus, Verbindet, An }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vpn { pub name: String, pub stand: Stand, /// Netzwerkgerät, solange es verbunden ist
    pub schnitt: String, /// Im NetworkManager gespeichert; leer: Ein anderes Programm hat es aufgebaut
    pub verbindung: String, /// Die laufende Verbindung im NetworkManager
    pub lauf: String }
impl Vpn {
    pub fn schluessel(&self) -> &str { if self.verbindung.is_empty() { &self.schnitt } else { &self.verbindung } }
    pub fn anbieter(&self) -> Option<&'static Anbieter> { anbieter(&self.schnitt, &self.name) }
    /// Ob wir es selbst trennen können. Sonst geht es nur in dem Programm, das es aufgebaut hat
    pub fn trennbar(&self) -> bool { !self.lauf.is_empty() || self.verbindung.is_empty() && self.anbieter().is_some_and(|a| a.trennbefehl().is_some()) }
}

/// Alle Tunnel, die gerade laufen. Virtuelle Maschinen (TAP) und Behälter (Brücken) sind keine VPN
pub fn schnittstellen() -> Vec<String> { schnittstellen_in(Path::new("/sys/class/net")) }
fn schnittstellen_in(o: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(o).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().into_string().ok()?; let l = |d: &str| std::fs::read_to_string(e.path().join(d)).unwrap_or_default(); let zahl = |d: &str| u32::from_str_radix(l(d).trim().trim_start_matches("0x"), 16).ok();
        if zahl("flags")? & 1 == 0 { return None }
        if l("uevent").lines().any(|z| matches!(z, "DEVTYPE=wireguard" | "DEVTYPE=ovpn")) { return Some(n) }
        // 1 = Tunnel, 2 = TAP. Ohne Träger hat kein Programm den Tunnel offen
        let art = zahl("tun_flags")?; (l("carrier").trim() == "1" && (art & 1 != 0 || art & 2 != 0 && anbieter(&n, "").is_some())).then_some(n)
    }).collect(); v.sort(); v
}
/// Tunnel anderer Programme dazunehmen und ordnen: Verbundene zuerst. `belegt` gehört schon zu Verbindungen im NetworkManager
pub fn dazu(v: &mut Vec<Vpn>, schnitte: Vec<String>, belegt: &[String]) {
    v.extend(schnitte.into_iter().filter(|s| !belegt.contains(s)).map(|s| Vpn { name: anbieter(&s, "").map_or_else(|| format!("VPN ({s})"), |a| a.name.into()), stand: Stand::An, schnitt: s, ..Default::default() }));
    v.sort_by(|a, b| b.stand.cmp(&a.stand).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then_with(|| a.schluessel().cmp(b.schluessel())));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn erkennt_tunnel_am_geraet() {
        let o = std::env::temp_dir().join(format!("suissetux-vpn-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o);
        let g = |n: &str, d: &[(&str, &str)]| { let p = o.join(n); std::fs::create_dir_all(&p).unwrap(); for (k, w) in d { std::fs::write(p.join(k), w).unwrap() } };
        g("enp5s0", &[("flags", "0x1003\n"), ("carrier", "1\n"), ("uevent", "INTERFACE=enp5s0\n")]); g("heim", &[("flags", "0x91\n"), ("uevent", "DEVTYPE=wireguard\nINTERFACE=heim\n")]); g("wg9", &[("flags", "0x90\n"), ("uevent", "DEVTYPE=wireguard\n")]);
        g("tun0", &[("flags", "0x1091\n"), ("tun_flags", "0x1001\n"), ("carrier", "1\n")]); g("tun1", &[("flags", "0x1091\n"), ("tun_flags", "0x1001\n"), ("carrier", "0\n")]); g("vnet0", &[("flags", "0x1103\n"), ("tun_flags", "0x5002\n"), ("carrier", "1\n")]);
        g("ztabc123", &[("flags", "0x1103\n"), ("tun_flags", "0x1002\n"), ("carrier", "1\n")]); g("docker0", &[("flags", "0x1003\n"), ("carrier", "1\n"), ("uevent", "DEVTYPE=bridge\n")]); g("pvpnksintrf0", &[("flags", "0x83\n"), ("carrier", "1\n")]);
        assert_eq!(schnittstellen_in(&o), ["heim", "tun0", "ztabc123"]); std::fs::remove_dir_all(&o).unwrap(); assert!(schnittstellen_in(&o).is_empty());
    }
    #[test] fn nennt_den_anbieter() {
        let n = |s, v| anbieter(s, v).map(|a| a.name); assert_eq!((n("proton0", ""), n("", "ProtonVPN CH#12"), n("", "Proton VPN CH-IT#3"), n("wg0-mullvad", ""), n("nordlynx", ""), n("tailscale0", "")), (Some("Proton VPN"), Some("Proton VPN"), Some("Proton VPN"), Some("Mullvad VPN"), Some("NordVPN"), Some("Tailscale")));
        assert_eq!((n("tun0", ""), n("heim", "Heim"), n("wg0", ""), n("", "")), (None, None, None, None));
        let app = |id: &str| crate::apps::App { id: id.into(), ..Default::default() }; let apps = [app("mullvad-browser"), app("proton.vpn.app.gtk"), app("mullvad-vpn")]; assert_eq!((anbieter("proton0", "").unwrap().app(&apps).unwrap().id.as_str(), anbieter("wg0-mullvad", "").unwrap().app(&apps).unwrap().id.as_str()), ("proton.vpn.app.gtk", "mullvad-vpn"));
        assert!(anbieter("proton0", "").unwrap().app(&[app("com.protonvpn.www")]).is_some() && anbieter("nordlynx", "").unwrap().app(&apps).is_none());
    }
    #[test] fn fremde_kommen_dazu_eigene_nicht_doppelt() {
        let mut v = vec![Vpn { name: "Arbeit".into(), verbindung: "/3".into(), ..Default::default() }, Vpn { name: "heim".into(), stand: Stand::An, schnitt: "heim".into(), verbindung: "/2".into(), lauf: "/a/7".into() }];
        dazu(&mut v, vec!["heim".into(), "tun0".into(), "wg0-mullvad".into()], &["heim".into()]); assert_eq!(v.iter().map(|v| (v.name.as_str(), v.schluessel(), v.stand == Stand::An)).collect::<Vec<_>>(), [("heim", "/2", true), ("Mullvad VPN", "wg0-mullvad", true), ("VPN (tun0)", "tun0", true), ("Arbeit", "/3", false)]);
        assert!(v[0].trennbar() && !v[2].trennbar() && !v[3].trennbar());
    }
}
