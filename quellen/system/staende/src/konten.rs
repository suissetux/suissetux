// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Konten zusammenführen: Ein alter Stand brächte sonst das alte Passwort zurück, und der Mensch käme nicht mehr hinein.
//!
//! Menschliche Konten (Nummern 1000 bis 59999) und das Passwort von root kommen immer aus dem aktuellen System, alle Dienste aus dem Stand.
//! Gelöschte Konten kommen nicht zurück, neue gehen nicht verloren. Ist im aktuellen System nichts Brauchbares lesbar, bleibt der Stand, wie er ist.
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

/// Inhalt der sechs Dateien in /etc
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Konten { pub passwd: String, pub shadow: String, pub group: String, pub gshadow: String, pub subuid: String, pub subgid: String }
pub const DATEIEN: [&str; 6] = ["passwd", "shadow", "group", "gshadow", "subuid", "subgid"];
impl Konten {
    pub fn lesen(etc: &Path) -> std::io::Result<Self> { let l = |n: &str| std::fs::read_to_string(etc.join(n)); Ok(Self { passwd: l("passwd")?, shadow: l("shadow")?, group: l("group")?, gshadow: l("gshadow").unwrap_or_default(), subuid: l("subuid").unwrap_or_default(), subgid: l("subgid").unwrap_or_default() }) }
    pub fn teil(&self, n: &str) -> &str { match n { "passwd" => &self.passwd, "shadow" => &self.shadow, "group" => &self.group, "gshadow" => &self.gshadow, "subuid" => &self.subuid, _ => &self.subgid } }
}
fn name(z: &str) -> &str { z.split(':').next().unwrap_or("") }
fn feld(z: &str, n: usize) -> &str { z.split(':').nth(n).unwrap_or("") }
fn mensch(nr: &str) -> bool { nr.parse::<u32>().is_ok_and(|n| (1000..60000).contains(&n)) }
pub fn menschen(passwd: &str) -> BTreeSet<&str> { passwd.lines().filter(|z| z.split(':').count() == 7 && !name(z).is_empty() && mensch(feld(z, 2))).map(name).collect() }
fn zeilen(v: Vec<String>) -> String { v.into_iter().map(|z| z + "\n").collect() }
/// Kann sich damit jemand mit Passwort anmelden?
pub fn anmeldbar(k: &Konten) -> bool { let m = menschen(&k.passwd); k.shadow.lines().any(|z| m.contains(name(z)) && feld(z, 1).starts_with('$')) }

/// `huelle_da`: Gibt es diese Anmelde-Shell im Stand? Sonst nimmt das Konto /bin/bash, sonst käme niemand mehr hinein.
/// `None`: Das aktuelle System ist unbrauchbar, der Stand behält seine eigenen Konten
pub fn zusammen(aktuell: &Konten, stand: &Konten, huelle_da: impl Fn(&str) -> bool) -> Option<Konten> {
    if !anmeldbar(aktuell) { return None }
    let dienste: BTreeSet<&str> = stand.passwd.lines().map(name).filter(|n| !menschen(&stand.passwd).contains(n)).collect();
    let neu: BTreeSet<&str> = menschen(&aktuell.passwd).into_iter().filter(|n| !dienste.contains(n)).collect(); let alt = menschen(&stand.passwd); let bleibt = |z: &&str| !z.is_empty() && !alt.contains(name(z)) && !neu.contains(name(z));
    let mut passwd: Vec<String> = stand.passwd.lines().filter(bleibt).map(Into::into).collect();
    passwd.extend(aktuell.passwd.lines().filter(|z| neu.contains(name(z))).map(|z| { let h = feld(z, 6); if h.is_empty() || huelle_da(h) { z.to_owned() } else { format!("{}:/bin/bash", z.rsplit_once(':').map_or(z, |x| x.0)) } }));
    let root = aktuell.shadow.lines().find(|z| name(z) == "root");
    let mut shadow: Vec<String> = stand.shadow.lines().filter(bleibt).map(|z| if name(z) == "root" { root.unwrap_or(z).to_owned() } else { z.to_owned() }).collect();
    shadow.extend(aktuell.shadow.lines().filter(|z| neu.contains(name(z))).map(Into::into));
    // Gruppen: Die eigenen der Menschen kommen aus dem aktuellen System, in Dienstgruppen (sudo, lpadmin …) nur die Mitgliedschaft
    let leute = |liste: &str, wer: &BTreeSet<&str>, drin: bool| liste.split(',').filter(|m| !m.is_empty() && wer.contains(m) == drin).map(str::to_owned).collect::<Vec<_>>();
    let mitglieder: BTreeMap<&str, Vec<String>> = aktuell.group.lines().map(|z| (name(z), leute(feld(z, 3), &neu, true))).collect(); let beide: BTreeSet<&str> = alt.union(&neu).copied().collect();
    let eigene = |z: &&str| mensch(feld(z, 2)); let weg: BTreeSet<&str> = stand.group.lines().filter(eigene).map(name).collect();
    let mischen = |z: &str, n: usize| { let mut f: Vec<String> = z.split(':').map(Into::into).collect(); if f.len() > n { let mut m = leute(&f[n], &beide, false); m.extend(mitglieder.get(name(z)).cloned().unwrap_or_default()); f[n] = m.join(",") } f.join(":") };
    let mut group: Vec<String> = stand.group.lines().filter(|z| !z.is_empty() && !eigene(z)).map(|z| mischen(z, 3)).collect(); let da: BTreeSet<String> = group.iter().map(|z| name(z).to_owned()).collect();
    let dazu: Vec<&str> = aktuell.group.lines().filter(|z| eigene(z) && !da.contains(name(z))).collect(); let dazu_n: BTreeSet<&str> = dazu.iter().map(|z| name(z)).collect(); group.extend(dazu.iter().map(|z| z.to_string()));
    let mut gshadow: Vec<String> = stand.gshadow.lines().filter(|z| !z.is_empty() && !weg.contains(name(z)) && !dazu_n.contains(name(z))).map(|z| mischen(z, 3)).collect(); gshadow.extend(aktuell.gshadow.lines().filter(|z| dazu_n.contains(name(z))).map(Into::into));
    let unter = |a: &str, s: &str| { let mut v: Vec<String> = s.lines().filter(bleibt).map(Into::into).collect(); v.extend(a.lines().filter(|z| neu.contains(name(z))).map(Into::into)); zeilen(v) };
    let k = Konten { passwd: zeilen(passwd), shadow: zeilen(shadow), group: zeilen(group), gshadow: zeilen(gshadow), subuid: unter(&aktuell.subuid, &stand.subuid), subgid: unter(&aktuell.subgid, &stand.subgid) };
    // Sicherheitsnetz: Lieber das alte Passwort als gar keines
    (anmeldbar(&k) && k.passwd.lines().any(|z| z.starts_with("root:x:0:"))).then_some(k)
}
/// Während der Probe geänderte Passwörter zurück ins normale System: nur Zeilen von Menschen (und root), die es dort noch gibt und die sich seit Beginn der Probe geändert haben
pub fn zurueck(vorher: &str, danach: &str, normal_passwd: &str, normal_shadow: &str) -> Option<String> {
    let wer = menschen(normal_passwd); let zeile = |t: &str, n: &str| t.lines().find(|z| name(z) == n).map(str::to_owned); let mut anders = false;
    let v = normal_shadow.lines().map(|z| { let n = name(z); if n != "root" && !wer.contains(n) { return z.to_owned() } match (zeile(vorher, n), zeile(danach, n)) { (Some(a), Some(b)) if a != b && feld(&b, 1).starts_with('$') => { anders |= b != z; b } _ => z.to_owned() } }).collect();
    anders.then(|| zeilen(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(p: &str, s: &str, g: &str) -> Konten { Konten { passwd: p.into(), shadow: s.into(), group: g.into(), gshadow: g.lines().map(|z| format!("{}:!::{}\n", name(z), feld(z, 3))).collect(), subuid: menschen(p).iter().map(|n| format!("{n}:100000:65536\n")).collect(), subgid: String::new() } }
    const R: &str = "root:x:0:0:root:/root:/bin/bash\ndaemon:x:1:1::/:/usr/sbin/nologin\n";
    fn alt() -> Konten { k(&format!("{R}sddm:x:101:110::/var/lib/sddm:/bin/false\nanna:x:1000:1000:Anna:/home/anna:/bin/bash\nweg:x:1001:1001::/home/weg:/bin/bash\nnobody:x:65534:65534::/:/usr/sbin/nologin\n"), "root:*:1::::::\ndaemon:*:1::::::\nsddm:!:1::::::\nanna:$y$alt:1::::::\nweg:$y$weg:1::::::\nnobody:*:1::::::\n", "root:x:0:\nsudo:x:27:anna,weg\nsddm:x:110:\nanna:x:1000:\nweg:x:1001:\nfprint:x:120:weg\n") }
    fn neu() -> Konten { k(&format!("{R}neudienst:x:102:111::/:/bin/false\nanna:x:1000:1000:Anna Muster:/home/anna:/usr/bin/fish\nberta:x:1002:1002::/home/berta:/bin/bash\n"), "root:$y$rootneu:1::::::\ndaemon:*:1::::::\nneudienst:!:1::::::\nanna:$y$neu:2::::::\nberta:$y$berta:2::::::\n", "root:x:0:\nsudo:x:27:anna\nneudienst:x:111:\nanna:x:1000:\nberta:x:1002:\nlpadmin:x:112:berta\n") }
    #[test] fn passwort_von_heute() {
        let z = zusammen(&neu(), &alt(), |h| h == "/bin/bash").unwrap();
        for x in ["anna:$y$neu:", "berta:$y$berta:", "root:$y$rootneu:", "sddm:!:"] { assert!(z.shadow.contains(x), "{x}\n{}", z.shadow) } for x in ["$y$alt", "$y$weg", "neudienst"] { assert!(!z.shadow.contains(x), "{x}") }
        assert!(z.passwd.contains("anna:x:1000:1000:Anna Muster:/home/anna:/bin/bash\n") && z.passwd.contains("sddm:x:101") && z.passwd.contains("nobody:") && !z.passwd.contains("weg:") && !z.passwd.contains("neudienst"));
        assert!(z.group.contains("sudo:x:27:anna\n") && z.group.contains("berta:x:1002:\n") && !z.group.contains("weg") && z.group.contains("fprint:x:120:\n") && !z.group.contains("lpadmin")); assert!(z.gshadow.contains("sudo:!::anna\n") && z.gshadow.contains("berta:!::\n") && !z.gshadow.contains("weg"));
        assert_eq!(z.subuid, "anna:100000:65536\nberta:100000:65536\n"); for t in [&z.passwd, &z.group] { let mut n: Vec<&str> = t.lines().map(name).collect(); let l = n.len(); n.sort(); n.dedup(); assert_eq!(n.len(), l) }
        assert_eq!(zusammen(&z, &z, |_| true).unwrap(), z);
    }
    #[test] fn unlesbares_behaelt_den_stand() { for f in [Konten::default(), k(R, "root:*:1::::::\n", ""), { let mut n = neu(); n.shadow = "Müll\0".into(); n }, { let mut n = neu(); n.shadow = n.shadow.replace("$y$", "!$y$"); n }] { assert_eq!(zusammen(&f, &alt(), |_| true), None) } }
    #[test] fn dienst_mit_gleichem_namen() { let mut s = alt(); s.passwd += "berta:x:130:130::/:/bin/false\n"; s.shadow += "berta:!:1::::::\n"; let z = zusammen(&neu(), &s, |_| true).unwrap(); assert_eq!(z.passwd.matches("berta:").count(), 1); assert!(z.shadow.contains("berta:!:")); }
    #[test] fn aenderung_waehrend_der_probe() {
        let (p, s) = (neu().passwd, neu().shadow); let d = s.replace("$y$neu", "$y$ganzneu"); let r = zurueck(&s, &d, &p, &s).unwrap(); assert!(r.contains("anna:$y$ganzneu:") && r.contains("neudienst:!:")); assert_eq!(r.lines().count(), s.lines().count());
        assert_eq!(zurueck(&s, &s, &p, &s), None); assert_eq!(zurueck(&s, &s.replace("$y$neu", "!"), &p, &s), None); assert_eq!(zurueck(&s, &d.replace("neudienst:!", "neudienst:$y$x"), &p, &s).unwrap(), r);
    }
}
