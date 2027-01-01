// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// SuisseTux: runde Ecken für jede App, auch wenn sie ihre Titelleiste selbst zeichnet (Browser, GTK, Electron, Steam …).
//
// KWin rundet nur Fenster mit Rahmen. Fenster ohne Rahmen bekommen hier unseren, aber ohne Titelleiste: Es bleiben Rundung, Randlinie, Schatten
// und der Rand zum Greifen (rahmen.cpp, „ohne“). Entschieden wird je Fenster nach dem, was es selbst angibt; eine Liste von Namen gibt es nicht.
// Unberührt bleiben: Vollbild, randlose Spiele über den ganzen Bildschirm, durchsichtige und besonders geformte Fenster, Menüs, Hinweise und
// Fenster, denen der Benutzer den Rahmen selbst genommen hat.
//
// Eigene Datei, weil sie im Gegensatz zum Rahmen Teile von KWin benutzt. Der Rahmen lädt sie nur bei der passenden KWin-Reihe und nur, wenn
// alles Nötige da ist. Sonst sehen diese Apps aus wie überall, mehr passiert nicht.  SPDX-License-Identifier: GPL-3.0-or-later
#include <core/output.h>
#include <wayland/server_decoration.h>
#include <wayland/surface.h>
#include <wayland/xdgdecoration_v1.h>
#include <wayland/xdgshell.h>
#include <workspace.h>
#include <x11eventfilter.h>
#include <x11window.h>
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QLoggingCategory>
#include <QPointer>
#include <QTimer>
#include <array>
#include <memory>
#include <tuple>
#include <csignal>
#include <dlfcn.h>
#include <wayland-server-core.h>
#include <xcb/xcb.h>
#include <xcb/xcbext.h>
#include "spiele.h"
using namespace KWin;
#ifndef SUI_KWIN
#define SUI_KWIN 606 // KWin von Debian; quellen/kwin/bauen.sh übersetzt dieselbe Datei für die neuere Fassung unter /opt
#endif
Q_LOGGING_CATEGORY(ECKEN, "org.suissetux.ecken", QtInfoMsg)
static constexpr char OHNE[] = "suissetuxOhneLeiste";
/// So, wie es das Fenster selbst will
#if SUI_KWIN >= 608
static constexpr auto WILLE = KWin::DecorationPolicy::ClientPreference;
#else
static constexpr auto WILLE = KWin::DecorationPolicy::PreferredByClient;
#endif

static xcb_connection_t *x11() { return static_cast<xcb_connection_t *>(qApp->property("x11Connection").value<void *>()); }
/// Bereiche, die ein X11-Fenster mit Durchsichtigkeit als deckend angibt: _NET_WM_OPAQUE_REGION, in Bildpunkten von X11
static Region x11Deckend(xcb_window_t w) {
    auto *c = x11(); Region b; if (!c) return b; const double s = kwinApp()->xwaylandScale();
    static xcb_atom_t a = 0; if (!a) { if (auto *r = xcb_intern_atom_reply(c, xcb_intern_atom(c, 0, 21, "_NET_WM_OPAQUE_REGION"), nullptr)) { a = r->atom; free(r); } }
    if (auto *r = xcb_get_property_reply(c, xcb_get_property(c, 0, w, a, XCB_ATOM_CARDINAL, 0, 400), nullptr)) {
        const auto *v = static_cast<quint32 *>(xcb_get_property_value(r)); const int n = r->format == 32 ? xcb_get_property_value_length(r) / 16 : 0;
        for (int i = 0; i < n; ++i) b = b.united(Rect(QPoint(std::floor(v[4 * i] / s), std::floor(v[4 * i + 1] / s)), QSize(std::ceil(v[4 * i + 2] / s), std::ceil(v[4 * i + 3] / s))));
        free(r);
    } return b;
}
static xcb_atom_t motifAtom() {
    static xcb_atom_t a = 0; if (auto *c = x11(); !a && c) if (auto *r = xcb_intern_atom_reply(c, xcb_intern_atom(c, 0, 15, "_MOTIF_WM_HINTS"), nullptr)) { a = r->atom; free(r); }
    return a;
}
/// Farbtiefe (24 heisst ohne Durchsichtigkeit) und Grösse in Bildpunkten von X11
static std::tuple<int, int, int> x11Mass(xcb_window_t w) { auto *c = x11(); std::tuple<int, int, int> t{0, 0, 0}; if (c) if (auto *r = xcb_get_geometry_reply(c, xcb_get_geometry(c, w), nullptr)) { t = {r->depth, r->width, r->height}; free(r); } return t; }

class Ecken : public QObject, public X11EventFilter {
    Q_OBJECT
public:
    /// Ein X11-Fenster hat seinen Wunsch nach einer Titelleiste geändert. Erst KWin, dann wir
    bool event(xcb_generic_event_t *e) override {
        auto *p = reinterpret_cast<xcb_property_notify_event_t *>(e); if (p->atom != motifAtom()) return false;
        QMetaObject::invokeMethod(this, [this, id = p->window] { for (Window *w : Workspace::self()->windows()) if (auto *x = qobject_cast<X11Window *>(w); x && x->window() == id && ist(x)) freigeben(x); }, Qt::QueuedConnection);
        return false;
    }
    using QObject::event;
    Ecken() : X11EventFilter(QList<int>{XCB_PROPERTY_NOTIFY}) {
        connect(Workspace::self(), &Workspace::windowAdded, this, &Ecken::neu);
        for (Window *w : Workspace::self()->windows()) neu(w);
    }
private:
    static bool echt(Window *w) { return w && !w->isDeleted() && w->isClient() && !w->isInternal() && (w->isNormalWindow() || w->isDialog()); }
    /// Randlos über einen ganzen Bildschirm: Spiel, Film oder Vorführung
    static bool ganz(Window *w) { return w->isFullScreen() || w->isRequestedFullScreen() || (w->output() && w->frameGeometry().contains(w->output()->geometryF()) && w->requestedMaximizeMode() != MaximizeFull); }
    /// Manche X11-Programme (Steam) melden sich als durchsichtig und sagen nicht, wo. Dann entscheiden vier Bildpunkte am Rand, je in der Mitte einer Seite.
    /// Gefragt wird im Hintergrund, KWin wartet nie auf die Antwort. Zu Beginn ist das Fenster oft noch leer, darum mehrere Versuche.
    void nachsehen(X11Window *x, int versuch) {
        static constexpr int PAUSE[] = {200, 600, 1500, 4000, 10000}; if (versuch >= int(std::size(PAUSE))) return;
        QTimer::singleShot(PAUSE[versuch], x, [this, x, versuch] {
            auto *c = x11(); if (!c || !echt(x) || x->isDecorated()) return; const auto [tiefe, b, h] = x11Mass(x->window()); if (tiefe != 32 || b < 8 || h < 8) return;
            const int px[] = {b / 2, b / 2, 3, b - 4}, py[] = {3, h - 4, h / 2, h / 2}; auto k = std::make_shared<std::array<unsigned, 4>>();
            for (int i = 0; i < 4; ++i) (*k)[i] = xcb_get_image(c, XCB_IMAGE_FORMAT_Z_PIXMAP, x->window(), px[i], py[i], 1, 1, ~0u).sequence;
            xcb_flush(c); abholen(x, versuch, k, 0, 0);
        });
    }
    void abholen(X11Window *x, int versuch, std::shared_ptr<std::array<unsigned, 4>> k, int i, int runde) {
        // An KWin gehängt, nicht ans Fenster: Die Antworten müssen auch abgeholt werden, wenn es inzwischen zu ist
        QTimer::singleShot(25, this, [this, x = QPointer<X11Window>(x), versuch, k, i, runde]() mutable {
            auto *c = x11(); if (!c) return; bool gut = true;
            for (; i < 4; ++i) {
                void *a = nullptr; xcb_generic_error_t *f = nullptr; if (!xcb_poll_for_reply(c, (*k)[i], &a, &f)) { if (runde < 80) abholen(x, versuch, k, i, runde + 1); else for (; i < 4; ++i) xcb_discard_reply(c, (*k)[i]); return; }
                auto *r = static_cast<xcb_get_image_reply_t *>(a); gut = gut && r && xcb_get_image_data_length(r) >= 4 && xcb_get_image_data(r)[3] == 0xff; free(a); free(f);
                if (!gut) { for (++i; i < 4; ++i) xcb_discard_reply(c, (*k)[i]); if (x) nachsehen(x, versuch + 1); return; }
            }
            if (x) { x->setProperty("suissetuxDeckend", true); pruefen(x); }
        });
    }
    /// Nur Fenster mit deckender Fläche. Rund um ein durchsichtiges oder besonders geformtes Fenster sähe man sonst Rand und Schatten in der Luft
    bool deckend(Window *w) {
        // X11-Programme mit eigenem Schatten (GTK) runden selbst. Mit Rahmen zählte KWin ihren Schatten zum Fenster
        if (qobject_cast<X11Window *>(w) && w->frameGeometry() != w->bufferGeometry()) return false;
        Region r; if (auto *x = qobject_cast<X11Window *>(w)) {
            const auto [tiefe, breite, hoehe] = x11Mass(x->window()); if (tiefe == 24 || x->property("suissetuxDeckend").toBool()) return true;
            r = x11Deckend(x->window()); if (r.isEmpty()) { if (tiefe == 32 && breite > 60 && hoehe > 60 && !x->property("suissetuxGesehen").toBool()) { x->setProperty("suissetuxGesehen", true); nachsehen(x, 0); } return false; }
        }
        else if (SurfaceInterface *s = w->surface()) {
#if SUI_KWIN >= 607
            r = s->opaque().roundedIn(); // seit 6.7 in Bruchteilen von Punkten
#else
            r = s->opaque();
#endif
        } else return false;
        const RectF f = w->frameGeometry(), b = w->bufferGeometry(); const QPointF o = f.topLeft() - b.topLeft();
        if (f.width() < 60 || f.height() < 60) return false;
        if (ECKEN().isDebugEnabled()) { QString z; for (const Rect &q : r.rects()) z += QStringLiteral(" %1,%2,%3,%4").arg(q.x()).arg(q.y()).arg(q.width()).arg(q.height()); qCDebug(ECKEN) << "deckend:" << w->resourceClass() << QRectF(o, f.size()) << QSizeF(b.size()) << qPrintable(z); }
        // Links und rechts dürfen 14 Punkte fehlen: Viele Apps runden selbst etwas, meist um 6 bis 12. Runden sie stärker, stimmt unser Rand nicht, dann bleibt ihrer
        return r.contains(Rect(QPoint(std::ceil(o.x()) + 14, std::ceil(o.y()) + 2), QSize(std::floor(f.width()) - 28, std::floor(f.height()) - 4)));
    }
    void neu(Window *w) {
        if (!w || w->isInternal() || !w->isClient()) return;
        // Erst wenn KWin mit dem Fenster fertig ist
        auto spaeter = [this, z = QPointer<Window>(w)] { QMetaObject::invokeMethod(this, [this, z] { if (z) pruefen(z); }, Qt::QueuedConnection); };
        connect(w, &Window::fullScreenChanged, this, spaeter); connect(w, &Window::decorationPolicyChanged, this, spaeter); connect(w, &Window::frameGeometryChanged, this, [this, w, spaeter] { if (ist(w) ? ganz(w) : !w->isDecorated() && !gross.contains(w)) spaeter(); if (!ganz(w)) gross.remove(w); });
        connect(w, &QObject::destroyed, this, [this](QObject *o) { gross.remove(static_cast<Window *>(o)); });
        if (qobject_cast<X11Window *>(w)) {} else if (auto *s = w->surface()) {
            // Empfänger ist das Fenster selbst: Die Fläche eines Programms kann länger leben als sein Fenster und meldete sich sonst bei einem, das es nicht mehr gibt (Absturz von KWin)
            connect(s, &SurfaceInterface::opaqueChanged, w, [ich = QPointer<Ecken>(this), w, spaeter] { if (ich && !w->isDeleted() && !ist(w) && !w->isDecorated()) spaeter(); }); wuensche(w, s);
        }
#if SUI_KWIN >= 608
        // KWin merkt sich für manche Programme auch den Rahmen über ihr Ende hinaus, und damit unsere Vorgabe. Beim nächsten Start bekäme die App sonst eine zweite Titelleiste. Regeln des Benutzers gelten weiter: KWin wendet sie hier selbst wieder an
        if (w->decorationPolicy() == DecorationPolicy::Server) w->setDecorationPolicy(WILLE);
#endif
        spaeter();
    }
    static bool ist(const Window *w) { return w->property(OHNE).toBool(); }
    /// Ein Programm kann jederzeit doch noch eine Titelleiste verlangen, etwa Chromium mit „Titelleiste des Systems verwenden“
    void wuensche(Window *w, SurfaceInterface *s) {
        struct Suche { SurfaceInterface *s; XdgToplevelInterface *t = nullptr; } suche{s};
        if (s->resource()) wl_client_for_each_resource(wl_resource_get_client(s->resource()), [](wl_resource *r, void *d) {
            auto *g = static_cast<Suche *>(d); if (qstrcmp(wl_resource_get_class(r), "xdg_toplevel") != 0) return WL_ITERATOR_CONTINUE;
            auto *t = XdgToplevelInterface::get(r); if (!t || t->surface() != g->s) return WL_ITERATOR_CONTINUE; g->t = t; return WL_ITERATOR_STOP; }, &suche);
        auto neuer = [this, z = QPointer<Window>(w)] { if (z && ist(z)) freigeben(z); };
        if (auto *d = suche.t ? XdgToplevelDecorationV1Interface::get(suche.t) : nullptr) connect(d, &XdgToplevelDecorationV1Interface::preferredModeChanged, this, neuer);
        if (auto *d = ServerSideDecorationInterface::get(s)) connect(d, &ServerSideDecorationInterface::preferredModeChanged, this, neuer);
    }
    /// Zurück zu dem, was das Fenster selbst will. KWin baut einen vorhandenen Rahmen nicht von sich aus neu, ohne Titelleiste bliebe er so. Bleibt es dann ohne Rahmen, kommt es über decorationPolicyChanged gleich wieder hierher
    void freigeben(Window *w) { w->setProperty(OHNE, false); w->setDecorationPolicy(WILLE); if (!w->isFullScreen()) w->invalidateDecoration(); }
    void pruefen(Window *w) {
        if (!echt(w)) return;
        if (ist(w)) { if (w->decorationPolicy() != DecorationPolicy::Server) w->setProperty(OHNE, false); else if (!w->isFullScreen() && !w->isRequestedFullScreen() && ganz(w)) { gross.insert(w); freigeben(w); } return; }
        if (w->isDecorated() || w->decorationPolicy() != WILLE) return;
        if (ganz(w)) { gross.insert(w); return; }
        if (!deckend(w)) return;
        w->setProperty(OHNE, true); w->setDecorationPolicy(DecorationPolicy::Server);
        qCDebug(ECKEN) << "rund:" << w->resourceClass() << w->frameGeometry();
    }
    QSet<Window *> gross; // schon als bildschirmfüllend erkannt, nicht bei jedem Bild neu prüfen
};

/// KWin ruft Fenster über eine Tabelle von Funktionen auf. Steht die gesuchte nicht dort, wo diese Datei sie erwartet, passt KWin nicht
static bool passt() {
    void **tabelle = static_cast<void **>(dlsym(RTLD_DEFAULT, "_ZTVN4KWin6WindowE")), *f = dlsym(RTLD_DEFAULT, "_ZN4KWin6Window19setDecorationPolicyENS_16DecorationPolicyE"), *g = dlsym(RTLD_DEFAULT, "_ZNK4KWin6Window16decorationPolicyEv"), *h = dlsym(RTLD_DEFAULT, "_ZN4KWin6Window20invalidateDecorationEv");
    if (!tabelle || !f || !g || !h) return false;
    auto stelle = [](auto m) { ptrdiff_t v[2]; static_assert(sizeof m == sizeof v); memcpy(v, &m, sizeof v); return (v[0] - 1) / ptrdiff_t(sizeof(void *)); };
    return tabelle[2 + stelle(&Window::setDecorationPolicy)] == f && tabelle[2 + stelle(&Window::decorationPolicy)] == g && tabelle[2 + stelle(&Window::invalidateDecoration)] == h;
}
/// Ist KWin in dieser Sitzung schon zweimal abgestürzt, bleibt dieser Teil aus, damit er nie die Anmeldung verhindert
static bool sicher() {
    const QString o = qEnvironmentVariable("XDG_RUNTIME_DIR") + QStringLiteral("/suissetux"); if (o.startsWith(u"/suissetux")) return false;
    QDir().mkpath(o); static QString datei; datei = o + QStringLiteral("/ecken"); int zahl = 0;
    if (QFile f(datei); f.open(QIODevice::ReadOnly)) { const auto t = f.readAll().split(' '); if (t.size() == 2) { const qint64 p = t[0].toLongLong(); zahl = t[1].toInt(); if (p != qApp->applicationPid() && (p <= 0 || kill(pid_t(p), 0) != 0)) ++zahl; } }
    if (QFile f(datei); f.open(QIODevice::WriteOnly)) f.write(QByteArray::number(qApp->applicationPid()) + ' ' + QByteArray::number(zahl));
    QObject::connect(qApp, &QCoreApplication::aboutToQuit, qApp, [] { QFile::remove(datei); }); return zahl < 2;
}
extern "C" Q_DECL_EXPORT void suissetux_ecken() {
    static bool schon = false; if (schon || !Workspace::self()) return; schon = true;
    if (!passt()) { qCWarning(ECKEN) << "Diese Fassung von KWin passt nicht, Apps mit eigener Titelleiste behalten ihre Ecken"; return; }
    if (!sicher()) { qCWarning(ECKEN) << "KWin ist in dieser Sitzung zweimal abgestürzt, runde Ecken für Apps mit eigener Titelleiste bleiben aus"; return; }
    spiele::beginnen(new Ecken); qCInfo(ECKEN) << "runde Ecken auch für Apps mit eigener Titelleiste";
}
#include "ecken.moc"
