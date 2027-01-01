// SuisseTux: fragt nach dem Passwort, wenn Dolphin ein verschlüsseltes Laufwerk öffnet.
// Solid ruft dafür das kded-Modul „soliduiserver“. Es steckt sonst in plasma-workspace, das SuisseTux nicht mitbringt. Gleiche Schnittstelle, gleiche Ablage in KWallet.
// C++, weil kded nur solche Module lädt. Nach soliduiserver.cpp von KDE (2005–2014 Jean-Remy Falleri, Kevin Ottens, Alexis Ménard, Lukas Tinkl).  SPDX-License-Identifier: LGPL-2.0-only
#include <KDEDModule>
#include <KPasswordDialog>
#include <KPluginFactory>
#include <KWallet>
#include <KWindowSystem>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QHash>
#include <QIcon>
#include <QLocale>
#include <QPointer>
#include <QWindow>
#include <Solid/Device>
#include <Solid/StorageVolume>
#include <memory>
#include "laufwerksart.h"
static const QString ORDNER = QStringLiteral("SolidLuks");
static QString frage(const QString &name) {
    const QString s = QLocale().uiLanguages().value(0).left(2);
    const char *t = s == QLatin1String("fr") ? "« %1 » est chiffré. Saisissez le mot de passe pour l’ouvrir." : s == QLatin1String("it") ? "«%1» è cifrato. Inserisca la password per aprirlo." : s == QLatin1String("en") ? "“%1” is encrypted. Enter the password to open it." : "„%1“ ist verschlüsselt. Zum Öffnen das Passwort eingeben.";
    return QString::fromUtf8(t).arg(name);
}
static std::unique_ptr<KWallet::Wallet> brieftasche(WId w) { return std::unique_ptr<KWallet::Wallet>(KWallet::Wallet::isEnabled() ? KWallet::Wallet::openWallet(KWallet::Wallet::LocalWallet(), w) : nullptr); }

class SolidUiServer : public KDEDModule {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.SolidUiServer")
    QHash<QString, QPointer<KPasswordDialog>> offen;
public:
    SolidUiServer(QObject *eltern, const QList<QVariant> &) : KDEDModule(eltern) {}
public Q_SLOTS:
    Q_SCRIPTABLE void showPassphraseDialog(const QString &udi, const QString &dienst, const QString &objekt, uint fenster, const QString &) {
        const QString marke = dienst + u':' + udi; if (auto d = offen.value(marke)) { d->activateWindow(); return; }
        const Solid::Device g(udi); QString name = Laufwerksart::name(g); if (name.isEmpty()) name = (g.vendor() + u' ' + g.product()).trimmed(); QString uuid; if (auto *v = g.as<Solid::StorageVolume>()) uuid = v->uuid();
        auto *d = new KPasswordDialog(nullptr, uuid.isEmpty() ? KPasswordDialog::NoFlags : KPasswordDialog::ShowKeepPassword); d->setAttribute(Qt::WA_DeleteOnClose); d->setPrompt(frage(name)); d->setIcon(QIcon::fromTheme(Laufwerksart::symbol(g))); offen[marke] = d;
        if (!uuid.isEmpty()) if (auto w = brieftasche(fenster); w && w->hasFolder(ORDNER) && w->setFolder(ORDNER)) { QString p; if (w->readPassword(uuid, p) == 0 && !p.isEmpty()) { d->setKeepPassword(true); d->setPassword(p); } }
        // Auch „Abbrechen“ meldet sich, mit leerem Passwort; sonst wartet Dolphin weiter
        auto antwort = [this, marke, dienst, objekt](const QString &p) { offen.remove(marke); auto m = QDBusMessage::createMethodCall(dienst, objekt, QString(), QStringLiteral("passphraseReply")); m << p; return QDBusConnection::sessionBus().call(m).type() != QDBusMessage::ErrorMessage; };
        connect(d, &KPasswordDialog::gotPassword, this, [antwort, uuid](const QString &p, bool merken) { if (!antwort(p) || !merken || uuid.isEmpty()) return; if (auto w = brieftasche(0); w && (w->hasFolder(ORDNER) || w->createFolder(ORDNER)) && w->setFolder(ORDNER)) w->writePassword(uuid, p); });
        connect(d, &KPasswordDialog::rejected, this, [antwort] { antwort(QString()); });
        d->setAttribute(Qt::WA_NativeWindow, true); if (fenster) KWindowSystem::setMainWindow(d->windowHandle(), fenster); d->show(); d->raise(); d->activateWindow();
    }
};
K_PLUGIN_CLASS_WITH_JSON(SolidUiServer, "soliduiserver.json")
#include "laufwerk.moc"
