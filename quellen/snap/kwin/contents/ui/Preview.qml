// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/*
    SuisseTux Snap – Vorschau über der Taskleiste: Ruht die Maus auf einer App, erscheinen lebende Bilder
    ihrer Fenster, auch der minimierten. Klick holt das Fenster nach vorne, das Kreuz schliesst es.
    Die Leiste (suissetux-schale) meldet Knopf und Fenster über den Dienst; gezeichnet wird hier, weil nur
    KWin die Fensterbilder ohne Umweg auf der Grafikkarte hat. Farben wie in der Leiste (baukasten.rs).

    SPDX-FileCopyrightText: 2026 SuisseTux
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import QtQuick.Window as QW
import org.kde.kirigami as Kirigami
import org.kde.kwin
import "Texte.js" as Texte

Item {
    id: preview

    property var windows: []
    property var cells: []                  // Lage der Karten: { x, y, w, h }
    property rect button: Qt.rect(0, 0, 0, 0)
    property var screen: null
    property bool dark: false
    property var colors: null              // Farben des gewählten Designs, sonst die hier
    readonly property bool running: popup.visible

    readonly property int pad: 8            // Rand der Karte
    readonly property int titleH: 28
    readonly property int shade: 8          // Platz für den Schatten; unten reicht er genau bis zur Leiste
    readonly property int maxW: 236

    readonly property color cardColor: colors ? colors.card : dark ? "#292B31" : "#FFFFFF"
    readonly property color line: colors ? colors.line : dark ? "#3D4048" : "#E1E3E8"
    readonly property color ink: colors ? colors.ink : dark ? "#F4F5F7" : "#1B1B1F"
    readonly property color soft: colors ? colors.soft : dark ? "#37465C" : "#E3EDFB"
    readonly property color accent: colors ? colors.accent : dark ? "#6CB1FF" : "#0B5FCC"

    function request(e) {
        const list = [];
        for (const id of e.windows) {
            for (const w of Workspace.stackingOrder) {
                if (w && !w.deleted && String(w.internalId) === id) {
                    list.push(w);
                    break;
                }
            }
        }
        const s = Workspace.screens.find(x => x.name === e.screen);
        if (list.length === 0 || !s) {
            close();
            return;
        }
        screen = s;
        dark = e.dark;
        colors = e.colors || null;
        button = Qt.rect(s.geometry.x + e.x, s.geometry.y + e.y, e.w, e.h);
        show(list);
    }

    // Grösse je Fenster in dessen Seitenverhältnis; reicht der Platz nicht, werden alle kleiner, zuletzt gibt es mehrere Reihen
    function show(list) {
        const room = screen.geometry.width - 2 * shade - 16;
        let out = [], width = 0, height = 0;
        for (const hoch of [142, 112, 86]) {
            const sizes = list.map(w => {
                const g = w.frameGeometry;
                const r = g.height > 0 ? g.width / g.height : 1.6;
                return Math.round(Math.max(112, Math.min(maxW, hoch * r))) + 2 * pad;
            });
            const h = hoch + titleH + 2 * pad;
            let x = pad, y = pad;
            out = [];
            width = 0;
            for (const b of sizes) {
                if (x > pad && x + b + pad > room) {
                    x = pad;
                    y += h + pad;
                }
                out.push({ x: x, y: y, w: b, h: h });
                x += b + pad;
                width = Math.max(width, x);
            }
            height = y + h + pad;
            if (y === pad) {
                break;
            }
        }
        cells = out;
        windows = list;
        const area = screen.geometry;
        popup.width = width + 2 * shade;
        popup.height = height + 2 * shade;
        popup.x = Math.round(Math.max(area.x, Math.min(button.x + button.width / 2 - popup.width / 2, area.x + area.width - popup.width)));
        popup.y = Math.round(Math.max(area.y, button.y - 5 - popup.height));
        if (!popup.visible) {
            panel.opacity = 0;
            popup.show();
            hide();
            fade.restart();
        }
        leave.outside = 0;
        leave.start();
    }

    function close() {
        leave.stop();
        popup.close();
        windows = [];       // ohne Fenster keine Bilder: Geschlossen kostet die Vorschau nichts
        cells = [];
    }

    // nicht in Taskleiste und Alt+Tab
    function hide() {
        for (const k of Workspace.stackingOrder) {
            if (k.pid === -1 && k.caption === popup.title) {
                k.skipTaskbar = true;
                k.skipSwitcher = true;
                k.skipPager = true;
                break;
            }
        }
    }

    function pick(w) {
        close();
        if (w && !w.deleted) {
            if (w.minimized) {
                w.minimized = false;
            }
            Workspace.activeWindow = w;
        }
    }

    function inside(p, r, rand) {
        return p.x >= r.x - rand && p.x <= r.x + r.width + rand && p.y >= r.y - rand && p.y <= r.y + r.height + rand;
    }

    Timer {
        id: leave
        property int outside: 0
        interval: 100
        repeat: true
        onTriggered: {
            const p = Workspace.cursorPos;
            const drin = preview.inside(p, preview.button, 7) || preview.inside(p, Qt.rect(popup.x, popup.y, popup.width, popup.height), 4);
            outside = drin ? 0 : outside + 1;
            if (outside >= 3) {
                preview.close();
            }
        }
    }

    Connections {
        target: Workspace
        function onWindowRemoved(w) {
            if (!preview.running || preview.windows.indexOf(w) < 0) {
                return;
            }
            const rest = preview.windows.filter(x => x !== w && x && !x.deleted);
            if (rest.length > 0) {
                preview.show(rest);
            } else {
                preview.close();
            }
        }
    }

    QW.Window {
        id: popup
        title: "SuisseTux – " + Texte.t("Vorschau")
        visible: false
        color: "transparent"
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.ToolTip | Qt.WindowDoesNotAcceptFocus

        Item {
            id: panel
            anchors.fill: parent
            NumberAnimation on opacity { id: fade; running: false; from: 0; to: 1; duration: 130; easing.type: Easing.OutCubic }

            // weicher Schatten ohne Rechenaufwand
            Repeater {
                model: 4
                Rectangle {
                    required property int index
                    anchors.fill: parent
                    anchors.margins: 2 * index
                    radius: 18 - 2 * index
                    color: "transparent"
                    border.width: 2
                    border.color: Qt.rgba(0.04, 0.07, 0.13, 0.02 + 0.025 * index)
                }
            }
            Rectangle {
                anchors.fill: parent
                anchors.margins: preview.shade
                radius: 12
                color: preview.cardColor
                border.width: preview.colors ? 2 : 1
                border.color: preview.line

                Repeater {
                    model: preview.windows
                    Rectangle {
                        id: card
                        required property var modelData
                        required property int index
                        readonly property bool valid: modelData && !modelData.deleted
                        readonly property var cell: preview.cells[index] || { x: 0, y: 0, w: 0, h: 0 }
                        x: cell.x
                        y: cell.y
                        width: cell.w
                        height: cell.h
                        radius: 8
                        color: mouse.containsMouse || closeMouse.containsMouse ? preview.soft : Qt.rgba(preview.soft.r, preview.soft.g, preview.soft.b, 0)
                        border.width: valid && modelData.active ? 1.5 : 0
                        border.color: preview.accent
                        Behavior on color { ColorAnimation { duration: 90 } }

                        MouseArea {
                            id: mouse
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                            onClicked: e => {
                                if (e.button === Qt.MiddleButton) {
                                    if (card.valid && card.modelData.closeable) {
                                        card.modelData.closeWindow();
                                    }
                                } else {
                                    preview.pick(card.modelData);
                                }
                            }
                            Accessible.role: Accessible.Button
                            Accessible.name: card.valid ? card.modelData.caption : ""
                        }
                        Kirigami.Icon {
                            id: icon
                            x: preview.pad
                            y: 6
                            width: 18
                            height: 18
                            source: card.valid ? card.modelData.icon : ""
                        }
                        Text {
                            anchors.left: icon.right
                            anchors.leftMargin: 7
                            anchors.right: closeButton.left
                            anchors.rightMargin: 4
                            anchors.verticalCenter: icon.verticalCenter
                            text: card.valid ? card.modelData.caption : ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: preview.ink
                            font.pixelSize: 13
                        }
                        Rectangle {
                            id: closeButton
                            visible: card.valid && card.modelData.closeable
                            anchors.right: parent.right
                            anchors.rightMargin: 4
                            anchors.verticalCenter: icon.verticalCenter
                            width: 24
                            height: 22
                            radius: 5
                            color: closeMouse.containsMouse ? "#C42B1C" : "transparent"
                            Kirigami.Icon {
                                anchors.centerIn: parent
                                width: 14
                                height: 14
                                source: "window-close-symbolic"
                                isMask: true
                                color: closeMouse.containsMouse ? "white" : preview.ink
                            }
                            MouseArea {
                                id: closeMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: if (card.valid) card.modelData.closeWindow()
                            }
                            Accessible.role: Accessible.Button
                            Accessible.name: Texte.t("Fenster schliessen")
                        }
                        WindowThumbnail {
                            anchors.fill: parent
                            anchors.margins: preview.pad
                            anchors.topMargin: preview.titleH + 2
                            wId: card.valid ? card.modelData.internalId : ""
                        }
                    }
                }
            }
        }
    }
}
