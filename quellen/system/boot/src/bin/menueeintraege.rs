// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// menueeintraege: schreibt die Einträge des Bootmenüs für grub.cfg (Aufruf durch /etc/grub.d/09_suissetux).
// Mit Secure Boot lädt GRUB nur seine eingebaute Schrift. Die Beschriftungen kommen darum als Bilder (Klasse sx-…); den Text dazu schieben
// Leerzeichen (sx_l) aus dem sichtbaren Bereich, sobald Grafik und Bilder wirklich da sind. Die Einträge selbst stammen aus Debians 10_linux und 30_uefi-firmware.
//
// GRUB misst jeden ausgeführten Befehl und jede gelesene Datei ins Startprotokoll des TPM. Das fasst nur 64 KB, und die Schlüssellisten von Secure Boot
// füllen davon oft mehr als die Hälfte. Ist es voll, meldet der Kernel das mitten im Startbild. Darum: wenige Befehle, und die früheren Stände in einer eigenen
// Datei, die GRUB erst beim Öffnen des Untermenüs liest.
// Endet mit Fehler, sobald etwas anders aussieht als erwartet: dann nimmt 09_suissetux Debians Einträge.  SPDX-License-Identifier: GPL-3.0-or-later
//
// Dazu kommen andere Systeme im PC (über deren eigenen Startlader) und auf Btrfs die früheren Stände in einem Untermenü.
// Auf Btrfs ist das Menü zehn Sekunden sichtbar, auf ext4 erscheint es nur mit Esc (festgelegt am 30.12.2026).
#[path = "../beschriftung.rs"]
mod beschriftung;
use beschriftung::{Zeichen, Zeile};
use staende::{Anlass, Art, Stand};
use std::{collections::{BTreeMap, BTreeSet}, path::Path, process::{Command, ExitCode, Stdio}};
use systeme::laufwerk::Starter;

const BILDER: &str = "/boot/grub/themes/suissetux/icons"; const SCHRIFTEN: &str = "/usr/share/fonts/suissetux";

fn ausgabe(skript: &str) -> Option<String> {
    let a = Command::new("sh").arg(skript).stderr(Stdio::inherit()).output().ok()?;
    if a.status.success() { String::from_utf8(a.stdout).ok() } else { None }
}
/// „menuentry 'Titel' Rest“ → (Einrückung, Titel, Rest)
fn eintrag(z: &str) -> Option<(&str, &str, &str)> {
    let (vor, r) = z.split_once("menuentry '")?; let (t, rest) = r.split_once('\'')?;
    if vor.trim().is_empty() && !t.is_empty() && rest.trim_end().ends_with('{') { Some((vor, t, rest)) } else { None }
}

// ---- Texte ----
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spr { De, Fr, It, En }
fn sprache(locale_conf: &str) -> Spr { match locale_conf.lines().find_map(|z| z.trim().strip_prefix("LANG=")).unwrap_or("").trim_matches(['"', '\'']).split(['_', '.']).next() { Some("de") => Spr::De, Some("fr") => Spr::Fr, Some("it") => Spr::It, _ => Spr::En } }
fn w(s: Spr, t: [&'static str; 4]) -> &'static str { t[s as usize] }
fn frueher(s: Spr) -> &'static str { w(s, ["Frühere Stände", "États antérieurs", "Stati precedenti", "Earlier states"]) }
fn verschluesselt(s: Spr) -> &'static str { w(s, ["Verschlüsseltes System", "Système chiffré", "Sistema cifrato", "Encrypted system"]) }
fn bitlocker(s: Spr) -> &'static str { w(s, ["fragt evtl. nach dem BitLocker-Schlüssel", "demande peut-être la clé BitLocker", "può chiedere la chiave BitLocker", "may ask for the BitLocker key"]) }
fn standname(s: Spr, st: &Stand, zeit: &str) -> String {
    match (st.art, st.anlass) {
        (Art::Geprueft, _) => format!("{}, {zeit}", w(s, ["Geprüfter Stand", "État vérifié", "Stato verificato", "Checked state"])), (Art::Werk, _) => format!("{}, {zeit}", w(s, ["Werkzustand", "État d’usine", "Stato di fabbrica", "Factory state"])),
        _ if !st.name.is_empty() => format!("{zeit}, {}", st.name), (_, Anlass::Hand) => format!("{zeit}, {}", w(s, ["selbst erstellt", "créé par vous", "creato da Lei", "created by you"])),
        (_, Anlass::Zurueck) => format!("{zeit}, {}", w(s, ["vor dem Zurückkehren", "avant le retour", "prima del ripristino", "before going back"])), _ => format!("{zeit}, {}", w(s, ["vor einem Update", "avant une mise à jour", "prima di un aggiornamento", "before an update"])),
    }
}
fn mit_kernel(s: Spr) -> &'static str { w(s, [" mit Kernel {}", " avec le noyau {}", " con kernel {}", " with kernel {}"]) }
fn mit_aelterem(s: Spr) -> &'static str { w(s, [" mit älterem Kernel {}", " avec ancien noyau {}", " con kernel precedente {}", " with older kernel {}"]) }
fn seit(s: Spr) -> &'static str { w(s, ["seit", "du", "dal", "since"]) }
/// „7.3.8+deb13-amd64“ → „7.3.8“; gibt es davon zwei, steht die ganze Fassung da
fn kurz(v: &str, alle: &[&str]) -> String { let k = |v: &str| v.split(['+', '-']).next().unwrap_or(v).to_owned(); if alle.iter().filter(|a| k(a) == k(v)).count() > 1 { v.into() } else { k(v) } }
/// Der erste ist die Vorgabe. Bei den älteren steht dabei, seit wann sie auf dem Computer sind: So lassen sich auch zwei auseinanderhalten
fn kernelname(s: Spr, v: &str, alle: &[&str], zeit: &str) -> Zeile {
    let k = kurz(v, alle); let erster = alle.first() == Some(&v); let fett = "SuisseTux".to_owned();
    if erster { Zeile { zeichen: Zeichen::Start, fett, text: mit_kernel(s).replace("{}", &k), rechts: String::new() } } else { Zeile { zeichen: Zeichen::Uhr, fett, text: mit_aelterem(s).replace("{}", &k), rechts: if zeit.is_empty() { String::new() } else { format!("{} {zeit}", seit(s)) } } }
}
/// Text für eine Zeile von grub.cfg in einfachen Anführungszeichen
fn rein(t: &str) -> String { t.chars().filter(|c| !c.is_control()).map(|c| if c == '\'' { '’' } else { c }).collect() }

#[derive(Default)]
struct Dazu {
    andere: Vec<(Starter, String)>, staende: Vec<(Stand, String)>,
    /// Beschriftung je Kernel: Fassung → Zeile
    kernel: BTreeMap<String, Zeile>,
    /// Nur diese Kernel (während eines Umbaus der Startdateien), sonst alle
    nur: Option<Vec<String>>, frueher: String,
    /// Klasse mit eigenem Bild für eine Zeile
    bild: BildWahl,
}
type BildWahl = Option<Box<dyn Fn(&Zeile) -> String>>;

/// Mit NVIDIA-Karte entsteht das Kernelmodul auf dem Computer selbst. Fehlt es einem Kernel (zu neu für den Treiber), rückt er nach hinten: Vorgabe ist immer einer mit Bild
fn mit_modul_zuerst(linux: &str, hat: &dyn Fn(&str) -> bool) -> String {
    let (mut kopf, mut gut, mut ohne, mut jetzt) = (String::new(), String::new(), String::new(), None::<(bool, String)>);
    for z in linux.lines() {
        if z.starts_with("menuentry ") { let v = z.split_once("with Linux ").and_then(|(_, r)| r.split('\'').next()).unwrap_or(""); jetzt = Some((hat(v), String::new())) }
        match &mut jetzt { None => { kopf.push_str(z); kopf.push('\n') } Some((_, t)) => { t.push_str(z); t.push('\n') } }
        if z == "}" && let Some((h, t)) = jetzt.take() { if h { gut.push_str(&t) } else { ohne.push_str(&t) } }
    }
    if gut.is_empty() || ohne.is_empty() || jetzt.is_some() { linux.into() } else { kopf + &gut + &ohne }
}
fn hat_nvidia(v: &str) -> bool { !v.is_empty() && !v.contains('/') && std::fs::read_dir(format!("/usr/lib/modules/{v}/updates/dkms")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("nvidia.ko")) }

/// Fassungen in der Reihenfolge des Menüs
fn fassungen(linux: &str) -> Vec<&str> { linux.lines().filter(|z| z.starts_with("menuentry ")).filter_map(|z| z.split_once("with Linux ")?.1.split('\'').next()).collect() }
/// Seit wann ein Kernel da ist: dpkg schreibt diese Datei beim Einspielen
fn eingespielt(v: &str) -> Option<u64> { if v.contains('/') { return None } let p = Path::new("/var/lib/dpkg/info"); [format!("linux-image-{v}.list"), format!("linux-image-{v}:amd64.list")].iter().find_map(|n| p.join(n).metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()) }

/// Alles zwischen den geschweiften Klammern des ersten Eintrags, samt seiner Fassung
fn rumpf_des_ersten(linux: &str) -> Option<(String, String)> {
    let mut z = linux.lines().skip_while(|z| !z.trim_start().starts_with("menuentry ")); let version = z.next()?.split_once("with Linux ")?.1.split('\'').next()?.to_owned(); Some((version, z.take_while(|z| *z != "}").map(|z| format!("{z}\n")).collect()))
}
/// Das normale System heisst immer `@`. Läuft gerade eine Kopie, stünde sonst deren Name im Menü
fn normal(z: &str) -> String { let Some((a, r)) = z.split_once("rootflags=subvol=") else { return z.into() }; let (n, r) = r.split_once(' ').unwrap_or((r, "")); format!("{a}rootflags=subvol={} {r}", if staende::nummer(n).is_some() { "@" } else { n }) }

/// Hält die Textkonsole zurück, bis das Startbild steht: Sonst räumt Debians Kernel den Bildschirm schwarz (numlock/src/bin/konsole.rs gibt sie zurück).
/// Nur beim ersten Eintrag. Älterer Kernel und frühere Stände sind für den Notfall da und starten ohne solche Feinheiten.
const KONSOLE: &str = " fbcon=map:1";
/// Überflüssig in jedem Eintrag: Die Module sind geladen, sonst läse GRUB diese Datei nicht, und der Kernel ist nicht gepackt. `recordfail` ersetzt auf Btrfs der eigene Zähler
fn noetig(t: &str, btrfs: bool) -> bool { !(t.starts_with("insmod ") || t.starts_with("echo\t'") || t == "load_video" || t.starts_with("if [ x$grub_platform = xxen ]") || t.contains("linux_gfx_mode=") || t == "export linux_gfx_mode" || btrfs && t == "recordfail") }
/// (Einträge für grub.cfg, Inhalt von sx-staende.cfg)
fn umbauen(linux: &str, uefi: &str, d: &Dazu) -> Option<(String, String)> {
    let btrfs = linux.contains("rootflags=subvol="); let (mut rumpf, mut n) = (String::new(), 0);
    let bild = |z: &Zeile| d.bild.as_ref().map_or_else(|| "sx-ohne".into(), |b| b(z)); let mut auslassen = false;
    for z in linux.lines() {
        let t = z.trim_start();
        if auslassen { if z == "}" { auslassen = false } continue }
        if t.starts_with("submenu ") { return None }
        if t.starts_with("menuentry ") {
            let version = z.split_once("with Linux ").and_then(|(_, r)| r.split('\'').next())?; let (vor, _, rest) = eintrag(z)?;
            if d.nur.as_ref().is_some_and(|n| !n.iter().any(|k| k == version)) { auslassen = true; continue }
            // Fehlt das Bild mit der Fassung, nimmt GRUB das feste aus der zweiten Klasse
            let fest = if n == 0 { "sx-start" } else { "sx-alt" }; let eigen = d.kernel.get(version).map(&bild).filter(|b| b != "sx-ohne").map_or(String::new(), |b| format!("{b} --class "));
            rumpf.push_str(&format!("{vor}menuentry \"$sx_l\"'SuisseTux (Linux {version})' --class {eigen}{fest}{rest}\n\tsx_startbild\n{}", if btrfs { "\tsx_zaehlen\n" } else { "" })); n += 1;
        } else if noetig(t, btrfs) {
            rumpf.push_str(normal(z).trim_end().replace("$linux_gfx_mode", "keep").as_str()); // Wahl des Benutzers für Numlock, siehe NUMLOCK; ohne Wahl ist die Angabe leer und fällt weg
            if t.starts_with("linux\t") { if n == 1 && !t.contains("fbcon=") { rumpf.push_str(KONSOLE) } rumpf.push_str(if btrfs { " $sx_numlock $sx_ruhig" } else { " $sx_numlock" }) } rumpf.push('\n')
        }
    }
    if n == 0 || linux.matches("\tlinux\t").count() < n { return None }
    for (i, (s, name)) in d.andere.iter().enumerate() {
        // GRUB schaut selbst nach, ob es das noch gibt: Ist das Laufwerk ausgebaut oder das System gelöscht, fehlt der Eintrag sofort. Ohne sichtbares Menü entfällt die Suche
        rumpf.push_str(&format!("if [ \"$sx_menue\" != 0 ]; then if search --no-floppy --fs-uuid --set=sx_wo {0}; then if [ -f \"($sx_wo){1}\" ]; then\nmenuentry \"$sx_l\"'{2}' --class {3} $menuentry_id_option 'sx-fremd-{4}' {{\n\tinsmod part_gpt\n\tinsmod fat\n\tinsmod chain\n\tsearch --no-floppy --fs-uuid --set=root {0}\n\tchainloader {1}\n}}\nfi; fi; fi\n", s.uuid, s.pfad, rein(name), bild(&Zeile::neu(Zeichen::Laufwerk, name)), i + 1));
    }
    let mut stand_zeilen = String::new();
    if btrfs && !d.staende.is_empty() && let Some((version, muster)) = rumpf_des_ersten(linux) {
        for (s, name) in &d.staende {
            let k = s.kerne.first()?; let (Some(kern), Some(abbild)) = (k.dateien.get(&format!("vmlinuz-{}", k.version)), k.dateien.get(&format!("initrd.img-{}", k.version))) else { continue }; if [kern, abbild].iter().any(|h| h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit())) { continue }
            let mut r = String::new(); let mut teile = 0;
            for z in muster.lines() {
                let t = z.trim_start(); if !noetig(t, true) { continue }
                let y = z.replace(&format!("/vmlinuz-{version} "), &format!("/staende/{kern} ")).replace(&format!("/initrd.img-{version}"), &format!("/staende/{abbild}")); if y != z { teile += 1 }
                if t.starts_with("linux\t") { let y = normal(&y).replacen("rootflags=subvol=@ ", &format!("rootflags=subvol={} ", staende::kopie(s.nr)), 1); r.push_str(&format!("{} suissetux.stand={} $sx_numlock\n", y.trim_end(), s.nr)) } else { r.push_str(&format!("{}\n", y.replace("$linux_gfx_mode", "keep"))) }
            }
            if teile != 2 || !r.contains(&format!("rootflags=subvol={} ", staende::kopie(s.nr))) { continue }
            stand_zeilen.push_str(&format!("menuentry \"$sx_l\"'{}' --class {} $menuentry_id_option 'stand-{}' {{\n\tsx_startbild\n{r}}}\n", rein(name), bild(&Zeile::neu(Zeichen::Uhr, name)), s.nr));
        }
        if !stand_zeilen.is_empty() { rumpf.push_str(&format!("submenu \"$sx_l\"'{}' --class {} $menuentry_id_option 'sx-staende' {{\n\tsource $prefix/{STAENDE}\n}}\n", rein(&d.frueher), bild(&Zeile::neu(Zeichen::Staende, &d.frueher)))) }
    }
    for z in uefi.lines() { if z.trim_start().starts_with("menuentry ") { let (vor, titel, rest) = eintrag(z)?; rumpf.push_str(&format!("{vor}menuentry \"$sx_l\"'{}' --class sx-uefi{rest}\n", rein(titel))) } else { rumpf.push_str(z); rumpf.push('\n') } }
    let rueckweg = if stand_zeilen.is_empty() { None } else { [Art::Geprueft, Art::Normal, Art::Werk].iter().find_map(|a| d.staende.iter().find(|s| s.0.art == *a && stand_zeilen.contains(&format!("'stand-{}'", s.0.nr)))).map(|s| s.0.nr) };
    let zaehler = match (btrfs, rueckweg) { (true, Some(n)) => format!("{ZAEHLER}{}", RUECKWEG.replace("NUMMER", &n.to_string())), (true, None) => ZAEHLER.into(), _ => String::new() };
    // So viele Zeilen stehen im Menü; danach richtet sich der Kasten. Im Untermenü der früheren Stände sind es andere
    let thema = |zeilen: usize| zeilen.clamp(3, 7); let haupt = thema(rumpf.lines().filter(|z| { let t = z.trim_start(); t.starts_with("menuentry ") || t.starts_with("submenu ") }).count());
    if !stand_zeilen.is_empty() { stand_zeilen = format!("if [ -n \"$theme\" ]; then set theme=\"$prefix/themes/suissetux/theme-{}.txt\"; fi\n{stand_zeilen}", thema(stand_zeilen.matches("menuentry \"$sx_l\"").count())) }
    let aussehen = THEMA.replace("ZEILEN", &haupt.to_string()); Some((format!("{NUMLOCK}{zaehler}{}{rumpf}", if btrfs { SICHTBAR.replace("THEMA", &aussehen) } else { VERBORGEN.replace("THEMA", &aussehen) }), stand_zeilen))
}
/// Kommt das System nach einem Update zweimal nicht bis zur Anmeldung, startet beim dritten Mal der geprüfte Stand. `neu` setzt das Paketsystem, gelöscht wird der Zähler nach dem ersten gelungenen Start.
/// `sx_ruhig` sagt dem Startwächter, dass niemand das Menü berührt hat: GRUB löscht `fallback` beim ersten Tastendruck. Nur solche Starts lassen sich vergleichen.
/// `fallback` hat dazu seinen eigentlichen Zweck: Lässt sich der erste Kernel nicht laden, kommt der zweite.
const ZAEHLER: &str = r#"function sx_zaehlen {
  if [ "${sx_lauf}" = eins ]; then set sx_lauf=zwei; save_env sx_lauf; fi
  if [ "${sx_lauf}" = neu ]; then set sx_lauf=eins; save_env sx_lauf; fi
  if [ -n "${fallback}" -a -z "${sx_wieder}" ]; then set sx_ruhig=suissetux.ruhig=1; fi
}
set fallback=1
"#;
const RUECKWEG: &str = "if [ \"${sx_lauf}\" = zwei -a \"${boot_once}\" != true ]; then set default='sx-staende>stand-NUMMER'; fi\n";
/// Ganz zuoberst in grub.cfg (Aufruf durch /etc/grub.d/00_anfang). GRUB ruft grub.cfg aus einer kleinen Datei auf der EFI-Partition auf; Esc im Menü führte darum
/// auf seine Befehlszeile, wo ohne Fachwissen niemand weiterkommt. So kommt nach Esc wieder das Menü. Wer die Befehlszeile will, drückt dort weiterhin c.
/// Die Zahl der Runden ist begrenzt: Liesse sich die Datei nicht lesen, drehte sich GRUB sonst für immer im Kreis.
const ANFANG: &str = r#"if [ -z "${sx_innen}" -a -s "$prefix/grub.cfg" ]; then
  set sx_innen=1
  export sx_innen sx_wieder
  for sx_runde in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32; do
    configfile "$prefix/grub.cfg"
    set sx_wieder=1
  done
fi
"#;
/// Aus dem Merker von GRUB (`grubenv`, ungeschützt auf der Startpartition) gelten nur 0 und 1. Sein Text kommt nie selbst auf die Kernelzeile, sonst liesse sich darüber etwas einschleusen.
const NUMLOCK: &str = r#"set sx_numlock=
if [ "${suissetux_numlock}" = 1 ]; then set sx_numlock=suissetux.numlock=1; fi
if [ "${suissetux_numlock}" = 0 ]; then set sx_numlock=suissetux.numlock=0; fi
export sx_numlock
"#;
/// ext4: GRUB zeigt sofort dasselbe Bild, mit dem danach das Startbild weiterläuft; ein Menü gibt es im Normalfall nicht. Es erscheint mit Esc
/// oder von selbst, wenn der letzte Start nicht bis zum Ende kam (recordfail).
/// Zeitfenster für Esc: 3 Sekunden (vorher 1).
const VERBORGEN: &str = r#"function sx_startbild {
  if [ "$sx_menue" = 1 -a -f "$prefix/themes/suissetux/start.png" ]; then
    background_image -m stretch "$prefix/themes/suissetux/start.png"
    clear
  fi
}
set sx_menue=0
if [ -n "${sx_wieder}" ]; then
  set sx_menue=1
  set timeout=60
elif [ "${recordfail}" = 1 ]; then
  set sx_menue=1
  set timeout=12
else
  if loadfont unicode; then
    set gfxmode=auto
    load_video
    insmod gfxterm
    insmod png
    if [ -f "$prefix/themes/suissetux/start.png" ]; then
      if terminal_output gfxterm; then
        background_image -m stretch "$prefix/themes/suissetux/start.png"
        clear
      fi
    fi
  fi
  if sleep --interruptible 3; then
    set timeout_style=hidden
    set timeout=0
  else
    set sx_menue=1
    set timeout=60
  fi
fi
if [ "$sx_menue" = 1 ]; then
set timeout_style=menu
terminal_output console
THEMAfi
"#;
/// Btrfs: Das Menü mit den früheren Ständen steht zehn Sekunden da, Enter startet sofort. In den Einstellungen Vorgemerktes startet ohne Warten
const SICHTBAR: &str = r#"function sx_startbild {
  if [ -n "$theme" -a -f "$prefix/themes/suissetux/start.png" ]; then
    if [ "$sx_bild" != 1 ]; then background_image -m stretch "$prefix/themes/suissetux/start.png"; fi
    clear
  fi
}
set timeout_style=menu
set timeout=10
if [ "${boot_once}" = true ]; then set timeout=1; fi
if [ -n "${sx_wieder}" ]; then set timeout=60; fi
THEMA"#;
/// Das Startbild liegt schon vor dem Menü bereit: GRUB räumt den Schirm beim Verlassen des Menüs und entpackte es sonst erst dann, so lange war alles schwarz
const THEMA: &str = r#"if loadfont unicode; then
  set gfxmode=1920x1080,1600x900,1280x720,auto
  load_video
  insmod gfxterm
  if terminal_output gfxterm; then
    insmod gfxmenu
    insmod png
    if [ -f "$prefix/themes/suissetux/start.png" ]; then
      if background_image -m stretch "$prefix/themes/suissetux/start.png"; then set sx_bild=1; export sx_bild; fi
    fi
    if [ -f "$prefix/themes/suissetux/icons/sx-start.png" ]; then
      set theme="$prefix/themes/suissetux/theme-ZEILEN.txt"
      set sx_l="                                                            "
      export theme sx_l
    fi
  fi
fi
"#;
/// Die Einträge der früheren Stände, neben grub.cfg. GRUB liest sie erst beim Öffnen des Untermenüs
const STAENDE: &str = "sx-staende.cfg"; const GRUB: &str = "/boot/grub";
/// Vor grub.cfg geschrieben: Die Einträge darin gelten auch mit dem alten Menü, denn ihre Startdateien liegen schon bereit
fn staende_schreiben(ort: &Path, t: &str) -> std::io::Result<()> {
    use std::{fs, io::Write, os::unix::fs::OpenOptionsExt}; let ziel = ort.join(STAENDE);
    if t.is_empty() { return match fs::remove_file(&ziel) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }
    if fs::read_to_string(&ziel).is_ok_and(|a| a == t) { return Ok(()) }
    let neu = ort.join(".sx-staende.neu"); let _ = fs::remove_file(&neu); let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&neu)?; f.write_all(t.as_bytes())?; f.sync_all()?; fs::rename(&neu, &ziel)?; fs::File::open(ort)?.sync_all()
}
/// Datum und Uhrzeit in der Schreibweise der Systemsprache
fn zeit(z: u64, s: Spr) -> String { Command::new("date").arg(format!("--date=@{z}")).arg(if matches!(s, Spr::En) { "+%-d %b %Y, %H:%M" } else { "+%d.%m.%Y, %H:%M" }).env("LC_ALL", "C.UTF-8").output().ok().filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok()).map(|t| t.trim().to_owned()).unwrap_or_default() }
fn sammeln(linux: &str) -> Dazu {
    let conf = std::fs::read_to_string("/etc/locale.conf").unwrap_or_default(); let s = sprache(&conf);
    let esp = systeme::laufwerk::kennung("/boot/efi").unwrap_or_default();
    // Ohne Kennung der eigenen EFI-Partition stünde SuisseTux selbst als fremdes System im Menü
    let andere = if esp.is_empty() { vec![] } else { systeme::laufwerk::starter(&esp) }; let namen = protokoll::eindeutig(&andere.iter().map(|a| a.was.clone()).collect::<Vec<_>>(), verschluesselt(s));
    let andere: Vec<(Starter, String)> = andere.into_iter().zip(namen).map(|(a, n)| { let n = if a.was.bitlocker { format!("{n} ({})", bitlocker(s)) } else { n }; (a, n) }).collect();
    let staende: Vec<(Stand, String)> = staende::geordnet(staende::lesen(Path::new(staende::ORT))).into_iter().map(|x| { let n = standname(s, &x, &zeit(x.zeit, s)); (x, n) }).collect();
    let nur = std::env::var("SUISSETUX_KERNE").ok().map(|t| t.split_whitespace().map(str::to_owned).collect::<Vec<_>>()).filter(|v| !v.is_empty());
    let da: Vec<&str> = fassungen(linux).into_iter().filter(|v| nur.as_ref().is_none_or(|n| n.iter().any(|k| k == v))).collect(); let kernel = da.iter().map(|v| ((*v).to_owned(), kernelname(s, v, &da, &eingespielt(v).map(|z| zeit(z, s)).unwrap_or_default()))).collect();
    let mut d = Dazu { andere, staende, kernel, nur, frueher: frueher(s).into(), bild: None };
    if let Some(sch) = beschriftung::Schriften::laden(Path::new(SCHRIFTEN)) && Path::new(BILDER).is_dir() {
        for a in &mut d.andere { a.1 = beschriftung::lesbar(&sch, &a.1, "Linux") } for a in &mut d.staende { a.1 = beschriftung::lesbar(&sch, &a.1, &zeit(a.0.zeit, s)) }
        let alle: Vec<Zeile> = d.andere.iter().map(|a| Zeile::neu(Zeichen::Laufwerk, &a.1)).chain(d.staende.iter().map(|s| Zeile::neu(Zeichen::Uhr, &s.1))).chain([Zeile::neu(Zeichen::Staende, &d.frueher)]).chain(d.kernel.values().cloned()).collect(); let mut da = BTreeSet::new();
        for z in alle { let k = beschriftung::klasse(&z); let p = Path::new(BILDER).join(format!("{k}.png")); if p.is_file() || beschriftung::zeichnen(&sch, &z).is_some_and(|b| beschriftung::speichern(&p, &b).is_ok()) { da.insert(k); } }
        // Die Bilder des vorigen Menüs bleiben, solange es noch gilt; sie gehen beim übernächsten Mal
        let alt = ["grub.cfg", STAENDE].map(|n| std::fs::read_to_string(Path::new(GRUB).join(n)).unwrap_or_default()).concat(); for e in std::fs::read_dir(BILDER).into_iter().flatten().flatten() { let n = e.file_name(); let n = n.to_string_lossy(); if let Some(k) = n.strip_suffix(".png").filter(|k| k.starts_with("sx-x-")) && !da.contains(k) && !alt.contains(k) { let _ = std::fs::remove_file(e.path()); } }
        d.bild = Some(Box::new(move |z| { let k = beschriftung::klasse(z); if da.contains(&k) { k } else { "sx-ohne".into() } }));
    } d
}
fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("anfang") { print!("{ANFANG}"); return ExitCode::SUCCESS }
    // Andere Laufwerke werden kurz lesend eingehängt: in einem eigenen Bereich, damit kein Dateimanager sie aufblitzen sieht
    if std::env::var_os("SUISSETUX_ALLEIN").is_none() && let Ok(ich) = std::env::current_exe() && let Ok(s) = Command::new("unshare").args(["--mount", "--propagation", "private"]).arg(ich).env("SUISSETUX_ALLEIN", "1").status() && s.success() { return ExitCode::SUCCESS }
    if std::env::var_os("SUISSETUX_ALLEIN").is_none() { return ExitCode::FAILURE }
    match ausgabe("/etc/grub.d/10_linux").zip(ausgabe("/etc/grub.d/30_uefi-firmware")).and_then(|(l, u)| { let l = mit_modul_zuerst(&l, &hat_nvidia); let d = sammeln(&l); umbauen(&l, &u, &d).or_else(|| umbauen(&l, &u, &Dazu::default())) }) { Some((t, s)) => { if let Err(e) = staende_schreiben(Path::new(GRUB), &s) { eprintln!("menueeintraege: {STAENDE}: {e}"); return ExitCode::FAILURE } print!("{t}"); ExitCode::SUCCESS } None => ExitCode::FAILURE }
}
#[cfg(test)]
mod tests {
    use super::*;
    const L: &str = "set linux_gfx_mode=keep\nmenuentry 'SuisseTux GNU/Linux, with Linux 7.3.0-14-generic' --class suissetux --class os $menuentry_id_option 'gnulinux-a' {\n\techo\t'Loading Linux ...'\n\tlinux\t/vmlinuz-a root=x\n\tinitrd\t/initrd.img-a\n}\nmenuentry 'SuisseTux GNU/Linux, with Linux 7.0.0-56-generic' --class suissetux $menuentry_id_option 'gnulinux-b' {\n\tlinux\t/vmlinuz-b root=x\n}\n";
    const U: &str = "if x; then\n\t\tmenuentry 'UEFI Firmware Settings' $menuentry_id_option 'uefi-firmware' {\n\t\t\tfwsetup\n\t\t}\nfi\n";
    #[test] fn umgebaut() {
        let (t, s) = umbauen(L, U, &Dazu::default()).unwrap(); assert!(s.is_empty());
        for s in ["menuentry \"$sx_l\"'SuisseTux (Linux 7.3.0-14-generic)' --class sx-start --class suissetux --class os $menuentry_id_option 'gnulinux-a' {", "menuentry \"$sx_l\"'SuisseTux (Linux 7.0.0-56-generic)' --class sx-alt", "\t\tmenuentry \"$sx_l\"'UEFI Firmware Settings' --class sx-uefi $menuentry_id_option 'uefi-firmware' {", "\tinitrd\t/initrd.img-a\n"] { assert!(t.contains(s), "{s}\n{t}") }
        assert!(t.contains("\tlinux\t/vmlinuz-a root=x fbcon=map:1 $sx_numlock\n")); assert_eq!(t.matches("fbcon=").count(), 1); assert!(t.find("set sx_numlock=\n") < t.find("menuentry")); assert_eq!(t.matches("suissetux_numlock").count(), 2); assert!(!t.contains("Loading")); assert_eq!(t.lines().filter(|z| z.trim_start().starts_with("if ") && !z.ends_with("; fi")).count(), t.lines().filter(|z| z.trim() == "fi").count());
    }
    /// Gleich geschrieben wie auf der Seite „Wiederherstellung“. Debians `date` kennt die Landesform (`%x`) nicht
    #[test] fn datum_wie_in_den_einstellungen() { let d = zeit(1_798_660_377, Spr::De); assert!(d.len() == 17 && d.contains(".12.2026, "), "{d}"); let e = zeit(1_798_660_377, Spr::En); assert!(e.contains(" Dec 2026, "), "{e}"); assert_eq!(zeit(1_798_660_377, Spr::Fr), d) }
    #[test] fn kernel_mit_fassung_und_datum() {
        let da = ["7.3.8+deb13-amd64", "6.12.124+deb13-amd64", "6.12.123+deb13-amd64"]; let n = |s, i: usize| { let z = kernelname(s, da[i], &da, "15.03.2027, 12:00"); format!("{}|{}", z.text, z.rechts) }; assert_eq!([n(Spr::De, 0), n(Spr::De, 1), n(Spr::Fr, 2)], [" mit Kernel 7.3.8|", " mit älterem Kernel 6.12.124|seit 15.03.2027, 12:00", " avec ancien noyau 6.12.123|du 15.03.2027, 12:00"]);
        let z = kernelname(Spr::En, da[1], &da, ""); assert_eq!((z.text.as_str(), z.rechts.as_str()), (" with older kernel 6.12.124", "")); assert_eq!(kurz("7.3.8+deb13-amd64", &["7.3.8+deb13-amd64", "7.3.8+deb13+1-amd64"]), "7.3.8+deb13-amd64"); assert_eq!(fassungen(L), ["7.3.0-14-generic", "7.0.0-56-generic"]);
        let alt = Zeile { fett: "SuisseTux".into(), ..Zeile::neu(Zeichen::Uhr, " alt") }; let kernel = [("7.0.0-56-generic".to_owned(), alt.clone())].into(); let (t, _) = umbauen(L, U, &Dazu { kernel, bild: Some(Box::new(beschriftung::klasse)), ..Dazu::default() }).unwrap(); let k = beschriftung::klasse(&alt);
        assert!(t.contains(&format!("'SuisseTux (Linux 7.0.0-56-generic)' --class {k} --class sx-alt --class suissetux")) && t.contains("--class sx-start --class suissetux"), "{t}");
        // Ganz sichtbar, in jeder Sprache
        let s = beschriftung::Schriften::laden(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schrift")).unwrap(); for l in [Spr::De, Spr::Fr, Spr::It, Spr::En] { for i in 0..3 { let z = kernelname(l, da[i], &da, if l == Spr::En { "15 Mar 2027, 12:00" } else { "15.03.2027, 12:00" }); assert!(beschriftung::passt(&s, &z), "{z:?}"); if let Some(o) = std::env::var_os("BILD_NACH") { beschriftung::speichern(&Path::new(&o).join(format!("{l:?}{i}.png")), &beschriftung::zeichnen(&s, &z).unwrap()).unwrap() } } }
    }
    /// Der Kasten passt zur Zahl der Zeilen, auch im Untermenü, und jede Fassung des Aussehens liegt bei
    #[test] fn kasten_nach_zahl_der_zeilen() {
        let (t, _) = umbauen(L, U, &Dazu::default()).unwrap(); assert!(t.contains("set theme=\"$prefix/themes/suissetux/theme-3.txt\"") && !t.contains("ZEILEN"));
        let (t, s) = umbauen(&b(), U, &Dazu { andere: vec![starter("Windows 11")], staende: (1..=8).map(|n| stand(n, Art::Normal)).collect(), frueher: "F".into(), ..Dazu::default() }).unwrap(); assert!(t.contains("suissetux/theme-5.txt")); assert!(s.starts_with("if [ -n \"$theme\" ]; then set theme=\"$prefix/themes/suissetux/theme-7.txt\"; fi\nmenuentry "), "{s}");
        let o = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../boot/grub"); for n in 3..=7 { let t = std::fs::read_to_string(o.join(format!("theme-{n}.txt"))).unwrap(); for d in t.split('"').filter(|d| d.ends_with(".png") && !d.contains('*')) { assert!(d == "hinweis.png" || o.join(d).is_file(), "{d}") } } assert!(o.join("theme.txt").is_file());
    }
    #[test] fn zeitfenster_fuer_esc() { assert_eq!(umbauen(L, U, &Dazu::default()).unwrap().0.matches("sleep --interruptible 3;").count(), 1) }
    /// Nach Esc steht das Menü gleich da (kein unsichtbares Zeitfenster), und der Startwächter vergleicht einen solchen Start nicht
    #[test] fn esc_fuehrt_zum_menue() {
        assert!(ANFANG.contains("configfile \"$prefix/grub.cfg\"") && ANFANG.contains("export sx_innen sx_wieder")); let auf = |t: &str| t.lines().filter(|z| z.trim_start().starts_with("if ") && !z.ends_with("fi")).count(); assert_eq!(auf(ANFANG), ANFANG.lines().filter(|z| z.trim() == "fi").count());
        let (e, _) = umbauen(L, U, &Dazu::default()).unwrap(); assert!(e.find("sx_wieder").unwrap() < e.find("sleep --interruptible").unwrap()); let (b, _) = umbauen(&b(), U, &Dazu::default()).unwrap(); assert!(b.contains("-z \"${sx_wieder}\"") && b.contains("if [ -n \"${sx_wieder}\" ]; then set timeout=60; fi"));
    }
    #[test] fn unbekanntes_lehnt_ab() { assert!(umbauen("", U, &Dazu::default()).is_none()); assert!(umbauen(&L.replace("menuentry 'S", "submenu 'S"), U, &Dazu::default()).is_none()); assert!(umbauen(&L.replace("\tlinux\t", "\tkernel\t"), U, &Dazu::default()).is_none()) }
    fn klammern(t: &str) { let a = |x: &str| t.lines().filter(|z| z.trim() == x).count(); assert_eq!(t.lines().filter(|z| z.trim_end().ends_with('{')).count(), a("}"), "{t}") }
    fn starter(n: &str) -> (Starter, String) { (Starter { was: protokoll::Anderes { name: n.into(), art: protokoll::SystemArt::Windows, ..Default::default() }, uuid: "ABCD-1234".into(), pfad: "/EFI/Microsoft/Boot/bootmgfw.efi".into() }, n.into()) }
    fn stand(nr: u32, art: Art) -> (Stand, String) { let v = "7.0.0-56-generic"; (Stand { nr, art, anlass: Anlass::Update, zeit: 1, name: String::new(), tage: vec![], kerne: vec![staende::Kern { version: v.into(), dateien: [(format!("vmlinuz-{v}"), "a".repeat(64)), (format!("initrd.img-{v}"), "b".repeat(64))].into() }] }, format!("Stand '{nr}'")) }
    fn b() -> String { L.replace("root=x", "root=x ro rootflags=subvol=@stand-3 quiet").replace("vmlinuz-a", "vmlinuz-7.3.0-14-generic").replace("initrd.img-a", "initrd.img-7.3.0-14-generic") }
    #[test] fn andere_systeme_auch_auf_ext4() {
        let (t, s) = umbauen(L, U, &Dazu { andere: vec![starter("Windows 11")], staende: vec![stand(4, Art::Werk)], ..Dazu::default() }).unwrap(); klammern(&t); assert!(s.is_empty());
        assert!(t.contains("menuentry \"$sx_l\"'Windows 11' --class") && t.contains("--set=root ABCD-1234\n\tchainloader /EFI/Microsoft/Boot/bootmgfw.efi\n}")); assert!(t.contains("if [ \"$sx_menue\" != 0 ]; then if search --no-floppy --fs-uuid --set=sx_wo ABCD-1234; then if [ -f \"($sx_wo)/EFI/Microsoft/Boot/bootmgfw.efi\" ]; then\nmenuentry ") && t.contains("bootmgfw.efi\n}\nfi; fi; fi\n")); assert!(t.contains("sleep --interruptible 3;") && !t.contains("sx-staende") && !t.contains("sx_lauf") && !t.contains("sx_ruhig")); assert!(t.find("chainloader") < t.find("fwsetup"));
    }
    #[test] fn staende_auf_btrfs() {
        let (t, s) = umbauen(&b(), U, &Dazu { andere: vec![starter("Windows 11")], staende: vec![stand(9, Art::Geprueft), stand(8, Art::Normal), stand(1, Art::Werk)], frueher: "Frühere Stände".into(), ..Dazu::default() }).unwrap(); klammern(&t); klammern(&s);
        assert!(!t.contains("sleep --interruptible") && t.contains("set timeout=10\n")); assert_eq!((t.matches("rootflags=subvol=@ quiet fbcon=map:1 $sx_numlock $sx_ruhig\n").count(), t.matches("rootflags=subvol=@ quiet $sx_numlock $sx_ruhig\n").count()), (1, 1)); assert!(!s.contains("fbcon=")); assert_eq!(t.matches("\tsx_zaehlen\n").count(), 2);
        for n in [9, 8, 1] { assert!(s.contains(&format!("\tlinux\t/staende/{} root=x ro rootflags=subvol=@stand-{n} quiet suissetux.stand={n} $sx_numlock\n", "a".repeat(64))), "{s}"); assert!(s.contains(&format!("$menuentry_id_option 'stand-{n}' {{"))) } assert_eq!(s.matches(&format!("\tinitrd\t/staende/{}\n", "b".repeat(64))).count(), 3);
        assert!(t.contains("set default='sx-staende>stand-9'; fi\n") && t.contains("source $prefix/sx-staende.cfg\n") && s.contains("menuentry \"$sx_l\"'Stand ’9’' ") && !t.contains("@stand-")); assert!(t.find("chainloader") < t.find("submenu ") && t.find("submenu ") < t.find("fwsetup"));
        // Kein unnötiger Befehl: Jeder kostet Platz im Startprotokoll des TPM
        for x in ["insmod gzio", "insmod ext2", "recordfail", "linux_gfx_mode"] { assert!(!t.contains(x) && !s.contains(x), "{x}") }
    }
    #[test] fn beschaedigter_stand_fehlt_nur_selbst() {
        let mut k = stand(8, Art::Normal); k.0.kerne[0].dateien.insert("vmlinuz-7.0.0-56-generic".into(), "x; reboot".into()); let u = |v: Vec<(Stand, String)>| umbauen(&b(), U, &Dazu { staende: v, frueher: "F".into(), ..Dazu::default() }).unwrap();
        let (t, s) = u(vec![k.clone(), stand(1, Art::Werk)]); assert!(!s.contains("stand-8") && s.contains("'stand-1'") && t.contains("default='sx-staende>stand-1'")); klammern(&t); klammern(&s);
        let (t, s) = u(vec![k]); assert!(s.is_empty() && !t.contains("submenu") && !t.contains("sx-staende")); klammern(&t)
    }
    #[test] fn eigene_datei_der_staende() {
        let o = std::env::temp_dir().join(format!("sx-menue-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); let p = o.join(STAENDE); staende_schreiben(&o, "").unwrap(); staende_schreiben(&o, "a\n").unwrap(); assert_eq!(std::fs::read_to_string(&p).unwrap(), "a\n");
        use std::os::unix::fs::PermissionsExt; assert_eq!(p.metadata().unwrap().permissions().mode() & 0o777, 0o600); staende_schreiben(&o, "b\n").unwrap(); assert_eq!(std::fs::read_to_string(&p).unwrap(), "b\n"); staende_schreiben(&o, "").unwrap(); assert!(!p.exists()); assert_eq!(std::fs::read_dir(&o).unwrap().count(), 0); std::fs::remove_dir(&o).unwrap()
    }
    #[test] fn kernel_ohne_nvidia_nach_hinten() {
        let l = b(); let r = mit_modul_zuerst(&l, &|v| v.starts_with("7.0")); assert!(r.find("Linux 7.0.0-56").unwrap() < r.find("Linux 7.3.0-14").unwrap() && r.len() == l.len()); let (t, _) = umbauen(&r, U, &Dazu::default()).unwrap(); assert!(t.contains("'SuisseTux (Linux 7.0.0-56-generic)' --class sx-start"));
        for h in [|_: &str| true, |_: &str| false] { assert_eq!(mit_modul_zuerst(&l, &h), l) }
    }
    #[test] fn nur_bestimmte_kernel() { let (t, _) = umbauen(&b(), U, &Dazu { nur: Some(vec!["7.0.0-56-generic".into()]), ..Dazu::default() }).unwrap(); assert!(!t.contains("vmlinuz-7.3") && t.contains("vmlinuz-b") && t.contains("--class sx-start --class suissetux $menuentry_id_option 'gnulinux-b'")); klammern(&t); assert!(umbauen(&b(), U, &Dazu { nur: Some(vec!["1".into()]), ..Dazu::default() }).is_none()) }
}
