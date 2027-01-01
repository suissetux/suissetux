// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/*
    SuisseTux Snap – Anzeige beim Ziehen: Andockleiste am oberen Rand (Layouts wie bisher in SuisseTux)
    und die halbtransparente Vorschau, wo das Fenster landet. Nimmt keine Eingaben an (outputOnly),
    das Ziehen steuert main.qml über die Mausposition.

    SPDX-FileCopyrightText: 2026 SuisseTux
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import QtQuick.Effects
import org.kde.plasma.core as PlasmaCore

PlasmaCore.Dialog {
    id: overlay

    property rect screenRect: Qt.rect(0, 0, 1, 1)   // ganzer Bildschirm (Koordinaten von KWin)
    property rect areaRect: Qt.rect(0, 0, 1, 1)     // nutzbarer Bereich ohne Taskleiste
    property var layouts: []
    property bool barEnabled: true
    property bool near: false
    property bool expanded: false
    property int hoverLayout: -1
    property int hoverZone: -1
    property var previewRect: null                  // Rechteck in KWin-Koordinaten oder null

    // Masse der Leiste (wie die bisherige SuisseTux-Leiste)
    readonly property int cellW: 130
    readonly property int cellH: 70
    readonly property int gap: 15
    readonly property int barW: layouts.length * cellW + Math.max(0, layouts.length - 1) * gap + 2 * gap
    readonly property int barH: cellH + 2 * gap
    readonly property int barX: Math.round((areaRect.x - screenRect.x) + (areaRect.width - barW) / 2)
    readonly property int barY: (areaRect.y - screenRect.y) + (expanded ? 25 : (near ? 15 - barH : -barH - 30))

    // Trefferprüfung in KWin-Koordinaten: { inside, layout, zone }
    function hit(cx, cy) {
        const lx = cx - screenRect.x - barX;
        const ly = cy - screenRect.y - ((areaRect.y - screenRect.y) + 25);
        const res = { inside: false, layout: -1, zone: -1 };
        if (lx < 0 || ly < -25 || lx > barW || ly > barH + 1) {
            return res;
        }
        res.inside = true;
        for (let i = 0; i < layouts.length; ++i) {
            const ox = gap + i * (cellW + gap);
            const px = (lx - ox) / cellW;
            const py = (ly - gap) / cellH;
            if (px < 0 || px > 1 || py < 0 || py > 1) {
                continue;
            }
            const zones = layouts[i].zones;
            for (let z = 0; z < zones.length; ++z) {
                const q = zones[z];
                if (px >= q.x && px <= q.x + q.w && py >= q.y && py <= q.y + q.h) {
                    res.layout = i;
                    res.zone = z;
                    return res;
                }
            }
        }
        return res;
    }

    title: "SuisseTux Snap"
    location: PlasmaCore.Types.Desktop
    type: PlasmaCore.Dialog.OnScreenDisplay
    backgroundHints: PlasmaCore.Types.NoBackground
    flags: Qt.BypassWindowManagerHint | Qt.FramelessWindowHint | Qt.Popup
    outputOnly: true
    visible: false
    x: screenRect.x
    y: screenRect.y
    width: screenRect.width
    height: screenRect.height

    Item {
        id: content
        width: overlay.width
        height: overlay.height

        Colors { id: colors }

        // Vorschau, wo das Fenster landet (wie Windows 11: Akzentfarbe, halbtransparent)
        Rectangle {
            id: preview
            visible: overlay.previewRect !== null
            x: overlay.previewRect ? overlay.previewRect.x - overlay.screenRect.x + 6 : 0
            y: overlay.previewRect ? overlay.previewRect.y - overlay.screenRect.y + 6 : 0
            width: overlay.previewRect ? overlay.previewRect.width - 12 : 0
            height: overlay.previewRect ? overlay.previewRect.height - 12 : 0
            radius: 8
            color: colors.previewFill
            border.width: 2
            border.color: Qt.rgba(colors.accent.r, colors.accent.g, colors.accent.b, 0.7)
            Behavior on x { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
            Behavior on y { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
            Behavior on width { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
            Behavior on height { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
        }

        // Andockleiste
        Rectangle {
            id: bar
            visible: overlay.barEnabled && overlay.layouts.length > 0
            x: overlay.barX
            y: overlay.barY
            width: overlay.barW
            height: overlay.barH
            radius: 10
            color: colors.background
            border.width: 1
            border.color: colors.border(color)
            Behavior on y { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }

            Row {
                x: overlay.gap
                y: overlay.gap
                spacing: overlay.gap
                Repeater {
                    model: overlay.layouts
                    LayoutPreview {
                        required property var modelData
                        required property int index
                        width: overlay.cellW
                        height: overlay.cellH
                        zones: modelData.zones
                        scheme: colors
                        activeZone: overlay.hoverLayout === index ? overlay.hoverZone : -1
                    }
                }
            }
        }
        MultiEffect {
            source: bar
            anchors.fill: bar
            visible: bar.visible
            z: -1
            shadowEnabled: true
            shadowBlur: 1
            shadowColor: colors.shadow
            autoPaddingEnabled: true
        }
    }
}
