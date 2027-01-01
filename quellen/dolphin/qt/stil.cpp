// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Stil „SuisseTux“ für alle Qt- und KDE-Programme: Breeze, aber Menüs (wie im Entwurf) und Dialogfenster (`dialog.h`) in unserer Gestaltung.
// Fehlt diese Datei, nimmt KDE von selbst Breeze. C++, weil Qt-Stile nur so gehen (Ausnahme zur Rust-Regel).
#include "dialog.h"
#include "farben.h"
#include "glas.h"
#include <KWindowShadow>
#include <QApplication>
#include <QDBusConnection>
#include <QEvent>
#include <QGuiApplication>
#include <QIcon>
#include <QLibrary>
#include <QMenu>
#include <QPainter>
#include <QPlatformSurfaceEvent>
#include <QPointer>
#include <QProxyStyle>
#include <QStyleFactory>
#include <QStyleOption>
#include <QStylePlugin>
#include <QTimer>
#include <QWindow>
#include <algorithm>
#include <cmath>
#include <dlfcn.h>
#include <vector>

namespace {
constexpr int RAND = 1, INNEN = 6, RADIUS = 12, ZEILE = 34, ZRADIUS = 7, SEITE = 10, SYMBOL = 18, LUECKE = 12, HAKEN = 14, PFEIL = 14;

// Schrift im Verhältnis zur eingestellten Menüschrift (Vorgabe 11 Punkt = 14 Bildpunkte im Entwurf), folgt also der Schriftgrösse des Benutzers
QFont schrift(QFont f, qreal px, int dicke = QFont::Normal)
{
    const qreal pt = f.pointSizeF() > 0 ? f.pointSizeF() : 11.0; f.setPixelSize(qMax(8, qRound(px * pt / 11.0))); f.setWeight(QFont::Weight(dicke)); return f;
}
int hoehe(const QFont &f, int soll) { return qMax(soll, QFontMetrics(f).height() + 12); }

// Schatten 0 14px 40px rgba(10,18,34,.26), einmal berechnet und in acht Kacheln zerlegt
struct Schatten {
    static constexpr int PAD = 48, KERN = 145, VERSATZ = 14, N = KERN + 2 * PAD, MITTE = N / 2;
    QList<KWindowShadowTile::Ptr> t;
    Schatten()
    {
        std::vector<float> a(N * N, 0.f), b(N * N);
        for (int y = 0; y < KERN; ++y) for (int x = 0; x < KERN; ++x) {
            const int ex = qMax(0, RADIUS - qMin(x, KERN - 1 - x)), ey = qMax(0, RADIUS - qMin(y, KERN - 1 - y));
            if (ex * ex + ey * ey <= RADIUS * RADIUS) a[(y + PAD) * N + x + PAD] = 1.f;
        }
        // Drei Mittelwert-Durchgänge ergeben fast genau eine Gauss-Kurve mit Sigma 20
        for (int d = 0; d < 6; ++d) { // abwechselnd waagrecht und senkrecht
            constexpr int R = 19; for (int z = 0; z < N; ++z) for (int s = 0; s < N; ++s) { float w = 0; for (int k = qMax(0, s - R); k <= qMin(N - 1, s + R); ++k) w += a[z * N + k]; b[s * N + z] = w / (2 * R + 1); }
            a.swap(b);
        }
        // Unter dem Menü bleibt er leer, sonst schiene er durch das Glas
        const auto frei = [](int x, int y) { constexpr double H = KERN / 2.0 - RADIUS; const double dx = std::abs(x + .5 - PAD - KERN / 2.0) - H, dy = std::abs(y + .5 - (PAD - VERSATZ) - KERN / 2.0) - H; return std::clamp(std::hypot(std::max(dx, 0.0), std::max(dy, 0.0)) + std::min(std::max(dx, dy), 0.0) - RADIUS + .5, 0.0, 1.0); };
        QImage i(N, N, QImage::Format_ARGB32_Premultiplied); for (int y = 0; y < N; ++y) for (int x = 0; x < N; ++x) { const int v = qRound(a[y * N + x] * .26 * 255 * frei(x, y)); i.setPixel(x, y, qRgba(10 * v / 255, 18 * v / 255, 34 * v / 255, v)); }
        const int M = MITTE, R = N - M - 1; for (const QRect &r : {QRect(M, 0, 1, M), QRect(M + 1, 0, R, M), QRect(M + 1, M, R, 1), QRect(M + 1, M + 1, R, R), QRect(M, M + 1, 1, R), QRect(0, M + 1, M, R), QRect(0, M, M, 1), QRect(0, 0, M, M)}) { auto k = KWindowShadowTile::Ptr::create(); k->setImage(i.copy(r)); t << k; }
    }
};

class Stil : public QProxyStyle
{
    Q_OBJECT
public:
    Stil() : QProxyStyle(QStyleFactory::create(QStringLiteral("breeze"))) {}
    using QProxyStyle::polish;
    using QProxyStyle::unpolish;
    void polish(QApplication *a) override
    {
        QProxyStyle::polish(a);
        // Im Papierkorb und vor dem ersten Rechtsklick lädt Dolphin keine Zusatzmodule, darum hier
        static bool erst = true; Glas::beginnen();
        // Anderer Symbolsatz oder andere Ordnerfarbe: KDE lädt die Symbole neu, zeichnet offene Fenster aber nur neu, wenn sich auch die Farben ändern
        satz = QIcon::themeName(); QDBusConnection::sessionBus().connect(QString(), QStringLiteral("/KIconLoader"), QStringLiteral("org.kde.KIconLoader"), QStringLiteral("iconChanged"), this, SLOT(symboleNeu()));
        if (erst && QCoreApplication::applicationName() == QLatin1String("dolphin")) { erst = false; using F = void (*)(); if (auto f = reinterpret_cast<F>(QLibrary::resolve(QStringLiteral("/usr/lib/x86_64-linux-gnu/qt6/plugins/kf6/kfileitemaction/suissetuxmenue.so"), "suissetux_menue_beginnen"))) f(); }
        // Laufwerke mit richtigem Symbol und Namen, überall, wo es KDEs Seitenleiste mit den Orten gibt
        if (void *da = dlopen("libKF6KIOFileWidgets.so.6", RTLD_LAZY | RTLD_NOLOAD)) { dlclose(da); if (auto f = reinterpret_cast<void (*)()>(laufwerke("suissetux_laufwerke_beginnen"))) f(); }
    }
    void polish(QWidget *w) override
    {
        if (qobject_cast<QMenu *>(w)) { w->setProperty("_KDE_NET_WM_SKIP_SHADOW", true); w->setAttribute(Qt::WA_TranslucentBackground); w->removeEventFilter(this); w->installEventFilter(this); }
        QProxyStyle::polish(w);
        if (auto *d = qobject_cast<QDialog *>(w)) { d->removeEventFilter(this); d->installEventFilter(this); Dialog::merken(d); }
        if (fortschritt(w)) { w->removeEventFilter(this); w->installEventFilter(this); }
        if (w->inherits("KFilePlacesView")) if (auto f = reinterpret_cast<void (*)(QWidget *)>(laufwerke("suissetux_laufwerke_ansicht"))) f(w);
    }
    void unpolish(QWidget *w) override { if (qobject_cast<QMenu *>(w) || qobject_cast<QDialog *>(w) || fortschritt(w)) w->removeEventFilter(this); QProxyStyle::unpolish(w); }
public Q_SLOTS:
    void symboleNeu()
    {
        // Kurz warten, bis KDE selbst umgestellt hat; dann dasselbe Ereignis wie bei neuen Farben, darauf holt jede Ansicht ihre Symbole frisch
        QTimer::singleShot(60, this, [this] {
            if (const QString n = QIcon::themeName(); n == satz) return; else satz = n;
            const QWidgetList alle = QApplication::allWidgets(); QList<QPointer<QWidget>> v(alle.begin(), alle.end()); for (const auto &w : v) if (w) { QEvent e(QEvent::PaletteChange); QCoreApplication::sendEvent(w, &e); if (w) w->update(); }
        });
    }
public:
    bool eventFilter(QObject *o, QEvent *e) override
    {
        if (e->type() == QEvent::PlatformSurface && static_cast<QPlatformSurfaceEvent *>(e)->surfaceEventType() == QPlatformSurfaceEvent::SurfaceCreated) if (auto *w = qobject_cast<QMenu *>(o)) schatten(w);
        if (e->type() == QEvent::Show && o->isWidgetType()) {
            if (auto *d = qobject_cast<QDialog *>(o)) { Dialog::einrichten(d); davor(d); } // Erst jetzt ist der Inhalt sicher vollständig
            else if (auto *w = static_cast<QWidget *>(o); !e->spontaneous() && fortschritt(w)) warten(w);
        }
        if (e->type() == QEvent::ApplicationPaletteChange) if (auto *d = qobject_cast<QDialog *>(o); d && Dialog::klein(d)) Dialog::faerben(d);
        return QProxyStyle::eventFilter(o, e);
    }
    int styleHint(StyleHint h, const QStyleOption *o, const QWidget *w, QStyleHintReturn *r) const override
    {
        if (h == SH_DialogButtonBox_ButtonsHaveIcons) return 0;
        return h == SH_DialogButtonLayout ? int(QDialogButtonBox::GnomeLayout) : QProxyStyle::styleHint(h, o, w, r); // Hauptknopf ganz rechts, wie überall in SuisseTux
    }
    QRect subElementRect(SubElement e, const QStyleOption *o, const QWidget *w) const override
    {
        if (e == SE_LineEditContents && Dialog::in(w)) if (const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o); f && f->lineWidth > 0) return f->rect.adjusted(10, 1, -8, -2);
        return QProxyStyle::subElementRect(e, o, w);
    }
    int pixelMetric(PixelMetric m, const QStyleOption *o, const QWidget *w) const override
    {
        if (qobject_cast<const QMenu *>(w)) switch (m) {
            case PM_MenuPanelWidth: return RAND; case PM_MenuHMargin: case PM_MenuVMargin: return INNEN; case PM_SubMenuOverlap: return -INNEN - RAND; case PM_MenuScrollerHeight: return 20; default: break;
        }
        if (m == PM_MessageBoxIconSize) return 48;
        if (w && Dialog::klein(w)) switch (m) {
            case PM_LayoutLeftMargin: case PM_LayoutRightMargin: case PM_LayoutBottomMargin: if (w->isWindow()) return Dialog::RAND; break;
            case PM_LayoutTopMargin: if (w->isWindow()) return Dialog::RAND - 2; break; case PM_LayoutVerticalSpacing: return 12; case PM_LayoutHorizontalSpacing: return 10; default: break;
        }
        return QProxyStyle::pixelMetric(m, o, w);
    }
    QSize sizeFromContents(ContentsType t, const QStyleOption *o, const QSize &s, const QWidget *w) const override
    {
        if (Dialog::in(w)) {
            if (t == CT_PushButton) if (const auto *k = qstyleoption_cast<const QStyleOptionButton *>(o)) return Dialog::knopfmass(k, w, QProxyStyle::sizeFromContents(t, o, s, w));
            const int h = Dialog::klein(w) ? Dialog::FELD : Dialog::FELD_GROSS; if (t == CT_LineEdit) if (const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o); f && f->lineWidth > 0) { const QSize r = QProxyStyle::sizeFromContents(t, o, s, w); return {r.width() + 12, qMax(r.height(), h)}; }
            if (t == CT_ComboBox || t == CT_SpinBox) { const QSize r = QProxyStyle::sizeFromContents(t, o, s, w); return {r.width() + 8, qMax(r.height(), h)}; }
        }
        const auto *m = t == CT_MenuItem && qobject_cast<const QMenu *>(w) ? qstyleoption_cast<const QStyleOptionMenuItem *>(o) : nullptr;
        if (!m) return QProxyStyle::sizeFromContents(t, o, s, w);
        if (m->menuItemType == QStyleOptionMenuItem::Separator) { if (m->text.isEmpty()) return {10, 9}; const QFontMetrics f(schrift(m->font, 12, QFont::DemiBold)); return {f.horizontalAdvance(m->text) + 2 * SEITE, f.height() + 12}; }
        const QFont f = schrift(m->font, 14, m->menuItemType == QStyleOptionMenuItem::DefaultItem ? QFont::DemiBold : QFont::Normal); const QString x = m->text.section(QLatin1Char('\t'), 0, 0);
        int b = 2 * SEITE + links(m) + QFontMetrics(f).size(Qt::TextShowMnemonic | Qt::TextSingleLine, x).width() + 1; if (m->text.contains(QLatin1Char('\t'))) b += 2 * LUECKE; if (m->menuItemType == QStyleOptionMenuItem::SubMenu) b += LUECKE + PFEIL;
        return {b, hoehe(f, ZEILE)};
    }
    void drawPrimitive(PrimitiveElement p, const QStyleOption *o, QPainter *q, const QWidget *w) const override
    {
        if (Dialog::in(w)) switch (p) {
            case PE_PanelLineEdit: case PE_FrameLineEdit: if (w->parentWidget() && (qobject_cast<const QComboBox *>(w->parentWidget()) || qobject_cast<const QAbstractSpinBox *>(w->parentWidget()))) return; if (const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o); f && f->lineWidth > 0) { Dialog::feld(o->rect, o->state & State_Enabled && !(o->state & State_ReadOnly), o->state & State_HasFocus, q); return; } break;
            case PE_IndicatorCheckBox: Dialog::kaestchen(o, q, false); return; case PE_IndicatorRadioButton: Dialog::kaestchen(o, q, true); return; default: break;
        }
        const auto *m = qobject_cast<const QMenu *>(w); if (!m || (p != PE_PanelMenu && p != PE_FrameMenu)) return QProxyStyle::drawPrimitive(p, o, q, w);
        if (p == PE_FrameMenu || !m->isWindow()) return;
        const Glas::Satz *g = Glas::fuer(m); const Farben f = menuefarben(o->palette, g); q->save(); q->setRenderHint(QPainter::Antialiasing); q->setCompositionMode(QPainter::CompositionMode_Source); q->fillRect(o->rect, Qt::transparent); q->setCompositionMode(QPainter::CompositionMode_SourceOver);
        const auto linie = [&](const QPen &stift, double innen) { const double h = innen + stift.widthF() / 2; q->setPen(stift); q->drawRoundedRect(QRectF(o->rect).adjusted(h, h, -h, -h), RADIUS - h, RADIUS - h); };
        if (!g) { q->setBrush(f.karte); linie(QPen(f.rand, f.dick), 0); q->restore(); return; }
        // Wie die Karten des Desktops (baukasten.rs, „scheibe“): Tönung, Umrandung des Designs oder feine dunkle Linie, innen die Lichtkante
        q->setPen(Qt::NoPen); q->setBrush(g->ton); q->drawRoundedRect(o->rect, RADIUS, RADIUS); q->setBrush(Qt::NoBrush); linie(QPen(f.dick > 1 ? f.rand : g->aussen, f.dick), 0);
        QLinearGradient v(o->rect.topLeft(), o->rect.bottomRight()); v.setColorAt(0, g->licht[0]); v.setColorAt(.45, g->licht[1]); v.setColorAt(1, g->licht[2]); linie(QPen(QBrush(v), 1), f.dick); q->restore();
    }
    void drawControl(ControlElement c, const QStyleOption *o, QPainter *q, const QWidget *w) const override
    {
        if (c == CE_PushButton && Dialog::in(w)) if (const auto *k = qstyleoption_cast<const QStyleOptionButton *>(o)) { Dialog::knopf(k, q, w); return; }
        const auto *me = qobject_cast<const QMenu *>(w); if (!me || (c != CE_MenuItem && c != CE_MenuEmptyArea && c != CE_MenuHMargin && c != CE_MenuVMargin)) return QProxyStyle::drawControl(c, o, q, w);
        const auto *m = c == CE_MenuItem ? qstyleoption_cast<const QStyleOptionMenuItem *>(o) : nullptr; if (!m) return;
        const Farben f = menuefarben(o->palette, Glas::fuer(me)); q->save(); q->setRenderHint(QPainter::Antialiasing); zeile(m, me, q, f); q->restore();
    }
    void drawComplexControl(ComplexControl c, const QStyleOptionComplex *o, QPainter *q, const QWidget *w) const override
    {
        if (c == CC_ComboBox && Dialog::in(w)) if (const auto *k = qstyleoption_cast<const QStyleOptionComboBox *>(o); k && k->frame) { Dialog::auswahl(k, q); return; }
        if (c == CC_SpinBox && Dialog::in(w)) if (const auto *k = qstyleoption_cast<const QStyleOptionSpinBox *>(o); k && k->frame) { Dialog::zahl(k, q); return; }
        QProxyStyle::drawComplexControl(c, o, q, w);
    }
    QRect subControlRect(ComplexControl c, const QStyleOptionComplex *o, SubControl s, const QWidget *w) const override
    {
        if (Dialog::in(w) && (c == CC_ComboBox || c == CC_SpinBox)) {
            const QRect r = o->rect; const auto *k = qstyleoption_cast<const QStyleOptionComboBox *>(o); const auto *z = qstyleoption_cast<const QStyleOptionSpinBox *>(o); const int b = z && z->buttonSymbols == QAbstractSpinBox::NoButtons ? 0 : 28;
            if ((k && k->frame) || (z && z->frame)) {
                if (s == SC_ComboBoxEditField || (z && s == SC_SpinBoxEditField)) return visualRect(o->direction, r, r.adjusted(10, 1, -qMax(b, 6), -2)); if (k && s == SC_ComboBoxArrow) return visualRect(o->direction, r, QRect(r.right() - 27, r.top(), 28, r.height()));
                if (z && s == SC_SpinBoxUp) return visualRect(o->direction, r, QRect(r.right() - 27, r.top(), b, r.height() / 2)); if (z && s == SC_SpinBoxDown) return visualRect(o->direction, r, QRect(r.right() - 27, r.top() + r.height() / 2, b, r.height() - r.height() / 2));
            }
        }
        return QProxyStyle::subControlRect(c, o, s, w);
    }
private:
    QString satz;
#ifdef SUI_KWIN // im abgeschlossenen KWin: Dieses Modul gehört zum Qt von Debian, und KWin zeigt keine Dateidialoge
    static QFunctionPointer laufwerke(const char *) { return nullptr; }
#else
    static QFunctionPointer laufwerke(const char *was) { return QLibrary::resolve(QStringLiteral("/usr/lib/x86_64-linux-gnu/qt6/plugins/suissetux/laufwerke.so"), was); }
#endif
    // Fortschrittsfenster von KDE (Ark, Kopieren …). Es kommt erst eine halbe Sekunde nach dem Beginn und legte sich über die Frage nach dem Passwort, die inzwischen offen ist.
    static bool fortschritt(const QWidget *w) { return w->isWindow() && QLatin1String(w->metaObject()->className()).endsWith(QLatin1String("::ProgressWidget")); }
    // Solange eine Frage offen ist, bleibt es unsichtbar; es gibt ja auch noch keinen Fortschritt
    static void warten(QWidget *w)
    {
        auto *d = qobject_cast<QDialog *>(QApplication::activeModalWidget()); if (!d) return; w->setAttribute(Qt::WA_DontShowOnScreen);
        connect(d, &QDialog::finished, w, [w] { QTimer::singleShot(150, w, [w] { const bool noch = w->isVisible(); w->hide(); w->setAttribute(Qt::WA_DontShowOnScreen, false); if (noch) w->show(); }); }, Qt::SingleShotConnection); // Kommt gleich die nächste Frage, wartet es dank `Show` wieder
    }
    // Umgekehrt: Kommt die Frage, wenn es schon da ist, gehört sie davor
    static void davor(QDialog *d)
    {
        QWindow *f = d->windowHandle(); if (!f || f->transientParent() || !d->isWindow()) return;
        for (QWidget *w : QApplication::topLevelWidgets()) if (w->isVisible() && !w->testAttribute(Qt::WA_DontShowOnScreen) && w->windowHandle() && fortschritt(w)) { f->setTransientParent(w->windowHandle()); return; }
    }
    static Farben menuefarben(const QPalette &p, const Glas::Satz *g) { Farben f = farben(p); if (g) { f.karte = g->ton; f.schrift = g->text; f.matt = g->matt; f.linie = g->linie; f.sanft = g->weich; f.akzent = g->link; f.rot = g->rot; } return f; }
    static int links(const QStyleOptionMenuItem *m) { return (m->menuHasCheckableItems ? HAKEN + 10 : 0) + (m->maxIconWidth > 0 ? SYMBOL + LUECKE : 0); }
    void zeile(const QStyleOptionMenuItem *m, const QMenu *w, QPainter *q, const Farben &f) const
    {
        const QRect r = m->rect; const bool rtl = m->direction == Qt::RightToLeft; auto rand = [&](const QRect &x) { return visualRect(m->direction, r, x); };
        if (m->menuItemType == QStyleOptionMenuItem::Separator) {
            if (m->text.isEmpty()) q->fillRect(QRect(r.left() + 8, r.center().y(), r.width() - 16, 1), f.linie);
            else { q->setFont(schrift(m->font, 12, QFont::DemiBold)); q->setPen(f.matt); q->drawText(r.adjusted(SEITE, 7, -SEITE, -5), (rtl ? Qt::AlignRight : Qt::AlignLeft) | Qt::AlignVCenter | Qt::TextSingleLine, m->text); }
            return;
        }
        const bool an = m->state & State_Enabled; const QAction *a = w->actionAt(r.center());
        if (an && (m->state & State_Selected)) { q->setPen(Qt::NoPen); q->setBrush(f.sanft); q->drawRoundedRect(r, ZRADIUS, ZRADIUS); }
        if (!an) q->setOpacity(.45);
        const QColor farbe = a && a->property(ROT).toBool() ? f.rot : f.schrift; int x = r.left() + SEITE, bis = r.right() + 1 - SEITE;
        if (m->menuHasCheckableItems) { if (m->checked) { q->setFont(schrift(m->font, 14, QFont::Bold)); QPen p(f.akzent, 2.2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin); q->setPen(p); const QRectF h = rand(QRect(x, r.center().y() - 6, HAKEN, 13)); q->drawPolyline(QPolygonF{{h.left() + 1.5, h.top() + 7}, {h.left() + 5, h.top() + 10.5}, {h.left() + 12, h.top() + 2.5}}); } x += HAKEN + 10; }
        if (m->maxIconWidth > 0) { if (!m->icon.isNull()) m->icon.paint(q, rand(QRect(x, r.top() + (r.height() - SYMBOL) / 2, SYMBOL, SYMBOL)), Qt::AlignCenter, an ? QIcon::Normal : QIcon::Disabled, m->checked ? QIcon::On : QIcon::Off); x += SYMBOL + LUECKE; }
        if (m->menuItemType == QStyleOptionMenuItem::SubMenu) { bis -= PFEIL; q->setPen(QPen(f.matt, 1.3, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin)); const QRectF p = rand(QRect(bis, r.top() + (r.height() - PFEIL) / 2, PFEIL, PFEIL)); const qreal s = PFEIL / 24., v = rtl ? 15 : 9, n = rtl ? 8 : 16; q->drawPolyline(QPolygonF{{p.left() + v * s, p.top() + 5 * s}, {p.left() + n * s, p.top() + 12 * s}, {p.left() + v * s, p.top() + 19 * s}}); bis -= LUECKE; }
        const QString t = m->text.section(QLatin1Char('\t'), 0, 0), k = m->text.section(QLatin1Char('\t'), 1); const int senk = Qt::AlignVCenter | Qt::TextSingleLine;
        if (!k.isEmpty()) { q->setFont(schrift(m->font, 12)); q->setPen(f.matt); q->drawText(rand(QRect(x, r.top(), bis - x, r.height())), senk | (rtl ? Qt::AlignLeft : Qt::AlignRight), k); }
        q->setFont(schrift(m->font, 14, m->menuItemType == QStyleOptionMenuItem::DefaultItem ? QFont::DemiBold : QFont::Normal)); q->setPen(farbe);
        q->drawText(rand(QRect(x, r.top(), bis - x, r.height())), senk | (rtl ? Qt::AlignRight : Qt::AlignLeft) | Qt::TextHideMnemonic, t);
    }
    static void schatten(QMenu *w)
    {
        // Die Bilder bleiben bis zuletzt: Beim Beenden gäbe Qt sie erst frei, wenn die Verbindung zu Wayland schon weg ist, und das Programm stürzte ab
        QWindow *f = w->windowHandle(); if (!f || !w->isWindow()) return; static const Schatten &s = *new Schatten; Glas::vorbereiten(f, RADIUS); auto *k = f->findChild<KWindowShadow *>(QStringLiteral("suissetux"), Qt::FindDirectChildrenOnly);
        if (!k) { k = new KWindowShadow(f); k->setObjectName(QStringLiteral("suissetux")); } if (k->isCreated()) k->destroy();
        k->setTopTile(s.t[0]); k->setTopRightTile(s.t[1]); k->setRightTile(s.t[2]); k->setBottomRightTile(s.t[3]); k->setBottomTile(s.t[4]); k->setBottomLeftTile(s.t[5]); k->setLeftTile(s.t[6]); k->setTopLeftTile(s.t[7]);
        k->setPadding(QMargins(Schatten::PAD, Schatten::PAD - Schatten::VERSATZ, Schatten::PAD, Schatten::PAD + Schatten::VERSATZ)); k->setWindow(f); k->create();
    }
};
}
class StilModul : public QStylePlugin
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QStyleFactoryInterface_iid FILE "stil.json")
public:
    QStyle *create(const QString &k) override { return k.compare(QLatin1String("suissetux"), Qt::CaseInsensitive) == 0 ? new Stil : nullptr; }
};
#include "stil.moc"
