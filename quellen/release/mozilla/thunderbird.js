// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// SuisseTux: Thunderbird schickt ab Werk nichts über Sie, Ihren PC oder Ihr Verhalten. Nichts ist gesperrt: Wer mithelfen will, schaltet es in den Einstellungen von Thunderbird unter „Datenschutz & Sicherheit“ wieder ein.
pref("datareporting.healthreport.uploadEnabled", false);
pref("toolkit.telemetry.archive.enabled", false);
pref("toolkit.telemetry.newProfilePing.enabled", false);
pref("toolkit.telemetry.firstShutdownPing.enabled", false);
pref("toolkit.telemetry.shutdownPingSender.enabled", false);
pref("toolkit.telemetry.updatePing.enabled", false);
pref("toolkit.telemetry.bhrPing.enabled", false);
pref("toolkit.telemetry.user_characteristics_ping.opt-out", true);
// Keine Webseite bei jedem Start und keine Spendenaufrufe; beides meldet sonst Version, Sprache und System
pref("mailnews.start_page.enabled", false);
pref("mail.inappnotifications.enabled", false);
// Kein Nachfragen bei Mozilla, in welchem Land der PC steht
pref("browser.region.network.url", "");
pref("browser.region.update.enabled", false);
