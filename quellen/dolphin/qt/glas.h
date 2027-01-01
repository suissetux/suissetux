// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Glas für die Menüs aller Qt- und KDE-Programme, genau wie im Desktop selbst. Nur das Menü wird zu Glas, nie das Programm.
// KWin ab 6.7 versteht dafür nur noch `ext-background-effect-v1`. Die Bibliothek von KDE in Debian 13 (KF 6.13) spricht das ältere Protokoll, darum melden wir die Fläche selbst.
// Ohne Weichzeichner (Glas aus, keine Grafikkarte) bleibt das Menü deckend: Halb durchsichtig wäre es nicht lesbar.
#pragma once
#include "farben.h"
#include <QEvent>
#include <QPlatformSurfaceEvent>
#include <QPointer>
#include <QRegion>
#include <QWidget>
#include <QWindow>
#include <array>
#include <cmath>
#include <KWindowEffects>
#ifndef SUI_KWIN // In KWin selbst (Fenstermenü) genügt der Weg von KDE
#include "qwayland-ext-background-effect-v1.h"
#include <QtWaylandClient/QWaylandClientExtensionTemplate>
#include <qpa/qplatformwindow_p.h>
#endif

namespace Glas {
/// Farben des gewählten Designs auf Glas. Der Desktop rechnet sie so, dass Schrift auf jedem Hintergrund lesbar bleibt (quellen/designs/src/glas.rs), und legt sie in ~/.config/auroraerc ab
struct Satz { bool an = false; QColor ton, text, matt, linie, weich, link, rot, aussen; std::array<QColor, 3> licht; };
inline Satz lesen()
{
    const QSettings a(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/auroraerc"), QSettings::IniFormat); const QString g = QStringLiteral("kwin4_decoration_qml_suissetux/");
    if (a.value(g + QStringLiteral("Glas")).toString() != QLatin1String("ja")) return {};
    const auto farbe = [&](const char *n) { return QColor::fromString(a.value(g + QLatin1String(n)).toString()); };
    Satz s{true, farbe("GlasTon"), farbe("GlasText"), farbe("GlasMatt"), farbe("GlasLinie"), farbe("GlasWeich"), farbe("GlasLink"), farbe("GlasRot"), farbe("GlasAussen"), {}};
    const QStringList k = a.value(g + QStringLiteral("GlasKante")).toStringList(); for (int i = 0; i < 3; ++i) s.licht[i] = k.size() == 3 ? QColor::fromString(k[i].trimmed()) : farbe("GlasLicht");
    // Fehlt eine, gelten alle nicht
    for (const QColor &c : {s.ton, s.text, s.matt, s.linie, s.weich, s.link, s.rot, s.aussen, s.licht[0], s.licht[1], s.licht[2]}) if (!c.isValid()) return {};
    return s;
}
/// Ein rundes Rechteck als ganze Rechtecke; so beschreibt Wayland einen Bereich
inline QRegion rund(const QSize &m, int radius)
{
    QRegion v; const double r = std::min(double(radius), std::min(m.width(), m.height()) / 2.0);
    const auto ein = [&](int i) { const double d = r - std::min(i, m.height() - 1 - i) - .5; return d <= 0 ? 0 : int(std::lround(r - std::sqrt(std::max(0.0, r * r - d * d)))); };
    for (int y = 0; y < m.height();) { const int e = ein(y); int n = 1; while (y + n < m.height() && ein(y + n) == e) ++n; if (m.width() > 2 * e) v += QRect(e, y, m.width() - 2 * e, n); y += n; }
    return v;
}
#ifdef SUI_KWIN
inline void beginnen() {}
#else
class Werk : public QWaylandClientExtensionTemplate<Werk>, public QtWayland::ext_background_effect_manager_v1
{
public:
    Werk() : QWaylandClientExtensionTemplate<Werk>(1) { connect(this, &QWaylandClientExtension::activeChanged, this, [this] { if (!isActive()) kann = false; }); initialize(); }
    bool kann = false; // Zeichnet KWin gerade weich? Es meldet jede Änderung
protected:
    void ext_background_effect_manager_v1_capabilities(uint32_t f) override { kann = f & capability_blur; }
};
inline bool wayland() { return qGuiApp && QGuiApplication::platformName().startsWith(QLatin1String("wayland")); }
/// Lebt bis zum Ende des Programms und wird nie abgeräumt: Beim Beenden ist die Verbindung zu Wayland schon weg
inline Werk *werk() { static Werk *w = wayland() ? new Werk : nullptr; return w; }
/// Gleich beim Start des Programms fragen, damit die Antwort beim ersten Menü da ist
inline void beginnen() { werk(); }
#endif

/// Gehört zu einem Menüfenster und sagt KWin bei jedem Öffnen, wo Glas ist
class Scheibe : public QObject
{
public:
    Satz satz; bool an = false; int radius;
    Scheibe(QWindow *f, int radius) : QObject(f), radius(radius), f(f) { setObjectName(NAME); f->installEventFilter(this); merken(); }
    ~Scheibe() override { los(); }
    static inline const QString NAME = QStringLiteral("suissetuxGlas");
protected:
    bool eventFilter(QObject *o, QEvent *e) override
    {
        // Vor dem ersten Bild: KWin übernimmt den Bereich mit demselben Bild, und das Zeichnen weiss schon, ob es Glas gibt
        if (e->type() == QEvent::Expose && f->isExposed()) setzen();
        else if (e->type() == QEvent::PlatformSurface) { if (static_cast<QPlatformSurfaceEvent *>(e)->surfaceEventType() == QPlatformSurfaceEvent::SurfaceCreated) merken(); else los(); }
        return QObject::eventFilter(o, e);
    }
private:
    QWindow *f;
#ifdef SUI_KWIN
    void merken() { los(); }
    void los() { an = false; }
    void setzen() { an = satz.an && KWindowEffects::isEffectAvailable(KWindowEffects::BlurBehind); KWindowEffects::enableBlurBehind(f, an, rund(f->size(), radius)); }
#else
    ::ext_background_effect_surface_v1 *wirkung = nullptr; QMetaObject::Connection weg;
    // Wayland verbietet, etwas an einer Fläche zu ändern, die es nicht mehr gibt: mit ihr endet auch unsere Meldung
    void merken() { los(); disconnect(weg); if (auto *w = f->nativeInterface<QNativeInterface::Private::QWaylandWindow>()) weg = connect(w, &QNativeInterface::Private::QWaylandWindow::surfaceDestroyed, this, [this] { los(); }); }
    void los() { an = false; if (wirkung && wayland()) ext_background_effect_surface_v1_destroy(wirkung); wirkung = nullptr; }
    void setzen()
    {
        const QRegion r = rund(f->size(), radius);
        // Programme über XWayland, die Notfall-Sitzung mit dem KWin von Debian und eine spätere Bibliothek von KDE: Dort kann es KDE selbst
        if (KWindowEffects::isEffectAvailable(KWindowEffects::BlurBehind)) { los(); an = satz.an; KWindowEffects::enableBlurBehind(f, an, r); return; }
        auto *w = f->nativeInterface<QNativeInterface::Private::QWaylandWindow>(); auto *n = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>(); wl_surface *s = w ? w->surface() : nullptr;
        if (!satz.an || !s || !n || !n->compositor() || !werk() || !werk()->isActive() || !werk()->kann) { los(); return; }
        if (!wirkung) wirkung = werk()->get_background_effect(s);
        wl_region *b = wl_compositor_create_region(n->compositor()); for (const QRect &q : r) wl_region_add(b, q.x(), q.y(), q.width(), q.height());
        ext_background_effect_surface_v1_set_blur_region(wirkung, b); wl_region_destroy(b); an = true;
    }
#endif
};
inline Scheibe *scheibe(const QWidget *w) { const QWindow *f = w ? w->windowHandle() : nullptr; return f ? static_cast<Scheibe *>(f->findChild<QObject *>(Scheibe::NAME, Qt::FindDirectChildrenOnly)) : nullptr; }
/// Bei jedem Öffnen neu: Glas und Design lassen sich im laufenden Betrieb umschalten
inline void vorbereiten(QWindow *f, int radius) { auto *s = static_cast<Scheibe *>(f->findChild<QObject *>(Scheibe::NAME, Qt::FindDirectChildrenOnly)); if (!s) s = new Scheibe(f, radius); s->satz = lesen(); }
/// Die Farben, wenn dieses Menü gerade wirklich aus Glas ist
inline const Satz *fuer(const QWidget *w) { const Scheibe *s = scheibe(w); return s && s->an ? &s->satz : nullptr; }
}
