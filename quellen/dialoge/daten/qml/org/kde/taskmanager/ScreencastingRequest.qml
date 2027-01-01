// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Ersatz für das gleichnamige Modul aus plasma-workspace, das SuisseTux nicht enthält.
// Ohne dieses Modul kann das Portal von KDE die Auswahl „Bildschirm freigeben“ gar nicht zeigen.
// nodeId 0 heisst: keine Vorschau; das Portal zeigt dann das Symbol des Bildschirms oder der App.
import QtQuick

QtObject {
    property var outputName
    property var uuid
    readonly property int nodeId: 0
}
