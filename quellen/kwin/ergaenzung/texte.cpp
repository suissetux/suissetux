// SuisseTux: Die Übersetzungen der HDR-Kalibrierung liegen neben ihr. Unter /usr/share/locale steht die ältere Fassung von Debian, mit anderen Sätzen.
// SPDX-License-Identifier: GPL-2.0-or-later
#include <KLocalizedString>
#include <QCoreApplication>
static void texte() { KLocalizedString::addDomainLocaleDir("hdrcalibrator", QStringLiteral(TEXTE)); }
Q_COREAPP_STARTUP_FUNCTION(texte)
