// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// arbeitsplatz:/ – Übersicht aller Laufwerke in Dolphin, wie „Dieser PC“. Was darin steht, bestimmt suissetux-aktion (Rust); hier wird es nur an KIO weitergereicht.
// C++, weil KIO solche Ordner nur als Qt-Modul lädt.
#include <KIO/Global>
#include <KIO/UDSEntry>
#include <KIO/WorkerBase>
#include <QCoreApplication>
#include <QEventLoop>
#include <QProcess>
#include <QTimer>
#include <QUrl>
#include <Solid/Device>
#include <Solid/StorageAccess>
#include <sys/stat.h>
using KIO::UDSEntry;
using KIO::WorkerResult;

struct Laufwerk {
    QString kennung, name, symbol, adresse;
    qlonglong byte;
};

class Arbeitsplatz : public KIO::WorkerBase {
public:
    Arbeitsplatz(const QByteArray &pool, const QByteArray &app) : WorkerBase(QByteArrayLiteral("arbeitsplatz"), pool, app) {}

    WorkerResult listDir(const QUrl &url) override {
        const QString k = kennung(url);
        if (!k.isEmpty()) {
            QUrl ziel;
            const WorkerResult r = oeffnen(k, ziel);
            if (r.success()) redirection(ziel);
            return r;
        }
        const QList<Laufwerk> v = lesen();
        if (v.isEmpty()) return WorkerResult::fail(KIO::ERR_CANNOT_ENTER_DIRECTORY, url.toDisplayString());
        for (const Laufwerk &l : v) {
            UDSEntry e = eintrag(l);
            if (l.kennung.isEmpty()) e.replace(UDSEntry::UDS_NAME, QStringLiteral("."));
            listEntry(e);
        }
        return WorkerResult::pass();
    }
    WorkerResult stat(const QUrl &url) override {
        const QString k = kennung(url);
        for (const Laufwerk &l : lesen())
            if (l.kennung == k) {
                statEntry(eintrag(l));
                return WorkerResult::pass();
            }
        return WorkerResult::fail(KIO::ERR_DOES_NOT_EXIST, url.toDisplayString());
    }
    WorkerResult mimetype(const QUrl &) override {
        mimeType(QStringLiteral("inode/directory"));
        return WorkerResult::pass();
    }

private:
    static QString kennung(const QUrl &url) { return url.path().section(QLatin1Char('/'), 0, -1, QString::SectionSkipEmpty); }
    // Die erste Zeile ist der Ordner selbst
    static QList<Laufwerk> lesen() {
        QProcess p;
        p.start(QStringLiteral("/usr/bin/suissetux-aktion"), {QStringLiteral("arbeitsplatz")}, QIODevice::ReadOnly);
        QList<Laufwerk> aus;
        if (!p.waitForFinished(8000)) return aus;
        const QStringList zeilen = QString::fromUtf8(p.readAllStandardOutput()).split(QLatin1Char('\n'), Qt::SkipEmptyParts);
        for (const QString &z : zeilen) {
            const QStringList f = z.split(QLatin1Char('\t'));
            if (f.size() == 5) aus.append({f[0], f[1], f[2], f[3], f[4].toLongLong()});
        }
        return aus;
    }
    static UDSEntry eintrag(const Laufwerk &l) {
        UDSEntry e;
        e.fastInsert(UDSEntry::UDS_NAME, l.kennung.isEmpty() ? QStringLiteral("/") : l.kennung);
        e.fastInsert(UDSEntry::UDS_DISPLAY_NAME, l.name);
        e.fastInsert(UDSEntry::UDS_ICON_NAME, l.symbol);
        e.fastInsert(UDSEntry::UDS_FILE_TYPE, S_IFDIR);
        e.fastInsert(UDSEntry::UDS_ACCESS, 0500);
        e.fastInsert(UDSEntry::UDS_MIME_TYPE, QStringLiteral("inode/directory"));
        if (l.byte > 0) e.fastInsert(UDSEntry::UDS_SIZE, l.byte);
        if (!l.adresse.isEmpty()) {
            const QUrl u(l.adresse);
            e.fastInsert(UDSEntry::UDS_TARGET_URL, u.toString());
            e.fastInsert(UDSEntry::UDS_LOCAL_PATH, u.toLocalFile());
        }
        return e;
    }
    // Noch nicht eingehängt: Solid hängt ein und fragt bei Bedarf nach dem Passwort des Laufwerks, genau wie die Seitenleiste von Dolphin
    static WorkerResult oeffnen(const QString &k, QUrl &ziel) {
        for (const Laufwerk &l : lesen())
            if (l.kennung == k && !l.adresse.isEmpty()) {
                ziel = QUrl(l.adresse);
                return WorkerResult::pass();
            }
        QString udi = k;
        udi.replace(QLatin1Char('-'), QLatin1String("_2d"));
        Solid::Device g(QLatin1String("/org/freedesktop/UDisks2/block_devices/") + udi);
        auto *z = g.isValid() ? g.as<Solid::StorageAccess>() : nullptr;
        if (!z) return WorkerResult::fail(KIO::ERR_DOES_NOT_EXIST, k);
        QString grund;
        bool gut = z->isAccessible(), abgebrochen = false;
        if (!gut) {
            QEventLoop w;
            QObject::connect(z, &Solid::StorageAccess::setupDone, &w, [&](Solid::ErrorType f, const QVariant &text, const QString &) {
                gut = f == Solid::NoError;
                abgebrochen = f == Solid::UserCanceled;
                grund = text.toString();
                w.quit();
            });
            QTimer::singleShot(180000, &w, &QEventLoop::quit);
            if (z->setup()) w.exec();
        }
        if (gut && !z->filePath().isEmpty()) {
            ziel = QUrl::fromLocalFile(z->filePath());
            return WorkerResult::pass();
        }
        return abgebrochen ? WorkerResult::fail(KIO::ERR_USER_CANCELED, QString()) : WorkerResult::fail(KIO::ERR_WORKER_DEFINED, grund.isEmpty() ? g.displayName() : grund);
    }
};

class Anmeldung : public QObject {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID "org.kde.kio.worker.arbeitsplatz" FILE "arbeitsplatz.json")
};

extern "C" Q_DECL_EXPORT int kdemain(int argc, char **argv) {
    QCoreApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("kio_arbeitsplatz"));
    if (argc != 4) return 1;
    Arbeitsplatz a(argv[2], argv[3]);
    a.dispatchLoop();
    return 0;
}
#include "arbeitsplatz.moc"
