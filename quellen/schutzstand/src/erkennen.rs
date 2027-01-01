// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Aus Paketen, Startdateien, Diensten und `Roh` wird der `Bericht`. Was sich nicht belegen lässt, heisst „unbekannt“, nie „aktiv“.
use crate::{Apparmor, Bericht, Echtzeit, FASSUNG, Grund, Lage, Programm, Stand, Wurzel, liste::{Eintrag, Liste, Technik, passt}, pakete::{self, Paket}, roh::{self, Beobachter, Roh}, sauber, startdateien::{self, Startdatei}};
use std::collections::{BTreeSet, HashMap};

/// Zustand eines Dienstes bei systemd
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dienst { pub da: bool, pub laeuft: bool, pub gescheitert: bool, pub beschreibung: String }
pub type Dienste = HashMap<String, Dienst>;
/// Dienst von Debian, der die Profile beim Start lädt
pub const APPARMOR: &str = "apparmor.service";

/// Ein installiertes Programm, bevor klar ist, ob es läuft
#[derive(Clone, Debug)]
pub struct Fund { eintrag: Eintrag, bekannt: bool, oberflaeche: Option<Startdatei> }
/// Alles, was ohne Rechte und ohne Dienste zu sehen ist
#[derive(Clone, Debug)]
pub struct Vorlauf { funde: Vec<Fund>, kernel: bool, module: BTreeSet<String>, listen: Vec<(String, i64)>, roh: Option<Roh> }
impl Vorlauf {
    /// Dienste, deren Stand als Nächstes gebraucht wird
    pub fn dienste(&self) -> Vec<String> { let v: BTreeSet<&str> = self.funde.iter().flat_map(|f| f.eintrag.dienste.iter().chain(&f.eintrag.waechter)).map(String::as_str).chain([APPARMOR]).collect(); v.into_iter().map(String::from).collect() }
}

/// `roh`: `None`, wenn der Teil mit Rechten nicht antwortet
pub fn suchen(w: &Wurzel, l: &Liste, roh: Option<Roh>, jetzt: i64) -> Vorlauf {
    let pakete = pakete::installierte(w); let apps = startdateien::alle(w);
    let mut funde: Vec<Fund> = l.programme.iter().filter_map(|e| bekanntes(w, e, &pakete, &apps)).collect(); let mut fremde: Vec<Fund> = vec![];
    // 1. Wer Dateien beim Öffnen anhält, prüft sie: So fallen auch Programme auf, die in keiner Liste stehen
    for b in roh.iter().flat_map(|r| &r.beobachter).filter(|b| b.haelt_an) {
        if l.ausnahmen.programme.contains(&b.pfad) || l.programme.iter().any(|e| gehoert(e, b)) || b.pfad.is_empty() && b.dienst.is_empty() { continue }
        dazu(&mut fremde, am_verhalten(w, b, &pakete, &apps));
    }
    // 2. Pakete, die sich selbst so beschreiben und einen Dienst oder eine Oberfläche haben
    for p in pakete.iter().filter(|p| beschreibt_sich(&p.beschreibung) && !["libs", "libdevel", "doc", "python", "perl", "ruby", "mail", "devel", "oldlibs", "debug", "metapackages"].contains(&p.bereich.as_str())) {
        if passt(&l.ausnahmen.pakete, &p.name) || l.programme.iter().any(|e| e.pakete.contains(&p.name) || passt(&e.dazu, &p.name)) { continue }
        if let Some(f) = aus_paket(w, p, &apps) { dazu(&mut fremde, f) }
    }
    // 3. Startdateien ohne Paket (eigener Installer, Flatpak)
    for s in apps.iter().filter(|s| !s.versteckt && beschreibt_sich(&s.worte)) {
        if funde.iter().chain(&fremde).any(|f| zu(&f.eintrag, s) || f.oberflaeche.as_ref().is_some_and(|o| o.kennung == s.kennung)) || l.programme.iter().any(|e| zu(e, s)) { continue }
        // Die Startdateien aus Paketen sind oben schon beurteilt; ihre Ausnahmen sollen nicht hier wieder auftauchen
        if s.pfad.starts_with("/usr/share/") && pakete::von(w, &s.pfad).is_some() { continue }
        dazu(&mut fremde, Fund { eintrag: Eintrag { kennung: kennung(&s.kennung), name: s.name.clone(), apps: vec![s.kennung.clone()], ..Default::default() }, bekannt: false, oberflaeche: Some(s.clone()) });
    }
    funde.extend(fremde); funde.truncate(16);
    let module = w.text("/proc/modules", 4 << 20).unwrap_or_default().lines().filter_map(|z| z.split(' ').next()).map(String::from).collect();
    Vorlauf { funde, module, listen: roh::listen(w, l, jetzt), kernel: w.text("/sys/module/apparmor/parameters/enabled", 16).is_some_and(|t| t.trim() == "Y"), roh }
}
fn dazu(v: &mut Vec<Fund>, f: Fund) {
    let gleich = |x: &Fund| x.eintrag.kennung == f.eintrag.kennung || x.eintrag.pakete.iter().any(|p| f.eintrag.pakete.contains(p)) || x.eintrag.dienste.iter().any(|d| f.eintrag.dienste.contains(d));
    match v.iter_mut().find(|x| gleich(x)) { Some(x) => { for d in f.eintrag.dienste { if !x.eintrag.dienste.contains(&d) { x.eintrag.dienste.push(d) } } for d in f.eintrag.dateien { if !x.eintrag.dateien.contains(&d) { x.eintrag.dateien.push(d) } } if x.oberflaeche.is_none() { x.oberflaeche = f.oberflaeche } } None => v.push(f) }
}
fn beschreibt_sich(t: &str) -> bool { let t = t.to_lowercase(); ["antivirus", "anti-virus", "antivirenprogramm", "virenscanner", "virenschutz", "virus scanner", "anti-malware", "antimalware", "malware scanner"].iter().any(|w| t.contains(w)) }
/// Gehört diese Startdatei zu dem Programm? Entscheidend ist, was sie startet, nicht wie sie heisst
fn zu(e: &Eintrag, s: &Startdatei) -> bool { e.apps.contains(&s.kennung) || [&s.programm, &s.symbol].iter().any(|p| im_ordner(e, p)) || e.dateien.contains(&s.programm) }
fn im_ordner(e: &Eintrag, p: &str) -> bool { e.ordner.iter().any(|o| p.strip_prefix(o.as_str()).is_some_and(|r| r.starts_with('/'))) }
fn gehoert(e: &Eintrag, b: &Beobachter) -> bool { im_ordner(e, &b.pfad) || e.dateien.contains(&b.pfad) || !b.dienst.is_empty() && (e.dienste.contains(&b.dienst) || e.waechter.contains(&b.dienst)) }

fn bekanntes(w: &Wurzel, e: &Eintrag, pakete: &[Paket], apps: &[Startdatei]) -> Option<Fund> {
    let da: Vec<&Paket> = pakete.iter().filter(|p| e.pakete.contains(&p.name)).collect(); let app = |s: &&Startdatei| !s.versteckt && zu(e, s);
    if da.is_empty() && !e.dateien.iter().any(|d| w.gibt(d)) && !apps.iter().any(|s| e.apps.contains(&s.kennung)) { return None }
    // Zuerst die Oberfläche aus der Liste, sonst eine Startdatei aus dem Ordner oder dem Paket des Programms
    let oberflaeche = apps.iter().find(|s| !s.versteckt && e.apps.contains(&s.kennung)).or_else(|| apps.iter().find(app)).cloned().or_else(|| da.iter().find_map(|p| aus_dateien(&pakete::dateien(w, p), apps)));
    Some(Fund { eintrag: e.clone(), bekannt: true, oberflaeche })
}
fn aus_dateien(v: &[String], apps: &[Startdatei]) -> Option<Startdatei> { apps.iter().find(|s| !s.versteckt && v.contains(&s.pfad)).cloned() }
fn dienste_aus(v: &[String]) -> Vec<String> { v.iter().filter_map(|d| ["/usr/lib/systemd/system/", "/lib/systemd/system/", "/etc/systemd/system/"].iter().find_map(|o| d.strip_prefix(o))).filter(|n| n.ends_with(".service") && !n.contains('/') && !n.contains("@.") && crate::liste::dienstname(n)).map(String::from).take(8).collect() }
fn kennung(s: &str) -> String { let k: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(24).collect(); format!("fremd-{}", k.trim_matches('-')) }

fn am_verhalten(w: &Wurzel, b: &Beobachter, pakete: &[Paket], apps: &[Startdatei]) -> Fund {
    // Hinter Python oder Perl steckt ein Programm, das nur der Dienst beim Namen nennt
    let kurz = b.pfad.rsplit('/').next().unwrap_or("").to_string(); let hilfe = ["python", "perl", "ruby", "node", "java", "bash", "sh", "dash", "mono"].iter().any(|h| kurz == *h || kurz.strip_prefix(h).is_some_and(|r| r.bytes().all(|c| c.is_ascii_digit() || c == b'.')));
    let datei = if hilfe { ["/usr/lib/systemd/system/", "/lib/systemd/system/"].iter().map(|o| format!("{o}{}", b.dienst)).find(|d| !b.dienst.is_empty() && w.gibt(d)) } else { Some(b.pfad.clone()) };
    let paket = datei.and_then(|d| pakete::von(w, &d)).and_then(|n| pakete.iter().find(|p| p.name == n)); let dienst = b.dienst.trim_end_matches(".service"); let eigen = if hilfe || kurz.is_empty() { dienst } else { &kurz };
    // Programme mit eigenem Installer liegen meist unter /opt/<name>
    let ordner: Vec<String> = b.pfad.strip_prefix("/opt/").and_then(|r| r.split('/').next()).filter(|_| b.pfad.matches('/').count() > 2).map(|o| format!("/opt/{o}")).into_iter().collect();
    let mut e = Eintrag { kennung: kennung(if dienst.is_empty() { eigen } else { dienst }), pakete: paket.iter().map(|p| p.name.clone()).collect(), dateien: if hilfe || b.pfad.is_empty() { vec![] } else { vec![b.pfad.clone()] }, ordner, dienste: Some(b.dienst.clone()).filter(|d| !d.is_empty()).into_iter().collect(), ..Default::default() };
    let oberflaeche = apps.iter().find(|s| !s.versteckt && zu(&e, s)).cloned().or_else(|| paket.and_then(|p| aus_dateien(&pakete::dateien(w, p), apps)));
    e.name = oberflaeche.as_ref().map(|o| o.name.clone()).or_else(|| paket.map(|p| p.name.clone())).unwrap_or_default(); if e.name.is_empty() && e.dienste.is_empty() { e.name = sauber(eigen, 60) }
    Fund { eintrag: e, bekannt: false, oberflaeche }
}
fn aus_paket(w: &Wurzel, p: &Paket, apps: &[Startdatei]) -> Option<Fund> {
    let v = pakete::dateien(w, p); let (dienste, oberflaeche) = (dienste_aus(&v), aus_dateien(&v, apps)); if dienste.is_empty() && oberflaeche.is_none() { return None }
    Some(Fund { eintrag: Eintrag { kennung: kennung(&p.name), name: oberflaeche.as_ref().map_or_else(|| sauber(&p.name, 60), |o| o.name.clone()), pakete: vec![p.name.clone()], dienste, ..Default::default() }, bekannt: false, oberflaeche })
}

/// `dienste`: `None`, wenn systemd nicht antwortet
pub fn beurteilen(v: Vorlauf, dienste: Option<&Dienste>) -> Bericht {
    let apparmor = apparmor(v.kernel, v.roh.as_ref(), dienste.map(|d| d.get(APPARMOR).is_some_and(|d| d.laeuft)));
    let programme = v.funde.iter().map(|f| programm(f, &v, dienste)).collect();
    // Ist AppArmor im Kernel aus, gibt es keine Liste der Profile; dann fehlt auch nichts
    Bericht { fassung: FASSUNG, vollstaendig: dienste.is_some() && v.roh.as_ref().is_some_and(|r| r.alle_gesehen && (r.profile_gelesen || !v.kernel)), apparmor, programme }
}
fn apparmor(kernel: bool, roh: Option<&Roh>, dienst: Option<bool>) -> Apparmor {
    if !kernel { return Apparmor { lage: Lage::Aus, grund: Grund::Kernel, ..Default::default() } }
    let Some(r) = roh.filter(|r| r.profile_gelesen) else { return Apparmor { lage: Lage::Unbekannt, grund: Grund::NichtLesbar, ..Default::default() } };
    let (lage, grund) = if r.durchgesetzt == 0 && r.nur_melden == 0 { (Lage::Eingeschraenkt, Grund::KeineRegeln) } else if r.durchgesetzt == 0 || r.alles_nur_melden { (Lage::Eingeschraenkt, Grund::NurMeldung) } else if dienst == Some(false) { (Lage::Eingeschraenkt, Grund::Dienst) } else { (Lage::Aktiv, Grund::Keiner) };
    Apparmor { lage, grund, durchgesetzt: r.durchgesetzt, nur_melden: r.nur_melden }
}
fn programm(f: &Fund, v: &Vorlauf, dienste: Option<&Dienste>) -> Programm {
    let e = &f.eintrag; let laeuft = |n: &String| dienste.and_then(|d| d.get(n)).is_some_and(|d| d.laeuft);
    // Das Aussagekräftigste zuerst: Wer anhält, geht vor
    let wache = v.roh.iter().flat_map(|r| &r.beobachter).filter(|b| gehoert(e, b)).max_by_key(|b| (b.haelt_an, b.laufwerk));
    let stand = if wache.is_some() || e.dienste.iter().chain(&e.waechter).any(laeuft) { Stand::Aktiv } else if dienste.is_some() && !(e.dienste.is_empty() && !f.bekannt) { Stand::NichtAktiv } else { Stand::Unbekannt };
    let alles = v.roh.as_ref().is_some_and(|r| r.alle_gesehen); let geladen = e.module.iter().any(|m| v.module.contains(m));
    let echtzeit = match wache { Some(b) if b.haelt_an => Echtzeit::Blockiert, Some(_) => Echtzeit::Meldet, None if stand == Stand::NichtAktiv => Echtzeit::Aus, None => match e.technik { Technik::Fanotify if alles => Echtzeit::Aus, Technik::Modul if !geladen => Echtzeit::Aus, _ if geladen && stand == Stand::Aktiv => Echtzeit::Geladen, _ => Echtzeit::Unbekannt } };
    // Der Teil mit Rechten sieht auch Ordner, die hier verschlossen sind
    let von = |l: &[(String, i64)]| l.iter().find(|x| x.0 == e.kennung).map(|x| x.1); let mut name = e.name.clone();
    if name.is_empty() { name = e.dienste.iter().find_map(|d| dienste?.get(d)).map(|d| sauber(&d.beschreibung, 60)).filter(|s| !s.is_empty()).or_else(|| e.dienste.first().map(|d| sauber(d.trim_end_matches(".service"), 60))).unwrap_or_else(|| e.kennung.clone()) }
    Programm { kennung: e.kennung.clone(), name, bekannt: f.bekannt, stand, echtzeit, nur_ordner: wache.is_some_and(|b| !b.laufwerk), liste: von(&v.listen).max(v.roh.as_ref().and_then(|r| von(&r.listen))),
        oeffnen: f.oberflaeche.as_ref().map(|o| o.kennung.clone()), symbol: f.oberflaeche.as_ref().map(|o| o.symbol.clone()).filter(|s| !s.is_empty()), dienste: e.dienste.iter().chain(e.waechter.iter().filter(|w| !e.dienste.contains(w))).cloned().collect() }
}
