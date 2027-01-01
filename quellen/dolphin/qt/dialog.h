// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Fragen, Meldungen, Eingaben und Passwortfenster aller Qt- und KDE-Programme, gleich gestaltet wie die eigenen Fenster von suidialog.
// Gilt nur in Dialogfenstern. „Kleine“ Dialoge (ohne Listen und Reiter) bekommen zusätzlich deren Ränder, Farben und Masse.
#pragma once
#include "farben.h"
#include <QAbstractItemView>
#include <QAbstractSpinBox>
#include <QComboBox>
#include <QDialog>
#include <QDialogButtonBox>
#include <QFileDialog>
#include <QFormLayout>
#include <QLabel>
#include <QLayout>
#include <QLineEdit>
#include <QPainter>
#include <QPushButton>
#include <QScreen>
#include <QSplitter>
#include <QStackedWidget>
#include <QStyleOption>
#include <QTabBar>

namespace Dialog {
inline constexpr char KLEIN[] = "suissetuxKlein";
inline constexpr int RAND = 24, KNOPF = 36, FELD = 42, KNOPF_GROSS = 32, FELD_GROSS = 34, BREIT = 460;
inline bool in(const QWidget *w) { return w && qobject_cast<const QDialog *>(w->window()); }
inline bool klein(const QWidget *w) { return w && w->window()->property(KLEIN).toBool(); }
inline QColor misch(const QColor &a, const QColor &b, qreal t) { return QColor::fromRgbF(a.redF() + (b.redF() - a.redF()) * t, a.greenF() + (b.greenF() - a.greenF()) * t, a.blueF() + (b.blueF() - a.blueF()) * t); }
inline QColor deck(QColor a, qreal t) { a.setAlphaF(t); return a; }

// Ein Dialog ist klein, wenn er nur fragt, meldet oder ein paar Felder hat
inline bool ist_klein(const QDialog *d)
{
    if (!d->layout() || qobject_cast<const QFileDialog *>(d) || d->inherits("KPageDialog") || d->inherits("QWizard")) return false;
    const bool meldung = d->inherits("QMessageBox") || d->inherits("KMessageDialog") || d->inherits("KPasswordDialog") || d->inherits("KNewPasswordDialog");
    if (!meldung && (d->findChild<QTabBar *>() || d->findChild<QSplitter *>() || d->findChild<QStackedWidget *>())) return false;
    if (!meldung) for (const auto *v : d->findChildren<QAbstractItemView *>()) if (!v->window()->windowFlags().testFlag(Qt::Popup) && !v->parentWidget()->inherits("QComboBoxPrivateContainer")) return false;
    return d->findChild<QDialogButtonBox *>() || d->findChild<QPushButton *>();
}
inline void faerben(QDialog *d) { QPalette p = d->palette(); const QColor k = farben(QGuiApplication::palette()).karte; if (p.color(QPalette::Window) == k) return; p.setColor(QPalette::Window, k); d->setPalette(p); }
// Beim ersten „polish“: Von da an gelten Ränder und Masse der kleinen Dialoge
inline void merken(QDialog *d) { if (!klein(d) && ist_klein(d)) d->setProperty(KLEIN, true); }
// Vor jedem Zeigen, wenn der Inhalt vollständig ist. KPasswordDialog macht sich sonst bis zu 1000 Punkte breit (ein Viertel des Bildschirms).
inline void einrichten(QDialog *d)
{
    merken(d); if (!klein(d)) return;
    faerben(d); const Farben f = farben(QGuiApplication::palette()); auto farbe = [](QLabel *l, const QColor &c) { QPalette p = l->palette(); p.setColor(QPalette::WindowText, c); p.setColor(QPalette::Text, c); l->setPalette(p); };
    const bool passwort = d->inherits("KPasswordDialog") || d->inherits("KNewPasswordDialog");
    if (passwort) {
        const int innen = BREIT - 2 * RAND; d->setMinimumWidth(BREIT); const auto *bild = d->findChild<QLabel *>(QStringLiteral("pixmapLabel"));
        for (auto *l : d->findChildren<QLabel *>()) if (l->wordWrap()) { const int h = l->heightForWidth(innen - (l->objectName() == QLatin1String("prompt") && bild ? 48 + 16 : 0)); l->setMinimumSize(0, qMax(0, h)); }
        for (auto *l : d->findChildren<QFormLayout *>()) {
            l->setRowWrapPolicy(QFormLayout::WrapAllRows); l->setFieldGrowthPolicy(QFormLayout::AllNonFixedFieldsGrow); l->setVerticalSpacing(5); bool erste = true;
            for (int z = 0; z < l->rowCount(); ++z) if (auto *i = l->itemAt(z, QFormLayout::LabelRole)) if (auto *t = qobject_cast<QLabel *>(i->widget()); t && !t->isHidden()) { t->setContentsMargins(1, erste ? 0 : 8, 0, 0); farbe(t, f.matt); erste = false; }
        }
        if (auto *l = d->findChild<QHBoxLayout *>(QStringLiteral("hboxLayout"))) { l->setSpacing(16); if (bild) l->setAlignment(const_cast<QLabel *>(bild), Qt::AlignTop); }
        if (auto *t = d->findChild<QWidget *>(QStringLiteral("errorMessage")); t && t->inherits("KTitleWidget")) { t->setProperty("iconSize", QSize(22, 22)); for (auto *l : t->findChildren<QLabel *>()) if (!l->text().isEmpty()) l->setStyleSheet(QStringLiteral("QLabel { font-size: %1pt; color: %2 }").arg(d->font().pointSizeF()).arg(f.rot.name())); }
    }
    if (d->inherits("QInputDialog")) for (auto *e : d->findChildren<QLineEdit *>()) e->setMinimumWidth(332);
    // Knöpfe und Auswahlfelder merken sich ihre Grösse, Anordnungen ebenso, und die kann noch von vorher sein
    for (auto *b : d->findChildren<QWidget *>()) if (qobject_cast<QPushButton *>(b) || qobject_cast<QComboBox *>(b) || qobject_cast<QAbstractSpinBox *>(b)) { QEvent e(QEvent::StyleChange); QCoreApplication::sendEvent(b, &e); b->updateGeometry(); }
    for (auto *l : d->findChildren<QLayout *>()) l->invalidate();
    d->layout()->invalidate(); d->layout()->activate(); if (d->minimumSize() == d->maximumSize()) return;
    if (passwort) d->resize(BREIT, d->layout()->hasHeightForWidth() ? d->layout()->totalHeightForWidth(BREIT) : d->layout()->totalSizeHint().height()); else d->resize(d->size().expandedTo(d->layout()->totalSizeHint()));
}
// Knöpfe mit Text stehen ohne Bild da, wie in allen eigenen Fenstern (keine KDE-Symbole, kein dunkles Häkchen auf Blau)
inline bool mit_bild(const QStyleOptionButton *o) { return !o->icon.isNull() && o->text.isEmpty(); }
inline QFont knopfschrift(const QWidget *w) { QFont f = w ? w->font() : QGuiApplication::font(); f.setWeight(QFont::Medium); return f; }
inline QSize knopfmass(const QStyleOptionButton *o, const QWidget *w, const QSize &roh)
{
    const int h = klein(w) ? KNOPF : KNOPF_GROSS; const QFontMetrics f(knopfschrift(w)); if (o->text.isEmpty()) return {qMax(roh.width(), h), qMax(roh.height(), h)};
    int b = f.size(Qt::TextShowMnemonic, o->text).width() + 36; if (o->features & QStyleOptionButton::HasMenu) b += 18;
    return {qMax(b, klein(w) ? 88 : 76), qMax(h, f.height() + 12)};
}
inline void knopf(const QStyleOptionButton *o, QPainter *q, const QWidget *w)
{
    const Farben f = farben(QGuiApplication::palette()); const bool an = o->state & QStyle::State_Enabled, haupt = an && (o->features & QStyleOptionButton::DefaultButton || o->state & QStyle::State_On), flach = o->features & QStyleOptionButton::Flat;
    const bool ueber = an && o->state & QStyle::State_MouseOver, druck = an && o->state & QStyle::State_Sunken; QColor grund = haupt ? misch(f.akzent, f.schrift, (ueber ? .14 : 0) + (druck ? .12 : 0)) : misch(ueber ? f.sanft : f.feld, f.akzent, druck ? .12 : 0), schrift = haupt ? f.auf : f.schrift, rand = haupt ? grund : f.linie;
    if (!an) { grund = deck(f.linie, .55); schrift = deck(f.matt, .7); rand = Qt::transparent; }
    const QRectF r = QRectF(o->rect).adjusted(.5, .5, -.5, -.5); q->save(); q->setRenderHint(QPainter::Antialiasing);
    if (!flach || ueber || druck) { q->setPen(flach ? QColor(Qt::transparent) : rand); q->setBrush(grund); q->drawRoundedRect(r, 7, 7); }
    if (an && o->state & QStyle::State_HasFocus && o->state & QStyle::State_KeyboardFocusChange) { q->setPen(QPen(haupt ? f.auf : f.akzent, haupt ? 1.5 : 2)); q->setBrush(Qt::NoBrush); const qreal e = haupt ? 3 : .5; q->drawRoundedRect(r.adjusted(e, e, -e, -e), haupt ? 4.5 : 7, haupt ? 4.5 : 7); }
    const QFont s = knopfschrift(w); q->setFont(s); const QFontMetrics fm(s); const bool bild = mit_bild(o), menue = o->features & QStyleOptionButton::HasMenu; const int tb = o->text.isEmpty() ? 0 : fm.size(Qt::TextShowMnemonic, o->text).width(), bb = bild ? o->iconSize.width() : 0, pb = menue ? 18 : 0, luecke = bild && tb ? 6 : 0;
    int x = o->rect.left() + qMax(4, (o->rect.width() - tb - bb - luecke - pb) / 2); const int my = o->rect.top() + o->rect.height() / 2; const bool rtl = o->direction == Qt::RightToLeft; auto rand2 = [&](const QRect &a) { return QStyle::visualRect(o->direction, o->rect, a); };
    if (bild) { o->icon.paint(q, rand2(QRect(QPoint(x, my - o->iconSize.height() / 2), o->iconSize)), Qt::AlignCenter, !an ? QIcon::Disabled : haupt ? QIcon::Selected : QIcon::Normal, o->state & QStyle::State_On ? QIcon::On : QIcon::Off); x += bb + luecke; }
    if (tb) { q->setPen(schrift); const bool kuerzel = !w || w->style()->styleHint(QStyle::SH_UnderlineShortcut, o, w); q->drawText(rand2(QRect(x, o->rect.top(), qMin(tb, o->rect.right() - x - 2) + 1, o->rect.height())), (rtl ? Qt::AlignRight : Qt::AlignLeft) | Qt::AlignVCenter | (kuerzel ? Qt::TextShowMnemonic : Qt::TextHideMnemonic), o->text); x += tb; }
    if (menue) { q->setPen(QPen(schrift, 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin)); const QRectF p = rand2(QRect(x + 7, my - 5, 11, 11)); q->drawPolyline(QPolygonF{{p.left() + 1.5, p.top() + 3.5}, {p.center().x(), p.top() + 7.5}, {p.right() - 1.5, p.top() + 3.5}}); }
    q->restore();
}
// Grund eines Textfelds: unten ein Strich, mit der Eingabemarke darin in der Akzentfarbe
inline void feld(const QRect &aussen, bool an, bool fokus, QPainter *q)
{
    const Farben f = farben(QGuiApplication::palette()); const QRectF r(aussen); const qreal dick = fokus && an ? 2 : 1; q->save(); q->setRenderHint(QPainter::Antialiasing); q->setPen(Qt::NoPen);
    q->setBrush(f.linie); q->drawRoundedRect(r, 8, 8); q->save(); q->setClipRect(QRectF(r.left(), r.bottom() - 8, r.width(), 8), Qt::IntersectClip); q->setBrush(!an ? f.linie : fokus ? f.akzent : misch(f.linie, f.matt, .55)); q->drawRoundedRect(r, 8, 8); q->setBrush(f.linie); q->setClipRect(QRectF(r.left(), r.bottom() - 8, r.width(), 8 - dick), Qt::IntersectClip); q->drawRoundedRect(r.adjusted(0, 0, 0, -dick), 8, 8); q->restore();
    q->setBrush(an ? f.feld : f.karte); q->drawRoundedRect(r.adjusted(1, 1, -1, -dick), 7, 7); q->restore();
}
inline void kaestchen(const QStyleOption *o, QPainter *q, bool rund)
{
    const Farben f = farben(QGuiApplication::palette()); const bool an = o->state & QStyle::State_Enabled, voll = o->state & QStyle::State_On, halb = o->state & QStyle::State_NoChange, ueber = an && o->state & QStyle::State_MouseOver, fokus = o->state & QStyle::State_HasFocus && o->state & QStyle::State_KeyboardFocusChange;
    QRectF r(0, 0, 18, 18); r.moveCenter(QRectF(o->rect).center()); const qreal e = rund ? 9 : 5; q->save(); q->setRenderHint(QPainter::Antialiasing); if (!an) q->setOpacity(.45); const bool gefuellt = voll || halb;
    q->setPen(QPen(gefuellt || ueber || fokus ? f.akzent : f.matt, fokus ? 2.2 : 1.5)); q->setBrush(gefuellt ? f.akzent : f.feld); q->drawRoundedRect(r.adjusted(.75, .75, -.75, -.75), e - .75, e - .75);
    if (voll && rund) { q->setPen(Qt::NoPen); q->setBrush(f.auf); q->drawEllipse(r.center(), 4, 4); } else if (voll || halb) { q->setPen(QPen(f.auf, 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin)); if (halb) q->drawLine(QPointF(r.left() + 5, r.center().y()), QPointF(r.right() - 5, r.center().y())); else q->drawPolyline(QPolygonF{{r.left() + 5, r.top() + 9.4}, {r.left() + 7.8, r.top() + 12.2}, {r.left() + 13.2, r.top() + 6.4}}); }
    q->restore();
}
// Zahlenfeld mit Pfeilen
inline void zahl(const QStyleOptionSpinBox *o, QPainter *q)
{
    const bool an = o->state & QStyle::State_Enabled; feld(o->rect, an, o->state & QStyle::State_HasFocus, q); if (o->buttonSymbols == QAbstractSpinBox::NoButtons) return; const Farben f = farben(QGuiApplication::palette()); q->save(); q->setRenderHint(QPainter::Antialiasing);
    const QRectF p = QStyle::visualRect(o->direction, o->rect, QRect(o->rect.right() - 23, o->rect.center().y() - 8, 11, 17)); auto pfeil = [&](qreal y, qreal h, bool geht, bool aktiv) { q->setPen(QPen(deck(aktiv ? f.akzent : f.matt, an && geht ? 1 : .4), 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin)); q->drawPolyline(QPolygonF{{p.left() + 1.5, y}, {p.center().x(), y + h}, {p.right() - 1.5, y}}); };
    const bool ueber = o->state & QStyle::State_MouseOver; pfeil(p.top() + 5, -4, o->stepEnabled & QAbstractSpinBox::StepUpEnabled, ueber && o->activeSubControls == QStyle::SC_SpinBoxUp); pfeil(p.bottom() - 5, 4, o->stepEnabled & QAbstractSpinBox::StepDownEnabled, ueber && o->activeSubControls == QStyle::SC_SpinBoxDown); q->restore();
}
inline void auswahl(const QStyleOptionComboBox *o, QPainter *q)
{
    const bool an = o->state & QStyle::State_Enabled; feld(o->rect, an, o->state & QStyle::State_HasFocus, q); const Farben f = farben(QGuiApplication::palette()); q->save(); q->setRenderHint(QPainter::Antialiasing); q->setPen(QPen(deck(f.matt, an ? 1 : .5), 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    const QRectF p = QStyle::visualRect(o->direction, o->rect, QRect(o->rect.right() - 23, o->rect.center().y() - 5, 11, 11)); q->drawPolyline(QPolygonF{{p.left() + 1, p.top() + 3.5}, {p.center().x(), p.top() + 8}, {p.right() - 1, p.top() + 3.5}}); q->restore();
}
}
