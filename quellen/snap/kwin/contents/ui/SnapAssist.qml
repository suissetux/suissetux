// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/*
    SuisseTux Snap – Andockhilfe (Snap Assist), mit freier Zonenwahl:
    • Nach dem Andocken erscheinen alle Zonen des Layouts gleichzeitig. Die gewählte Zone (blauer Rahmen)
      zeigt Vorschaubilder der übrigen Fenster; ein Klick auf eine andere Zone wählt diese.
    • Fenster anklicken → kommt in die gewählte Zone. Oder das Vorschaubild in eine beliebige Zone ziehen;
      in einer belegten Zone ersetzt es das bisherige Fenster.
    • ✕ an der Vorschau schliesst das Fenster (wie sein eigener Schliessen-Knopf, ungespeicherte Arbeit wird erfragt).
    • Läuft weiter, bis keine Zone oder kein Fenster mehr übrig ist. Ende: Esc oder „Fertig“.
    Tastatur: Pfeile wählen, Eingabe setzt ein, Tab wechselt die Zone.

    SPDX-FileCopyrightText: 2026 SuisseTux
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import QtQuick.Window as QW
import org.kde.kirigami as Kirigami
import org.kde.kwin
import "Texte.js" as Texte

Item {
    id: assist

    property var zones: []          // [{ tile, win }], win = null: frei
    property int active: -1         // Zone, in der die Vorschaubilder stehen
    property var candidates: []
    property rect area: Qt.rect(0, 0, 0, 0)
    property int keyIndex: 0        // mit Maus oder Pfeiltasten gewählte Vorschau
    property bool placing: false
    property var lastPlaced: null
    property var closing: null      // Fenster, das gerade geschlossen wird

    // Ziehen eines Vorschaubilds
    property var dragged: null
    property point dragPos: Qt.point(0, 0)
    readonly property int dropZone: dragged ? zoneAt(dragPos.x, dragPos.y) : -1

    readonly property bool running: overlay.visible

    // Fertig: alle gemeinsam angedockten Fenster (für Andockgruppen)
    signal finished(var windows)

    // list: alle Zonen des Layouts mit dem Fenster, das schon darin sitzt
    function start(win, list, screenArea) {
        if (!win || list.length === 0) {
            return;
        }
        lastPlaced = win;
        closing = null;
        dragged = null;
        zones = list;
        active = -1;
        area = screenArea;
        refresh();
    }

    function placedWindows() {
        return zones.map(z => z.win).filter(w => w && !w.deleted);
    }

    function stop() {
        if (!running && zones.length === 0) {
            return;
        }
        const placed = placedWindows();
        closeTimer.stop();
        overlay.visible = false;
        dragged = null;
        closing = null;
        candidates = [];
        zones = [];
        active = -1;
        if (placed.length >= 2) {
            finished(placed);
        }
    }

    // Vom Benutzer beendet: zuletzt angedocktes Fenster behält den Fokus
    function finish() {
        const w = lastPlaced;
        stop();
        if (w && !w.deleted) {
            Workspace.activeWindow = w;
        }
    }

    function onCurrentDesktop(w) {
        return w.onAllDesktops || !w.desktops || w.desktops.length === 0 || w.desktops.indexOf(Workspace.currentDesktop) >= 0;
    }

    // KWin-Fenster unserer eigenen Anzeige (interne Fenster haben keine Prozess-ID)
    function ownWindow() {
        for (const w of Workspace.stackingOrder) {
            if (w.pid === -1 && w.caption === overlay.title) {
                return w;
            }
        }
        return null;
    }

    function eligible(w, placed) {
        return w && !w.deleted && w.normalWindow && w.pid !== -1 && !w.skipTaskbar && !w.skipSwitcher
            && placed.indexOf(w) === -1 && onCurrentDesktop(w);
    }

    function isFree(i) {
        return i >= 0 && i < zones.length && !zones[i].win;
    }

    function nextFree(from) {
        for (let k = 1; k <= zones.length; ++k) {
            const i = (from + k + zones.length) % zones.length;
            if (isFree(i)) {
                return i;
            }
        }
        return -1;
    }

    // Zonenfläche in Koordinaten der Anzeige
    function zoneRect(i) {
        const z = i >= 0 && i < zones.length ? zones[i] : null;
        if (!z || !z.tile) {
            return Qt.rect(0, 0, 0, 0);
        }
        const g = z.tile.absoluteGeometry;
        return Qt.rect(g.x - area.x, g.y - area.y, g.width, g.height);
    }

    function zoneAt(x, y) {
        for (let i = 0; i < zones.length; ++i) {
            const r = zoneRect(i);
            if (x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height) {
                return i;
            }
        }
        return -1;
    }

    function refresh() {
        // geschlossene Fenster geben ihre Zone frei
        if (zones.some(z => z.win && z.win.deleted)) {
            zones = zones.map(z => z.win && z.win.deleted ? { tile: z.tile, win: null } : z);
        }
        if (!isFree(active)) {
            active = nextFree(active);
        }
        const placed = placedWindows();
        const list = [];
        const order = Workspace.stackingOrder;
        for (let i = order.length - 1; i >= 0; --i) {
            if (eligible(order[i], placed)) {
                list.push(order[i]);
            }
        }
        candidates = list;
        keyIndex = Math.max(0, Math.min(keyIndex, list.length - 1));
        if (active < 0 || list.length === 0) {
            finish();
            return;
        }
        overlay.x = area.x;
        overlay.y = area.y;
        overlay.width = area.width;
        overlay.height = area.height;
        overlay.show();     // in KWin bleibt „visible = true“ wirkungslos
        overlay.requestActivate();
        keyCatcher.forceActiveFocus();
        // Tastatur (Pfeile, Eingabe, Esc) an die Andockhilfe; nicht in Taskleiste/Alt+Tab
        const own = ownWindow();
        if (own) {
            own.skipTaskbar = true;
            own.skipSwitcher = true;
            own.skipPager = true;
            placing = true;
            Workspace.activeWindow = own;
            placing = false;
        }
    }

    // Fenster w in Zone i setzen; ein bisheriges Fenster dort wird wieder zur Auswahl angeboten
    function place(w, i) {
        if (i < 0 || i >= zones.length || !w || w.deleted) {
            refresh();
            return;
        }
        const t = zones[i].tile;
        const old = zones[i].win;
        placing = true;
        if (old && !old.deleted && old !== w) {
            old.tile = null;
        }
        if (w.minimized) {
            w.minimized = false;
        }
        if (typeof w.setMaximize === "function") {
            w.setMaximize(false, false);
        }
        w.tile = t;
        zones = zones.map((z, k) => k === i ? { tile: t, win: w } : z);
        lastPlaced = w;
        Workspace.activeWindow = w;
        placing = false;
        keyIndex = 0;
        refresh();
    }

    function closeWindow(w) {
        if (!w || w.deleted || !w.closeable) {
            return;
        }
        closing = w;
        closeTimer.restart();
        w.closeWindow();
    }

    // Schliesst das Fenster nicht (z. B. „Änderungen speichern?“), gibt die Andockhilfe den Blick darauf frei
    function showClosing() {
        const w = closing;
        stop();
        if (w && !w.deleted) {
            Workspace.activeWindow = w;
        }
    }
    Timer {
        id: closeTimer
        interval: 1500
        onTriggered: if (assist.closing) assist.showClosing()
    }

    Connections {
        target: Workspace
        // Ein anderes Fenster wurde aktiviert (Taskleiste, Alt+Tab) -> Andockhilfe beenden
        function onWindowActivated(w) {
            if (assist.running && !assist.placing && !assist.closing && w && w.normalWindow && w.pid !== -1
                    && assist.placedWindows().indexOf(w) === -1) {
                assist.stop();
            }
        }
        function onWindowAdded(w) {
            if (assist.running && assist.closing && w && w.pid !== -1
                    && (w.transientFor === assist.closing || w.pid === assist.closing.pid)) {
                assist.showClosing();
            }
        }
        function onWindowRemoved(w) {
            if (!assist.running) {
                return;
            }
            if (w === assist.closing) {
                assist.closing = null;
                closeTimer.stop();
            }
            if (assist.dragged === w) {
                assist.dragged = null;
            }
            if (assist.candidates.indexOf(w) >= 0 || assist.zones.some(z => z.win === w)) {
                assist.zones = assist.zones.map(z => z.win === w ? { tile: z.tile, win: null } : z);
                Qt.callLater(assist.refreshIfRunning);
            }
        }
    }
    function refreshIfRunning() {
        if (running) {
            refresh();
        }
    }

    QW.Window {
        id: overlay
        title: "SuisseTux Snap – " + Texte.t("Andockhilfe")
        visible: false
        color: "transparent"
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Popup   // Popup: KWin gibt ihm die Tastatur

        Kirigami.Theme.colorSet: Kirigami.Theme.Window
        Kirigami.Theme.inherit: false
        readonly property bool dark: Kirigami.ColorUtils.brightnessForColor(Kirigami.Theme.backgroundColor) === Kirigami.ColorUtils.Dark
        readonly property color accent: Kirigami.Theme.highlightColor
        readonly property color textColor: dark ? "#ffffff" : "#1a1a1a"
        readonly property color panel: dark ? Qt.rgba(0.13, 0.13, 0.13, 1) : Qt.rgba(0.95, 0.95, 0.95, 1)

        function tint(a) {      // leichte Aufhellung bzw. Abdunklung
            return dark ? Qt.rgba(1, 1, 1, a) : Qt.rgba(0, 0, 0, a);
        }

        Item {
            id: keyCatcher
            anchors.fill: parent
            focus: true
            function move(d) {
                assist.keyIndex = Math.max(0, Math.min(assist.candidates.length - 1, assist.keyIndex + d));
                grid.positionViewAtIndex(assist.keyIndex, GridView.Contain);
            }
            Keys.onEscapePressed: assist.dragged ? assist.dragged = null : assist.finish()
            Keys.onRightPressed: move(1)
            Keys.onLeftPressed: move(-1)
            Keys.onDownPressed: move(picker.columns)
            Keys.onUpPressed: move(-picker.columns)
            Keys.onTabPressed: assist.active = assist.nextFree(assist.active)
            Keys.onReturnPressed: assist.place(assist.candidates[assist.keyIndex], assist.active)
            Keys.onEnterPressed: assist.place(assist.candidates[assist.keyIndex], assist.active)
        }

        // ---------- alle Zonen des Layouts ----------
        Repeater {
            model: assist.zones.length

            Rectangle {
                id: zone
                required property int index
                readonly property var entry: assist.zones[index] || null
                readonly property var win: entry ? entry.win : null
                readonly property rect r: assist.zoneRect(index)
                readonly property bool isActive: assist.active === index && !win
                readonly property bool isDrop: assist.dropZone === index

                x: r.x + 8
                y: r.y + 8
                width: r.width - 16
                height: r.height - 16
                radius: 12
                // belegt: durchsichtig, das echte Fenster bleibt sichtbar
                color: isDrop ? Qt.tint(win ? Qt.alpha(overlay.panel, 0.55) : Qt.alpha(overlay.panel, 0.9), Qt.alpha(overlay.accent, 0.35))
                     : win ? "transparent"
                     : Qt.alpha(overlay.panel, isActive ? 0.97 : 0.93)
                border.width: isActive || isDrop ? 2 : 1
                border.color: isActive || isDrop ? overlay.accent
                            : zoneMouse.containsMouse && !win ? Qt.alpha(overlay.accent, 0.6) : overlay.tint(0.14)
                Behavior on color { ColorAnimation { duration: 120 } }
                Behavior on border.color { ColorAnimation { duration: 120 } }

                MouseArea {
                    id: zoneMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: zone.win || zone.isActive ? Qt.ArrowCursor : Qt.PointingHandCursor
                    onClicked: if (!zone.win) assist.active = zone.index
                }

                // freie, nicht gewählte Zone
                Column {
                    visible: !zone.win && !zone.isActive
                    anchors.centerIn: parent
                    width: parent.width - 32
                    spacing: 8
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 44
                        height: 44
                        radius: 22
                        color: zoneMouse.containsMouse || zone.isDrop ? overlay.accent : overlay.tint(0.1)
                        Behavior on color { ColorAnimation { duration: 120 } }
                        Kirigami.Icon {
                            anchors.centerIn: parent
                            width: 22
                            height: 22
                            source: "list-add-symbolic"
                            isMask: true
                            color: zoneMouse.containsMouse || zone.isDrop ? "white" : overlay.textColor
                        }
                    }
                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        text: zone.isDrop ? Texte.t("Hier ablegen") : Texte.t("Diese Zone füllen")
                        color: overlay.textColor
                        font.pixelSize: 14
                    }
                }

                // belegte Zone: beim Ziehen zeigen, dass ersetzt wird
                Rectangle {
                    visible: zone.win !== null && zone.isDrop
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 24, replaceText.implicitWidth + 32)
                    height: 40
                    radius: 20
                    color: overlay.accent
                    Text {
                        id: replaceText
                        anchors.centerIn: parent
                        text: Texte.t("Fenster ersetzen")
                        color: "white"
                        font.pixelSize: 14
                    }
                }
            }
        }

        // ---------- Vorschaubilder in der gewählten Zone ----------
        Item {
            id: picker
            readonly property rect r: assist.zoneRect(assist.active)
            visible: assist.active >= 0
            x: r.x + 8
            y: r.y + 8
            width: Math.max(0, r.width - 16)
            height: Math.max(0, r.height - 16)

            readonly property int pad: 16
            readonly property int count: assist.candidates.length
            readonly property real innerW: Math.max(1, width - 2 * pad)
            readonly property real innerH: Math.max(1, height - 2 * pad)
            // Spaltenzahl mit den grössten Kacheln; bei sehr vielen Fenstern wird gerollt
            readonly property int columns: {
                let best = 1, bestW = 0;
                for (let c = 1; c <= Math.max(1, count); ++c) {
                    const rows = Math.ceil(count / c);
                    const w = Math.min(380, innerW / c, (innerH / rows - 40) * 1.6);
                    if (w > bestW + 0.5) {
                        bestW = w;
                        best = c;
                    }
                }
                return bestW >= 170 ? best : Math.max(1, Math.min(count, Math.floor(innerW / 190)));
            }
            readonly property int rows: Math.max(1, Math.ceil(count / columns))
            readonly property real cellW: Math.min(380, innerW / columns)
            readonly property real cellH: Math.max(Math.min(130, innerH), Math.min(cellW / 1.6 + 40, innerH / rows))

            GridView {
                id: grid
                anchors.centerIn: parent
                width: Math.min(picker.innerW, picker.columns * picker.cellW) + 0.5
                height: Math.min(picker.innerH, picker.rows * picker.cellH) + 0.5
                cellWidth: picker.cellW
                cellHeight: picker.cellH
                clip: contentHeight > height + 1
                interactive: contentHeight > height + 1 && !assist.dragged
                boundsBehavior: Flickable.StopAtBounds
                model: assist.candidates
                currentIndex: -1

                delegate: Item {
                    id: tile
                    required property var modelData
                    required property int index
                    readonly property bool active: assist.keyIndex === index
                    readonly property bool valid: modelData && !modelData.deleted
                    width: grid.cellWidth
                    height: grid.cellHeight
                    opacity: assist.dragged === modelData ? 0.35 : assist.closing === modelData ? 0.5 : 1

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 5
                        radius: 8
                        color: overlay.tint(tile.active ? 0.1 : 0.04)
                        border.width: tile.active ? 2 : 1
                        border.color: tile.active ? overlay.accent : overlay.tint(0.08)
                        Behavior on color { ColorAnimation { duration: 90 } }

                        MouseArea {
                            id: hover
                            property point from: Qt.point(0, 0)
                            property bool moved: false
                            anchors.fill: parent
                            hoverEnabled: true
                            preventStealing: true
                            cursorShape: assist.dragged ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                            onEntered: if (!assist.dragged) assist.keyIndex = tile.index
                            onPressed: mouse => { from = Qt.point(mouse.x, mouse.y); moved = false; }
                            onPositionChanged: mouse => {
                                if (!pressed || !tile.valid) {
                                    return;
                                }
                                if (!moved && Math.hypot(mouse.x - from.x, mouse.y - from.y) > 12) {
                                    moved = true;
                                    assist.dragPos = mapToItem(keyCatcher, mouse.x, mouse.y);
                                    assist.dragged = tile.modelData;
                                }
                                if (assist.dragged) {
                                    assist.dragPos = mapToItem(keyCatcher, mouse.x, mouse.y);
                                }
                            }
                            onCanceled: assist.dragged = null
                            onReleased: mouse => {
                                if (!moved) {
                                    return;
                                }
                                // Esc während des Ziehens hat „dragged“ schon geleert: nichts tun
                                const w = assist.dragged, z = assist.dropZone;
                                assist.dragged = null;
                                if (w && z >= 0) {
                                    assist.place(w, z);
                                }
                            }
                            onClicked: if (!moved) assist.place(tile.modelData, assist.active)
                        }

                        Kirigami.Icon {
                            id: icon
                            x: 10
                            y: 8
                            width: 18
                            height: 18
                            source: tile.valid ? tile.modelData.icon : ""
                        }
                        Text {
                            anchors.left: icon.right
                            anchors.leftMargin: 8
                            anchors.right: closeButton.visible ? closeButton.left : parent.right
                            anchors.rightMargin: 6
                            anchors.verticalCenter: icon.verticalCenter
                            text: tile.valid ? tile.modelData.caption : ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: overlay.textColor
                            font.pixelSize: 13
                        }

                        // Fenster schliessen: immer sichtbar, rot unter der Maus
                        Rectangle {
                            id: closeButton
                            visible: tile.valid && tile.modelData.closeable
                            anchors.right: parent.right
                            anchors.rightMargin: 4
                            anchors.verticalCenter: icon.verticalCenter
                            width: 28
                            height: 26
                            radius: 5
                            color: closeMouse.containsMouse ? "#c42b1c" : "transparent"
                            Kirigami.Icon {
                                anchors.centerIn: parent
                                width: 16
                                height: 16
                                source: "window-close-symbolic"
                                isMask: true
                                color: closeMouse.containsMouse ? "white" : overlay.textColor
                            }
                            MouseArea {
                                id: closeMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: assist.closeWindow(tile.modelData)
                            }
                            Accessible.role: Accessible.Button
                            Accessible.name: Texte.t("Fenster schliessen")
                        }

                        WindowThumbnail {
                            anchors.fill: parent
                            anchors.margins: 10
                            anchors.topMargin: 36
                            wId: tile.valid ? tile.modelData.internalId : ""
                        }
                    }
                }
            }
        }

        // ---------- Hinweis und „Fertig“ ----------
        Rectangle {
            id: bar
            visible: !assist.dragged
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 20
            width: barRow.implicitWidth + 24
            height: 44
            radius: 10
            color: overlay.panel
            border.width: 1
            border.color: overlay.tint(0.15)
            MouseArea { anchors.fill: parent }
            Row {
                id: barRow
                anchors.centerIn: parent
                spacing: 14
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: Texte.t("Fenster anklicken oder in eine Zone ziehen")
                    color: overlay.textColor
                    font.pixelSize: 13
                }
                Rectangle {
                    width: doneText.implicitWidth + 28
                    height: 30
                    radius: 5
                    color: doneMouse.containsMouse ? overlay.tint(0.18) : overlay.tint(0.1)
                    border.width: 1
                    border.color: overlay.tint(0.1)
                    Text {
                        id: doneText
                        anchors.centerIn: parent
                        text: Texte.t("Fertig")
                        color: overlay.textColor
                        font.pixelSize: 13
                    }
                    MouseArea {
                        id: doneMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: assist.finish()
                    }
                }
            }
        }

        // ---------- gezogenes Vorschaubild ----------
        Rectangle {
            visible: assist.dragged !== null
            width: 260
            height: 170
            x: assist.dragPos.x - width / 2
            y: assist.dragPos.y + 14
            radius: 8
            opacity: 0.92
            color: overlay.panel
            border.width: 2
            border.color: overlay.accent
            // erst beim Ziehen erzeugen: ein Vorschaubild ohne Fenster bleibt sonst leer
            Loader {
                anchors.fill: parent
                anchors.margins: 8
                active: assist.dragged !== null
                sourceComponent: WindowThumbnail {
                    wId: assist.dragged ? assist.dragged.internalId : ""
                }
            }
        }
    }
}
