// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Texte von UDisks in der App „Laufwerke“. Debian liefert den Katalog in keiner Sprache mit: Laufwerke, Formate und laufende Arbeiten stünden dort englisch.
//! Nur, was im Alltag vorkommt; seltene Bereichsarten fremder Systeme behalten ihren englischen Namen.
use crate::worte::Wort;
pub const KATALOG: &str = "udisks2";
const fn u(zusammenhang: &'static str, schluessel: &'static str, text: [&'static str; 3]) -> Wort { Wort { katalog: KATALOG, zusammenhang, schluessel, text } }
#[rustfmt::skip]
pub const LAUFWERKE: &[Wort] = &[
    // Laufwerke
    u("drive-with-size", "%s Drive", ["Laufwerk mit %s", "Lecteur de %s", "Unità da %s"]),
    u("drive-with-type", "%s Drive", ["%s-Laufwerk", "Lecteur %s", "Unità %s"]),
    u("drive-with-fixed-media", "%s Drive", ["%s-Laufwerk", "Lecteur %s", "Unità %s"]),
    u("drive-with-generic-media", "%s Disk", ["%s-Datenträger", "Support %s", "Supporto %s"]),
    u("drive-with-size-and-type", "%s %s Drive", ["Laufwerk mit %s (%s)", "Lecteur de %s (%s)", "Unità da %s (%s)"]),
    u("drive-card-reader", "%s Card Reader", ["Kartenleser für %s", "Lecteur de cartes %s", "Lettore di schede %s"]),
    u("generic-drive", "Drive", ["Laufwerk", "Lecteur", "Unità"]),
    u("disk-non-rotational", "%s Disk", ["SSD mit %s", "SSD de %s", "SSD da %s"]),
    u("disk-non-rotational", "Disk", ["SSD", "SSD", "SSD"]),
    u("disk-hdd", "%s Hard Disk", ["Festplatte mit %s", "Disque dur de %s", "Disco rigido da %s"]),
    u("disk-hdd", "Hard Disk", ["Festplatte", "Disque dur", "Disco rigido"]),
    u("flash-media", "%s Card", ["%s-Karte", "Carte %s", "Scheda %s"]),
    u("optical-media", "%s Disc", ["%s", "Disque %s", "Disco %s"]),
    u("optical-media", "Blank %s", ["Leere %s", "%s vierge", "%s vuoto"]),
    u("optical-media", "Mixed %s", ["%s mit Musik und Daten", "%s mixte", "%s misto"]),
    u("optical-media", "Audio %s", ["Musik-%s", "%s audio", "%s audio"]),
    u("media", "Floppy", ["Diskette", "Disquette", "Floppy"]),
    u("part-drive", "Partition %u of %s", ["Bereich %u von %s", "Partition %u de %s", "Partizione %u di %s"]),
    u("part-loop", "Partition %u of %s", ["Bereich %u von %s", "Partition %u de %s", "Partizione %u di %s"]),
    u("part-block", "Partition %u of %s", ["Bereich %u von %s", "Partition %u de %s", "Partizione %u di %s"]),
    u("part-raid", "Partition %u of %s", ["Bereich %u von %s", "Partition %u de %s", "Partizione %u di %s"]),
    u("mdraid-desc", "RAID Array", ["RAID-Verbund", "Ensemble RAID", "Insieme RAID"]),
    u("mdraid-desc", "RAID-0 Array", ["RAID-0-Verbund", "Ensemble RAID-0", "Insieme RAID-0"]),
    u("mdraid-desc", "RAID-1 Array", ["RAID-1-Verbund", "Ensemble RAID-1", "Insieme RAID-1"]),
    u("mdraid-desc", "RAID-5 Array", ["RAID-5-Verbund", "Ensemble RAID-5", "Insieme RAID-5"]),
    u("mdraid-desc", "RAID-6 Array", ["RAID-6-Verbund", "Ensemble RAID-6", "Insieme RAID-6"]),
    u("mdraid-desc", "RAID-10 Array", ["RAID-10-Verbund", "Ensemble RAID-10", "Insieme RAID-10"]),
    u("byte-size-pow2", "%s (%s bytes)", ["%s (%s Byte)", "%s (%s octets)", "%s (%s byte)"]),
    u("byte-size-pow10", "%s (%s bytes)", ["%s (%s Byte)", "%s (%s octets)", "%s (%s byte)"]),
    // Inhalt
    u("fs-type", "Unknown", ["Unbekannt", "Inconnu", "Sconosciuto"]),
    u("fs-type", "Unknown (%s)", ["Unbekannt (%s)", "Inconnu (%s)", "Sconosciuto (%s)"]),
    u("fs-type", "Unknown (%s %s)", ["Unbekannt (%s %s)", "Inconnu (%s %s)", "Sconosciuto (%s %s)"]),
    u("fs-type", "FAT (12-bit version)", ["FAT (12 Bit)", "FAT (12 bits)", "FAT (12 bit)"]),
    u("fs-type", "FAT (16-bit version)", ["FAT (16 Bit)", "FAT (16 bits)", "FAT (16 bit)"]),
    u("fs-type", "FAT (32-bit version)", ["FAT (32 Bit)", "FAT (32 bits)", "FAT (32 bit)"]),
    u("fs-type", "NTFS (version %s)", ["NTFS (Version %s)", "NTFS (version %s)", "NTFS (versione %s)"]),
    u("fs-type", "Ext2 (version %s)", ["Ext2 (Version %s)", "Ext2 (version %s)", "Ext2 (versione %s)"]),
    u("fs-type", "Ext3 (version %s)", ["Ext3 (Version %s)", "Ext3 (version %s)", "Ext3 (versione %s)"]),
    u("fs-type", "Ext4 (version %s)", ["Ext4 (Version %s)", "Ext4 (version %s)", "Ext4 (versione %s)"]),
    u("fs-type", "XFS (version %s)", ["XFS (Version %s)", "XFS (version %s)", "XFS (versione %s)"]),
    u("fs-type", "ISO 9660 (version %s)", ["ISO 9660 (Version %s)", "ISO 9660 (version %s)", "ISO 9660 (versione %s)"]),
    u("fs-type", "UDF (version %s)", ["UDF (Version %s)", "UDF (version %s)", "UDF (versione %s)"]),
    u("fs-type", "Swap (version %s)", ["Auslagerung (Version %s)", "Espace d’échange (version %s)", "Area di scambio (versione %s)"]),
    u("fs-type", "LUKS Encryption", ["Verschlüsselt mit LUKS", "Chiffré avec LUKS", "Cifrato con LUKS"]),
    u("fs-type", "LUKS Encryption (version %s)", ["Verschlüsselt mit LUKS (Version %s)", "Chiffré avec LUKS (version %s)", "Cifrato con LUKS (versione %s)"]),
    u("fs-type", "BitLocker Encryption", ["Verschlüsselt mit BitLocker", "Chiffré avec BitLocker", "Cifrato con BitLocker"]),
    u("fs-type", "VeraCrypt/TrueCrypt Encryption", ["Verschlüsselt mit VeraCrypt oder TrueCrypt", "Chiffré avec VeraCrypt ou TrueCrypt", "Cifrato con VeraCrypt o TrueCrypt"]),
    u("fs-type", "Possibly Encrypted", ["Vielleicht verschlüsselt", "Peut-être chiffré", "Forse cifrato"]),
    u("fs-type", "Linux RAID Member", ["Teil eines Linux-RAID", "Membre d’un RAID Linux", "Membro di un RAID Linux"]),
    u("fs-type", "Linux RAID Member (version %s)", ["Teil eines Linux-RAID (Version %s)", "Membre d’un RAID Linux (version %s)", "Membro di un RAID Linux (versione %s)"]),
    // Bereiche
    u("partition-info", "Unknown", ["Unbekannt", "Inconnu", "Sconosciuto"]),
    u("part-type", "EFI System", ["EFI-System", "Système EFI", "Sistema EFI"]),
    u("part-type", "BIOS Boot", ["Start für BIOS", "Démarrage BIOS", "Avvio BIOS"]),
    u("part-type", "Extended Boot Partition", ["Erweiterter Startbereich", "Partition de démarrage étendue", "Partizione di avvio estesa"]),
    u("part-type", "Linux Filesystem", ["Linux-Dateisystem", "Système de fichiers Linux", "File system Linux"]),
    u("part-type", "Linux Root Partition (amd64/x86_64)", ["Linux, System (amd64/x86_64)", "Linux, système (amd64/x86_64)", "Linux, sistema (amd64/x86_64)"]),
    u("part-type", "Linux Home Partition", ["Linux, Benutzerordner", "Linux, dossiers personnels", "Linux, cartelle personali"]),
    u("part-type", "Linux Swap", ["Linux-Auslagerung", "Espace d’échange Linux", "Area di scambio Linux"]),
    u("part-type", "Linux swap", ["Linux-Auslagerung", "Espace d’échange Linux", "Area di scambio Linux"]),
    u("part-type", "Linux Reserved", ["Für Linux reserviert", "Réservé à Linux", "Riservato a Linux"]),
    u("part-type", "Basic Data", ["Daten", "Données", "Dati"]),
    u("part-type", "Microsoft Reserved", ["Für Microsoft reserviert", "Réservé à Microsoft", "Riservato a Microsoft"]),
    u("part-type", "Microsoft Windows Recovery Environment", ["Windows-Wiederherstellung", "Récupération de Windows", "Ripristino di Windows"]),
    u("part-type", "Empty", ["Leer", "Vide", "Vuoto"]),
    u("gpt-part-flag", "System", ["System", "Système", "Sistema"]),
    u("gpt-part-flag", "Read-only", ["Nur lesen", "Lecture seule", "Sola lettura"]),
    u("gpt-part-flag", "Hidden", ["Versteckt", "Masqué", "Nascosto"]),
    u("gpt-part-flag", "No Automount", ["Nicht von selbst einhängen", "Pas de montage automatique", "Nessun montaggio automatico"]),
    u("dos-part-flag", "Bootable", ["Startfähig", "Amorçable", "Avviabile"]),
    // Laufende Arbeiten
    u("job", "SMART self-test", ["Selbsttest des Laufwerks", "Autotest du lecteur", "Autotest dell’unità"]),
    u("job", "Ejecting Medium", ["Wird ausgeworfen", "Éjection en cours", "Espulsione in corso"]),
    u("job", "Unlocking Device", ["Wird entsperrt", "Déverrouillage en cours", "Sblocco in corso"]),
    u("job", "Locking Device", ["Wird gesperrt", "Verrouillage en cours", "Blocco in corso"]),
    u("job", "Modifying Encrypted Device", ["Verschlüsselung wird geändert", "Modification du chiffrement", "Modifica della cifratura"]),
    u("job", "Resizing Encrypted Device", ["Grösse des verschlüsselten Bereichs wird geändert", "Redimensionnement de la zone chiffrée", "Ridimensionamento dell’area cifrata"]),
    u("job", "Checking Filesystem", ["Dateisystem wird geprüft", "Vérification du système de fichiers", "Controllo del file system"]),
    u("job", "Mounting Filesystem", ["Wird eingehängt", "Montage en cours", "Montaggio in corso"]),
    u("job", "Unmounting Filesystem", ["Wird ausgehängt", "Démontage en cours", "Smontaggio in corso"]),
    u("job", "Modifying Filesystem", ["Dateisystem wird geändert", "Modification du système de fichiers", "Modifica del file system"]),
    u("job", "Repairing Filesystem", ["Dateisystem wird repariert", "Réparation du système de fichiers", "Riparazione del file system"]),
    u("job", "Resizing Filesystem", ["Grösse des Dateisystems wird geändert", "Redimensionnement du système de fichiers", "Ridimensionamento del file system"]),
    u("job", "Erasing Device", ["Wird gelöscht", "Effacement en cours", "Cancellazione in corso"]),
    u("job", "Creating Filesystem", ["Dateisystem wird angelegt", "Création du système de fichiers", "Creazione del file system"]),
    u("job", "Setting Up Loop Device", ["Abbild wird geöffnet", "Ouverture de l’image", "Apertura dell’immagine"]),
    u("job", "Modifying Partition", ["Bereich wird geändert", "Modification de la partition", "Modifica della partizione"]),
    u("job", "Deleting Partition", ["Bereich wird gelöscht", "Suppression de la partition", "Eliminazione della partizione"]),
    u("job", "Creating Partition", ["Bereich wird angelegt", "Création de la partition", "Creazione della partizione"]),
    u("job", "Cleaning Up", ["Wird aufgeräumt", "Nettoyage en cours", "Pulizia in corso"]),
    u("job", "ATA Secure Erase", ["Sicheres Löschen (ATA)", "Effacement sécurisé (ATA)", "Cancellazione sicura (ATA)"]),
    u("job", "ATA Enhanced Secure Erase", ["Erweitertes sicheres Löschen (ATA)", "Effacement sécurisé renforcé (ATA)", "Cancellazione sicura avanzata (ATA)"]),
    u("unknown-job", "Unknown (%s)", ["Unbekannt (%s)", "Inconnu (%s)", "Sconosciuto (%s)"]),
];
#[cfg(test)]
mod tests {
    use super::*;
    /// Ein vertauschter oder fehlender Platzhalter liesse die App abstürzen
    #[test] fn platzhalter_bleiben() {
        let p = |s: &str| s.split('%').skip(1).map(|r| r.chars().next()).collect::<Vec<_>>(); let mut da = std::collections::HashSet::new();
        for x in LAUFWERKE { assert!(da.insert((x.zusammenhang, x.schluessel)), "doppelt: {}", x.schluessel); assert!(!x.text[0].contains('ß')); for t in x.text { assert!(!t.is_empty() && p(t) == p(x.schluessel), "{}", x.schluessel) } }
    }
}
