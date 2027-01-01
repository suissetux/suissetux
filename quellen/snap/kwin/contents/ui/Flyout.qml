// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/*
    SuisseTux Snap – Layout-Menü (Meta-Taste + Z), wie das Andock-Flyout von Windows 11:
    erscheint oben rechts am aktiven Fenster und zeigt die Layouts; Klick auf eine Zone dockt das
    Fenster dort an. Tastatur: erst Ziffer des Layouts, dann Ziffer der Zone; Pfeile/Eingabe, Esc.

    SPDX-FileCopyrightText: 2026 SuisseTux
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import QtQuick.Window as QW
import QtQuick.Effects
import org.kde.kwin
import "Texte.js" as Texte

Item {
    id: flyout

    property var win: null
    property var layouts: []
    property int hoverLayout: -1
    property int hoverZone: -1
    property int pickedLayout: -1      // per Tastatur gewähltes Layout (wartet auf die Zone)
    property bool hoverMode: false     // über die Maximieren-Schaltfläche geöffnet
    property rect anchorRect: Qt.rect(0, 0, 0, 0)
    readonly property bool running: popup.visible

    signal picked(var win, var layout, int zone)   // das Layout selbst: eine Nummer könnte auf dem neuen Bildschirm ein anderes meinen

    readonly property int cellW: 112
    readonly property int cellH: 62
    readonly property int gap: 12
    readonly property int columns: Math.min(4, Math.max(1, layouts.length))
    readonly property int rows: Math.ceil(layouts.length / columns)

    // Unter der Maximieren-Schaltfläche (button = Lage auf dem Bildschirm)
    function openAt(w, list, screenArea, button) {
        if (!w || list.length === 0) {
            return;
        }
        prepare(w, list);
        hoverMode = true;
        anchorRect = button;
        const width = panelWidth(), height = panelHeight();
        let x = button.x + button.width / 2 - width / 2;
        let y = button.y + button.height - 4;     // überlappt leicht, damit die Maus ohne Lücke hinüber kann
        x = Math.max(screenArea.x + 8, Math.min(x, screenArea.x + screenArea.width - width - 8));
        y = Math.max(screenArea.y + 8, Math.min(y, screenArea.y + screenArea.height - height - 8));
        popup.x = x;
        popup.y = y;
        popup.width = width;
        popup.height = height;
        popup.show();
        hide(false);
        leaveCheck.start();
    }

    function prepare(w, list) {
        win = w;
        layouts = list;
        hoverLayout = -1;
        hoverZone = -1;
        pickedLayout = -1;
    }
    function panelWidth() {
        return columns * cellW + (columns - 1) * gap + 2 * gap + 16;
    }
    function panelHeight() {
        return rows * cellH + (rows - 1) * gap + 2 * gap + 44 + 16;
    }
    // eigenes Fenster nicht in Taskleiste/Alt+Tab; bei Meta-Taste + Z auch aktivieren (Tastatur)
    function hide(activate) {
        for (const k of Workspace.stackingOrder) {
            if (k.pid === -1 && k.caption === popup.title) {
                k.skipTaskbar = true;
                k.skipSwitcher = true;
                k.skipPager = true;
                if (activate) {
                    Workspace.activeWindow = k;
                }
                break;
            }
        }
    }

    // Maus weder auf der Schaltfläche noch auf dem Menü → nach kurzer Zeit schliessen
    Timer {
        id: leaveCheck
        interval: 120
        repeat: true
        property int outside: 0
        onTriggered: {
            if (!flyout.running || !flyout.hoverMode) {
                outside = 0;
                stop();
                return;
            }
            const c = Workspace.cursorPos;
            const a = flyout.anchorRect;
            const inButton = c.x >= a.x - 2 && c.x <= a.x + a.width + 2 && c.y >= a.y - 2 && c.y <= a.y + a.height + 2;
            const inPopup = c.x >= popup.x + 6 && c.x <= popup.x + popup.width - 6 && c.y >= popup.y && c.y <= popup.y + popup.height - 6;
            outside = (inButton || inPopup) ? 0 : outside + 1;
            if (outside >= 3) {
                outside = 0;
                flyout.close();
            }
        }
    }

    function open(w, list, screenArea) {
        if (!w || list.length === 0) {
            return;
        }
        hoverMode = false;
        win = w;
        layouts = list;
        hoverLayout = -1;
        hoverZone = -1;
        pickedLayout = -1;
        const width = panelWidth(), height = panelHeight();
        const g = w.frameGeometry;
        // unter der rechten oberen Ecke des Fensters (dort sitzt der Maximieren-Knopf)
        let x = g.x + g.width - width - 40;
        let y = g.y + 36;
        x = Math.max(screenArea.x + 8, Math.min(x, screenArea.x + screenArea.width - width - 8));
        y = Math.max(screenArea.y + 8, Math.min(y, screenArea.y + screenArea.height - height - 8));
        popup.x = x;
        popup.y = y;
        popup.width = width;
        popup.height = height;
        opened.restart();
        popup.show();
        popup.requestActivate();
        keys.forceActiveFocus();
        hide(true);
    }

    function close() {
        popup.visible = false;
        leaveCheck.stop();
        hoverMode = false;
        win = null;
    }

    function choose(l, z) {
        const w = win;
        const layout = layouts[l];
        close();
        if (w && !w.deleted && layout && z >= 0) {
            picked(w, layout, z);
        }
    }

    // Die Schaltfläche wurde geklickt oder das Fenster sonst verändert → Menü weg
    Connections {
        target: flyout.hoverMode && flyout.running ? flyout.win : null
        ignoreUnknownSignals: true
        function onFrameGeometryChanged() { flyout.close(); }
        function onMinimizedChanged() { flyout.close(); }
        function onClosed() { flyout.close(); }
    }

    // Ein anderes Fenster wurde aktiviert → schliessen
    Connections {
        target: Workspace
        function onWindowActivated(w) {
            if (flyout.running && !flyout.hoverMode && w && w.normalWindow && w.pid !== -1 && w !== flyout.win) {
                flyout.close();
            }
        }
    }

    QW.Window {
        id: popup
        title: "SuisseTux Snap – " + Texte.t("Andocklayouts")
        visible: false
        color: "transparent"
        // Beim Zeigen auf die Schaltfläche darf das Menü keinen Klick abfangen, sonst wirkt „Maximieren“ erst beim zweiten Mal.
        // KWin gibt nur Qt.Popup allein den ganzen Mausgriff, Qt.ToolTip nicht (InternalWindow::hasPopupGrab)
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | (flyout.hoverMode ? Qt.ToolTip : Qt.Popup)
        onActiveChanged: if (!active && visible && !flyout.hoverMode && opened.running === false) flyout.close()
        Timer { id: opened; interval: 400 }

        Colors { id: colors }

        Item {
            id: keys
            anchors.fill: parent
            focus: true
            Keys.onEscapePressed: flyout.close()
            Keys.onPressed: event => {
                const n = event.key - Qt.Key_1;
                if (n >= 0 && n <= 8) {
                    if (flyout.pickedLayout < 0) {
                        if (n < flyout.layouts.length) {
                            flyout.pickedLayout = n;
                            flyout.hoverLayout = n;
                            flyout.hoverZone = 0;
                        }
                    } else if (n < flyout.layouts[flyout.pickedLayout].zones.length) {
                        flyout.choose(flyout.pickedLayout, n);
                    }
                    event.accepted = true;
                    return;
                }
                if (event.key === Qt.Key_Left || event.key === Qt.Key_Right || event.key === Qt.Key_Up || event.key === Qt.Key_Down) {
                    if (flyout.hoverLayout < 0) {
                        flyout.hoverLayout = 0;
                        flyout.hoverZone = 0;
                    } else if (flyout.pickedLayout >= 0) {
                        const count = flyout.layouts[flyout.hoverLayout].zones.length;
                        const step = (event.key === Qt.Key_Left || event.key === Qt.Key_Up) ? -1 : 1;
                        flyout.hoverZone = (flyout.hoverZone + step + count) % count;
                    } else {
                        const step = event.key === Qt.Key_Left ? -1 : event.key === Qt.Key_Right ? 1
                                   : event.key === Qt.Key_Up ? -flyout.columns : flyout.columns;
                        flyout.hoverLayout = Math.max(0, Math.min(flyout.layouts.length - 1, flyout.hoverLayout + step));
                        flyout.hoverZone = 0;
                    }
                    event.accepted = true;
                } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                    if (flyout.pickedLayout < 0 && flyout.hoverLayout >= 0) {
                        flyout.pickedLayout = flyout.hoverLayout;
                    } else if (flyout.hoverLayout >= 0) {
                        flyout.choose(flyout.hoverLayout, flyout.hoverZone);
                    }
                    event.accepted = true;
                }
            }
        }

        Rectangle {
            id: panel
            anchors.fill: parent
            anchors.margins: 8
            radius: 10
            color: colors.background
            border.width: 1
            border.color: colors.border(color)

            Text {
                x: flyout.gap
                y: 12
                text: flyout.pickedLayout < 0 ? Texte.t("Andocklayouts") : Texte.t("Zone wählen (1–%1)").arg(flyout.layouts[flyout.pickedLayout].zones.length)
                color: colors.text
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }

            Grid {
                x: flyout.gap
                y: 44
                columns: flyout.columns
                spacing: flyout.gap
                Repeater {
                    model: flyout.layouts
                    Item {
                        id: cellItem
                        required property var modelData
                        required property int index
                        width: flyout.cellW
                        height: flyout.cellH
                        LayoutPreview {
                            anchors.fill: parent
                            zones: cellItem.modelData.zones
                            scheme: colors
                            showNumbers: flyout.pickedLayout === cellItem.index
                            activeZone: flyout.hoverLayout === cellItem.index ? flyout.hoverZone : -1
                        }
                        // Treffer je Zone
                        Repeater {
                            model: cellItem.modelData.zones
                            MouseArea {
                                required property var modelData
                                required property int index
                                x: modelData.x * cellItem.width
                                y: modelData.y * cellItem.height
                                width: modelData.w * cellItem.width
                                height: modelData.h * cellItem.height
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: { flyout.hoverLayout = cellItem.index; flyout.hoverZone = index; }
                                onClicked: flyout.choose(cellItem.index, index)
                            }
                        }
                    }
                }
            }
        }
        MultiEffect {
            source: panel
            anchors.fill: panel
            z: -1
            shadowEnabled: true
            shadowBlur: 1
            shadowColor: colors.shadow
            autoPaddingEnabled: true
        }
    }
}
