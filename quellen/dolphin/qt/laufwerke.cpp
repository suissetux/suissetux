// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Richtige Symbole und Namen für Laufwerke in der Seitenleiste von Dolphin und in allen KDE-Dateidialogen.
// Die Seitenleiste (KIOFileWidgets) fragt `Solid::Device::icon()` und `displayName()`. Diese Aufrufe gehen hier über `laufwerksart.h`. Umgelenkt wird nur im laufenden Programm:
// Keine Datei von Debian wird verändert, Updates bleiben unberührt, und passt etwas nicht mehr zusammen, bleibt es einfach beim alten Symbol. C++, weil beides C++-Schnittstellen sind.
// Dazu kommen im Rechtsklick-Menü der Seitenleiste „Laufwerke“ (statt der Partitionsverwaltung von KDE) und „Netzlaufwerk verbinden …“.
#include "laufwerksart.h"
#include <KFilePlacesModel>
#include <KFilePlacesView>
#include <QDBusObjectPath>
#include <QMenu>
#include <QProcess>
#include <QStandardPaths>
#include <Solid/Block>
#include <Solid/NetworkShare>
#include <Solid/StorageAccess>
#include <Solid/Predicate>
#include <elf.h>
#include <link.h>
#include <string_view>
#include <sys/mman.h>
#include <unistd.h>

static QString symbol(const Solid::Device *d) { return Laufwerksart::symbol(*d); }
static QString name(const Solid::Device *d) { return Laufwerksart::name(*d); }
// Ein geöffnetes verschlüsseltes Laufwerk nennt UDisks zweimal, als Hülle und als Inhalt. In der Seitenleiste genügt die Hülle: Sie war schon vorher da, zeigt den Platz und wirft alles zusammen aus.
static bool doppelt(const Solid::Device &d)
{
    const auto *g = d.as<Solid::GenericInterface>(); const QString h = g ? g->property(QStringLiteral("CryptoBackingDevice")).value<QDBusObjectPath>().path() : QString(); if (h.size() < 2) return false;
    const Solid::Device huelle(h); const auto *v = huelle.as<Solid::StorageVolume>(); const auto *a = huelle.as<Solid::GenericInterface>(); return v && a && !v->isIgnored() && !a->property(QStringLiteral("HintSystem")).toBool();
}
// Ein verbundenes Handy steht schon mit seinem Namen da (KDE Connect). Was KDE Connect dafür unter `/run/user` einhängt, erschiene daneben ein zweites Mal, mit der Kennung als Namen.
static bool handy(const Solid::Device &d) { const auto *z = d.is<Solid::NetworkShare>() ? d.as<Solid::StorageAccess>() : nullptr; return z && z->filePath().startsWith(QStringLiteral("/run/user/%1/").arg(getuid())); }
static bool weg(const Solid::Device &d) { return doppelt(d) || handy(d); }
static bool passt(const Solid::Predicate *p, const Solid::Device &d) { return p->matches(d) && !weg(d); }
static QList<Solid::Device> liste(const Solid::Predicate &p, const QString &eltern) { auto l = Solid::Device::listFromQuery(p, eltern); l.removeIf(weg); return l; }

// ---- Rechtsklick-Menü der Seitenleiste ----
static QString text(const char *de, const char *fr, const char *it, const char *en) { const QString s = QLocale().uiLanguages().value(0).left(2); return QString::fromUtf8(s == QLatin1String("fr") ? fr : s == QLatin1String("it") ? it : s == QLatin1String("de") ? de : en); }
static bool fest(Solid::Device d) { for (int i = 0; i < 5 && d.isValid(); ++i, d = d.parent()) if (const auto *l = d.as<Solid::StorageDrive>()) return !l->isRemovable() && !l->isHotpluggable(); return true; }
static void menue(KFilePlacesView *v, const QModelIndex &i, QMenu *m)
{
    const auto *orte = qobject_cast<KFilePlacesModel *>(v->model()); if (!orte) return;
    const auto dazu = [m](const QString &symbol, const QString &t, const QString &prog, const QStringList &p) { auto *a = new QAction(QIcon::fromTheme(symbol), t, m); QObject::connect(a, &QAction::triggered, a, [prog, p] { QProcess::startDetached(prog, p); }); m->addSeparator(); m->addAction(a); m->addSeparator(); };
    if (i.isValid() && orte->isDevice(i)) {
        // Die Zeile von KDE gibt es nur, wenn die Partitionsverwaltung installiert ist
        for (QAction *a : m->actions()) if (a->icon().name() == QLatin1String("partitionmanager")) a->setVisible(false);
        const Solid::Device d = orte->deviceForIndex(i); const auto *b = d.as<Solid::Block>(); const QString prog = QStandardPaths::findExecutable(QStringLiteral("gnome-disks"));
        if (b && !b->device().isEmpty() && !prog.isEmpty()) dazu(QStringLiteral("org.gnome.DiskUtility"), fest(d) ? text("In „Laufwerke“ zeigen …", "Afficher dans « Disques »…", "Mostra in «Dischi»…", "Show in “Disks”…") : text("Formatieren und verwalten …", "Formater et gérer…", "Formatta e gestisci…", "Format and manage…"), prog, {QStringLiteral("--block-device"), b->device()});
        return;
    }
    // Am Eintrag „Netzwerk“ und an der Überschrift darüber (dort nennt KDE keinen Eintrag)
    const QModelIndex hier = i.isValid() ? i : v->indexAt(v->mapFromGlobal(QCursor::pos())); const QString prog = QStandardPaths::findExecutable(QStringLiteral("suissetux-netzlaufwerk"));
    if (!prog.isEmpty() && orte->url(hier).scheme() == QLatin1String("remote")) dazu(QStringLiteral("suissetux-netzlaufwerk"), text("Netzlaufwerk verbinden …", "Connecter un lecteur réseau…", "Connetti unità di rete…", "Connect network drive…"), prog, {});
}
static int modul(dl_phdr_info *i, size_t, void *)
{
    if (!i->dlpi_name || !std::string_view(i->dlpi_name).ends_with("/libKF6KIOFileWidgets.so.6")) return 0;
    const Elf64_Dyn *dyn = nullptr; for (int n = 0; n < i->dlpi_phnum; ++n) if (i->dlpi_phdr[n].p_type == PT_DYNAMIC) dyn = reinterpret_cast<const Elf64_Dyn *>(i->dlpi_addr + i->dlpi_phdr[n].p_vaddr);
    const Elf64_Rela *rel = nullptr; const Elf64_Sym *sym = nullptr; const char *str = nullptr; size_t groesse = 0; auto ort = [&](Elf64_Addr a) { return a < i->dlpi_addr ? a + i->dlpi_addr : a; };
    for (; dyn && dyn->d_tag != DT_NULL; ++dyn) switch (dyn->d_tag) {
        case DT_JMPREL: rel = reinterpret_cast<const Elf64_Rela *>(ort(dyn->d_un.d_ptr)); break; case DT_PLTRELSZ: groesse = dyn->d_un.d_val; break;
        case DT_SYMTAB: sym = reinterpret_cast<const Elf64_Sym *>(ort(dyn->d_un.d_ptr)); break; case DT_STRTAB: str = reinterpret_cast<const char *>(ort(dyn->d_un.d_ptr)); break; default: break;
    }
    if (!rel || !sym || !str) return 1;
    const long seite = sysconf(_SC_PAGESIZE);
    for (size_t n = 0; n < groesse / sizeof(Elf64_Rela); ++n) {
        const std::string_view s(str + sym[ELF64_R_SYM(rel[n].r_info)].st_name); void *neu = s == "_ZNK5Solid6Device4iconEv" ? reinterpret_cast<void *>(&symbol) : s == "_ZNK5Solid6Device11displayNameEv" ? reinterpret_cast<void *>(&name)
            : s == "_ZNK5Solid9Predicate7matchesERKNS_6DeviceE" ? reinterpret_cast<void *>(&passt) : s == "_ZN5Solid6Device13listFromQueryERKNS_9PredicateERK7QString" ? reinterpret_cast<void *>(&liste) : nullptr;
        if (!neu || ELF64_R_TYPE(rel[n].r_info) != R_X86_64_JUMP_SLOT) continue;
        auto **platz = reinterpret_cast<void **>(i->dlpi_addr + rel[n].r_offset); void *blatt = reinterpret_cast<void *>(reinterpret_cast<uintptr_t>(platz) & ~uintptr_t(seite - 1));
        // Der Lader hat die Sprungtabelle nach dem Start schreibgeschützt; danach gilt der Schutz wieder
        if (mprotect(blatt, seite, PROT_READ | PROT_WRITE) == 0) { __atomic_store_n(platz, neu, __ATOMIC_RELEASE); mprotect(blatt, seite, PROT_READ); }
    }
    return 1;
}
extern "C" __attribute__((visibility("default"))) void suissetux_laufwerke_ansicht(QWidget *w)
{
    auto *v = qobject_cast<KFilePlacesView *>(w); if (!v || v->property("suissetuxMenue").toBool()) return; v->setProperty("suissetuxMenue", true);
    QObject::connect(v, &KFilePlacesView::contextMenuAboutToShow, v, [v](const QModelIndex &i, QMenu *m) { menue(v, i, m); });
}
extern "C" __attribute__((visibility("default"))) void suissetux_laufwerke_beginnen() { static bool erst = true; if (erst) { erst = false; dl_iterate_phdr(modul, nullptr); } }
