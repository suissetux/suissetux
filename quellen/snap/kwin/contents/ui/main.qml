// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/*
    SuisseTux Snap – Fenster andocken (KWin-Skript).

    • Fensteroberkante bis auf 1 cm an den oberen Bildschirmrand ziehen → Andockleiste mit den Layouts; Zone wählen → andocken.
    • An den linken/rechten Rand oder in eine Ecke ziehen → Hälfte bzw. Viertel (mit Vorschau);
      auf Wunsch schon kurz vor dem Rand („ohne bis zum Bildschirmrand ziehen“).
    • Danach die Andockhilfe: Vorschaubilder der übrigen Fenster füllen die freien Kacheln.
    • Meta-Taste + Z → Layout-Menü am aktiven Fenster.
    • Angedockt wird in echte Plasma-Kacheln: gemeinsame Trennlinien, beim Wegziehen alte Grösse.
    • Fenster, die zusammen angedockt wurden, meldet das Skript als Andockgruppe an den Dienst.

    Einstellungen und Layouts kommen vom Dienst suissetux-snap (D-Bus org.suissetux.Snap). Läuft er nicht,
    arbeitet das Skript mit Standardwerten und einfachen Layouts weiter.

    SPDX-FileCopyrightText: 2026 SuisseTux
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import org.kde.kwin
import "Texte.js" as Texte
import "Abstand.js" as Abstand

Item {
    id: root

    property var options: ({ enabled: true, assist: true, flyout: true, bar: true, groups: true, nearEdge: true })
    property var layoutCache: ({})          // "BREITExHÖHE" → Layouts vom Dienst
    property var dragWin: null
    property var target: null              // { kind: "layout"|"quick"|"maximize", … }
    property bool applying: false           // eigenes Andocken läuft (kein zweites Auslösen)

    // Einfache Layouts, falls der Dienst nicht erreichbar ist
    readonly property var fallbackLayouts: [
        { id: "haelften", name: "Hälften", tree: { size: 1, split: "h", parts: [{ size: 0.5 }, { size: 0.5 }] },
          zones: [{ x: 0, y: 0, w: 0.5, h: 1 }, { x: 0.5, y: 0, w: 0.5, h: 1 }] },
        { id: "vollbild", name: "Vollbild", tree: { size: 1 }, zones: [{ x: 0, y: 0, w: 1, h: 1 }] }
    ]

    // Reihenfolge der Kacheln in KWins QuickRootTile (in Plasma 6.8 geprüft)
    readonly property var quickSlots: ["Left", "Right", "Top", "Bottom", "TopLeft", "TopRight", "BottomLeft", "BottomRight"]

    // ---------------------------------------------------------------- Dienst

    Component {
        id: callComponent
        DBusCall {
            service: "org.suissetux.Snap"
            path: "/org/suissetux/Snap"
            dbusInterface: "org.suissetux.Snap1"
        }
    }
    Component {
        id: eventCallComponent
        DBusCall {
            service: "org.suissetux.Snap"
            path: "/org/suissetux/Snap/Events"
            dbusInterface: "org.suissetux.SnapEvents1"
        }
    }

    function call(method, args, done, events) {
        const c = (events ? eventCallComponent : callComponent).createObject(root, { method: method, arguments: args });
        c.finished.connect(rv => {
            if (done) {
                done(rv && rv.length > 0 ? rv[0] : undefined);
            }
            c.destroy();
        });
        c.failed.connect(() => {
            if (done) {
                done(undefined);
            }
            c.destroy();
        });
        c.call();
    }

    function loadOptions() {
        call("Config", [], v => {
            if (typeof v !== "string") {
                return;
            }
            try {
                const o = JSON.parse(v);
                const next = Object.assign({}, options);
                for (const k of ["enabled", "assist", "flyout", "bar", "groups", "nearEdge"]) {
                    if (typeof o[k] === "boolean") {
                        next[k] = o[k];
                    }
                }
                options = next;
            } catch (e) {
                console.warn("SuisseTux Snap: Einstellungen unlesbar", e);
            }
        });
    }

    function screenKey(s) {
        return Math.round(s.width) + "x" + Math.round(s.height);
    }

    // Layouts für einen Bildschirm; holt sie beim ersten Mal beim Dienst
    function layoutsFor(screen) {
        const g = screen.geometry;
        const key = screenKey(g);
        if (layoutCache[key]) {
            return layoutCache[key];
        }
        call("Layouts", [key], v => {
            if (typeof v !== "string") {
                return;
            }
            try {
                const list = JSON.parse(v);
                if (Array.isArray(list) && list.length > 0) {
                    const next = Object.assign({}, layoutCache);
                    next[key] = list;
                    layoutCache = next;
                }
            } catch (e) {
                console.warn("SuisseTux Snap: Layouts unlesbar", e);
            }
        });
        return fallbackLayouts;
    }

    // ---------------------------------------------------------------- Kacheln

    function rootTileFor(screen) {
        try {
            return Workspace.rootTile(screen, Workspace.currentDesktop);
        } catch (e) {
            return Workspace.tilingForScreen(screen).rootTile;
        }
    }

    function isQuickTile(t) {
        return t && t.parent && String(t.parent).indexOf("QuickRootTile") >= 0;
    }

    function leaves(t, out) {
        if (t.tiles.length === 0) {
            out.push(t);
        } else {
            for (const c of t.tiles) {
                leaves(c, out);
            }
        }
        return out;
    }

    function signatureOfTile(t) {
        if (t.tiles.length === 0) {
            return "z";
        }
        return (t.layoutDirection === 2 ? "v" : "h") + "(" + t.tiles.map(c => {
            const r = c.relativeGeometry, p = t.relativeGeometry;
            const share = t.layoutDirection === 2 ? r.height / Math.max(0.0001, p.height) : r.width / Math.max(0.0001, p.width);
            return Math.round(share * 100) + ":" + signatureOfTile(c);
        }).join(",") + ")";
    }

    function signatureOfNode(n) {
        if (!n.split || !n.parts || n.parts.length === 0) {
            return "z";
        }
        return n.split + "(" + n.parts.map(p => Math.round(p.size * 100) + ":" + signatureOfNode(p)).join(",") + ")";
    }

    // Layout-Baum in Plasma-Kacheln umsetzen
    function build(tile, node) {
        tile.padding = 0;
        if (!node.split || !node.parts || node.parts.length < 2) {
            return;
        }
        const dir = node.split === "h" ? 1 : 2;
        tile.split(dir);
        while (tile.tiles.length < node.parts.length) {
            tile.tiles[tile.tiles.length - 1].split(dir);
        }
        const kids = tile.tiles.slice();
        const r = tile.relativeGeometry;
        let offset = 0;
        for (let i = 0; i < node.parts.length && i < kids.length; ++i) {
            const s = node.parts[i].size;
            kids[i].relativeGeometry = dir === 1 ? Qt.rect(r.x + offset * r.width, r.y, s * r.width, r.height)
                                                 : Qt.rect(r.x, r.y + offset * r.height, r.width, s * r.height);
            offset += s;
        }
        for (let i = 0; i < node.parts.length && i < kids.length; ++i) {
            build(kids[i], node.parts[i]);
        }
    }

    // Layout auf dem Bildschirm einrichten (falls nicht schon da) und Fenster in eine Zone setzen
    function applyLayout(screen, layout, zone, win) {
        if (!win || win.deleted || !layout) {
            return;
        }
        applying = true;
        const rootTile = rootTileFor(screen);
        if (signatureOfTile(rootTile) !== signatureOfNode(layout.tree)) {
            // Fenster aus dem alten Layout lösen, sonst landen sie beim Umbau in irgendeiner neuen Zone
            for (const old of leaves(rootTile, [])) {
                for (const w of old.windows.slice()) {
                    w.tile = null;
                }
            }
            while (rootTile.tiles.length > 0) {
                rootTile.tiles[rootTile.tiles.length - 1].remove();
            }
            build(rootTile, layout.tree);
        }
        const all = leaves(rootTile, []);
        const t = all[Math.min(zone, all.length - 1)];
        if (win.minimized) {
            win.minimized = false;
        }
        if (typeof win.setMaximize === "function") {
            win.setMaximize(false, false);
        }
        win.tile = t;
        Workspace.activeWindow = win;
        applying = false;
        if (options.assist) {
            const zones = all.map(x => ({ tile: x, win: x === t ? win : occupant(x, win) }));
            if (zones.some(z => !z.win)) {
                assist.start(win, zones, Workspace.clientArea(KWin.FullScreenArea, screen, Workspace.currentDesktop));
            }
        }
    }

    // Fenster, das eine Zone sichtbar belegt. Minimierte oder von anderen verdeckte Fenster zählen nicht:
    // ihre Zone ist für den Benutzer leer und soll angeboten werden. „except“ ist das eben angedockte Fenster.
    function occupant(tile, except) {
        const order = Workspace.stackingOrder;
        const g = tile.absoluteGeometry;
        for (let i = order.length - 1; i >= 0; --i) {
            const w = order[i];
            if (!w || w === except || w.deleted || w.minimized || !w.normalWindow || w.pid === -1
                    || (!w.onAllDesktops && w.desktops.indexOf(Workspace.currentDesktop) < 0)) {
                continue;
            }
            const f = w.frameGeometry;
            if (tile.windows.indexOf(w) >= 0 && f.width * f.height < g.width * g.height * 1.5) {
                return w;
            }
            const ow = Math.min(f.x + f.width, g.x + g.width) - Math.max(f.x, g.x);
            const oh = Math.min(f.y + f.height, g.y + g.height) - Math.max(f.y, g.y);
            if (ow > 0 && oh > 0 && ow * oh > g.width * g.height * 0.5) {
                return null;    // ein anderes Fenster liegt darüber
            }
        }
        return null;
    }

    // Andockhilfe nach KWins Hälften/Vierteln (Ziehen an den Rand oder Meta-Taste + Pfeil)
    function startQuickAssist(win) {
        if (!win || win.deleted || !isQuickTile(win.tile) || assist.running || flyout.running) {
            return;
        }
        const siblings = win.tile.parent.tiles;
        const index = siblings.indexOf(win.tile);
        const order = [[1], [0], [3], [2], [5, 6, 7], [4, 7, 6], [7, 4, 5], [6, 5, 4]][index] || [];
        const taken = siblings.filter(t => t !== win.tile).map(t => ({ tile: t, win: occupant(t, win) })).filter(z => z.win);
        const busy = taken.concat([{ tile: win.tile }]).map(z => z.tile.absoluteGeometry);
        const overlaps = (a, b) => a.x < b.x + b.width - 2 && b.x < a.x + a.width - 2 && a.y < b.y + b.height - 2 && b.y < a.y + a.height - 2;
        const free = [];
        for (const i of order) {
            const t = siblings[i];
            if (t && !busy.some(b => overlaps(b, t.absoluteGeometry)) && !free.some(f => overlaps(f.absoluteGeometry, t.absoluteGeometry))) {
                free.push(t);
            }
        }
        if (free.length > 0) {
            const zones = [{ tile: win.tile, win: win }].concat(taken, free.map(t => ({ tile: t, win: null })));
            assist.start(win, zones, Workspace.clientArea(KWin.FullScreenArea, win.output, Workspace.currentDesktop));
        }
    }

    // ---------------------------------------------------------------- Ziehen

    // 1 cm auf diesem Bildschirm, in logischen Bildpunkten
    function centimetre(screen) {
        const s = Application.screens.find(x => x.name === screen.name);
        return Abstand.zentimeter(s ? s.pixelDensity : 0);
    }

    function eligible(w) {
        return w && !w.deleted && w.normalWindow && w.pid !== -1 && w.moveable && w.resizeable && !w.fullScreen;
    }

    // Ein neues Fenster liegt nie unter der Taskleiste: Thunderbird etwa wünscht sich beim ersten Start die ganze
    // Bildschirmhöhe. Was den Bildschirm genau füllt (randlose Spiele), bleibt unberührt.
    function einpassen(w) {
        if (!eligible(w)) {
            return;
        }
        const a = Workspace.clientArea(KWin.MaximizeArea, w.output, Workspace.currentDesktop);
        const s = Workspace.clientArea(KWin.FullScreenArea, w.output, Workspace.currentDesktop);
        const g = w.frameGeometry;
        if ((g.width <= a.width && g.height <= a.height) || (g.width >= s.width && g.height >= s.height)) {
            return;
        }
        const b = Math.min(g.width, a.width), h = Math.min(g.height, a.height);
        w.frameGeometry = Qt.rect(Math.max(a.x, Math.min(g.x, a.x + a.width - b)), Math.max(a.y, Math.min(g.y, a.y + a.height - h)), b, h);
    }

    function watch(w) {
        if (!w || !w.normalWindow || w.pid === -1) {
            return;
        }
        w.interactiveMoveResizeStarted.connect(() => onMoveStarted(w));
        w.interactiveMoveResizeFinished.connect(() => onMoveFinished(w));
        w.tileChanged.connect(() => onTileChanged(w));
    }

    function onMoveStarted(w) {
        if (!w.move || !eligible(w)) {
            return;
        }
        loadOptions();
        if (!options.enabled) {
            return;
        }
        assist.stop();
        flyout.close();
        dragWin = w;
        target = null;
        layoutsFor(Workspace.activeScreen);
        dragTimer.start();
    }

    function onMoveFinished(w) {
        if (w !== dragWin) {
            return;
        }
        dragTimer.stop();
        dragWin = null;
        overlay.visible = false;
        overlay.near = false;
        overlay.expanded = false;
        overlay.previewRect = null;
        const t = target;
        target = null;
        if (!t || !options.enabled || w.deleted) {
            return;
        }
        if (t.kind === "layout") {
            applyLayout(t.screen, t.layout, t.zone, w);
        } else if (t.kind === "quick") {
            Workspace.activeWindow = w;
            Workspace["slotWindowQuickTile" + t.slot]();
        } else if (t.kind === "maximize") {
            Workspace.activeWindow = w;
            if (typeof w.setMaximize === "function") {
                w.setMaximize(true, true);
            }
        }
    }

    function onTileChanged(w) {
        if (applying || assist.placing || dragWin || !options.enabled || !options.assist) {
            return;
        }
        if (isQuickTile(w.tile)) {
            quickAssistTimer.win = w;
            quickAssistTimer.restart();
        }
    }

    // Kurz warten: bei Meta-Taste + Pfeil folgen oft mehrere Tasten hintereinander
    Timer {
        id: quickAssistTimer
        property var win: null
        interval: 450
        onTriggered: {
            const w = win;
            win = null;
            if (w && !w.deleted && isQuickTile(w.tile)) {
                root.startQuickAssist(w);
            }
        }
    }

    function quickRect(area, slot) {
        const hw = area.width / 2, hh = area.height / 2;
        switch (slot) {
        case "Left": return Qt.rect(area.x, area.y, hw, area.height);
        case "Right": return Qt.rect(area.x + hw, area.y, hw, area.height);
        case "TopLeft": return Qt.rect(area.x, area.y, hw, hh);
        case "TopRight": return Qt.rect(area.x + hw, area.y, hw, hh);
        case "BottomLeft": return Qt.rect(area.x, area.y + hh, hw, hh);
        case "BottomRight": return Qt.rect(area.x + hw, area.y + hh, hw, hh);
        }
        return area;
    }

    Timer {
        id: dragTimer
        interval: 16
        repeat: true
        onTriggered: {
            const w = root.dragWin;
            if (!w || w.deleted || !w.move) {
                return;
            }
            const c = Workspace.cursorPos;
            const screen = Workspace.screenAt(c);
            if (!screen) {
                return;
            }
            const full = screen.geometry;
            const area = Workspace.clientArea(KWin.MaximizeArea, screen, Workspace.currentDesktop);
            const layouts = root.layoutsFor(screen);
            let t = null;

            // 1. Andockleiste am oberen Rand
            overlay.screenRect = full;
            overlay.areaRect = area;
            overlay.barEnabled = root.options.bar;
            if (root.options.bar) {
                overlay.layouts = layouts;
                const dy = c.y - area.y;
                const h = overlay.hit(c.x, c.y);
                const s = Abstand.stand(overlay, w.frameGeometry.y - full.y, root.centimetre(screen), h.inside, dy, overlay.barH);
                overlay.expanded = s.expanded;
                overlay.near = s.near;
                overlay.hoverLayout = overlay.expanded ? h.layout : -1;
                overlay.hoverZone = overlay.expanded ? h.zone : -1;
                if (overlay.expanded && h.zone >= 0) {
                    const L = layouts[h.layout];
                    const z = L.zones[h.zone];
                    t = { kind: "layout", screen: screen, layout: L, zone: h.zone,
                          rect: Qt.rect(area.x + z.x * area.width, area.y + z.y * area.height, z.w * area.width, z.h * area.height) };
                }
            } else {
                overlay.near = false;
                overlay.expanded = false;
            }

            // 2. Ränder und Ecken (nicht, solange die Leiste aufgeklappt ist)
            if (!t && !overlay.expanded) {
                const band = root.options.nearEdge ? 24 : 2;
                const corner = Math.max(band, Math.min(160, full.height * 0.15));
                const left = c.x - full.x < band;
                const right = full.x + full.width - 1 - c.x < band;
                const top = c.y - full.y < corner;
                const bottom = full.y + full.height - 1 - c.y < corner;
                let slot = "";
                if (left) {
                    slot = top ? "TopLeft" : bottom ? "BottomLeft" : "Left";
                } else if (right) {
                    slot = top ? "TopRight" : bottom ? "BottomRight" : "Right";
                }
                if (slot) {
                    t = { kind: "quick", slot: slot, rect: root.quickRect(area, slot) };
                } else if (!root.options.bar && c.y - full.y < 2) {
                    // ohne Andockleiste: oben = maximieren (wie Windows)
                    t = { kind: "maximize", rect: area };
                }
            }

            root.target = t;
            overlay.previewRect = t ? t.rect : null;
            const show = t !== null || overlay.near || overlay.expanded;
            if (show && !overlay.visible) {
                overlay.visible = true;
            } else if (!show && overlay.visible) {
                overlay.visible = false;
            }
        }
    }

    // ---------------------------------------------------------------- Maximieren-Schaltfläche

    // Der Fensterrahmen (quellen/rahmen/kwin) meldet das Überfahren über den Dienst.
    // Das Skript wartet dort dauernd auf das nächste Ereignis (langes Warten, höchstens 20 s).
    property real eventSeq: 0
    property var hoverWin: null
    property rect hoverRect: Qt.rect(0, 0, 0, 0)

    function waitEvents() {
        call("WaitEvent", [String(eventSeq)], v => {
            if (typeof v !== "string") {
                eventRetry.start();     // Dienst nicht erreichbar: später neu versuchen
                return;
            }
            handleEvent(v);
            waitEvents();
        }, true);
    }
    Timer {
        id: eventRetry
        interval: 5000
        onTriggered: root.waitEvents()
    }

    function handleEvent(json) {
        let e;
        try {
            e = JSON.parse(json);
        } catch (err) {
            return;
        }
        if (typeof e.seq === "number") {
            eventSeq = e.seq;
        }
        if (e.type === "preview") {
            preview.request(e);
            return;
        }
        if (e.type !== "maximizeHover") {
            return;
        }
        if (!e.hovered) {
            if (!flyout.running) {
                hoverTimer.stop();
            }
            return;
        }
        const w = windowAt(Workspace.cursorPos);
        if (!w || isCsd(w)) {
            return;
        }
        const g = w.frameGeometry;
        armHover(w, Qt.rect(g.x + e.x, g.y + e.y, e.w, e.h));
    }

    // oberstes normales Fenster unter dem Mauszeiger
    function windowAt(p) {
        const list = Workspace.stackingOrder;
        for (let i = list.length - 1; i >= 0; --i) {
            const w = list[i];
            if (!w || w.deleted || w.minimized || !w.normalWindow || w.pid === -1) {
                continue;
            }
            if (!w.onAllDesktops && w.desktops.indexOf(Workspace.currentDesktop) < 0) {
                continue;
            }
            const g = w.frameGeometry;
            if (p.x >= g.x && p.x < g.x + g.width && p.y >= g.y && p.y < g.y + g.height) {
                return w;
            }
        }
        return null;
    }

    function inRect(p, r, pad) {
        return p.x >= r.x - pad && p.x <= r.x + r.width + pad && p.y >= r.y - pad && p.y <= r.y + r.height + pad;
    }

    function armHover(w, rect) {
        if (!options.enabled || !options.flyout || dragWin || flyout.running || assist.running) {
            return;
        }
        if (hoverWin === w && hoverTimer.running) {
            return;
        }
        hoverWin = w;
        hoverRect = rect;
        hoverTimer.restart();
    }

    // wie Windows: erst nach kurzem Verweilen öffnen
    Timer {
        id: hoverTimer
        interval: 450
        onTriggered: {
            const w = root.hoverWin;
            if (!w || w.deleted || !root.eligible(w) || root.dragWin || flyout.running) {
                return;
            }
            if (!root.inRect(Workspace.cursorPos, root.hoverRect, 1) || root.windowAt(Workspace.cursorPos) !== w) {
                return;
            }
            const screen = w.output;
            flyout.openAt(w, root.layoutsFor(screen), Workspace.clientArea(KWin.MaximizeArea, screen, Workspace.currentDesktop), root.hoverRect);
        }
    }

    // Apps mit eigener Titelleiste (Firefox, Thunderbird, Chromium/Electron, GTK) zeichnen ihre
    // Schaltflächen selbst. Für sie wird die Lage der Maximieren-Schaltfläche aus bekannten Massen
    // bestimmt (rechts oben, zweite von rechts). Werte in logischen Pixeln ab rechter oberer Ecke.
    // Firefox/Thunderbird gemessen (Plasma 6.8, GTK-Knopfreihe „minimize,maximize,close“): Mitte der
    // Maximieren-Schaltfläche 47 px vom rechten, 22 px vom oberen Rand, Abstand der Knöpfe 26 px –
    // gleich für normale und maximierte Fenster. Chromium/Brave/Electron nutzen den Fensterrahmen.
    readonly property var csdProfiles: [
        { match: /firefox|librewolf|floorp|waterfox|zen|thunderbird|betterbird|tor ?browser|mullvad/i, right: 35, top: 9, w: 25, h: 26 },
        { match: /.*/, right: 38, top: 8, w: 28, h: 28 }       // GTK/libadwaita und übrige (Annahme)
    ]

    // eigene Titelleiste: KWin zeichnet keinen Rahmen, Inhalt beginnt oben am Fenster
    function isCsd(w) {
        return w.noBorder || Math.abs(w.clientGeometry.y - w.frameGeometry.y) < 1;
    }

    function csdButtonRect(w) {
        const g = w.frameGeometry;
        const cls = String(w.resourceClass || "") + " " + String(w.resourceName || "") + " " + String(w.desktopFileName || "");
        for (const p of csdProfiles) {
            if (p.match.test(cls)) {
                return Qt.rect(g.x + g.width - p.right - p.w, g.y + p.top, p.w, p.h);
            }
        }
        return null;
    }

    Connections {
        target: Workspace
        function onCursorPosChanged() {
            if (!root.options.enabled || !root.options.flyout || root.dragWin || flyout.running) {
                return;
            }
            const c = Workspace.cursorPos;
            if (hoverTimer.running && !root.inRect(c, root.hoverRect, 1)) {
                hoverTimer.stop();
                root.hoverWin = null;
            }
            const w = root.windowAt(c);
            if (!w || !root.isCsd(w) || !root.eligible(w) || w.fullScreen) {
                return;
            }
            // nur die oberste Zeile prüfen (schnell)
            const g = w.frameGeometry;
            if (c.y - g.y > 48 || g.x + g.width - c.x > 160) {
                return;
            }
            const r = root.csdButtonRect(w);
            if (r && root.inRect(c, r, 0)) {
                root.armHover(w, r);
            }
        }
    }

    // ---------------------------------------------------------------- Andockgruppen

    function rememberGroup(windows) {
        if (!options.groups) {
            return;
        }
        const ids = windows.filter(w => w && !w.deleted).map(w => String(w.internalId));
        if (ids.length >= 2) {
            call("SetGroup", [ids.join(",")], null);
        }
    }

    // ---------------------------------------------------------------- Bausteine

    Overlay {
        id: overlay
    }

    SnapAssist {
        id: assist
        onFinished: windows => root.rememberGroup(windows)
    }

    Flyout {
        id: flyout
        onPicked: (win, layout, zone) => {
            root.applyLayout(win.output, layout, zone, win);
        }
    }

    // Vorschau über der Taskleiste
    Preview {
        id: preview
    }

    ShortcutHandler {
        name: "SuisseTux Snap: Andocklayouts anzeigen"
        text: "SuisseTux Snap: " + Texte.t("Andocklayouts anzeigen")
        sequence: "Meta+Z"
        onActivated: {
            root.loadOptions();
            const w = Workspace.activeWindow;
            if (!root.options.enabled || !root.eligible(w)) {
                return;
            }
            assist.stop();
            const screen = w.output;
            flyout.open(w, root.layoutsFor(screen), Workspace.clientArea(KWin.MaximizeArea, screen, Workspace.currentDesktop));
        }
    }

    Connections {
        target: Workspace
        function onWindowAdded(w) {
            root.watch(w);
            root.einpassen(w);
        }
        function onWindowRemoved(w) {
            if (w && w.normalWindow) {
                root.call("ForgetWindow", [String(w.internalId)], null);
            }
        }
    }

    Component.onCompleted: {
        for (const w of Workspace.stackingOrder) {
            watch(w);
        }
        loadOptions();
        for (const s of Workspace.screens) {
            layoutsFor(s);
        }
        waitEvents();
    }
}
