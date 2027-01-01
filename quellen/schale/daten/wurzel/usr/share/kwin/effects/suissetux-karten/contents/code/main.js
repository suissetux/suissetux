"use strict";
// Flächen der Oberfläche (Leiste, Startmenü, Hinweise …) und die Kalender-Übersicht sind für KWin gewöhnliche Fenster und
// bekämen zusätzlich dessen Zoom beim Öffnen und Schliessen. Die Oberfläche blendet selbst; den Kalender bewegt dieser Effekt,
// denn auf der Grafikkarte kostet das nichts. Muss JavaScript sein: KWin lädt Effekte nur so oder als C++-Modul.
const WEG = 12;
let auf, zu;
function laden() { auf = animationTime(180); zu = animationTime(120); }
function schale(w) { return w.windowClass === "suissetux-schale suissetux-schale"; }
// Das Hauptfenster des Kalenders steht im Fensterwechsler, die Übersicht nicht
function kalender(w) { return w.windowClass.startsWith("suicalendar ") && w.skipSwitcher; }
// Bewegte Fenster zeichnet KWin sonst ohne Glas: Der Hintergrund bliebe scharf und spränge erst am Schluss um
function glas(w, an) { w.setData(Effect.WindowForceBlurRole, an); }

effects.windowAdded.connect(w => {
    if (!schale(w) && !kalender(w)) return;
    effect.grab(w, Effect.WindowAddedGrabRole, true);
    if (kalender(w) && w.visible && !effects.hasActiveFullScreenEffect) {
        glas(w, true); w.karteAuf = animate({ window: w, duration: auf, curve: QEasingCurve.OutCubic,
            animations: [{ type: Effect.Opacity, from: 0 }, { type: Effect.Translation, from: { value1: 0, value2: WEG } }] });
    }
});
effects.windowClosed.connect(w => {
    if (!schale(w) && !kalender(w)) return;
    effect.grab(w, Effect.WindowClosedGrabRole, true);
    if (w.karteAuf) { cancel(w.karteAuf); delete w.karteAuf; }
    if (kalender(w) && w.visible && !effects.hasActiveFullScreenEffect) {
        glas(w, true); animate({ window: w, duration: zu, curve: QEasingCurve.OutCubic,
            animations: [{ type: Effect.Opacity, to: 0 }, { type: Effect.Translation, to: { value1: 0, value2: WEG } }] });
    }
});
effect.animationEnded.connect(w => { if (kalender(w)) { glas(w, null); delete w.karteAuf; } });
effect.configChanged.connect(laden);
laden();
