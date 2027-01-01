// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Knopf mit Symbol am unteren Rand. Heikle Knöpfe (Neu starten, Ausschalten) fragen beim ersten Klick nach. SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Effects

Rectangle {
    id: k
    required property var f                 // Farben
    property string text
    property string zeichen                 // SVG-Pfad, 24×24
    property string frage: ""
    property real s: 1
    property bool offen: false
    signal gewaehlt()

    implicitWidth: reihe.implicitWidth + 44 * s
    implicitHeight: 56 * s
    radius: 10 * s
    color: offen ? f.akzent : maus.containsMouse || activeFocus ? f.sanft : f.karte
    border.width: activeFocus ? 2 : 1
    border.color: activeFocus ? f.akzent : f.linie
    scale: maus.pressed ? 0.97 : 1
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: beschriftung.text
    Behavior on color { ColorAnimation { duration: 140 } }
    Behavior on scale { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
    Behavior on implicitWidth { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

    function druecken() {
        if (frage && !offen) { offen = true; zurueck.restart(); return; }
        offen = false; gewaehlt();
    }
    Keys.onReturnPressed: druecken()
    Keys.onEnterPressed: druecken()
    Keys.onSpacePressed: druecken()
    Timer { id: zurueck; interval: 4000; onTriggered: k.offen = false }

    layer.enabled: true
    layer.effect: MultiEffect { shadowEnabled: true; shadowBlur: 0.5; shadowVerticalOffset: 3; shadowColor: k.f.schatten; autoPaddingEnabled: true }

    Row {
        id: reihe
        anchors.centerIn: parent
        spacing: 12 * k.s
        Image {
            width: 24 * k.s; height: width; sourceSize: Qt.size(width * 2, height * 2)
            anchors.verticalCenter: parent.verticalCenter
            source: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='" + encodeURIComponent(k.offen ? k.f.aufAkzent : k.f.text) + "' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'><path d='" + k.zeichen + "'/></svg>"
        }
        Text {
            id: beschriftung
            anchors.verticalCenter: parent.verticalCenter
            text: k.offen ? k.text + ": " + k.frage : k.text
            color: k.offen ? k.f.aufAkzent : k.f.text
            font { family: "Figtree"; pixelSize: 17 * k.s; weight: Font.Medium }
        }
    }
    MouseArea { id: maus; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: k.druecken() }
}
