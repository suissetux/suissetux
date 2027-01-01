// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Meldungen im Terminal und auf der Textkonsole in Deutsch, Französisch, Italienisch und Englisch. Der deutsche Text ist zugleich der Schlüssel.
//! Unübersetzt bleiben mit Absicht: `name=wert`-Zeilen und „Berührungen: n“ (lesen Programme), Einträge im Systemprotokoll.
fn spalte(wert: impl Fn(&str) -> Option<String>) -> usize {
    let v = |k| wert(k).filter(|w| !w.is_empty()); let l = v("LC_ALL").or_else(|| v("LC_MESSAGES")).or_else(|| v("LANG")).unwrap_or_default();
    // Bei „C“ gilt LANGUAGE nicht (wie bei gettext)
    if l.is_empty() || l.starts_with('C') || l.starts_with("POSIX") { return 3 }
    format!("{}:{l}", v("LANGUAGE").unwrap_or_default()).split(':').find_map(|w| ["de", "fr", "it", "en"].iter().position(|s| w.starts_with(s))).unwrap_or(3)
}
pub fn t(de: &'static str) -> &'static str { let i = spalte(|k| std::env::var(k).ok()); TEXTE.iter().find(|z| z[0] == de).map_or(de, |z| z[i]) }

pub const HILFE: &str = "Aufruf: suissetux-fingerabdruck <befehl>
  stand                    zeigt Sensor und Einrichtung als name=wert
  einrichten <benutzer> [finger] [--bis-eingabe-endet]
                           lernt einen weiteren Finger ein (Vorgabe: right-index-finger) und schaltet die Anmeldung mit Finger ein;
                           mit dem Zusatz bricht das Schliessen der Eingabe das Einlernen ab
  loeschen <benutzer> <finger>
                           löscht einen einzelnen Finger; nach dem letzten ist die Anmeldung mit Finger für dieses Konto aus
  entfernen [benutzer]     löscht alle Finger und das versiegelte Passwort, ohne Angabe bei allen; die Anmeldung mit Passwort bleibt
  feste-anmeldung <an|aus> erlaubt SDDM die feste automatische Anmeldung ohne Finger; geht nur, solange kein Finger eingerichtet ist

Jedes Konto hat eigene Finger. Ein Finger öffnet immer nur das Konto, für das er eingelernt ist.";

const TEXTE: &[[&str; 4]] = &[
    [HILFE, "Utilisation : suissetux-fingerabdruck <commande>
  stand                    affiche le lecteur et la configuration sous la forme nom=valeur
  einrichten <utilisateur> [doigt] [--bis-eingabe-endet]
                           enregistre un doigt de plus (par défaut : right-index-finger) et active la connexion par empreinte ;
                           avec l’option, fermer l’entrée interrompt l’enregistrement
  loeschen <utilisateur> <doigt>
                           supprime un seul doigt ; après le dernier, la connexion par empreinte est désactivée pour ce compte
  entfernen [utilisateur]  supprime tous les doigts et le mot de passe scellé, pour tous les comptes si aucun n’est indiqué ; la connexion par mot de passe reste
  feste-anmeldung <an|aus> autorise la connexion automatique de SDDM sans empreinte (an = oui, aus = non) ; possible seulement si aucun doigt n’est configuré

Chaque compte a ses propres doigts. Un doigt n’ouvre que le compte pour lequel il est enregistré.",
     "Uso: suissetux-fingerabdruck <comando>
  stand                    mostra lettore e configurazione nella forma nome=valore
  einrichten <utente> [dito] [--bis-eingabe-endet]
                           registra un altro dito (predefinito: right-index-finger) e attiva l’accesso con impronta;
                           con l’opzione, chiudere l’ingresso interrompe la registrazione
  loeschen <utente> <dito>
                           elimina un solo dito; dopo l’ultimo, l’accesso con impronta è disattivato per questo account
  entfernen [utente]       elimina tutte le dita e la password sigillata, per tutti gli account se non indicato; l’accesso con password resta
  feste-anmeldung <an|aus> consente a SDDM l’accesso automatico senza impronta (an = sì, aus = no); possibile solo se nessun dito è configurato

Ogni account ha le proprie dita. Un dito apre solo l’account per cui è registrato.",
     "Usage: suissetux-fingerabdruck <command>
  stand                    shows sensor and setup as name=value
  einrichten <user> [finger] [--bis-eingabe-endet]
                           enrols another finger (default: right-index-finger) and turns on fingerprint sign-in;
                           with the option, closing the input cancels the enrolment
  loeschen <user> <finger>
                           deletes a single finger; after the last one, fingerprint sign-in is off for this account
  entfernen [user]         deletes all fingers and the sealed password, for all accounts if none is given; password sign-in stays
  feste-anmeldung <an|aus> lets SDDM sign in automatically without a finger (an = on, aus = off); only while no finger is set up

Each account has its own fingers. A finger only ever opens the account it was enrolled for."],
    ["Fingerabdruck am Sensor, Versuch {n} von {v} (Enter = Passwort)", "Empreinte sur le lecteur, essai {n} sur {v} (Entrée = mot de passe)", "Impronta sul lettore, tentativo {n} di {v} (Invio = password)", "Finger on the sensor, attempt {n} of {v} (Enter = password)"],
    ["Diesen Finger gibt es nicht.", "Ce doigt n’existe pas.", "Questo dito non esiste.", "There is no such finger."],
    ["Diesen Benutzer gibt es nicht.", "Cet utilisateur n’existe pas.", "Questo utente non esiste.", "There is no such user."],
    ["Für diesen Sensor fehlt der Treiber: sudo apt install suissetux-cs9711", "Le pilote de ce lecteur manque : sudo apt install suissetux-cs9711", "Manca il driver di questo lettore: sudo apt install suissetux-cs9711", "The driver for this sensor is missing: sudo apt install suissetux-cs9711"],
    ["Kein Fingerabdrucksensor gefunden.", "Aucun lecteur d’empreintes trouvé.", "Nessun lettore di impronte trovato.", "No fingerprint sensor found."],
    ["Dieser Finger ist schon gespeichert.", "Ce doigt est déjà enregistré.", "Questo dito è già registrato.", "This finger is already saved."],
    ["Finger immer wieder auflegen, jedes Mal ein wenig anders ({finger}).", "Posez le doigt plusieurs fois, un peu différemment à chaque fois ({finger}).", "Appoggi il dito più volte, ogni volta in modo un po’ diverso ({finger}).", "Keep placing your finger, slightly differently each time ({finger})."],
    ["fprintd-enroll startet nicht: {e}", "fprintd-enroll ne démarre pas : {e}", "fprintd-enroll non si avvia: {e}", "fprintd-enroll does not start: {e}"],
    ["Der Finger wurde nicht eingelernt.", "Le doigt n’a pas été enregistré.", "Il dito non è stato registrato.", "The finger was not enrolled."],
    ["Die Einstellung liess sich nicht speichern: {e}", "Le réglage n’a pas pu être enregistré : {e}", "Non è stato possibile salvare l’impostazione: {e}", "The setting could not be saved: {e}"],
    ["Fertig. Dieser Finger gilt ab sofort.", "Terminé. Ce doigt est valable dès maintenant.", "Fatto. Questo dito vale da subito.", "Done. This finger works from now on."],
    ["Fertig. Melden Sie sich einmal mit dem Passwort an, danach genügt beim Start der Finger.", "Terminé. Connectez-vous une fois avec le mot de passe ; ensuite, le doigt suffit au démarrage.", "Fatto. Acceda una volta con la password; dopo, all’avvio basta il dito.", "Done. Sign in once with your password; after that, your finger is enough at startup."],
    ["Abgebrochen. Es bleibt beim Passwort.", "Annulé. Le mot de passe reste en vigueur.", "Annullato. Resta valida la password.", "Cancelled. The password stays in use."],
    ["Abgebrochen. Die gespeicherten Finger bleiben.", "Annulé. Les doigts enregistrés sont conservés.", "Annullato. Le dita registrate restano.", "Cancelled. The saved fingers stay."],
    ["Dieser Finger ist nicht gespeichert.", "Ce doigt n’est pas enregistré.", "Questo dito non è registrato.", "This finger is not saved."],
    ["Der Finger liess sich nicht löschen.", "Le doigt n’a pas pu être supprimé.", "Non è stato possibile eliminare il dito.", "The finger could not be deleted."],
    ["Gelöscht. Die übrigen Finger gelten weiter.", "Supprimé. Les autres doigts restent valables.", "Eliminato. Le altre dita restano valide.", "Deleted. The other fingers keep working."],
    ["Die Einstellung liess sich nicht ändern: {e}", "Le réglage n’a pas pu être modifié : {e}", "Non è stato possibile modificare l’impostazione: {e}", "The setting could not be changed: {e}"],
    ["Die Finger liessen sich nicht löschen.", "Les doigts n’ont pas pu être supprimés.", "Non è stato possibile eliminare le dita.", "The fingers could not be deleted."],
    ["Entfernt. Die Anmeldung verlangt wieder das Passwort.", "Supprimé. La connexion demande à nouveau le mot de passe.", "Rimosso. L’accesso richiede di nuovo la password.", "Removed. Signing in needs the password again."],
    ["Solange ein Finger eingerichtet ist, meldet der Finger an.", "Tant qu’un doigt est configuré, la connexion se fait avec le doigt.", "Finché è configurato un dito, l’accesso avviene con il dito.", "While a finger is set up, the finger signs you in."],
    ["Bitte als root ausführen.", "À exécuter en tant que root.", "Da eseguire come root.", "Please run as root."],
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sprache_wie_gettext() {
        let s = |w: &'static [(&str, &str)]| spalte(move |k| w.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string()));
        assert_eq!([s(&[("LANG", "de_CH.UTF-8")]), s(&[("LANG", "fr_CH.UTF-8")]), s(&[("LANG", "it_CH.UTF-8")]), s(&[("LANG", "en_GB.UTF-8")])], [0, 1, 2, 3]);
        assert_eq!([s(&[]), s(&[("LC_ALL", "C"), ("LANGUAGE", "de")]), s(&[("LANG", "de_CH.UTF-8"), ("LC_ALL", "it_CH.UTF-8")]), s(&[("LANG", "es_ES.UTF-8"), ("LANGUAGE", "es:fr")]), s(&[("LANG", "es_ES.UTF-8")])], [3, 3, 2, 1, 3]);
    }
    /// Jede Meldung im Quelltext steht in der Tabelle, keine ist leer, doppelt, unübersetzt oder überzählig, und die Platzhalter stimmen
    #[test] fn alles_uebersetzt() {
        let q = concat!(include_str!("bin/suissetux-fingerabdruck.rs"), include_str!("bin/fingerabdruck-anmelden.rs"));
        // Alles, was als t("…") oder fehler(…, "…") dasteht; „hat_geraet("“ und Ähnliches endet auch auf t("
        let mut gebraucht = std::collections::BTreeSet::new();
        for (i, _) in q.match_indices("t(\"") { if !q[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') { gebraucht.extend(q[i + 3..].split('"').next()) } }
        for r in q.split("fehler(").skip(1) { gebraucht.extend(r.split(") }").next().unwrap_or("").split('"').skip(1).step_by(2)) } gebraucht.retain(|x| x.contains(' '));
        for g in &gebraucht { assert!(TEXTE.iter().any(|z| z[0].starts_with(g)), "fehlt: {g}") } assert!(gebraucht.len() >= 20, "{gebraucht:?}");
        let klammern = |x: &str| { let mut v: Vec<String> = x.split('{').skip(1).filter_map(|r| r.split_once('}').map(|r| r.0.to_string())).collect(); v.sort(); v };
        for (i, z) in TEXTE.iter().enumerate() { assert!(z.iter().all(|x| !x.trim().is_empty()) && z[1..].iter().all(|x| *x != z[0] && klammern(x) == klammern(z[0])), "{}", z[0]); assert!(TEXTE[..i].iter().all(|y| y[0] != z[0])); assert!(z[0] == HILFE || q.contains(z[0]), "überzählig: {}", z[0]); assert!(!z[0].contains('ß')) }
    }
}
