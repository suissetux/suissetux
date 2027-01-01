// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// SuisseTux: Die HDR-Werte „Nur Spiele“ (kwinrc, Gruppe Windows_HDR) gelten für jedes Windows-Spiel und sofort.  SPDX-License-Identifier: GPL-3.0-or-later
//
// KWin (geprüft 6.6.7 bis 6.8.4) rechnet Windows-Programme mit diesen Werten um, aber nur, wenn das Programm seine Farbangabe wechselt, nachdem sein
// Fenster schon da ist. Ist HDR vom ersten Bild an eingeschaltet, gälten die Werte nie, und Änderungen im laufenden Spiel übersieht KWin ganz
// (surfaceitem_wayland.cpp: Der Aufbau übernimmt die Angabe ungerechnet, dazu „TODO also react to config changes“).
// Hier wird KWin nur gebeten, dieselbe Rechnung nochmals zu machen. Für alle anderen Programme passiert nichts.
#pragma once
#include <wayland/subcompositor.h>
#include <wayland/surface.h>
#include <window.h>
#include <workspace.h>
#include <QPointer>
namespace spiele {
using namespace KWin;
/// Eine Fläche und alles, was darin liegt: Spiele zeichnen oft in eine Teilfläche ihres Fensters
template<typename F> static void alle(SurfaceInterface *s, const F &f, int tiefe = 0) {
    if (!s || tiefe > 8) return;
    f(s); for (const auto &liste : {s->below(), s->above()}) for (SubSurfaceInterface *u : liste) if (u) alle(u->surface(), f, tiefe + 1);
}
static void rechnen(SurfaceInterface *s) { alle(s, [](SurfaceInterface *x) { if (x->colorDescriptionType() == ColorDescriptionType::Windows) Q_EMIT x->colorDescriptionChanged(); }); }
static void folgen(SurfaceInterface *s) {
    static constexpr char DA[] = "suissetuxSpiele";
    alle(s, [](SurfaceInterface *x) {
        if (x->property(DA).toBool()) return;
        x->setProperty(DA, true);
        // Verzögert: Erst legt KWin die neue Teilfläche an, dann wird gerechnet
        const auto spaeter = [x] { QMetaObject::invokeMethod(x, [x] { folgen(x); rechnen(x); }, Qt::QueuedConnection); };
        QObject::connect(x, &SurfaceInterface::childSubSurfacesChanged, x, spaeter); QObject::connect(x, &SurfaceInterface::mapped, x, spaeter);
    });
}
static void fenster(Window *w) {
    if (!w || w->isInternal()) return;
    const auto neu = [w] { if (!w->isDeleted()) { folgen(w->surface()); rechnen(w->surface()); } };
    QObject::connect(w, &Window::surfaceChanged, w, neu); neu();
}
/// `k` lebt so lange wie KWin
static void beginnen(QObject *k) {
    auto *a = Workspace::self(); QObject::connect(a, &Workspace::windowAdded, k, [](Window *w) { fenster(w); }); for (Window *w : a->windows()) fenster(w);
    // Neue Werte aus den Einstellungen: KWin hat die Datei eben neu gelesen
    QObject::connect(a, &Workspace::configChanged, k, [a] { for (Window *w : a->windows()) if (!w->isDeleted()) rechnen(w->surface()); });
}
}
