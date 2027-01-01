// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Ordnet das Rechtsklick-Menü von Dolphin nach dem Entwurf „Rechtsklick-Menüs“ um. Dolphin selbst bleibt das Paket von Debian.
// Dolphins eigene Aktionen werden nur ausgelöst, nie verändert. Passt etwas nicht, bleibt das Menü von Dolphin, wie es ist.
// Alles, was Dateien anfasst, macht das Rust-Programm suissetux-aktion. C++, weil KDE-Module nur so gehen (Ausnahme zur Rust-Regel).
#include "farben.h"
#include <KAbstractFileItemActionPlugin>
#include <KActionCollection>
#include <KActionMenu>
#include <KConfigGroup>
#include <KFileItemActions>
#include <KFileItemListProperties>
#include <KFilePlacesModel>
#include <KFilePlacesView>
#include <KFileUtils>
#include <KIO/JobUiDelegateFactory>
#include <KIO/ListJob>
#include <KIO/OpenUrlJob>
#include <KIO/RestoreJob>
#include <KJobWidgets>
#include <KNewFileMenu>
#include <KPluginFactory>
#include <KService>
#include <KSharedConfig>
#include <KXmlGuiWindow>
#include <QApplication>
#include <QDialog>
#include <QDockWidget>
#include <QFileInfo>
#include <QIconEngine>
#include <QKeyEvent>
#include <QLineEdit>
#include <QMenu>
#include <QPainter>
#include <QPointer>
#include <QProcess>
#include <QRegularExpression>
#include <QScreen>
#include <QSvgRenderer>
#include <QTemporaryFile>
#include <QTimer>
#include <QWidgetAction>
#include <functional>
#include <optional>

using namespace Qt::StringLiterals;
namespace {
const QString PROG = u"/usr/bin/suissetux-aktion"_s, NETZPROG = u"/usr/bin/suissetux-netzlaufwerk"_s, SYSPROG = u"/usr/bin/suisysteminfo"_s;
// Kurze Frage an unser Programm. Hängt es, etwa an einem toten Netzlaufwerk, geht es ohne Antwort weiter; aufgeräumt wird, sobald es wirklich weg ist, und Dolphin wartet nicht darauf
std::optional<QByteArray> fragen(const QStringList &a, int ms, const QByteArray &ein = {})
{
    auto *p = new QProcess; p->start(PROG, a); if (!ein.isEmpty()) p->write(ein); p->closeWriteChannel();
    if (p->waitForFinished(ms)) { const bool gut = p->exitStatus() == QProcess::NormalExit && p->exitCode() == 0; const QByteArray o = p->readAllStandardOutput(); delete p; return gut ? std::optional(o) : std::nullopt; }
    if (p->state() == QProcess::NotRunning) { delete p; return std::nullopt; }
    QObject::connect(p, &QProcess::finished, p, &QObject::deleteLater); p->kill(); return std::nullopt;
}
QByteArray liste(const QStringList &d) { QByteArray l; for (const QString &p : d) { l += p.toUtf8(); l += '\0'; } return l; }
// Aktion losschicken; sie läuft weiter, auch wenn Dolphin zugeht. Eine sehr lange Liste hätte in der Befehlszeile nicht Platz und geht über eine Datei
void losschicken(const QString &was, const QStringList &d)
{
    const QByteArray l = liste(d); if (l.size() < 500000) { QProcess::startDetached(PROG, QStringList{was, u"--"_s} + d); return; }
    QTemporaryFile f; if (!f.open() || f.write(l) != l.size() || !f.flush()) return;
    QProcess p; p.setProgram(PROG); p.setArguments({was, u"--liste"_s}); p.setStandardInputFile(f.fileName()); p.startDetached(); // kehrt erst zurück, wenn das Programm die Datei offen hat
}
/// Was unser Programm bekommt: Pfad auf diesem Computer, sonst die Adresse im Netz (nie mit Passwort)
QString angabe(const KFileItem &d) { const QString p = d.localPath(); return p.isEmpty() ? d.targetUrl().toString(QUrl::FullyEncoded | QUrl::RemovePassword) : p; }
// ---- Texte: Deutsch ist der Schlüssel, Reihenfolge fr, it, en; Sprachwahl wie im Desktop ----
int sprache()
{
    static const int s = [] {
        QString l; for (const char *v : {"LC_ALL", "LC_MESSAGES", "LANG"}) if (l = qEnvironmentVariable(v); !l.isEmpty()) break;
        if (l.isEmpty() || l.startsWith(u'C') || l.startsWith("POSIX"_L1)) return 3;
        for (const QString &w : (qEnvironmentVariable("LANGUAGE") + u':' + l).split(u':')) { const QString k = w.left(2); if (k == "de"_L1) return 0; if (k == "fr"_L1) return 1; if (k == "it"_L1) return 2; if (k == "en"_L1) return 3; }
        return 3;
    }();
    return s;
}
QString t(const char *de)
{
    static const QHash<QByteArray, QList<const char *>> T{
        {"Ausschneiden", {"Couper", "Taglia", "Cut"}}, {"Kopieren", {"Copier", "Copia", "Copy"}}, {"Umbenennen", {"Renommer", "Rinomina", "Rename"}}, {"Teilen", {"Partager", "Condividi", "Share"}}, {"Löschen", {"Supprimer", "Elimina", "Delete"}},
        {"Öffnen", {"Ouvrir", "Apri", "Open"}}, {"Öffnen mit", {"Ouvrir avec", "Apri con", "Open with"}}, {"Andere App wählen …", {"Choisir une autre app…", "Scegli un’altra app…", "Choose another app…"}}, {"Drucken", {"Imprimer", "Stampa", "Print"}},
        {"Als Hintergrund festlegen", {"Définir comme fond d’écran", "Imposta come sfondo", "Set as background"}}, {"Nach rechts drehen", {"Pivoter à droite", "Ruota a destra", "Rotate right"}},
        {"Hier entpacken", {"Extraire ici", "Estrai qui", "Extract here"}}, {"Komprimieren", {"Compresser", "Comprimi", "Compress"}}, {"Als ZIP", {"En ZIP", "Come ZIP", "As ZIP"}}, {"Als 7z", {"En 7z", "Come 7z", "As 7z"}}, {"Als ZIP mit Passwort …", {"En ZIP avec mot de passe…", "Come ZIP con password…", "As ZIP with password…"}},
        {"Pfad kopieren", {"Copier le chemin", "Copia percorso", "Copy path"}}, {"Deinstallieren", {"Désinstaller", "Disinstalla", "Uninstall"}}, {"Verknüpfung erstellen", {"Créer un lien", "Crea collegamento", "Create link"}}, {"Prüfsumme anzeigen", {"Afficher la somme de contrôle", "Mostra somma di controllo", "Show checksum"}},
        {"Mit Nextcloud teilen", {"Partager avec Nextcloud", "Condividi con Nextcloud", "Share with Nextcloud"}}, {"Mit ESET prüfen", {"Analyser avec ESET", "Controlla con ESET", "Check with ESET"}}, {"Im Netzwerk freigeben …", {"Partager sur le réseau…", "Condividi in rete…", "Share on the network…"}},
        {"Eigenschaften", {"Propriétés", "Proprietà", "Properties"}}, {"In neuem Tab öffnen", {"Ouvrir dans un nouvel onglet", "Apri in una nuova scheda", "Open in new tab"}}, {"In neuen Tabs öffnen", {"Ouvrir dans de nouveaux onglets", "Apri in nuove schede", "Open in new tabs"}}, {"In neuem Fenster öffnen", {"Ouvrir dans une nouvelle fenêtre", "Apri in una nuova finestra", "Open in new window"}},
        {"An Seitenleiste anheften", {"Épingler au panneau latéral", "Fissa alla barra laterale", "Pin to sidebar"}}, {"Terminal hier öffnen", {"Ouvrir un terminal ici", "Apri terminale qui", "Open terminal here"}},
        {"Ansicht", {"Affichage", "Vista", "View"}}, {"Grosse Symbole", {"Grandes icônes", "Icone grandi", "Large icons"}}, {"Liste", {"Liste", "Elenco", "List"}}, {"Details", {"Détails", "Dettagli", "Details"}}, {"Versteckte Dateien zeigen", {"Afficher les fichiers cachés", "Mostra file nascosti", "Show hidden files"}},
        {"Sortieren nach", {"Trier par", "Ordina per", "Sort by"}}, {"Name", {"Nom", "Nome", "Name"}}, {"Grösse", {"Taille", "Dimensione", "Size"}}, {"Typ", {"Type", "Tipo", "Type"}}, {"Änderungsdatum", {"Date de modification", "Data di modifica", "Date modified"}},
        {"Neu", {"Nouveau", "Nuovo", "New"}}, {"Aktualisieren", {"Actualiser", "Aggiorna", "Refresh"}}, {"Ordner", {"Dossier", "Cartella", "Folder"}}, {"Verknüpfung", {"Lien", "Collegamento", "Link"}}, {"Einfügen", {"Coller", "Incolla", "Paste"}}, {"Rückgängig", {"Annuler", "Annulla", "Undo"}},
        {"Per E-Mail senden", {"Envoyer par e-mail", "Invia per e-mail", "Send by email"}}, {"Wiederherstellen", {"Restaurer", "Ripristina", "Restore"}}, {"Alles wiederherstellen", {"Tout restaurer", "Ripristina tutto", "Restore all"}}, {"Papierkorb leeren …", {"Vider la corbeille…", "Svuota cestino…", "Empty trash…"}}, {"Endgültig löschen …", {"Supprimer définitivement…", "Elimina definitivamente…", "Delete permanently…"}},
        {"Ziel anzeigen", {"Afficher la cible", "Mostra destinazione", "Show target"}}, {"Entpacken nach …", {"Extraire vers…", "Estrai in…", "Extract to…"}}, {"Verknüpfung auf den Desktop", {"Lien sur le bureau", "Collegamento sul desktop", "Link on the desktop"}}, {"Netzlaufwerk verbinden …", {"Connecter un lecteur réseau…", "Connetti unità di rete…", "Connect network drive…"}},
    };
    const int s = sprache(); if (s == 0) return QString::fromUtf8(de); const auto z = T.constFind(de); return QString::fromUtf8(z == T.constEnd() ? de : z->at(s - 1));
}
// ---- Strichsymbole aus dem Entwurf (24er-Raster, Strich 1.8); die Farbe folgt Hell und Dunkel ----
#define SYM(n, d) constexpr char n[] = d;
SYM(FRISCH, "M20 12a8 8 0 1 1-2.5-5.8L20 9M20 4v5h-5") SYM(AUF, "M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5") SYM(MIT, "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM16.5 13v7M13 16.5h7")
SYM(CUT, "M6 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM8.5 8L20 19M8.5 16L20 5") SYM(COPY, "M9 8h10a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1zM16 8V4a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h3")
SYM(PASTE, "M9 4H6a1 1 0 0 0-1 1v15a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V5a1 1 0 0 0-1-1h-3M9 3h6v4H9z") SYM(NAME, "M4 20h16M14.5 4.5l4 4L10 17H6v-4z") SYM(SHARE, "M12 15V3M8 7l4-4 4 4M5 12v8h14v-8") SYM(DEL, "M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6M14 11v6")
SYM(BILD, "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4") SYM(DREH, "M20 5v5h-5M20 10a8 8 0 1 0 0 5") SYM(ZIP, "M4 4h16v5H4zM5 9v11h14V9M10 13h4") SYM(PLUS, "M12 5v14M5 12h14") SYM(INFO, "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8v.01")
SYM(GRID, "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z") SYM(SORT, "M7 4v16M4 17l3 3 3-3M13 6h8M13 12h6M13 18h4") SYM(TERM, "M3 5h18v14H3zM7 9l3 3-3 3M13 15h4") SYM(TAB, "M3 6h7l2 3h9v10H3z") SYM(ORDNER, "M3 6h7l2 3h9v10H3zM12 12v5M9.5 14.5L12 17l2.5-2.5") SYM(FEN, "M4 5h16v14H4zM4 9h16") SYM(PIN, "M9 4h6l-1 6 4 4H6l4-4zM12 14v6") SYM(UNDO, "M8 5L4 9l4 4M4 9h10a5 5 0 0 1 0 10h-3")
// Im Entwurf nicht enthalten, im gleichen Strich ergänzt
SYM(DRUCK, "M7 8V3h10v5M7 17H4V9a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v8h-3M7 14h10v7H7z") SYM(ENTPACK, "M4 4h16v5H4zM5 9v11h14V9M12 11v6M9 14l3 3 3-3") SYM(KETTE, "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1")
SYM(SCHLOSS, "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3") SYM(SUMME, "M9 4L7 20M17 4l-2 16M4 9h16M3 15h16") SYM(WOLKE, "M7 18a4 4 0 0 1-.5-8A6 6 0 0 1 18 9.5a4.2 4.2 0 0 1 0 8.5z") SYM(SCHILD, "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4") SYM(NETZ, "M4 5h16v10H4zM12 15v4M7 19h10") SYM(PULS, "M3 12h4l3-7 4 14 3-7h4") SYM(POST, "M3 6h18v12H3zM3 7l9 7 9-7") SYM(GERAET, "M8 3h8v18H8zM11 18h2") SYM(TISCH, "M4 5h16v11H4zM12 16v4M8 20h8M10 12l4-4M10.5 8H14v3.5")

class Strich : public QIconEngine
{
public:
    Strich(const char *d, bool rot) : m_d(d), m_rot(rot) {}
    void paint(QPainter *q, const QRect &r, QIcon::Mode m, QIcon::State) override { malen(q, r, m_d, m_rot ? farben().rot : farben().schrift, m == QIcon::Disabled); }
    QPixmap pixmap(const QSize &g, QIcon::Mode m, QIcon::State s) override { QPixmap p(g); p.fill(Qt::transparent); QPainter q(&p); paint(&q, QRect({}, g), m, s); return p; }
    QIconEngine *clone() const override { return new Strich(*this); }
    static void malen(QPainter *q, const QRectF &r, const char *d, const QColor &f, bool matt)
    {
        QSvgRenderer s(("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"" + f.name().toLatin1() + "\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"" + d + "\"/></svg>"));
        q->save(); q->setRenderHint(QPainter::Antialiasing); if (matt) q->setOpacity(q->opacity() * .45); s.render(q, r); q->restore();
    }
private:
    const char *m_d; bool m_rot;
};
QIcon symbol(const char *d, bool rot = false) { return QIcon(new Strich(d, rot)); }
QFont menueSchrift(const QWidget *w, qreal px, int dicke) { QFont f = w->font(); const qreal pt = f.pointSizeF() > 0 ? f.pointSizeF() : 11.; f.setPixelSize(qMax(8, qRound(px * pt / 11.))); f.setWeight(QFont::Weight(dicke)); return f; }
/// Tastennamen, wie sie auf der Tastatur der Sprache heissen
QString tasten(QString k)
{
    k.replace("Return"_L1, "Enter"_L1);
    static const char *const S[4][4] = {{"Strg", "Umschalt", "Enter", "Entf"}, {"Ctrl", "Maj", "Entrée", "Suppr"}, {"Ctrl", "Maiusc", "Invio", "Canc"}, {"Ctrl", "Shift", "Enter", "Del"}};
    static const char *const O[4] = {"Ctrl", "Shift", "Enter", "Del"}; for (int i = 0; i < 4; ++i) k.replace(QLatin1String(O[i]), QString::fromUtf8(S[sprache()][i])); return k;
}
QString kuerzel(const QAction *a) { return a ? tasten(a->shortcut().toString(QKeySequence::PortableText)) : QString(); }
using Tun = std::function<void()>;

// ---- Schnellreihe oben ----
struct Schnell { QString text; const char *d; bool rot, an; Tun tun; QMenu *unter; };
class Reihe : public QWidget
{
public:
    Reihe(QMenu *m, QList<Schnell> k) : QWidget(m), m_menue(m), m_k(std::move(k)) { setMouseTracking(true); setFocusPolicy(Qt::StrongFocus); QStringList n; for (const auto &x : m_k) n << x.text; setAccessibleName(n.join(u", "_s)); }
    // Breite regelt das Menü selbst (QMenu würde sonst noch die Spalte der Tastenkürzel dazuzählen)
    QSize sizeHint() const override { return {1, 61 + qMax(0, QFontMetrics(menueSchrift(this, 11, QFont::Medium)).height() - 14)}; }
    int breite() const { const QFontMetrics f(menueSchrift(this, 11, QFont::Medium)); int b = 0; for (const auto &k : m_k) b += qMax(48, f.horizontalAdvance(k.text) + 8); return b; }
protected:
    QList<QRect> felder() const
    {
        // wie „justify-content: space-between“: gleiche Lücken zwischen den Knöpfen
        const QFontMetrics f(menueSchrift(this, 11, QFont::Medium)); QList<int> b; int s = 0; for (const auto &k : m_k) { b << qMax(48, f.horizontalAdvance(k.text) + 8); s += b.last(); }
        const qreal l = m_k.size() > 1 ? qMax(0., double(width() - s) / (m_k.size() - 1)) : 0; QList<QRect> r; qreal x = 0; for (int i : b) { r << QRect(qRound(x), 0, i, height() - 7); x += i + l; } return r;
    }
    void paintEvent(QPaintEvent *) override
    {
        QPainter q(this); q.setRenderHint(QPainter::Antialiasing); const Farben f = farben(palette()); q.setFont(menueSchrift(this, 11, QFont::Medium)); const int h = QFontMetrics(q.font()).height(); const auto r = felder();
        for (int i = 0; i < m_k.size(); ++i) {
            const auto &k = m_k[i]; q.setOpacity(1); if (i == m_an && k.an) { q.setPen(Qt::NoPen); q.setBrush(f.sanft); q.drawRoundedRect(r[i], 8, 8); } if (!k.an) q.setOpacity(.45);
            const QColor c = k.rot ? f.rot : f.schrift; const int o = r[i].top() + (r[i].height() - 26 - h) / 2; Strich::malen(&q, QRectF(r[i].center().x() - 9.5, o, 20, 20), k.d, c, false); q.setPen(c); q.drawText(QRect(r[i].left(), o + 26, r[i].width(), h), Qt::AlignCenter | Qt::TextSingleLine, k.text);
        }
        q.setOpacity(1); q.setRenderHint(QPainter::Antialiasing, false); q.fillRect(0, height() - 1, width(), 1, f.linie);
    }
    int bei(QPoint p) const { const auto r = felder(); for (int i = 0; i < r.size(); ++i) if (r[i].contains(p)) return i; return -1; }
    void setzen(int i) { if (i != m_an) { m_an = i; update(); } }
    void mouseMoveEvent(QMouseEvent *e) override { m_menue->setActiveAction(nullptr); setzen(bei(e->position().toPoint())); }
    void leaveEvent(QEvent *) override { setzen(-1); }
    void mousePressEvent(QMouseEvent *e) override { e->accept(); }
    void mouseReleaseEvent(QMouseEvent *e) override { if (e->button() == Qt::LeftButton) ausloesen(bei(e->position().toPoint())); }
    void focusInEvent(QFocusEvent *) override { if (m_an < 0) setzen(0); }
    void focusOutEvent(QFocusEvent *) override { setzen(-1); }
    void keyPressEvent(QKeyEvent *e) override
    {
        const int n = m_k.size();
        switch (e->key()) { case Qt::Key_Left: setzen((qMax(m_an, 0) + n - 1) % n); break; case Qt::Key_Right: setzen((m_an + 1) % n); break; case Qt::Key_Return: case Qt::Key_Enter: case Qt::Key_Space: ausloesen(m_an); break; default: e->ignore(); }
    }
    void ausloesen(int i)
    {
        if (i < 0 || i >= m_k.size() || !m_k[i].an) return;
        if (QMenu *u = m_k[i].unter) { u->popup(mapToGlobal(felder()[i].bottomLeft() + QPoint(-7, 4))); return; }
        const Tun tun = m_k[i].tun; m_menue->close(); if (tun) tun(); // danach kann die Reihe schon weg sein
    }
private:
    QMenu *m_menue; QList<Schnell> m_k; int m_an = -1;
};

// ---- Umbau eines Menüs ----
class Umbau
{
public:
    Umbau(QMenu *m, KXmlGuiWindow *f, const KFileItemList &d, const QStringList &kann) : m(m), f(f), c(f->actionCollection()), dateien(d), kann(kann), alt(m->actions()) {}
    bool machen()
    {
        const bool schneiden = hat(u"edit_cut"_s), name = hat(u"renamefile"_s), eigen = hat(u"properties"_s), sort = hat(u"sort"_s) || hat(u"view_mode"_s);
        if (schneiden && name && eigen) return !dateien.isEmpty() && eintrag();
        if (schneiden && eigen && hat(u"deletefile"_s)) return papierkorbEintrag();
        if (!schneiden && eigen && c->action(u"new_menu"_s)) return flaeche();
        if (!schneiden && !eigen && sort) return papierkorb();
        return false;
    }
private:
    QMenu *m; KXmlGuiWindow *f; KActionCollection *c; KFileItemList dateien; QStringList kann; const QList<QAction *> alt; QList<QAction *> neu; QSet<QAction *> benutzt; QWidgetAction *kopf = nullptr;
    bool hat(const QString &n) const { QAction *a = c->action(n); return a && alt.contains(a); }
    QAction *nach(const QString &symbolname) const { for (QAction *a : alt) if (a->objectName().isEmpty() && a->icon().name() == symbolname) return a; return nullptr; }
    static Tun los(QAction *a) { return [p = QPointer<QAction>(a)] { if (p && p->isEnabled()) p->trigger(); }; }
    QAction *punkt(QObject *eltern, const QString &text, const char *d, Tun tun, const QString &k = {}, bool rot = false)
    {
        auto *a = new QAction(eltern); QString s = text; s.replace(u'&', "&&"_L1); a->setText(k.isEmpty() ? s : s + u'\t' + k); if (d) a->setIcon(symbol(d, rot)); if (rot) a->setProperty(ROT, true); if (tun) QObject::connect(a, &QAction::triggered, a, std::move(tun)); return a;
    }
    QAction *zeile(const char *text, const char *d, Tun tun, const QString &k = {}, bool rot = false) { neu << punkt(m, t(text), d, std::move(tun), k, rot); return neu.last(); }
    // Aktion, die nur zu diesem einen Menü gehört: sie selbst bleibt, mit unserem Text und Symbol
    QAction *selbst(QAction *a, const char *text, const char *d, bool rot = false) { benutzt << a; a->setText(t(text)); a->setIcon(symbol(d, rot)); a->setProperty(ROT, rot); neu << a; return a; }
    // Zeile, die eine Aktion von Dolphin auslöst; gibt es sie nicht, entfällt die Zeile
    QAction *von(const QString &n, const char *text, const char *d, bool nurWennDa = true, bool mitKuerzel = false) { QAction *o = c->action(n); if (!o || (nurWennDa && !alt.contains(o))) return nullptr; QAction *a = zeile(text, d, los(o), mitKuerzel ? kuerzel(o) : QString()); a->setEnabled(o->isEnabled()); return a; }
    void strich() { if (!neu.isEmpty() && !neu.last()->isSeparator()) { auto *a = new QAction(m); a->setSeparator(true); neu << a; } }
    QMenu *unter(const char *text, const char *d) { auto *u = new QMenu(m); u->setMinimumWidth(236); u->setTitle(t(text)); if (d) u->setIcon(symbol(d)); return u; }
    void dazu(QMenu *u) { if (u->isEmpty()) delete u; else neu << u->menuAction(); }
    QAction *wahl(QMenu *u, const QString &text, QAction *o, bool an) { auto *a = punkt(u, text, nullptr, los(o)); a->setCheckable(true); a->setChecked(an); a->setEnabled(o->isEnabled()); u->addAction(a); return a; }
    Tun rust(const QString &was) const { QStringList p; for (const auto &d : dateien) p << angabe(d); return [was, p] { losschicken(was, p); }; }
    bool geht(const char *w) const { return kann.contains(QLatin1String(w)); }
    void rustZeile(const char *w, const char *text, const char *d) { if (geht(w)) zeile(text, d, rust(QString::fromLatin1(w))); }

    void schnellreihe(bool ordner)
    {
        QAction *weg = nullptr; for (QAction *a : alt) if (!qstrcmp(a->metaObject()->className(), "DolphinRemoveAction")) weg = a;
        for (const auto &n : {u"movetotrash"_s, u"deletefile"_s}) if (!weg && hat(n)) weg = c->action(n);
        QMenu *teilen = unter("Teilen", nullptr); if (!ordner && geht("email")) teilen->addAction(punkt(teilen, t("Per E-Mail senden"), POST, rust(u"email"_s)));
        // Handys und PCs in Reichweite (KDE Connect liefert den Eintrag nur, wenn ein Gerät da ist)
        // Bei einem einzigen Gerät steht es selbst im Menü (mit seiner Kennung als Merkmal), sonst ein Untermenü
        for (QAction *a : alt) if (a->icon().name() == "kdeconnect"_L1 || a->property("id").isValid()) { benutzt << a; for (QAction *g : a->menu() ? a->menu()->actions() : QList{a}) if (!g->isSeparator()) teilen->addAction(punkt(teilen, g->text().remove(u'&'), GERAET, los(g))); }
        if (geht("nextcloud")) teilen->addAction(punkt(teilen, t("Mit Nextcloud teilen"), WOLKE, rust(u"nextcloud"_s)));
        QObject::connect(teilen, &QMenu::triggered, m, [m = m] { m->close(); });
        auto k = [&](const char *x, const char *d, QAction *o, bool rot = false) { return Schnell{t(x), d, rot, o && o->isEnabled(), los(o), nullptr}; };
        QList<Schnell> l{k("Ausschneiden", CUT, c->action(u"edit_cut"_s)), k("Kopieren", COPY, c->action(u"edit_copy"_s)), k("Umbenennen", NAME, c->action(u"renamefile"_s))};
        if (!teilen->isEmpty()) l << Schnell{t("Teilen"), SHARE, false, true, {}, teilen};   // ohne Ziel kein Knopf
        auto *r = new Reihe(m, l << k("Löschen", DEL, weg, true));
        kopf = new QWidgetAction(m); kopf->setDefaultWidget(r); neu << kopf; if (weg) benutzt << weg;
    }
    void oeffnen(bool alleOrdner)
    {
        if (dateien.size() == 1 && dateien.first().isDir()) { const QUrl u = dateien.first().targetUrl(); m->setDefaultAction(zeile("Öffnen", AUF, [f = QPointer<KXmlGuiWindow>(f), u] { if (f) QMetaObject::invokeMethod(f, "changeUrl", Q_ARG(QUrl, u)); }, tasten(u"Enter"_s))); return; }
        if (alleOrdner) return;
        m->setDefaultAction(zeile("Öffnen", AUF, [f = QPointer<QWidget>(f), d = dateien] {
            if (d.size() == 1) { auto *j = new KIO::OpenUrlJob(d.first().targetUrl(), d.first().mimetype()); j->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, f)); j->setShowOpenOrExecuteDialog(true); j->start(); }
            else { auto *a = new KFileItemActions(f); a->setParentWidget(f); a->runPreferredApplications(d); a->deleteLater(); }
        }, tasten(u"Enter"_s)));
        // „Öffnen mit“: Dolphins eigene Aktionen, das Standardprogramm mit Haken zuoberst
        QList<QAction *> apps; QAction *andere = nullptr;
        std::function<void(const QList<QAction *> &)> suchen = [&](const QList<QAction *> &l) { for (QAction *a : l) { if (a->objectName() == "openwith"_L1) { apps << a; benutzt << a; } else if (a->objectName() == "openwith_browse"_L1) { andere = a; benutzt << a; } else if (a->objectName() == "openWith_submenu"_L1 && a->menu()) { benutzt << a; suchen(a->menu()->actions()); } } };
        suchen(alt); if (apps.isEmpty() && !andere) return; QMenu *u = unter("Öffnen mit", MIT);
        for (int i = 0; i < apps.size(); ++i) { const auto s = apps[i]->data().value<KService::Ptr>(); wahl(u, s ? s->name() : apps[i]->text().section(u'\t', 0, 0).remove(u'&'), apps[i], i == 0)->setIcon(s && !s->icon().isEmpty() ? QIcon::fromTheme(s->icon(), apps[i]->icon()) : apps[i]->icon()); }
        if (andere) u->addAction(punkt(u, t("Andere App wählen …"), MIT, los(andere))); dazu(u);
    }
    void komprimieren()
    {
        QMenu *u = unter("Komprimieren", ZIP); if (geht("zip")) u->addAction(punkt(u, t("Als ZIP"), ZIP, rust(u"zip"_s))); if (geht("7z")) u->addAction(punkt(u, t("Als 7z"), ZIP, rust(u"7z"_s))); if (geht("zip-passwort")) u->addAction(punkt(u, t("Als ZIP mit Passwort …"), SCHLOSS, rust(u"zip-passwort"_s))); dazu(u);
    }
    void rest()
    {
        // Was sonst noch im Menü war: Doppeltes weglassen (Zusatzmodule: /etc/xdg/kservicemenurc), Unbekanntes (eigene Dienste, Git, „Pfad öffnen“ in der Suche) zeigen
        static const QSet<QString> weg{u"edit_cut"_s, u"edit_copy"_s, u"copy_location"_s, u"edit_paste"_s, u"duplicate"_s, u"renamefile"_s, u"movetotrash"_s, u"deletefile"_s, u"add_to_places"_s, u"open_in_new_tab"_s, u"open_in_new_tabs"_s, u"open_in_new_window"_s, u"open_in_split_view"_s, u"open_terminal_here"_s, u"properties"_s, u"sort"_s, u"view_mode"_s, u"new_menu"_s, u"openwith"_s, u"openwith_browse"_s, u"openWith_submenu"_s, u"hamburger_menu"_s, u"show_target"_s, u"view_redisplay"_s};
        QList<QAction *> mehr; std::function<void(const QList<QAction *> &)> sammeln = [&](const QList<QAction *> &l) {
            for (QAction *a : l) {
                if (a->isSeparator() || !a->isVisible() || benutzt.contains(a) || weg.contains(a->objectName())) continue;
                if (a->objectName() == "actions_submenu"_L1 && a->menu()) { sammeln(a->menu()->actions()); continue; }   // kein Menü im Menü
                if (a->objectName().isEmpty() && !a->menu() && a->parent() && !qstrcmp(a->parent()->metaObject()->className(), "KFileItemActionsPrivate")) continue;   // „Öffnen“ bei gemischter Auswahl
                if (qobject_cast<KNewFileMenu *>(a) || a->icon().name() == "edit-paste"_L1) continue;   // im Ordner-Menü, steht im Menü der freien Fläche
                mehr << a;
            } };
        sammeln(alt); if (mehr.isEmpty()) return; strich(); neu << mehr;
    }
    void eigenschaften() { strich(); von(u"properties"_s, "Eigenschaften", INFO, true, true); }

    bool eintrag()
    {
        const bool alleOrdner = std::all_of(dateien.begin(), dateien.end(), [](const KFileItem &d) { return d.isDir(); }); const bool ordner = std::any_of(dateien.begin(), dateien.end(), [](const KFileItem &d) { return d.isDir(); });
        schnellreihe(ordner); oeffnen(alleOrdner); if (alleOrdner) { von(u"open_in_new_tab"_s, "In neuem Tab öffnen", TAB); von(u"open_in_new_tabs"_s, "In neuen Tabs öffnen", TAB); von(u"open_in_new_window"_s, "In neuem Fenster öffnen", FEN); }
        rustZeile("drucken", "Drucken", DRUCK); von(u"show_target"_s, "Ziel anzeigen", TAB); strich();
        rustZeile("hintergrund", "Als Hintergrund festlegen", BILD); rustZeile("drehen", "Nach rechts drehen", DREH); strich();
        if (alleOrdner) von(u"add_to_places"_s, "An Seitenleiste anheften", PIN); rustZeile("auspacken", "Hier entpacken", ENTPACK); rustZeile("entpacken-nach", "Entpacken nach …", ORDNER); komprimieren(); if (alleOrdner && dateien.size() == 1) von(u"open_terminal_here"_s, "Terminal hier öffnen", TERM, false);
        if (dateien.size() == 1) von(u"copy_location"_s, "Pfad kopieren", COPY, false); else rustZeile("pfad", "Pfad kopieren", COPY);
        rustZeile("verknuepfen", "Verknüpfung erstellen", KETTE); rustZeile("auf-den-desktop", "Verknüpfung auf den Desktop", TISCH); rustZeile("pruefsumme", "Prüfsumme anzeigen", SUMME); rustZeile("freigeben", "Im Netzwerk freigeben …", NETZ); rustZeile("nextcloud", "Mit Nextcloud teilen", WOLKE); rustZeile("eset", "Mit ESET prüfen", SCHILD);
        rest(); eigenschaften(); if (geht("deinstallieren")) { strich(); zeile("Deinstallieren", DEL, rust(u"deinstallieren"_s), {}, true); } return fertig();
    }
    void ansichtUndSortierung()
    {
        QMenu *u = unter("Ansicht", GRID); for (const auto &[n, x] : {std::pair{u"icons"_s, "Grosse Symbole"}, {u"compact"_s, "Liste"}, {u"details"_s, "Details"}, {u"show_hidden_files"_s, "Versteckte Dateien zeigen"}}) if (QAction *o = c->action(n)) wahl(u, t(x), o, o->isChecked()); dazu(u);
        u = unter("Sortieren nach", SORT); for (const auto &[n, x] : {std::pair{u"sort_by_text"_s, "Name"}, {u"sort_by_size"_s, "Grösse"}, {u"sort_by_type"_s, "Typ"}, {u"sort_by_modificationtime"_s, "Änderungsdatum"}}) if (QAction *o = c->action(n)) wahl(u, t(x), o, o->isChecked()); dazu(u);
        von(u"view_redisplay"_s, "Aktualisieren", FRISCH, false, true);
    }
    bool flaeche()
    {
        auto *n = qobject_cast<KActionMenu *>(c->action(u"new_menu"_s)); if (!n) return false;
        // Übersicht der Netzwerkseite und die Liste der Computer im Netz
        if (const QUrl o = dateien.isEmpty() ? QUrl() : dateien.first().url(); (o.scheme() == "remote"_L1 || (o.scheme() == "smb"_L1 && o.host().isEmpty())) && QFileInfo::exists(NETZPROG)) { zeile("Netzlaufwerk verbinden …", NETZ, [] { QProcess::startDetached(NETZPROG, {}); }); strich(); }
        // „Arbeitsplatz“: dieselbe Zeile wie am Symbol auf dem Desktop
        if (!dateien.isEmpty() && dateien.first().url().scheme() == "arbeitsplatz"_L1 && QFileInfo::exists(SYSPROG)) { zeile("Sui-Systeminfo", PULS, [] { QProcess::startDetached(SYSPROG, {u"uebersicht"_s}); }); strich(); }
        ansichtUndSortierung(); strich();
        // „Neu“: Ordner, unsere Vorlagen in fester Reihenfolge, eigene Vorlagen, Verknüpfung
        QMenu *u = unter("Neu", PLUS); QList<QAction *> l; QAction *ordner = nullptr, *kette = nullptr;
        for (QAction *a : n->menu()->actions()) { if (a->isSeparator() || !a->isVisible()) continue; if (!ordner && !a->data().isValid()) ordner = a; else if (a->icon().name() == "emblem-symbolic-link"_L1) kette = a; else l << a; }
        const QStringList folge = vorlagen(); std::stable_sort(l.begin(), l.end(), [&](QAction *a, QAction *b) { auto p = [&](QAction *x) { const int i = folge.indexOf(x->text().remove(u'&')); return i < 0 ? 999 : i; }; return p(a) < p(b); });
        // Farbige Bilder wie in den Ordnern selbst
        auto rein = [&](QAction *o, const QString &x, const QString &bild = {}) { auto *a = punkt(u, x, nullptr, los(o)); a->setIcon(bild.isEmpty() ? (o->icon().isNull() ? QIcon::fromTheme(u"text-plain"_s) : o->icon()) : QIcon::fromTheme(bild, o->icon())); a->setEnabled(o->isEnabled() && n->isEnabled()); u->addAction(a); };
        if (ordner) rein(ordner, t("Ordner"), u"folder"_s); for (QAction *a : l) rein(a, a->text().remove(u'&')); if (kette) rein(kette, t("Verknüpfung"), u"emblem-symbolic-link"_s); dazu(u);
        von(u"edit_paste"_s, "Einfügen", PASTE, false, true); von(u"edit_undo"_s, "Rückgängig", UNDO, false, true); strich(); von(u"open_terminal_here"_s, "Terminal hier öffnen", TERM); rest(); eigenschaften(); return fertig();
    }
    static QStringList vorlagen() { const auto o = fragen({u"vorlagen"_s}, 300); if (!o) return {}; QStringList l; for (const QByteArray &z : o->split('\n')) if (const int i = z.indexOf('\t'); i > 0) l << QString::fromUtf8(z.left(i)); return l; }
    bool papierkorbEintrag()
    {
        QAction *zurueck = nach(u"edit-reset"_s); if (!zurueck) return false; m->setDefaultAction(selbst(zurueck, "Wiederherstellen", UNDO)); strich(); von(u"edit_cut"_s, "Ausschneiden", CUT); von(u"edit_copy"_s, "Kopieren", COPY); strich();
        QAction *o = c->action(u"deletefile"_s); zeile("Endgültig löschen …", DEL, los(o), {}, true)->setEnabled(o->isEnabled()); rest(); eigenschaften(); return fertig();
    }
    bool papierkorb()
    {
        QAction *leer = nach(u"edit-delete"_s); if (!leer) return false; zeile("Alles wiederherstellen", UNDO, [f = QPointer<QWidget>(f)] {
            auto *j = KIO::listDir(QUrl(u"trash:/"_s), KIO::HideProgressInfo); auto l = std::make_shared<QList<QUrl>>(); QObject::connect(j, &KIO::ListJob::entries, j, [l](KIO::Job *, const KIO::UDSEntryList &e) { for (const auto &x : e) if (const QString n = x.stringValue(KIO::UDSEntry::UDS_NAME); n != "."_L1 && n != ".."_L1) { QUrl u(u"trash:/"_s); u.setPath(u'/' + n); *l << u; } });
            QObject::connect(j, &KJob::result, j, [l, f](KJob *k) { if (k->error() || l->isEmpty()) return; auto *r = KIO::restoreFromTrash(*l); KJobWidgets::setWindow(r, f); r->uiDelegate()->setAutoErrorHandlingEnabled(true); });
        })->setEnabled(leer->isEnabled()); strich(); selbst(leer, "Papierkorb leeren …", DEL, true); strich(); ansichtUndSortierung(); rest(); return fertig();
    }
    bool fertig()
    {
        while (!neu.isEmpty() && neu.last()->isSeparator() && !alt.contains(neu.last())) delete neu.takeLast(); if (neu.size() < 3) return false;
        QAction *vorgabe = m->defaultAction(); for (QAction *a : alt) if (!neu.contains(a)) m->removeAction(a);
        // Übernommene Aktionen bleiben an ihrem Platz: QMenu trennt beim Entfernen deren Verbindung zum Menü
        QAction *vor = nullptr; for (auto i = neu.crbegin(); i != neu.crend(); ++i) { if (!alt.contains(*i)) m->insertAction(vor, *i); vor = *i; }
        m->setDefaultAction(vorgabe); m->setMinimumWidth(qMax(324, kopf ? static_cast<Reihe *>(kopf->defaultWidget())->breite() + 14 : 0)); return true;
    }
public:
    void aufraeumen() { for (QAction *a : std::as_const(neu)) if (!alt.contains(a)) delete a; neu.clear(); m->setDefaultAction(nullptr); if (m->actions().isEmpty()) m->addActions(alt); }
};

// ---- Wächter: bemerkt jedes Rechtsklick-Menü und den Dialog „Neue Datei“ ----
struct Auswahl { KFileItemList dateien; QStringList kann; QPointer<QWidget> fenster; } auswahl;
class Waechter : public QObject
{
public:
    using QObject::QObject;
    bool eventFilter(QObject *o, QEvent *e) override
    {
        if (e->type() == QEvent::Polish && o->inherits("DolphinContextMenu")) {
            if (auto *m = qobject_cast<QMenu *>(o); m && !m->property("suissetuxGesehen").toBool()) { m->setProperty("suissetuxGesehen", true); connect(m, &QMenu::aboutToShow, this, [m = QPointer<QMenu>(m)] { if (m) umbauen(m); }, Qt::SingleShotConnection); }
        } else if (e->type() == QEvent::Show && !e->spontaneous() && o->inherits("DolphinMainWindow")) { // nur einmal je Fenster, noch bevor es sichtbar ist
            if (auto *f = static_cast<QMainWindow *>(o); !f->property("suissetuxGesehen").toBool()) { f->setProperty("suissetuxGesehen", true); groesse(f); seitenleiste(f); }
        }
        else if (e->type() == QEvent::Show && o->isWidgetType()) if (auto *d = qobject_cast<QDialog *>(o)) if (auto *z = d->findChild<QLineEdit *>(u"lineEdit"_s); z && d->findChild<QObject *>(u"folderIconGrid"_s)) QTimer::singleShot(0, z, [z, d] { dateiname(z, d); });
        return false;
    }
private:
    // ---- Fenster beim ersten Mal: gross genug für alles, was üblich ist. Danach gilt, was der Benutzer eingestellt hat. ----
    static KConfigGroup stand(const char *g) { return KSharedConfig::openStateConfig()->group(QLatin1String(g)); }
    static KFilePlacesView *orte(const QWidget *f) { return f->findChild<KFilePlacesView *>(); }
    static void groesse(QMainWindow *f)
    {
        // Hat der Benutzer die Grösse je verändert, steht sie je Bildschirm im Stand („… Width …“); Tests und Aufrufe mit fester Grösse bleiben auch
        for (const QString &k : stand("State").keyList()) if (k.contains("Width"_L1) || k.contains("Maximized"_L1)) return;
        const QScreen *s = f->screen(); if (!s) return; const QSize platz = s->availableSize(); int h = 760;
        // Höhe, bei der die Seitenleiste ohne Rollbalken auskommt: ihre Zeilen (die Überschrift zählt zur ersten jeder Gruppe) und die Leiste oben
        if (const auto *o = orte(f); o && o->model()) { int z = 0; for (int i = 0; i < o->model()->rowCount(); ++i) if (!o->isRowHidden(i)) z += o->sizeHintForRow(i); h = qMax(h, z + 80); }
        f->resize(qMin(1180, platz.width() * 85 / 100), qMin(h, platz.height() * 85 / 100));
    }
    static void seitenleiste(QMainWindow *f)
    {
        KConfigGroup g = stand("SuisseTux"); if (g.readEntry("Seitenleiste", 0) >= 1) return; auto *o = orte(f); auto *d = f->findChild<QDockWidget *>(u"placesDock"_s); if (!o || !d || !o->model() || d->isFloating() || !d->isVisibleTo(f)) return;
        // Längster Name, Symbol, Knopf zum Auswerfen und Ränder
        const QFontMetrics s(o->font()); int b = 0; for (int i = 0; i < o->model()->rowCount(); ++i) { const auto x = o->model()->index(i, 0); if (!x.data(KFilePlacesModel::HiddenRole).toBool()) b = qMax(b, s.horizontalAdvance(x.data().toString()) + (x.data(KFilePlacesModel::TeardownAllowedRole).toBool() && !x.data(KFilePlacesModel::FixedDeviceRole).toBool() ? 24 : 0)); }
        b = qBound(200, b + 22 + 44, 340); if (d->width() < b) f->resizeDocks({d}, {b}, Qt::Horizontal); g.writeEntry("Seitenleiste", 1); g.sync();
    }
    static void umbauen(QMenu *m)
    {
        const Auswahl a = std::exchange(auswahl, {}); auto *f = qobject_cast<KXmlGuiWindow *>(m->parentWidget()); if (!f || (a.fenster && a.fenster != f)) return;
        if (qEnvironmentVariableIsSet("SUISSETUX_MENUE_ZEIGEN")) zeigen(m->actions(), 0);
        Umbau u(m, f, a.dateien, a.kann); if (!u.machen()) u.aufraeumen();
    }
    static void zeigen(const QList<QAction *> &l, int e) { for (QAction *a : l) { qWarning().noquote() << QString(e * 4, u' ') << (a->isSeparator() ? u"---"_s : a->text()) << a->objectName() << a->icon().name() << (a->parent() ? a->parent()->metaObject()->className() : "") << (a->menu() && a->menu()->parent() ? a->menu()->parent()->metaObject()->className() : "") << a->isVisible(); if (a->menu()) zeigen(a->menu()->actions(), e + 1); } }
    // KDE schlägt den Menünamen als Dateinamen vor („Neues Dokument erstellen.docx“). Kürzen, falls es eine unserer Vorlagen ist.
    static void dateiname(QLineEdit *z, QDialog *d)
    {
        const QString alt = z->text(); const int i = alt.lastIndexOf(u'.'); if (i < 1) return; QString stamm = alt.left(i); const QString endung = alt.mid(i); static const QRegularExpression nr(u" \\(\\d+\\)$"_s); stamm.remove(nr);
        const auto o = fragen({u"vorlage-name"_s, u"--"_s, stamm}, 300); if (!o) return; const QString neu = QString::fromUtf8(*o).trimmed(); if (neu.isEmpty() || neu == stamm) return;
        QString n = neu + endung; if (auto *f = qobject_cast<KXmlGuiWindow *>(d->parentWidget())) if (auto *m = qobject_cast<KNewFileMenu *>(f->actionCollection()->action(u"new_menu"_s))) if (const QUrl o = m->workingDirectory(); o.isLocalFile() && QFileInfo::exists(o.toLocalFile() + u'/' + n)) n = KFileUtils::suggestName(o, n);
        z->setText(n); z->setSelection(0, n.lastIndexOf(u'.'));
    }
};
}
extern "C" Q_DECL_EXPORT void suissetux_menue_beginnen() { static QPointer<Waechter> w; if (!w && qApp) { w = new Waechter(qApp); qApp->installEventFilter(w); } }

class SuissetuxMenue : public KAbstractFileItemActionPlugin
{
    Q_OBJECT
public:
    SuissetuxMenue(QObject *p, const QVariantList &) : KAbstractFileItemActionPlugin(p) { suissetux_menue_beginnen(); }
    // Merkt sich nur die Auswahl. Das Umordnen folgt, wenn das Menü ganz gefüllt ist.
    QList<QAction *> actions(const KFileItemListProperties &p, QWidget *f) override
    {
        auswahl = {p.items(), {}, f}; QStringList a; if (p.urlList().isEmpty() || p.urlList().first().scheme() == "trash"_L1) return {}; for (const auto &d : p.items()) a << angabe(d);
        if (const auto o = fragen({u"kann"_s, u"--liste"_s}, 500, liste(a))) auswahl.kann = QString::fromLatin1(*o).split(u'\n', Qt::SkipEmptyParts); return {};
    }
};
K_PLUGIN_CLASS_WITH_JSON(SuissetuxMenue, "menue.json")
#include "menue.moc"
