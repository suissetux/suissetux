// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Was für ein Laufwerk ist das? Solid übergeht unsere Angabe „HintIconName“ aus udev (fragt eine Qt-Eigenschaft statt UDisks) und zeigt jedes USB-Laufwerk als Stick.
// Hier wird sie richtig gelesen. Bestimmt wird die Art nur an einer Stelle: `kern::laufwerk` in Rust, über `laufwerkart` und udev.
#pragma once
#include <QIcon>
#include <QLocale>
#include <Solid/Device>
#include <Solid/GenericInterface>
#include <Solid/StorageDrive>
#include <Solid/StorageVolume>

namespace Laufwerksart {
inline QString angabe(const Solid::Device &d, const char *k) { const auto *g = d.as<Solid::GenericInterface>(); return g ? g->property(QLatin1String(k)).toString() : QString(); }
inline QString symbol(const Solid::Device &d) { const QString h = angabe(d, "HintIconName"); return !h.isEmpty() && QIcon::hasThemeIcon(h) ? h : d.icon(); }
inline QString wort(const QString &symbol)
{
    static const struct { const char *symbol, *de, *en, *fr, *it; } W[] = {
        {"drive-harddisk-external-ssd", "Externe SSD", "External SSD", "SSD externe", "SSD esterno"}, {"drive-harddisk-external", "Externe Festplatte", "External hard drive", "Disque dur externe", "Disco rigido esterno"},
        {"drive-removable-media", "USB-Stick", "USB stick", "Clé USB", "Chiavetta USB"}, {"media-flash-sd-mmc", "Speicherkarte", "Memory card", "Carte mémoire", "Scheda di memoria"}};
    const QString s = QLocale().uiLanguages().value(0).left(2); for (const auto &w : W) if (symbol == QLatin1String(w.symbol)) return QString::fromUtf8(s == QLatin1String("en") ? w.en : s == QLatin1String("fr") ? w.fr : s == QLatin1String("it") ? w.it : w.de);
    return {};
}
// Mit Beschriftung bleibt sie stehen; sonst „Externe SSD PSSD T7“ statt „1.8 TiB Wechselmedium“
inline QString name(const Solid::Device &d)
{
    const QString w = wort(angabe(d, "HintIconName")); if (w.isEmpty()) return d.displayName();
    if (const auto *v = d.as<Solid::StorageVolume>(); v && !v->label().isEmpty()) return d.displayName();
    const QString teil = angabe(d, "Name"); if (!teil.isEmpty() && !QStringList{QStringLiteral("Basic data partition"), QStringLiteral("Microsoft basic data"), QStringLiteral("primary")}.contains(teil)) return d.displayName();
    Solid::Device p = d; for (int i = 0; i < 4 && p.isValid() && !p.is<Solid::StorageDrive>(); ++i) p = p.parent();
    const QString m = p.isValid() ? p.product().simplified() : QString(); return m.isEmpty() ? w : w + u' ' + m;
}
}
