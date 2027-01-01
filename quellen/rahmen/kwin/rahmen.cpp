// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// SuisseTux: Fensterrahmen nach Designs/Bilder/02-Fensterknoepfe.png, hell und dunkel.
// Gezeichnet wird mit QPainter und nur, was sich ändert, wie beim Rahmen von KDE selbst. Der frühere QML-Rahmen entstand für jedes Bild neu
// auf der Grafikkarte und musste von dort zurückgelesen werden; beim Maximieren und Verkleinern stockte dadurch der ganze Bildschirm.
// C++, weil KWin Rahmen nur über diese C++-Schnittstelle lädt.  SPDX-License-Identifier: GPL-3.0-or-later
#include <KDecoration3/DecoratedWindow>
#include <KDecoration3/Decoration>
#include <KDecoration3/DecorationButton>
#include <KDecoration3/DecorationSettings>
#include <KDecoration3/DecorationShadow>
#include <KPluginFactory>
#include <QCoreApplication>
#include <QCursor>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QFile>
#include <QHash>
#include <QHoverEvent>
#include <QImage>
#include <QPainter>
#include <QPainterPath>
#include <QSettings>
#include <QStandardPaths>
#include <QTimer>
#include <QVariantAnimation>
#include <cmath>
#include <dlfcn.h>
using namespace KDecoration3;
#ifndef ECKEN_DATEI
#define ECKEN_DATEI "/usr/lib/suissetux/ecken.so" // zum KWin von Debian; das neuere unter /opt bringt seine eigene mit
#endif
using Schatten = std::shared_ptr<DecorationShadow>;
// Einige KDE-Programme (Kate, Dolphin …) schicken KWin ein eigenes Bild. Damit in Titelleiste, Taskleiste und Menü dasselbe
// Symbol steht, gilt für sie unser gewählter Symbolsatz. Alle anderen Programme zeigen, was sie selbst mitgeben.
static QString symbolthema = QStringLiteral("suissetux"); // aus kdeglobals, siehe Rahmen::lesen()
static QIcon symbol(const DecoratedWindow *w, double punkte) {
    static QHash<QString, QIcon> bekannt;
    const QString k = w->windowClass().section(u' ', -1);
    if (!k.startsWith(QLatin1String("org.kde.")) || k.contains(u'/')) return w->icon();
    // Bis 27 Bildpunkte gilt die vereinfachte Zeichnung, wie in jedem anderen Programm
    const QString art = punkte < 28 ? QStringLiteral("apps/16/") : QStringLiteral("apps/48/"), marke = symbolthema + u'/' + art + k;
    auto i = bekannt.find(marke);
    if (i == bekannt.end()) {
        QIcon b; QStringList themen{symbolthema}; if (symbolthema.startsWith(QLatin1String("suissetux-klassisch"))) themen << QStringLiteral("suissetux-klassisch"); themen << QStringLiteral("suissetux");
        for (const QString &t : std::as_const(themen)) for (const QString &o : {art, QStringLiteral("apps/")}) { const QString d = QStringLiteral("/usr/share/icons/%1/%2%3.svg").arg(t, o, k); if (b.isNull() && QFile::exists(d)) b = QIcon(d); }
        i = bekannt.insert(marke, b);
    }
    return i->isNull() ? w->icon() : *i;
}

/// Schatten rund um ein Fenster mit runden Ecken. Unter dem Fenster bleibt er leer, sonst schiene er durch durchsichtige Fenster.
static Schatten schatten(int radius, int weite, const QColor &farbe) {
    static QHash<quint64, std::weak_ptr<DecorationShadow>> lager; // alle Fenster teilen sich dieselben Bilder
    const quint64 marke = quint64(farbe.rgba()) << 32 | quint64(radius) << 16 | quint64(weite);
    if (auto s = lager.value(marke).lock()) return s;
    const int ecke = weite + radius + 4, n = 2 * ecke + 1; const double mitte = n / 2.0, halb = mitte - weite - radius;
    QImage b(n, n, QImage::Format_ARGB32_Premultiplied);
    for (int y = 0; y < n; ++y) for (int x = 0; x < n; ++x) {
        const double dx = std::abs(x + .5 - mitte) - halb, dy = std::abs(y + .5 - mitte) - halb;
        const double weg = std::hypot(std::max(dx, 0.0), std::max(dy, 0.0)) + std::min(std::max(dx, dy), 0.0) - radius; // Abstand zum Fensterrand
        const double a = farbe.alphaF() * std::pow(1 - std::clamp(weg / weite, 0.0, 1.0), 2.4) * std::clamp(weg + .5, 0.0, 1.0);
        QColor c = farbe; c.setAlphaF(a); b.setPixel(x, y, qPremultiply(c.rgba()));
    }
    auto s = std::make_shared<DecorationShadow>(); s->setShadow(b); s->setPadding(QMarginsF(weite, weite, weite, weite)); s->setInnerShadowRect(QRectF(ecke, ecke, 1, 1));
    lager.insert(marke, s); return s;
}
static QColor mischen(const QColor &a, const QColor &b, double t) {
    return QColor::fromRgbF(a.redF() + (b.redF() - a.redF()) * t, a.greenF() + (b.greenF() - a.greenF()) * t, a.blueF() + (b.blueF() - a.blueF()) * t);
}
/// Ein Wert zwischen 0 und 1, der weich zum Ziel läuft
class Weich : public QVariantAnimation {
public:
    double wert = 0;
    Weich(QObject *eltern, std::function<void()> neu) : QVariantAnimation(eltern) { setEasingCurve(QEasingCurve::OutCubic); connect(this, &QVariantAnimation::valueChanged, eltern, [this, neu](const QVariant &v) { wert = v.toDouble(); neu(); }); }
    void nach(double ziel, int dauer) { if (dauer < 10) { stop(); setStartValue(ziel); setEndValue(ziel); setDuration(0); start(); return; } stop(); setStartValue(wert); setEndValue(ziel); setDuration(dauer); start(); }
};

class Rahmen : public Decoration {
    Q_OBJECT
public:
    explicit Rahmen(QObject *eltern, const QVariantList &args) : Decoration(eltern, args) {}
    bool init() override;
    void paint(QPainter *p, const QRectF &bereich) override;
    void menue(const QPointF &hier, const QPointF &global);
    // „leistendunkel“ gilt nur für die Leiste: im dunklen Design und wenn sie schwarz sein soll
    bool dunkel = false, schwarz = false, finger = false, ohne = false; double tempo = 1;
    bool leistendunkel() const { return dunkel || schwarz; }
    /// Gewählte Höhe der Titelleiste, 0 heisst Standard: 40 Punkte, mit grosser Titelschrift entsprechend mehr.
    /// Nie niedriger, als es die Schrift braucht; dieselbe Rechnung steht in quellen/schale/kern/src/einstellungen.rs (titel_hoch)
    int hoehe = 0;
    int leiste() const {
        if (ohne) return 0;
        const int schrift = int(std::ceil(QFontMetricsF(settings()->font()).height())); if (hoehe <= 0) return std::max(finger ? 56 : 40, schrift + 14);
        const int unten = std::max(24, schrift + 6); return std::max(finger ? 56 : 0, std::clamp(hoehe, unten, std::max(80, unten)));
    }
    /// Knöpfe, Zeichen und Symbol wachsen und schrumpfen mit der gewählten Höhe
    double mass() const { return hoehe > 0 ? leiste() / 40.0 : 1; }
    int breite() const { return std::max(finger ? 64 : 32, 2 * int(std::lround(24 * mass()))); }
    int bild() const { return hoehe > 0 ? std::clamp(int(std::lround(18 * mass())), 14, std::max(14, leiste() - 8)) : 18; }
    int rundung() const { return window()->isMaximized() ? 0 : 10; }
    int dauer() const { return int(140 * tempo); }
    // Farben des gewählten Designs. Ungültig heisst: Grunddesign, dann gelten die festen Werte. Auf der schwarzen Leiste zählt nur der Rand
    struct Satz { QColor rand, ruhig, titel, text, matt, linie, weich, akzent; } satz;
    bool design() const { return satz.titel.isValid() && !schwarz; }
    QColor text() const { return glas.an ? glas.text : design() ? satz.text : leistendunkel() ? QColor(0xF4, 0xF5, 0xF7) : QColor(0x1B, 0x1B, 0x1F); }
    QColor matt() const { return glas.an ? glas.matt : design() ? satz.matt : leistendunkel() ? QColor(0xA0, 0xA5, 0xB0) : QColor(0x55, 0x59, 0x63); }
    /// Glas gibt es nur, wenn der Desktop es wünscht und KWin wirklich weichzeichnet, sonst bleibt die Leiste deckend. Die Farben rechnet quellen/designs/src/glas.rs
    struct Glas { bool wunsch = false, an = false; QColor ton, text, matt, linie, weich, licht; } glas;
    static bool weichzeichner();
    Weich *aktiv = nullptr;
protected:
    void mousePressEvent(QMouseEvent *e) override;
    void mouseReleaseEvent(QMouseEvent *e) override;
private:
    void lesen(); void weichNeu(int warten); void bemessen(); void anordnen(); void rand();
    QList<DecorationButton *> knoepfe; DecorationButton *symbol = nullptr; bool rechts = false; Schatten s;
};

class Knopf : public DecorationButton {
    Q_OBJECT
    Rahmen *r; Weich *an;
public:
    Knopf(DecorationButtonType art, Rahmen *r) : DecorationButton(art, r, r), r(r), an(new Weich(this, [this] { update(); })) {
        connect(this, &DecorationButton::hoveredChanged, this, [this](bool ja) { an->nach(ja ? 1 : 0, this->r->dauer()); });
        connect(this, &DecorationButton::pressedChanged, this, [this] { update(); });
        // Der Andock-Dienst zeigt nach kurzem Verweilen die Layouts; bei Apps mit eigener Titelleiste erkennt das KWin-Skript die Stelle selbst
        if (art == DecorationButtonType::Maximize) connect(this, &DecorationButton::hoveredChanged, this, &Knopf::andocken);
    }
    void andocken(bool drauf) {
        const QRectF g = geometry(); if (g.width() < 1 || g.height() < 1) return;
        auto m = QDBusMessage::createMethodCall(QStringLiteral("org.suissetux.Snap"), QStringLiteral("/org/suissetux/Snap/Events"), QStringLiteral("org.suissetux.SnapEvents1"), QStringLiteral("MaximizeHover"));
        m << drauf << g.x() << g.y() << g.width() << g.height(); m.setAutoStartService(false); QDBusConnection::sessionBus().send(m);
    }
    void paint(QPainter *p, const QRectF &) override {
        const QRectF g = geometry(); const bool zu = type() == DecorationButtonType::Close, d = r->leistendunkel(); const double t = isPressed() ? 1 : an->wert; p->save(); p->setRenderHint(QPainter::Antialiasing);
        if (t > 0) {
            // unten bleibt die Trennlinie frei; „Schliessen“ folgt der Rundung des Fensters
            const QRectF f = g.adjusted(0, 0, 0, -1); const QColor c = zu ? (isPressed() ? 0xA32316 : 0xC42B1C) : r->glas.an ? QColor(r->glas.weich.red(), r->glas.weich.green(), r->glas.weich.blue(), isPressed() ? 230 : r->glas.weich.alpha()) : r->design() ? mischen(r->satz.weich, r->satz.akzent, isPressed() ? .18 : 0) : d ? (isPressed() ? 0x3A4A63 : 0x2F3B4E) : (isPressed() ? 0xCFE0F8 : 0xE3EDFB); const double e = zu ? r->rundung() : 0; QPainterPath w;
            w.moveTo(f.topLeft()); w.lineTo(f.right() - e, f.top()); if (e > 0) w.arcTo(f.right() - 2 * e, f.top(), 2 * e, 2 * e, 90, -90); w.lineTo(f.bottomRight()); w.lineTo(f.bottomLeft()); w.closeSubpath(); p->setOpacity(t); p->fillPath(w, c); p->setOpacity(1);
        }
        const QColor ruhig = mischen(r->matt(), r->text(), r->aktiv->wert); const double k = std::clamp(r->mass(), .75, 1.8); /* Der Strich wird nie dünner */ p->setPen(QPen(mischen(ruhig, zu ? QColor(Qt::white) : r->text(), t), 1.3 / std::min(k, 1.0), Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin)); p->setBrush(Qt::NoBrush);
        // Mitte auf einem halben Punkt: waagrechte Striche bleiben scharf
        p->translate(g.x() + g.width() / 2, g.y() + std::floor(g.height() / 2) + .5); if (k != 1) p->scale(k, k);
        switch (type()) {
        case DecorationButtonType::Minimize: p->drawLine(QPointF(-5.5, 0), QPointF(5.5, 0)); break;
        case DecorationButtonType::Maximize:
            if (r->window()->isMaximized()) { p->drawRoundedRect(QRectF(-5.5, -2, 8, 7), 2, 2); QPainterPath w(QPointF(-2, -5)); w.lineTo(2, -5); w.arcTo(-1, -5, 6, 6, 90, -90); w.lineTo(5, 2); p->drawPath(w); } else p->drawRoundedRect(QRectF(-4.5, -5, 9, 9), 2, 2);
            break;
        default: p->drawLine(QPointF(-5, -5), QPointF(5, 5)); p->drawLine(QPointF(5, -5), QPointF(-5, 5));
        }
        p->restore();
    }
};
/// Programmsymbol: ein Klick öffnet das Fenstermenü, ein Doppelklick schliesst
class Symbol : public DecorationButton {
    Q_OBJECT
    QTimer warten;
public:
    explicit Symbol(Rahmen *r) : DecorationButton(DecorationButtonType::Custom, r, r) {
        setAcceptedButtons(Qt::LeftButton | Qt::RightButton); warten.setSingleShot(true); warten.setInterval(250); auto zeigen = [this, r] { r->menue(QPointF(13, 0), QCursor::pos()); };
        connect(&warten, &QTimer::timeout, this, zeigen);
        connect(this, &DecorationButton::clicked, this, [this, r, zeigen](Qt::MouseButton t) { if (t == Qt::RightButton) { warten.stop(); zeigen(); } else if (warten.isActive()) { warten.stop(); r->requestClose(); } else warten.start(); });
    }
    void paint(QPainter *p, const QRectF &) override {
        auto *r = static_cast<Rahmen *>(decoration()); p->save(); p->setRenderHint(QPainter::SmoothPixmapTransform); p->setOpacity(.7 + .3 * r->aktiv->wert); symbol(r->window(), r->bild() * p->device()->devicePixelRatioF()).paint(p, QRect(13, (r->leiste() - r->bild()) / 2, r->bild(), r->bild())); p->restore();
    }
};

/// Läuft in KWin selbst; in der Vorschau der Einstellungen gibt es dieses Objekt nicht
bool Rahmen::weichzeichner() {
    QObject *e = QDBusConnection::sessionBus().objectRegisteredAt(QStringLiteral("/Effects")); bool da = false;
    if (e) QMetaObject::invokeMethod(e, "isEffectLoaded", Qt::DirectConnection, Q_RETURN_ARG(bool, da), Q_ARG(QString, QStringLiteral("blur")));
    return da;
}
bool Rahmen::init() {
    auto *w = window(); ohne = parent() && parent()->property("suissetuxOhneLeiste").toBool(); aktiv = new Weich(this, [this] { update(titleBar().adjusted(-1, -1, 0, 0)); }); aktiv->wert = w->isActive() ? 1 : 0;
    symbol = new Symbol(this);
    auto knopf = [&](DecorationButtonType art, auto kann, auto geaendert) { auto *k = new Knopf(art, this); k->setVisible((w->*kann)()); connect(w, geaendert, k, [this, k](bool ja) { k->setVisible(ja); anordnen(); update(); }); knoepfe << k; };
    knopf(DecorationButtonType::Close, &DecoratedWindow::isCloseable, &DecoratedWindow::closeableChanged);
    knopf(DecorationButtonType::Maximize, &DecoratedWindow::isMaximizeable, &DecoratedWindow::maximizeableChanged);
    knopf(DecorationButtonType::Minimize, &DecoratedWindow::isMinimizeable, &DecoratedWindow::minimizeableChanged);
    lesen(); bemessen();
    connect(w, &DecoratedWindow::widthChanged, this, [this] { anordnen(); update(); });
    connect(w, &DecoratedWindow::heightChanged, this, [this] { weichNeu(0); });
    connect(w, &DecoratedWindow::maximizedChanged, this, [this] { bemessen(); update(); });
    connect(w, &DecoratedWindow::activeChanged, this, [this](bool ja) { aktiv->nach(ja ? 1 : 0, dauer()); rand(); });
    connect(w, &DecoratedWindow::captionChanged, this, [this] { update(titleBar()); });
    connect(w, &DecoratedWindow::iconChanged, this, [this] { symbol->update(); });
    connect(w, &DecoratedWindow::paletteChanged, this, [this] { lesen(); rand(); update(); });
    connect(settings().get(), &DecorationSettings::reconfigured, this, [this] { lesen(); bemessen(); update(); });
    connect(settings().get(), &DecorationSettings::fontChanged, this, [this] { bemessen(); update(); });
    return true;
}
/// Hell oder dunkel, die schwarze Leiste, Höhe, Glas und den Tablet-Modus schreibt der Desktop nach ~/.config/auroraerc. Fehlt das, zählt die Titelfarbe des Farbschemas; die meldet KWin offenen Fenstern beim Umschalten nicht.
void Rahmen::lesen() {
    const QString o = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation); const QSettings a(o + QStringLiteral("/auroraerc"), QSettings::IniFormat), k(o + QStringLiteral("/kdeglobals"), QSettings::IniFormat); const QString g = QStringLiteral("kwin4_decoration_qml_suissetux/");
    const QString sy = k.value(QStringLiteral("Icons/Theme")).toString(); symbolthema = sy.startsWith(QLatin1String("suissetux")) && !sy.contains(u'/') ? sy : QStringLiteral("suissetux");
    const QString f = a.value(g + QStringLiteral("Farben")).toString(); dunkel = f == QLatin1String("dunkel") || (f != QLatin1String("hell") && window()->color(ColorGroup::Active, ColorRole::TitleBar).lightnessF() < .5);
    const auto farbe = [&](const char *n) { return QColor::fromString(a.value(g + QLatin1String(n)).toString()); };
    satz = {farbe("Rand"), farbe("RandRuhig"), farbe("Titel"), farbe("Text"), farbe("Matt"), farbe("Linie"), farbe("Weich"), farbe("Akzent")};
    // Fehlt eine, gelten alle nicht
    if (!satz.rand.isValid() || !satz.ruhig.isValid() || !satz.text.isValid() || !satz.matt.isValid() || !satz.linie.isValid() || !satz.weich.isValid() || !satz.akzent.isValid() || !satz.titel.isValid()) satz = {};
    schwarz = a.value(g + QStringLiteral("Leiste")).toString() == QLatin1String("schwarz");
    finger = a.value(g + QStringLiteral("Finger")).toString() == QLatin1String("ja"); bool gut = false; const double t = k.value(QStringLiteral("KDE/AnimationDurationFactor")).toString().toDouble(&gut); tempo = gut ? std::clamp(t, 0.0, 4.0) : 1;
    hoehe = a.value(g + QStringLiteral("Hoehe")).toInt();
    glas = {a.value(g + QStringLiteral("Glas")).toString() == QLatin1String("ja") && !schwarz && !ohne, false, farbe("GlasTon"), farbe("GlasText"), farbe("GlasMatt"), farbe("GlasLinie"), farbe("GlasWeich"), farbe("GlasLicht")};
    glas.wunsch = glas.wunsch && glas.ton.isValid() && glas.text.isValid() && glas.matt.isValid() && glas.linie.isValid() && glas.weich.isValid() && glas.licht.isValid(); glas.an = glas.wunsch && weichzeichner();
}
void Rahmen::bemessen() {
    const bool gross = window()->isMaximized(); setBorders(QMarginsF(0, leiste(), 0, 0));
    // Zum Greifen reicht der Rand unsichtbar 6 Punkte nach aussen
    setResizeOnlyBorders(gross ? QMarginsF() : QMarginsF(6, 6, 6, 6)); setOpaque(gross && !glas.an); rand(); anordnen();
    // Fenster von fester Grösse melden keine neue Höhe
    weichNeu(400);
}
/// KWin schneidet den weichgezeichneten Streifen auf den Rahmen zu, der beim Melden gerade gilt. Eine neue Höhe gilt aber erst, wenn das Programm sein Bild geliefert hat: danach nochmals melden, sonst scheint der Rest der Leiste scharf durch
void Rahmen::weichNeu(int warten) { if (glas.an) QTimer::singleShot(warten, this, [this] { if (glas.an) Q_EMIT blurRegionChanged(); }); }
/// Rundung, Randlinie und Schatten zeichnet KWin selbst, an allen vier Ecken gleich; auch der Fensterinhalt wird zugeschnitten
void Rahmen::rand() {
    const int r = rundung(); const bool a = window()->isActive();
#ifndef OHNE_RUNDUNG   // KWin 6.3 von Debian (Notfall-Sitzung) kennt weder Rundung noch Randlinie
    const BorderRadius b(r); setBorderRadius(b);
    // Im gewählten Design ist die Umrandung 2 Punkte breit; gleich breit bei allen Fenstern, damit beim Wechseln nichts springt
    setBorderOutline(!r ? BorderOutline() : satz.rand.isValid() ? BorderOutline(2, a ? satz.rand : satz.ruhig, b) : BorderOutline(1, dunkel ? QColor(0x3A, 0x3D, 0x45) : QColor(0xD9, 0xDC, 0xE3), b));
    // KWin stimmt Rahmen und Fensterinhalt aufeinander ab und wartet dafür auf ein neues Bild des Programms. Wer beim Aktivwerden nichts neu zeichnet, behielte sonst die alte Randfarbe. Ändert sich nur die Farbe, gibt es nichts abzustimmen
    if (const auto jetzt = currentState(), neu = nextState(); jetzt && neu && jetzt->borders() == neu->borders() && jetzt->borderRadius() == neu->borderRadius() && jetzt->borderOutline() != neu->borderOutline()) apply(neu->clone());
#endif
    s = r ? schatten(r, 32, QColor::fromRgbF(11 / 255., 21 / 255., 36 / 255., dunkel ? (a ? .42 : .26) : (a ? .16 : .09))) : nullptr; if (shadow() != s) setShadow(s);
}
void Rahmen::anordnen() {
    setBlurRegion(glas.an ? QRegion(0, 0, int(std::ceil(window()->width())), leiste()) : QRegion());
    if (ohne) { setTitleBar(QRectF()); symbol->setGeometry(QRectF()); for (auto *k : std::as_const(knoepfe)) k->setGeometry(QRectF()); return; }
    // Der oberste und der linke Punkt gehören zum Vergrössern
    const double e = window()->isMaximized() ? 0 : 1, b = window()->width(); setTitleBar(QRectF(e, e, b - e, leiste() - e)); symbol->setGeometry(QRectF(0, 0, 18 + bild(), leiste()));
    double x = b; for (auto *k : std::as_const(knoepfe)) if (k->isVisible()) { x -= breite(); k->setGeometry(QRectF(x, 0, breite(), leiste())); }
}
void Rahmen::paint(QPainter *p, const QRectF &bereich) {
    const double b = window()->width(), h = leiste(), r = rundung(); if (ohne || bereich.top() >= h) return;
    // Der Weichzeichner kam erst nach dem Fenster dazu oder ist weggefallen: neu bemessen, damit nie etwas halb durchsichtig bleibt
    if (glas.wunsch && glas.an != weichzeichner()) QTimer::singleShot(0, this, [this] { lesen(); bemessen(); update(); });
    p->save(); p->setRenderHint(QPainter::Antialiasing); const QColor grund = glas.an ? glas.ton : schwarz ? QColor(Qt::black) : design() ? satz.titel : dunkel ? QColor(0x1F, 0x20, 0x25) : QColor(Qt::white);
    if (r > 0) { QPainterPath w; w.moveTo(0, h); w.lineTo(0, r); w.arcTo(0, 0, 2 * r, 2 * r, 180, -90); w.lineTo(b - r, 0); w.arcTo(b - 2 * r, 0, 2 * r, 2 * r, 90, -90); w.lineTo(b, h); w.closeSubpath(); p->fillPath(w, grund); } else p->fillRect(QRectF(0, 0, b, h), grund);
    if (glas.an) { // Lichtkante oben. Sie folgt der Rundung und läuft an den Seiten bis zur Unterkante der Leiste aus, statt an der Ecke abzubrechen
        QPainterPath w; if (r > 0) { w.moveTo(.5, h); w.lineTo(.5, r + .5); w.arcTo(.5, .5, 2 * r, 2 * r, 180, -90); w.lineTo(b - .5 - r, .5); w.arcTo(b - .5 - 2 * r, .5, 2 * r, 2 * r, 90, -90); w.lineTo(b - .5, h); } else { w.moveTo(0, .5); w.lineTo(b, .5); }
        QLinearGradient v(0, 0, 0, h); QColor aus = glas.licht; aus.setAlpha(0); v.setColorAt(0, glas.licht); v.setColorAt(1, aus); p->strokePath(w, QPen(v, 1));
    }
    p->fillRect(QRectF(0, h - 1, b, 1), glas.an ? glas.linie : schwarz ? grund : design() ? satz.linie : dunkel ? QColor(0x33, 0x36, 0x3E) : QColor(0xE1, 0xE3, 0xE8));
    double rechts = b; for (auto *k : std::as_const(knoepfe)) if (k->isVisible()) rechts = std::min(rechts, k->geometry().left());
    const double links = 23 + bild(); const QRectF platz(links, 0, rechts - 12 - links, h - 1);
    if (platz.width() > 12 && platz.intersects(bereich)) { const QFont f = settings()->font(); p->setFont(f); p->setPen(mischen(matt(), text(), aktiv->wert)); p->drawText(platz, Qt::AlignLeft | Qt::AlignVCenter | Qt::TextSingleLine, QFontMetricsF(f).elidedText(window()->caption(), Qt::ElideRight, platz.width())); }
    p->restore(); if (symbol->geometry().intersects(bereich)) symbol->paint(p, bereich); for (auto *k : std::as_const(knoepfe)) if (k->isVisible() && k->geometry().intersects(bereich)) k->paint(p, bereich);
}
// Rechtsklick auf die Titelleiste: das Menü zeigt der Desktop. Fehlt er, kommt das Menü von KWin selbst.
void Rahmen::menue(const QPointF &hier, const QPointF &global) {
    auto m = QDBusMessage::createMethodCall(QStringLiteral("org.suissetux.Desktop"), QStringLiteral("/Desktop"), QStringLiteral("org.suissetux.Desktop"), QStringLiteral("Titelmenue")); m << window()->caption() << global.x() << global.y(); m.setAutoStartService(false);
    auto *w = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(m, 1500), this); connect(w, &QDBusPendingCallWatcher::finished, this, [this, hier](QDBusPendingCallWatcher *w) { w->deleteLater(); if (w->isError()) requestShowWindowMenu(QRect(int(hier.x()), 0, 1, leiste())); });
}
void Rahmen::mousePressEvent(QMouseEvent *e) { Decoration::mousePressEvent(e); if (!e->isAccepted() && e->button() == Qt::RightButton && titleBar().contains(e->position())) { rechts = true; e->accept(); } }
void Rahmen::mouseReleaseEvent(QMouseEvent *e) { if (rechts && e->button() == Qt::RightButton) { rechts = false; e->accept(); if (titleBar().contains(e->position())) menue(e->position(), e->globalPosition()); return; } Decoration::mouseReleaseEvent(e); }

/// Runde Ecken für Apps mit eigener Titelleiste (ecken.cpp). Nur in KWin selbst, nicht in der Vorschau der Einstellungen, und nur bei der Reihe, für die sie gebaut ist
static void ecken() {
    if (!QCoreApplication::applicationFilePath().endsWith(QLatin1String("/kwin_wayland")) || qEnvironmentVariable("SUISSETUX_ECKEN") == QLatin1String("0")) return;
    QTimer::singleShot(0, qApp, [] {
        if (!QCoreApplication::applicationVersion().startsWith(QLatin1String(KWIN_REIHE "."))) { qWarning("SuisseTux: KWin %s, runde Ecken für Apps mit eigener Titelleiste gibt es nur mit %s", qPrintable(QCoreApplication::applicationVersion()), KWIN_REIHE); return; }
        // RTLD_NOW: Fehlt nur ein Teil, wird die Datei gar nicht geladen
        void *d = dlopen(ECKEN_DATEI, RTLD_NOW | RTLD_LOCAL); auto f = d ? reinterpret_cast<void (*)()>(dlsym(d, "suissetux_ecken")) : nullptr;
        if (f) f(); else qWarning("SuisseTux: runde Ecken für Apps mit eigener Titelleiste nicht geladen: %s", dlerror());
    });
}
Q_COREAPP_STARTUP_FUNCTION(ecken)
K_PLUGIN_FACTORY_WITH_JSON(Fabrik, "rahmen.json", registerPlugin<Rahmen>();)
#include "rahmen.moc"
