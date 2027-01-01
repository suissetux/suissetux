// SuisseTux: Funktionen, die libkscreen 6.8 nicht mehr hat, die Programme von Debian (kscreen 6.3: Dienst in kded, Anzeige für Win+P) aber aufrufen.
// Ohne sie stürzte kded in der neuen Sitzung ab. Verhalten wie in 6.3.6. Die Namen sind fest vorgegeben, weil die Kopfdateien sie nicht mehr kennen.
// SPDX-License-Identifier: LGPL-2.1-or-later
#include "config.h"
#include "output.h"
#include <QCryptographicHash>
#include <QStringList>
#include <algorithm>
#define NAME(n) asm(n) __attribute__((visibility("default"), used))
namespace alt {
/// backends/kwayland/waylandconfig.cpp: beschreibbar, Skalierung je Bildschirm, Drehung, Tablet-Modus, Spiegeln, sofort wirksam, Skalierung für X11
int faehigkeiten(const KScreen::Config *) NAME("_ZNK7KScreen6Config17supportedFeaturesEv");
int faehigkeiten(const KScreen::Config *) { return FAEHIGKEITEN; }
QString abdruck(const KScreen::Config *) NAME("_ZNK7KScreen6Config20connectedOutputsHashEv");
QString abdruck(const KScreen::Config *c) {
    QStringList l; const auto v = c->connectedOutputs(); for (const auto &o : v) l << o->hash(); std::sort(l.begin(), l.end());
    return QString::fromLatin1(QCryptographicHash::hash(l.join(QString()).toLatin1(), QCryptographicHash::Md5).toHex());
}
/// Das Protokoll von kscreen war nur mit KSCREEN_LOGGING an. Hier schreibt es nichts
struct Protokoll { virtual ~Protokoll() = default; void *d = nullptr; };
Protokoll *protokoll() NAME("_ZN7KScreen3Log8instanceEv");
Protokoll *protokoll() { static Protokoll p; return &p; }
void zusammenhang(Protokoll *, const QString &) NAME("_ZN7KScreen3Log10setContextERK7QString");
void zusammenhang(Protokoll *, const QString &) {}
void schreiben(const QString &, const QString &) NAME("_ZN7KScreen3Log3logERK7QStringS3_");
void schreiben(const QString &, const QString &) {}
/// Der Hauptbildschirm ist seit Plasma 5.27 der mit dem Rang 1; diese beiden Namen hat erst libkscreen 6.8 gestrichen
bool haupt(const KScreen::Output *) NAME("_ZNK7KScreen6Output9isPrimaryEv");
bool haupt(const KScreen::Output *o) { return o->isEnabled() && o->priority() == 1; }
void haupt_setzen(KScreen::Config *, const KScreen::OutputPtr &) NAME("_ZN7KScreen6Config16setPrimaryOutputERK14QSharedPointerINS_6OutputEE");
void haupt_setzen(KScreen::Config *c, const KScreen::OutputPtr &o) { if (o) c->setOutputPriority(o, 1); }
}
