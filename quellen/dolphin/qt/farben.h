// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Farben des Entwurfs (Designs/11-rechtsklick-menues), hell und dunkel nach dem Farbschema des Programms. Im gewählten Design kommen sie aus dem Farbschema.
#pragma once
#include <QGuiApplication>
#include <QPalette>
#include <QSettings>
#include <QStandardPaths>
struct Farben { bool dunkel; QColor karte, schrift, matt, linie, akzent, sanft, rot, feld, auf, rand; int dick; };
inline Farben farben(const QPalette &p = QGuiApplication::palette())
{
    const bool dunkel = p.color(QPalette::Window).lightness() < 128; const QColor akzent = p.color(QPalette::Active, QPalette::Highlight);
    Farben f = dunkel ? Farben{true, 0x292B31, 0xF4F5F7, 0xB9BDC7, 0x3D4048, 0x6CB1FF, 0x37465C, 0xFF9A92, 0x22242A, 0x0A1A2E, 0x3D4048, 1}
                      : Farben{false, 0xFFFFFF, 0x1B1B1F, 0x555963, 0xE1E3E8, 0x0B5FCC, 0xE3EDFB, 0xB3261E, 0xF7F8FA, 0xFFFFFF, 0xE1E3E8, 1};
    // Mit dem Grunddesign bleibt es genau beim Entwurf. Dunkel markiert sein Farbschema in „sanft“, nicht im Akzent.
    if (!akzent.isValid() || akzent.rgb() == f.akzent.rgb() || akzent.rgb() == f.sanft.rgb()) return f;
    const auto misch = [](const QColor &a, const QColor &b, double t) { return QColor::fromRgbF(a.redF() + (b.redF() - a.redF()) * t, a.greenF() + (b.greenF() - a.greenF()) * t, a.blueF() + (b.blueF() - a.blueF()) * t); };
    f.karte = p.color(QPalette::Active, QPalette::Base); f.feld = p.color(QPalette::Active, QPalette::Window); f.schrift = p.color(QPalette::Active, QPalette::Text); f.matt = misch(f.schrift, f.karte, dunkel ? .27 : .28);
    f.akzent = akzent; f.auf = p.color(QPalette::Active, QPalette::HighlightedText); f.linie = misch(f.karte, f.schrift, dunkel ? .13 : .12); f.sanft = misch(f.karte, akzent, dunkel ? .2 : .12);
    // Umrandung, Linie und Weich stehen genau im Farbschema, aber nicht in der Palette; einmal je Design nachgelesen
    static struct { QRgb akzent = 0, grund = 0; QColor rand, linie, matt, sanft; } m;
    if (m.akzent != akzent.rgb() || m.grund != f.feld.rgb()) {
        const QSettings k(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/kdeglobals"), QSettings::IniFormat);
        const auto farbe = [&](const QString &n) { const QStringList w = k.value(n).toStringList(); return w.size() < 3 ? QColor() : QColor(w[0].toInt(), w[1].toInt(), w[2].toInt()); };
        m = {}; if (const QColor a = farbe(QStringLiteral("Colors:Selection/BackgroundNormal")); a.isValid() && a.rgb() == akzent.rgb()) m = {akzent.rgb(), f.feld.rgb(), farbe(QStringLiteral("WM/frame")), farbe(QStringLiteral("WM/inactiveFrame")), farbe(QStringLiteral("Colors:View/ForegroundInactive")), farbe(QStringLiteral("Colors:Button/BackgroundAlternate"))};
    }
    if (m.linie.isValid()) f.linie = m.linie;
    if (m.matt.isValid()) f.matt = m.matt;
    if (m.sanft.isValid()) f.sanft = m.sanft;
    f.rand = f.linie; if (m.rand.isValid()) { f.rand = m.rand; f.dick = 2; }
    return f;
}
// Eine Aktion mit dieser Eigenschaft wird rot geschrieben
inline constexpr char ROT[] = "suissetuxRot";
