.pragma library
// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// SPDX-License-Identifier: GPL-3.0-or-later
const T = {
    de: { passwort: "Passwort", name: "Benutzername", anmelden: "Anmelden", falsch: "Das Passwort stimmt nicht. Bitte noch einmal versuchen.", pruefe: "Einen Moment …", gross: "Die Feststelltaste ist eingeschaltet.", tastatur: "Tastatur", neustart: "Neu starten", aus: "Ausschalten", zeigen: "Passwort anzeigen", sicher: "Wirklich?", kwinNeu: "Normaler Desktop", kwinBisher: "Ersatz-Desktop" },
    fr: { passwort: "Mot de passe", name: "Nom d’utilisateur", anmelden: "Se connecter", falsch: "Mot de passe incorrect. Veuillez réessayer.", pruefe: "Un instant…", gross: "Le verrouillage des majuscules est activé.", tastatur: "Clavier", neustart: "Redémarrer", aus: "Éteindre", zeigen: "Afficher le mot de passe", sicher: "Vraiment ?", kwinNeu: "Bureau normal", kwinBisher: "Bureau de secours" },
    it: { passwort: "Password", name: "Nome utente", anmelden: "Accedi", falsch: "Password errata. Riprovare.", pruefe: "Un momento…", gross: "Il blocco maiuscole è attivo.", tastatur: "Tastiera", neustart: "Riavvia", aus: "Spegni", zeigen: "Mostra password", sicher: "Davvero?", kwinNeu: "Desktop normale", kwinBisher: "Desktop di riserva" },
    en: { passwort: "Password", name: "User name", anmelden: "Sign in", falsch: "That password is not correct. Please try again.", pruefe: "One moment…", gross: "Caps Lock is on.", tastatur: "Keyboard", neustart: "Restart", aus: "Shut down", zeigen: "Show password", sicher: "Really?", kwinNeu: "Standard desktop", kwinBisher: "Backup desktop" }
};
function fuer(gebiet) { return T[String(gebiet).slice(0, 2)] || T.en; }
