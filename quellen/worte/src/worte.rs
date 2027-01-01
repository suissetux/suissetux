// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Eigene Worte: Katalog, Zusammenhang, Schlüssel und die Fassung in Deutsch, Französisch und Italienisch. Leer = die Fassung von KDE bleibt.
//! Der englische Grundtext lässt sich so nicht ändern (KDE schlägt ihn nirgends nach), er ist bei diesen Stellen aber verständlich.
pub struct Wort { pub katalog: &'static str, pub zusammenhang: &'static str, pub schluessel: &'static str, pub text: [&'static str; 3] }
const fn w(katalog: &'static str, zusammenhang: &'static str, schluessel: &'static str, text: [&'static str; 3]) -> Wort { Wort { katalog, zusammenhang, schluessel, text } }
pub const SPRACHEN: [&str; 3] = ["de", "fr", "it"];
/// Alle Gebiete, die der Installer anbietet, und Liechtenstein. Die ersten schreiben „ss“ statt „ß“.
pub const GEBIETE: [(&str, bool); 8] = [("de_CH", true), ("de_LI", true), ("de_DE", false), ("de_AT", false), ("fr_CH", false), ("fr_FR", false), ("it_CH", false), ("it_IT", false)];
/// Katalog der Ordnerauswahl von KDE: Debian liefert ihn in keiner Sprache mit, das Fenster bliebe englisch
pub const FEHLT: &str = "plasmaintegration5";
#[rustfmt::skip]
pub const WORTE: &[Wort] = &[
    // Seitenleiste von Dolphin und aller Dateidialoge
    // Der Ort heisst wie im Startmenü und auf dem Desktop selbst; Französisch sagt schon „Bureau“
    w("kio6", "KFile System Bookmarks", "Desktop", ["Desktop", "", "Desktop"]),
    w("kio6", "@item", "Remote", ["Netzwerk", "Réseau", "Rete"]),
    w("dolphin", "@action:intoolbar Split view", "Split", ["Ansicht teilen", "Scinder la vue", "Dividi la vista"]),
    // Rückfragen von Apps: „Desktop“ wie überall, nicht „Arbeitsfläche“
    w("xdg-desktop-portal-kde", "", "Remote desktop", ["Fernzugriff auf den Desktop", "Bureau à distance", "Desktop remoto"]),
    w("xdg-desktop-portal-kde", "%1 is the application name", "Allow %1 to set the desktop background?", ["Darf %1 das Hintergrundbild ändern?", "Autoriser %1 à changer l’image de fond ?", "Consentire a %1 di cambiare lo sfondo?"]),
    w("xdg-desktop-portal-kde", "the app is unknown", "Allow an application to set the desktop background?", ["Darf eine App das Hintergrundbild ändern?", "Autoriser une application à changer l’image de fond ?", "Consentire a un’app di cambiare lo sfondo?"]),
    w("xdg-desktop-portal-kde", "%1 is the application name", "Allow %1 to set desktop and lock screen backgrounds?", ["Darf %1 das Hintergrundbild und das Bild des Sperrbildschirms ändern?", "Autoriser %1 à changer l’image de fond et celle de l’écran de verrouillage ?", "Consentire a %1 di cambiare lo sfondo e l’immagine della schermata di blocco?"]),
    w("xdg-desktop-portal-kde", "the app is unknown", "Allow an application to set desktop and lock screen backgrounds?", ["Darf eine App das Hintergrundbild und das Bild des Sperrbildschirms ändern?", "Autoriser une application à changer l’image de fond et celle de l’écran de verrouillage ?", "Consentire a un’app di cambiare lo sfondo e l’immagine della schermata di blocco?"]),
    // Anmeldung an einer Freigabe
    w("kio6", "", "Authentication Dialog", ["Anmelden", "Connexion", "Accesso"]),
    w("kio6", "", "Retry Authentication", ["Nochmals anmelden", "Nouvelle connexion", "Nuovo accesso"]),
    w("kio6", "", "Server Authentication", ["Anmeldung am Server", "Connexion au serveur", "Accesso al server"]),
    w("kio6", "", "You may have supplied incorrect authentication details or none at all.", ["Benutzername oder Passwort stimmt nicht, oder es fehlt eine Angabe.", "Le nom d’utilisateur ou le mot de passe est incorrect ou manquant.", "Il nome utente o la password non sono corretti o mancano."]),
    w("kio6_smb", "", "Please enter authentication information for:\nServer = %1\nShare = %2", [
        "„%2“ auf „%1“ verlangt eine Anmeldung. Geben Sie Benutzername und Passwort ein, die auf „%1“ gelten.",
        "« %2 » sur « %1 » demande une connexion. Saisissez le nom d’utilisateur et le mot de passe valables sur « %1 ».",
        "«%2» su «%1» richiede l’accesso. Inserire il nome utente e la password validi su «%1»."]),
    w("kio6_smb", "", "<qt>Please enter authentication information for <b>%1</b></qt>", [
        "<qt>„<b>%1</b>“ verlangt eine Anmeldung. Geben Sie Benutzername und Passwort ein, die dort gelten.</qt>",
        "<qt>« <b>%1</b> » demande une connexion. Saisissez le nom d’utilisateur et le mot de passe valables sur cet ordinateur.</qt>",
        "<qt>«<b>%1</b>» richiede l’accesso. Inserire il nome utente e la password validi su quel computer.</qt>"]),
    w("kio6_smb", "@info:whatsthis", "<para>There are various options for authenticating on SMB shares.</para><para><placeholder>username</placeholder>: When authenticating within a home network the username on the server is sufficient</para><para><placeholder>username@domain.com</placeholder>: Modern corporate logon names are formed like e-mail addresses</para><para><placeholder>DOMAIN\\username</placeholder>: For ancient corporate networks or workgroups you may need to prefix the NetBIOS domain name (pre-Windows 2000)</para><para><placeholder>anonymous</placeholder>: Anonymous logins can be attempted using empty username and password. Depending on server configuration non-empty usernames may be required</para>", [
        "<para>So schreiben Sie den Benutzernamen:</para><para><placeholder>anna</placeholder>: zu Hause und in kleinen Büros der Name, der auf dem Server eingerichtet ist</para><para><placeholder>anna@firma.ch</placeholder>: in Firmen oft wie eine E-Mail-Adresse</para><para><placeholder>FIRMA\\anna</placeholder>: in älteren Firmennetzen mit der Domäne davor</para>",
        "<para>Voici comment écrire le nom d’utilisateur :</para><para><placeholder>anna</placeholder> : à la maison et dans les petits bureaux, le nom configuré sur le serveur</para><para><placeholder>anna@entreprise.ch</placeholder> : en entreprise, souvent comme une adresse e-mail</para><para><placeholder>ENTREPRISE\\anna</placeholder> : dans les réseaux plus anciens, précédé du domaine</para>",
        "<para>Come scrivere il nome utente:</para><para><placeholder>anna</placeholder>: a casa e nei piccoli uffici il nome configurato sul server</para><para><placeholder>anna@azienda.ch</placeholder>: nelle aziende spesso come un indirizzo e-mail</para><para><placeholder>AZIENDA\\anna</placeholder>: nelle reti aziendali più vecchie preceduto dal dominio</para>"]),
    // Ordnerauswahl
    w(FEHLT, "folder name", "New Folder", ["Neuer Ordner", "Nouveau dossier", "Nuova cartella"]),
    w(FEHLT, "@title:window", "New Folder", ["Neuer Ordner", "Nouveau dossier", "Nuova cartella"]),
    w(FEHLT, "@label:textbox", "Create new folder in:\n%1", ["Neuen Ordner erstellen in:\n%1", "Créer un nouveau dossier dans :\n%1", "Crea una nuova cartella in:\n%1"]),
    w(FEHLT, "", "A file or folder named %1 already exists.", ["%1 gibt es hier schon.", "%1 existe déjà ici.", "%1 esiste già qui."]),
    w(FEHLT, "", "You do not have permission to create that folder.", ["Hier dürfen Sie keinen Ordner erstellen.", "Vous ne pouvez pas créer de dossier ici.", "Qui non è possibile creare cartelle."]),
    w(FEHLT, "", "Show Hidden Folders", ["Versteckte Ordner zeigen", "Afficher les dossiers cachés", "Mostra cartelle nascoste"]),
    w(FEHLT, "@option:check", "Show Hidden Folders", ["Versteckte Ordner zeigen", "Afficher les dossiers cachés", "Mostra cartelle nascoste"]),
    w(FEHLT, "@title:window", "Open File", ["Datei öffnen", "Ouvrir un fichier", "Apri file"]),
    w(FEHLT, "@title:window", "Save File", ["Datei speichern", "Enregistrer le fichier", "Salva file"]),
    w(FEHLT, "@title:window", "Select Folder", ["Ordner wählen", "Choisir un dossier", "Scegli cartella"]),
    w(FEHLT, "@action:button", "New Folder...", ["Neuer Ordner …", "Nouveau dossier…", "Nuova cartella…"]),
    w(FEHLT, "@action:inmenu", "New Folder...", ["Neuer Ordner …", "Nouveau dossier…", "Nuova cartella…"]),
    w(FEHLT, "@action:inmenu", "Move to Trash", ["In den Papierkorb", "Mettre à la corbeille", "Sposta nel cestino"]),
    w(FEHLT, "@action:inmenu", "Delete", ["Löschen", "Supprimer", "Elimina"]),
    w(FEHLT, "@action:inmenu", "Properties", ["Eigenschaften", "Propriétés", "Proprietà"]),
    w(FEHLT, "@action:button", "Save All", ["Alle speichern", "Tout enregistrer", "Salva tutto"]),
    w(FEHLT, "@action:button", "&Yes", ["&Ja", "&Oui", "&Sì"]),
    w(FEHLT, "@action:button", "Yes to All", ["Ja für alle", "Oui pour tout", "Sì a tutto"]),
    w(FEHLT, "@action:button", "&No", ["&Nein", "&Non", "&No"]),
    w(FEHLT, "@action:button", "No to All", ["Nein für alle", "Non pour tout", "No a tutto"]),
    w(FEHLT, "@action:button", "Abort", ["Abbrechen", "Abandonner", "Interrompi"]),
    w(FEHLT, "@action:button", "Retry", ["Nochmals versuchen", "Réessayer", "Riprova"]),
    w(FEHLT, "@action:button", "Ignore", ["Ignorieren", "Ignorer", "Ignora"]),
    w(FEHLT, "", "Failed to launch for unknown reasons. Please try with a pre-existing application.", ["Das Programm lässt sich nicht starten. Wählen Sie bitte ein anderes.", "Impossible de lancer ce programme. Veuillez en choisir un autre.", "Impossibile avviare il programma. Sceglierne un altro."]),
];
/// Schweizer Schreibweise. Ein „ß“, das für sich steht, bleibt: Dort geht es um das Zeichen selbst (Zeichentabelle, Tastaturen).
pub fn schweizer(s: &str) -> String { let mut aus = String::with_capacity(s.len()); for c in s.chars() { if c == 'ß' && aus.chars().next_back().is_some_and(char::is_alphabetic) { aus.push_str("ss") } else { aus.push(c) } } aus }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn schreibweise() { assert_eq!(schweizer("Größe schließen, gemäß „ß“ & Strauß"), "Grösse schliessen, gemäss „ß“ & Strauss") }
    #[test] fn worte_sind_vollstaendig() { for x in WORTE {
        // Leer heisst: Debians eigener Text ist schon richtig. Das gilt nur für „Bureau“
        assert!(x.text.iter().all(|t| !t.is_empty()) || x.schluessel == "Desktop", "{}", x.schluessel);
        assert!(!x.text[0].is_empty() && !x.text[0].contains('ß')); for t in x.text { for p in ["%1", "%2"] { assert!(t.is_empty() || t.contains(p) == x.schluessel.contains(p), "{}", x.schluessel) } for z in ["para>", "placeholder>", "<qt>"] { assert!(t.is_empty() || (t.matches(z).count() % 2 == 0 || z == "<qt>") && t.contains(z) == x.schluessel.contains(z), "{t}") } } } }
}
