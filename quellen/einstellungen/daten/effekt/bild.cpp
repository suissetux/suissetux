// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Kontrast und Gamma normaler Inhalte bei eingeschaltetem HDR.
//
// KWin wendet Farbprofile bei HDR nicht an (drm_output.cpp: "ICC profiles don't support HDR (yet)"). Dieser Effekt rechnet
// darum dieselbe Kurve wie src/farbprofil.rs Fenster für Fenster, genau wie KWins eigene Farbkorrektur für Farbenblinde.
// Unangetastet bleiben: Bildschirme ohne HDR, Fenster im Vollbild (Direct Scanout, VRR) und Fenster mit HDR-Inhalt.
// Ein geschriebener Effekt (JavaScript) kann das nicht: Dort zeigt ein Schattierer nur ein Standbild des Fensters.
// Werte: kwinrc [Effect-suissetux_bild] <Anschluss>=<Kontrast>,<Gamma> in Hundertsteln. Geladen wird er nur, wenn einer davon nicht 100 ist.
#include <core/backendoutput.h>
#include <core/colorspace.h>
#include <core/output.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <effect/offscreeneffect.h>
#include <opengl/glshader.h>
#include <opengl/glshadermanager.h>
#include <scene/surfaceitem.h>
#include <scene/windowitem.h>

#include <KConfigGroup>
#include <KSharedConfig>
#include <map>
#include <set>

using namespace KWin;
#ifndef SUI_KWIN
#define SUI_KWIN 606 // KWin von Debian; quellen/kwin/bauen.sh übersetzt dieselbe Datei für die neuere Fassung unter /opt
#endif

static const QByteArray KURVE = R"(
#include "colormanagement.glsl"
uniform sampler2D sampler;
uniform vec4 modulation;
uniform vec2 bild;
in vec2 texcoord0;
out vec4 fragColor;
void main()
{
    vec4 t = texture(sampler, texcoord0);
    // Dieselbe Kurve wie im Farbprofil, auf den kodierten Werten: Schwarz bleibt Schwarz, Weiss bleibt Weiss
    vec3 x = clamp(t.rgb / max(t.a, 0.001), 0.0, 1.0);
    vec3 s = mix(0.5 * pow(2.0 * x, vec3(bild.x)), 1.0 - 0.5 * pow(2.0 * (1.0 - x), vec3(bild.x)), step(0.5, x));
    t.rgb = pow(clamp(s, 0.0, 1.0), vec3(1.0 / bild.y)) * t.a;
    fragColor = nitsToDestinationEncoding(sourceEncodingToNitsInDestinationColorspace(t) * modulation);
}
)";

class BildEffekt : public OffscreenEffect
{
    Q_OBJECT
public:
    BildEffekt()
    {
        effects->config()->reparseConfiguration(); // beim Laden kennt KWin die eben geschriebenen Werte sonst noch nicht
        lesen();
        connect(effects, &EffectsHandler::windowDeleted, this, [this](EffectWindow *w) { m_fenster.erase(w); });
        effects->addRepaintFull();
    }
    static bool geht() { return effects->isOpenGLCompositing(); }
    void reconfigure(ReconfigureFlags) override { lesen(); effects->addRepaintFull(); }
    // Ohne passenden Bildschirm ist der Effekt gar nicht in der Kette
    bool isActive() const override { return !m_werte.empty() && (!m_fenster.empty() || betrifftBildschirm()); }
    int requestedEffectChainPosition() const override { return 98; }

#if SUI_KWIN >= 607
    void prePaintScreen(ScreenPrePaintData &data) override
#else
    void prePaintScreen(ScreenPrePaintData &data, std::chrono::milliseconds zeit) override
#endif
    {
        for (const auto liste = effects->stackingOrder(); EffectWindow *w : liste) {
            GLShader *s = schattierer(w);
            const auto alt = m_fenster.find(w);
            GLShader *vorher = alt == m_fenster.end() ? nullptr : alt->second.schattierer;
            if (s == vorher) {
                // KWin erneuert das Zwischenbild nur bei neuem Inhalt. Menüs, die nur eingeblendet oder verschoben werden, blieben sonst unsichtbar oder schemenhaft.
                if (s) {
                    if (const size_t z = zustand(w->windowItem()); z != alt->second.zustand) {
                        alt->second.zustand = z;
                        Q_EMIT w->windowDamaged(w);
                    }
                }
                continue;
            }
            if (s) {
                redirect(w);
                setShader(w, s);
                m_fenster[w] = {s, zustand(w->windowItem())};
            } else {
                unredirect(w);
                m_fenster.erase(w);
            }
            w->addRepaintFull();
        }
#if SUI_KWIN >= 607
        effects->prePaintScreen(data);
#else
        effects->prePaintScreen(data, zeit);
#endif
    }

private:
    struct Wert {
        std::unique_ptr<GLShader> schattierer;
    };
    struct Fenster {
        GLShader *schattierer;
        size_t zustand;
    };
    // Kennzahl für alles, was das Aussehen ohne neuen Inhalt ändert: Deckkraft, Lage, Grösse, Ausschnitt und Reihenfolge aller Teile.
    // Die Lage des Fensters selbst gehört nicht dazu, sonst würde beim Verschieben jedes Bild neu gerechnet.
    static size_t zustand(const Item *i, bool oben = true)
    {
        size_t h = qHashMulti(0, i, i->opacity(), i->explicitVisible(), i->size().width(), i->size().height());
        if (!oben) {
            h = qHashMulti(h, i->position().x(), i->position().y(), i->z());
        }
        if (const auto s = qobject_cast<const SurfaceItem *>(i)) {
            const RectF q = s->bufferSourceBox();
            h = qHashMulti(h, q.x(), q.y(), q.width(), q.height(), s->destinationSize().width(), s->destinationSize().height());
        }
        const auto kinder = i->childItems();
        for (const Item *k : kinder) {
            h = qHashMulti(h, zustand(k, false));
        }
        return h;
    }
    static bool hdr(const LogicalOutput *o)
    {
        // Nur für Messungen ohne HDR-Bildschirm
        static const bool immer = qEnvironmentVariableIsSet("SUISSETUX_BILD_OHNE_HDR");
        return o && o->backendOutput() && (immer || o->backendOutput()->highDynamicRange());
    }
    bool betrifftBildschirm() const
    {
        const auto schirme = effects->screens();
        return std::ranges::any_of(schirme, [this](LogicalOutput *o) { return m_werte.contains(o->name()) && hdr(o); });
    }
    static bool hdrInhalt(const Item *i)
    {
        if (const auto s = qobject_cast<const SurfaceItem *>(i)) {
            const auto &f = s->colorDescription();
#if SUI_KWIN >= 608
            if (f->transferFunction().type == TransferFunction::HLG) {
                return true;
            }
#endif
            if (f->transferFunction().type == TransferFunction::PerceptualQuantizer || f->maxHdrLuminance().value_or(0) > f->referenceLuminance() * 1.01) {
                return true;
            }
        }
        const auto kinder = i->childItems();
        return std::ranges::any_of(kinder, [](const Item *k) { return hdrInhalt(k); });
    }
    GLShader *schattierer(EffectWindow *w) const
    {
        if (w->isDeleted() || w->isFullScreen() || !w->screen()) {
            return nullptr;
        }
        const auto wert = m_werte.find(w->screen()->name());
        if (wert == m_werte.end() || !hdr(w->screen()) || hdrInhalt(w->windowItem())) {
            return nullptr;
        }
        return wert->second.schattierer.get();
    }
    void lesen()
    {
        for (const auto &[w, _] : m_fenster) {
            unredirect(w);
        }
        m_fenster.clear();
        m_werte.clear();
        const KConfigGroup g = effects->config()->group(QStringLiteral("Effect-suissetux_bild"));
        for (const auto namen = g.keyList(); const QString &name : namen) {
            const QStringList z = g.readEntry(name, QString()).split(QLatin1Char(','));
            if (z.size() != 2) {
                continue;
            }
            // Gleiche Grenzen wie in den Einstellungen: Das Bild kann nie verschwinden
            const int k = std::clamp(z[0].toInt(), 70, 150), gamma = std::clamp(z[1].toInt(), 70, 150);
            if (k == 100 && gamma == 100) {
                continue;
            }
            auto s = ShaderManager::instance()->generateCustomShader(ShaderTrait::MapTexture, QByteArray(), QByteArray("#version 140\n") + KURVE);
#if SUI_KWIN >= 607
            if (!s) {
#else
            if (!s || !s->isValid()) {
#endif
                qWarning("suissetux_bild: Schattierer liess sich nicht laden");
                return;
            }
            ShaderBinder binder(s.get());
            s->setUniform("bild", QVector2D(k / 100.0f, gamma / 100.0f));
            m_werte[name].schattierer = std::move(s);
        }
    }
    std::map<QString, Wert> m_werte;
    std::map<EffectWindow *, Fenster> m_fenster;
};

KWIN_EFFECT_FACTORY_SUPPORTED_ENABLED(BildEffekt, "metadata.json", return BildEffekt::geht();, return false;)
#include "bild.moc"
