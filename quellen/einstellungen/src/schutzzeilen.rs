// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! AppArmor und Antivirenprogramme in der Karte „Schutz dieses PCs“ (Seite Sicherheit). Was sich nicht feststellen lässt, steht auch so da.
use crate::{app::*, daten::*, dienste::symbole, t, teile::{Bau, El}, texte::tf, zeichen};
use iced::widget::{container, image, space};
pub use schutzstand::{Apparmor, Bericht, Echtzeit, Grund, Lage, Programm, Stand};

const APPARMOR: &str = "Schutz vor schädlichen Programmen (AppArmor)";
/// Neutrales Schild, wenn ein Programm kein eigenes Logo mitbringt
const SCHILD: &str = "m12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6z";
fn apparmor(a: &Apparmor) -> (bool, &'static str, &'static str) {
    let unter = match a.grund {
        Grund::Kernel => "Programme werden nicht begrenzt. Starten Sie den PC neu. Bleibt es dabei, ist der Schutz in den Startoptionen ausgeschaltet.",
        Grund::KeineRegeln | Grund::Dienst => "Nicht alle Schutzregeln sind geladen. Starten Sie den PC neu.",
        Grund::NurMeldung => "Verstösse werden nur aufgeschrieben, nicht verhindert. Das wurde von Hand so eingestellt.",
        Grund::Keiner | Grund::NichtLesbar => "Begrenzt, worauf Programme zugreifen dürfen",
    };
    (a.lage == Lage::Aktiv, unter, match a.lage { Lage::Aktiv => "Aktiv", Lage::Eingeschraenkt => "Eingeschränkt", Lage::Aus => "Aus", Lage::Unbekannt => "Nicht feststellbar" })
}
fn einzelheiten(p: &Programm) -> String {
    let schutz = t(match (p.echtzeit, p.nur_ordner) {
        (Echtzeit::Blockiert, false) => "Echtzeitschutz aktiv", (Echtzeit::Blockiert, true) => "Echtzeitschutz aktiv für ausgewählte Ordner",
        (Echtzeit::Meldet, false) => "Echtzeitschutz prüft erst nach dem Öffnen", (Echtzeit::Meldet, true) => "Echtzeitschutz prüft ausgewählte Ordner, erst nach dem Öffnen",
        (Echtzeit::Geladen, _) => "Echtzeitschutz geladen, Einzelheiten im Programm", (Echtzeit::Aus, _) => "Echtzeitschutz aus", (Echtzeit::Unbekannt, _) => "Echtzeitschutz nicht feststellbar",
    });
    let liste = match p.liste.and_then(|z| chrono::DateTime::from_timestamp(z, 0)) { Some(z) => tf("Virenliste vom {n}", &[("{n}", &z.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string())]), None => t("Alter der Virenliste nicht feststellbar").into() }; format!("{schutz} · {liste}")
}
/// Grün nur, wenn der Schutz selbst nachgewiesen ist, nicht schon, weil irgendein Teil des Programms läuft
fn stand(p: &Programm) -> (bool, &'static str) { match p.stand { Stand::Aktiv => (p.echtzeit.an() || p.echtzeit == Echtzeit::Geladen, "Aktiv"), Stand::NichtAktiv => (false, "Installiert, aber nicht aktiv"), Stand::Unbekannt => (false, "Nicht feststellbar") } }

/// Symbole der Programme für `App::bildwuensche`
pub fn symbole(x: &Sicherheit) -> impl Iterator<Item = String> + '_ { x.schutz.iter().flat_map(|b| &b.programme).filter_map(|p| p.symbol.as_deref()).map(symbole::nur_echt) }
impl App {
    pub(crate) fn schutzzeilen<'a>(&'a self, b: Bau, x: &'a Bericht) -> Vec<El<'a>> {
        let (gut, unter, lage) = apparmor(&x.apparmor); let mut aus = vec![b.zeile(APPARMOR, t(unter), b.stand(gut, t(lage)))];
        for (i, p) in x.programme.iter().enumerate() {
            let bild = p.symbol.as_ref().and_then(|s| self.bilder.get(&symbole::schluessel(&symbole::nur_echt(s), self.f.dunkel))).cloned().flatten();
            let bild: El = match bild { Some(h) => image(h).width(28).height(28).opacity(b.f.da).into(), None => container(zeichen::linie(SCHILD, 24.0, b.f.matt)).center(28).into() };
            let (gut, lage) = stand(p); let lage = b.stand(gut, t(lage)); let rechts = match &p.oeffnen { Some(id) => b.knoepfe(vec![lage, space().width(6).into(), b.knopf("Öffnen", Message::Tat(Tat::AppStarten(id.clone())))]), None => lage };
            aus.push(b.zeile_bild_mit(bild, p.name.as_str(), einzelheiten(p), rechts, (i == 0).then_some("Antivirenprogramm")));
        }
        if x.programme.is_empty() { aus.push(b.zeile_mit(None, t(if x.vollstaendig { "Kein Antivirenprogramm installiert" } else { "Kein Antivirenprogramm gefunden" }), t("Wird eines installiert, erscheint es hier von selbst"), space(), Some("Antivirenprogramm"))) } aus
    }
}
