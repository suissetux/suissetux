// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Texte in vier Sprachen. Der deutsche Text ist der Schlüssel, die Sprache wählt `kern` (wie im Desktop).
use kern::sprache::{Sprache, aktuell};
pub fn t(de: &'static str) -> &'static str {
    let i = match aktuell() { Sprache::De => return de, Sprache::Fr => 1, Sprache::It => 2, Sprache::En => 3 };
    TEXTE.iter().find(|z| z[0] == de).map_or(de, |z| z[i])
}
pub fn tf(de: &'static str, wert: &str) -> String { t(de).replacen("{}", wert, 1) }
/// „Datei: Grund“; im Französischen steht vor dem Doppelpunkt ein (geschütztes) Leerzeichen
pub fn zu(name: &str, grund: &str) -> String { format!("{name}{}: {grund}", if aktuell() == Sprache::Fr { "\u{a0}" } else { "" }) }
/// Systemfehler in der Sprache des Benutzers. Rust und die Programme selbst melden sie nur englisch.
pub fn fehler(e: &std::io::Error) -> String {
    use std::io::ErrorKind as K;
    if let Some(x) = e.get_ref() { return x.to_string() }
    match e.kind() {
        K::PermissionDenied => t("Keine Berechtigung.").into(), K::NotFound => t("Die Datei gibt es nicht mehr.").into(), K::StorageFull | K::QuotaExceeded => t("Es ist kein Platz mehr frei.").into(),
        K::ReadOnlyFilesystem => t("Der Datenträger ist schreibgeschützt.").into(), K::TimedOut => t("Das hat zu lange gedauert.").into(), K::AlreadyExists => t("Diesen Namen gibt es schon.").into(),
        _ => tf("Unerwarteter Fehler ({})", &e.raw_os_error().map_or_else(|| "?".into(), |n| n.to_string())),
    }
}
/// Dasselbe für die englische Ausgabe eines Programms; der Wortlaut geht ins Protokoll
pub fn fehler_aus(prog: &str, aus: &str) -> String {
    use std::io::{Error, ErrorKind as K}; eprintln!("{prog}: {}", aus.trim());
    for (w, k) in [("No space left", K::StorageFull), ("Permission denied", K::PermissionDenied), ("Read-only file system", K::ReadOnlyFilesystem)] { if aus.contains(w) { return fehler(&Error::from(k)) } }
    tf("Unerwarteter Fehler ({})", prog)
}
#[rustfmt::skip]
pub const TEXTE: &[[&str; 4]] = &[
    ["Dateien", "Fichiers", "File", "Files"],
    ["Deinstallieren nicht möglich", "Désinstallation impossible", "Disinstallazione impossibile", "Could not uninstall"],
    ["Abbild nicht geöffnet", "Image non ouverte", "Immagine non aperta", "Could not open image"],
    ["In dieser Datei ist nichts, was sich öffnen lässt.", "Ce fichier ne contient rien qui puisse être ouvert.", "Questo file non contiene nulla che si possa aprire.", "There is nothing in this file that can be opened."],
    ["Wird gedruckt", "Impression en cours", "Stampa in corso", "Printing"],
    ["Drucken wird vorbereitet", "Préparation de l’impression", "Preparazione della stampa", "Preparing to print"],
    ["Drucken nicht möglich", "Impression impossible", "Impossibile stampare", "Cannot print"],
    ["Auf „{}“", "Sur « {} »", "Su «{}»", "On “{}”"],
    ["Kein Drucker eingerichtet", "Aucune imprimante configurée", "Nessuna stampante configurata", "No printer set up"],
    ["Richten Sie zuerst einen Drucker ein. Danach druckt „Drucken“ sofort.", "Configurez d’abord une imprimante. « Imprimer » imprimera ensuite directement.", "Configuri prima una stampante. In seguito «Stampa» stamperà subito.", "Set up a printer first. After that, “Print” prints right away."],
    ["Kein Standarddrucker gewählt", "Aucune imprimante par défaut", "Nessuna stampante predefinita", "No default printer chosen"],
    ["Wählen Sie, welcher Drucker der Standard ist.", "Choisissez l’imprimante par défaut.", "Scelga la stampante predefinita.", "Choose which printer is the default."],
    ["Drucker einrichten", "Configurer l’imprimante", "Configura stampante", "Set up printer"],
    ["Der Druckdienst antwortet nicht.", "Le service d’impression ne répond pas.", "Il servizio di stampa non risponde.", "The print service is not responding."],
    ["OnlyOffice fehlt. Es wandelt Office-Dateien zum Drucken um.", "OnlyOffice est absent. Il convertit les fichiers bureautiques pour l’impression.", "OnlyOffice non è installato. Serve a convertire i file Office per la stampa.", "OnlyOffice is missing. It converts Office files for printing."],
    ["Diese Datei lässt sich nicht umwandeln. Vielleicht ist sie beschädigt oder mit einem Passwort geschützt.", "Impossible de convertir ce fichier. Il est peut-être endommagé ou protégé par un mot de passe.", "Impossibile convertire il file. Forse è danneggiato o protetto da password.", "This file cannot be converted. It may be damaged or password-protected."],
    ["Dieses Format lässt sich nicht drucken.", "Ce format ne peut pas être imprimé.", "Questo formato non può essere stampato.", "This format cannot be printed."],
    ["Hintergrund geändert", "Fond d’écran modifié", "Sfondo cambiato", "Background changed"],
    ["Hintergrund nicht geändert", "Fond d’écran non modifié", "Sfondo non cambiato", "Background not changed"],
    ["Die Einstellungsdatei des Desktops ist beschädigt.", "Le fichier de réglages du bureau est endommagé.", "Il file delle impostazioni del desktop è danneggiato.", "The desktop settings file is damaged."],
    ["Bild nicht gedreht", "Image non pivotée", "Immagine non ruotata", "Picture not rotated"],
    ["Bewegte Bilder lassen sich hier nicht drehen.", "Les images animées ne peuvent pas être pivotées ici.", "Le immagini animate non possono essere ruotate qui.", "Animated pictures cannot be rotated here."],
    ["Wird komprimiert", "Compression en cours", "Compressione in corso", "Compressing"],
    ["ZIP mit Passwort", "ZIP avec mot de passe", "ZIP con password", "ZIP with password"],
    ["Archiv erstellt", "Archive créée", "Archivio creato", "Archive created"],
    ["Archiv nicht erstellt", "Archive non créée", "Archivio non creato", "Archive not created"],
    ["Passwort für „{}“", "Mot de passe pour « {} »", "Password per «{}»", "Password for “{}”"],
    ["Ohne dieses Passwort lässt sich das Archiv nicht mehr öffnen.", "Sans ce mot de passe, l’archive ne pourra plus être ouverte.", "Senza questa password l’archivio non potrà più essere aperto.", "Without this password the archive cannot be opened again."],
    ["Nicht entpackt", "Échec de l’extraction", "Estrazione non riuscita", "Not extracted"],
    ["Pfad kopiert", "Chemin copié", "Percorso copiato", "Path copied"],
    ["Kopieren nicht möglich", "Copie impossible", "Impossibile copiare", "Cannot copy"],
    ["Verknüpfung mit {}", "Lien vers {}", "Collegamento a {}", "Link to {}"],
    ["Verknüpfung nicht erstellt", "Lien non créé", "Collegamento non creato", "Link not created"],
    ["Prüfsumme (SHA-256)", "Somme de contrôle (SHA-256)", "Somma di controllo (SHA-256)", "Checksum (SHA-256)"],
    ["Prüfsumme wird berechnet", "Calcul de la somme de contrôle", "Calcolo della somma di controllo", "Calculating checksum"],
    ["Stimmt sie mit der Angabe des Anbieters überein, ist die Datei unverändert.", "Si elle correspond à celle indiquée par le fournisseur, le fichier est intact.", "Se corrisponde a quella indicata dal fornitore, il file è integro.", "If it matches the one given by the provider, the file is unchanged."],
    ["Prüfsumme nicht berechnet", "Somme de contrôle non calculée", "Somma di controllo non calcolata", "Checksum not calculated"],
    ["Kopieren", "Copier", "Copia", "Copy"],
    ["Schliessen", "Fermer", "Chiudi", "Close"],
    ["Teilen nicht möglich", "Partage impossible", "Impossibile condividere", "Cannot share"],
    ["Nextcloud läuft nicht oder gleicht diesen Ordner nicht ab.", "Nextcloud n’est pas lancé ou ne synchronise pas ce dossier.", "Nextcloud non è in esecuzione o non sincronizza questa cartella.", "Nextcloud is not running or does not sync this folder."],
    ["ESET prüft", "Analyse par ESET", "Controllo con ESET", "ESET is checking"],
    ["Keine Bedrohung gefunden", "Aucune menace détectée", "Nessuna minaccia trovata", "No threat found"],
    ["ESET hat eine Bedrohung gefunden", "ESET a détecté une menace", "ESET ha trovato una minaccia", "ESET found a threat"],
    ["ESET konnte nicht alles prüfen", "ESET n’a pas pu tout analyser", "ESET non ha potuto controllare tutto", "ESET could not check everything"],
    ["Terminal nicht geöffnet", "Terminal non ouvert", "Terminale non aperto", "Terminal not opened"],
    ["Datei nicht erstellt", "Fichier non créé", "File non creato", "File not created"],
    ["Das geht mit dieser Auswahl nicht.", "Impossible avec cette sélection.", "Non è possibile con questa selezione.", "This does not work with this selection."],
    ["In diesem Ordner dürfen Sie nichts ablegen.", "Vous ne pouvez rien enregistrer dans ce dossier.", "Non può salvare nulla in questa cartella.", "You are not allowed to save anything in this folder."],
    ["Das Programm „{}“ fehlt.", "Le programme « {} » est absent.", "Il programma «{}» non è installato.", "The program “{}” is missing."],
    ["{} Dateien", "{} fichiers", "{} file", "{} files"],
    ["Keine Berechtigung.", "Autorisation refusée.", "Autorizzazione negata.", "Permission denied."],
    ["Die Datei gibt es nicht mehr.", "Ce fichier n’existe plus.", "Il file non esiste più.", "The file no longer exists."],
    ["Es ist kein Platz mehr frei.", "Il n’y a plus d’espace libre.", "Lo spazio è esaurito.", "There is no space left."],
    ["Der Datenträger ist schreibgeschützt.", "Le support est protégé en écriture.", "Il supporto è protetto da scrittura.", "The drive is read-only."],
    ["Das hat zu lange gedauert.", "L’opération a pris trop de temps.", "L’operazione ha richiesto troppo tempo.", "This took too long."],
    ["Diesen Namen gibt es schon.", "Ce nom existe déjà.", "Questo nome esiste già.", "This name already exists."],
    ["Unerwarteter Fehler ({})", "Erreur inattendue ({})", "Errore imprevisto ({})", "Unexpected error ({})"],
    ["Das Bild ist beschädigt.", "L’image est endommagée.", "L’immagine è danneggiata.", "The picture is damaged."],
    ["Diesen Drucker gibt es nicht mehr.", "Cette imprimante n’existe plus.", "Questa stampante non esiste più.", "This printer no longer exists."],
    ["Der Druckdienst hat den Auftrag abgelehnt.", "Le service d’impression a refusé la tâche.", "Il servizio di stampa ha rifiutato il lavoro.", "The print service rejected the job."],
    ["Neuer Ordner", "Nouveau dossier", "Nuova cartella", "New folder"],
    ["„{}“ entpacken nach", "Extraire « {} » vers", "Estrai «{}» in", "Extract “{}” to"],
    ["{} Archive entpacken nach", "Extraire {} archives vers", "Estrai {} archivi in", "Extract {} archives to"],
    ["Entpacken", "Extraire", "Estrai", "Extract"],
    ["Das Fenster zur Auswahl lässt sich nicht öffnen.", "Impossible d’ouvrir la fenêtre de sélection.", "Impossibile aprire la finestra di selezione.", "The selection window cannot be opened."],
    ["Verknüpfung liegt auf dem Desktop", "Le lien se trouve sur le bureau", "Il collegamento si trova sul desktop", "The link is on the desktop"],
];
#[cfg(test)]
mod tests {
    #[test] fn vollstaendig() { for z in super::TEXTE { let n = z[0].matches("{}").count(); assert!(z.iter().all(|x| !x.is_empty() && x.matches("{}").count() == n && !x.contains('ß')), "{}", z[0]) } }
    #[test] fn fehler_ohne_englisch() {
        use std::io::{Error, ErrorKind as K}; assert_eq!(super::fehler(&Error::from_raw_os_error(13)), super::t("Keine Berechtigung.")); assert_eq!(super::fehler(&Error::from_raw_os_error(28)), super::t("Es ist kein Platz mehr frei.")); assert_eq!(super::fehler(&Error::from_raw_os_error(30)), super::t("Der Datenträger ist schreibgeschützt."));
        assert_eq!(super::fehler(&Error::from(K::TimedOut)), super::t("Das hat zu lange gedauert.")); assert_eq!(super::fehler(&Error::from_raw_os_error(5)), super::tf("Unerwarteter Fehler ({})", "5")); assert_eq!(super::fehler(&Error::other("eigen")), "eigen"); assert_eq!(super::fehler_aus("7z", "x\nerrno=28 : No space left on device\n"), super::t("Es ist kein Platz mehr frei."));
    }
    /// Name, Beschreibung und Suchworte in allen vier Sprachen; ohne Zusatz steht Deutsch oder Englisch
    #[test] fn desktop_dateien_vollstaendig() {
        let mut n = 0; for d in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../wurzel/usr/share/remoteview")).unwrap().chain(std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../wurzel/usr/share/applications")).unwrap()).flatten().map(|d| d.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")) {
            let q = std::fs::read_to_string(&d).unwrap(); let wert = |k: &str| q.lines().find_map(|z| z.strip_prefix(k)?.strip_prefix('=')).filter(|w| !w.trim().is_empty()); assert!(wert("Name").is_some());
            for f in ["Name", "GenericName", "Comment", "Keywords"] { if wert(f).is_none() { continue } n += 1; for s in ["fr", "it"] { assert!(wert(&format!("{f}[{s}]")).is_some(), "{}: {f}[{s}] fehlt", d.display()) } assert!(wert(&format!("{f}[de]")).is_some() || wert(&format!("{f}[en]")).is_some(), "{}: {f} auf Deutsch oder Englisch fehlt", d.display()) }
        } assert!(n >= 3);
    }
    /// Rechtsklick-Menü (Qt): jede Zeile der Tabelle vollständig, jeder benutzte Text darin
    #[test] fn menue_vollstaendig() {
        let q: String = include_str!("../../qt/menue.cpp").lines().filter(|z| !z.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n"); let a = q.find("QList<const char *>> T{").unwrap(); let e = a + q[a..].find("};").unwrap();
        let worte = |s: &str| -> Vec<String> { s.split('"').skip(1).step_by(2).map(String::from).collect() }; let tab = worte(&q[a..e]); assert!(tab.len() % 4 == 0 && tab.len() > 200, "{}", tab.len()); assert!(tab.iter().all(|w| !w.trim().is_empty() && !w.contains('ß')));
        let da: Vec<&String> = tab.iter().step_by(4).collect(); let mut n = 0; for w in worte(&(q[..a].to_string() + &q[e..])) { if w.chars().next().is_some_and(char::is_uppercase) && (w.contains(' ') || !w.is_ascii()) && w.chars().all(|c| c.is_alphabetic() || " …-".contains(c)) && w != "Entrée" { n += 1; assert!(da.contains(&&w), "fehlt: {w}") } } assert!(n > 20, "{n}");
    }
    /// Jeder im Code benutzte Text steht in der Tabelle
    #[test] fn alle_benutzten_da() {
        let mut n = 0;
        for d in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten() {
            let q = std::fs::read_to_string(d.path()).unwrap(); if d.file_name() == "texte.rs" { continue }
            for m in [" t(\"", "(t(\"", "&t(\"", " tf(\"", "(tf(\"", "&tf(\""] { for (i, _) in q.match_indices(m) { let r = &q[i + m.len()..]; let s = &r[..r.find('"').unwrap()]; n += 1; assert!(super::TEXTE.iter().any(|z| z[0] == s), "fehlt: {s}") } }
        }
        assert!(n > 20);
    }
}
