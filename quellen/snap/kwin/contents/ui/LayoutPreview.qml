// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/*
    SuisseTux Snap – kleines Abbild eines Layouts (für Andockleiste und Layout-Menü).
    Zonen kommen relativ (0..1) vom Dienst suissetux-snap.

    SPDX-FileCopyrightText: 2026 SuisseTux
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick

Item {
    id: preview

    property var zones: []
    property int activeZone: -1
    property bool showNumbers: false
    property var scheme

    Repeater {
        model: preview.zones

        Item {
            required property var modelData
            required property int index

            x: modelData.x * preview.width
            y: modelData.y * preview.height
            width: modelData.w * preview.width
            height: modelData.h * preview.height

            Rectangle {
                anchors.fill: parent
                anchors.margins: 2
                radius: 5
                color: preview.activeZone === index ? preview.scheme.accent : preview.scheme.button
                border.width: 1
                border.color: preview.scheme.border(color)
                Behavior on color { ColorAnimation { duration: 120 } }

                Text {
                    visible: preview.showNumbers
                    anchors.centerIn: parent
                    text: index + 1
                    color: preview.activeZone === index ? preview.scheme.onAccent : preview.scheme.text
                    font.pixelSize: Math.max(9, Math.min(parent.height * 0.45, 14))
                }
            }
        }
    }
}
