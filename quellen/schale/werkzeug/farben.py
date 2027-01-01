#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
"""Erzeugt die KDE-Farbschemata und die Vorgabe /etc/xdg/kdeglobals aus den Farben der Entwürfe (Wissen/03-Desktop-und-Grafik.md)."""
import pathlib
W = pathlib.Path(__file__).resolve().parent.parent / "daten/wurzel"
def z(h): return ",".join(str(int(h[i:i+2], 16)) for i in (1, 3, 5))
EFFEKTE = """[ColorEffects:Disabled]
Color=56,56,56
ColorAmount=0
ColorEffect=0
ContrastAmount=0.65
ContrastEffect=1
IntensityAmount=0.1
IntensityEffect=2

[ColorEffects:Inactive]
ChangeSelectionColor=true
Color=112,111,110
ColorAmount=0.025
ColorEffect=2
ContrastAmount=0.1
ContrastEffect=2
Enable=false
IntensityAmount=0
IntensityEffect=0
"""
HELL = dict(bg="#F7F8FA", karte="#FFFFFF", ink="#1B1B1F", mut="#555963", akz="#0B5FCC", auf="#FFFFFF", sanft="#E3EDFB", taste="#FFFFFF", wahl="#0B5FCC", wahltext="#FFFFFF", besucht="#7A4FD6", schlecht="#C42B1C", mittel="#9D5D00", gut="#0F7B0F")
DUNKEL = dict(bg="#17181C", karte="#202227", ink="#F4F5F7", mut="#B9BDC7", akz="#6CB1FF", auf="#0A1A2E", sanft="#37465C", taste="#292B31", wahl="#37465C", wahltext="#F4F5F7", besucht="#B4A0FF", schlecht="#FF99A4", mittel="#FCE100", gut="#6CCB5F")
def gruppe(name, f, bg, alt, text, still=None):
    # Auf der Auswahl wäre der Akzent nicht zu sehen: Sie hat selbst diese Farbe
    betont = text if bg == f['wahl'] else f['akz']
    return f"""[{name}]
BackgroundNormal={z(bg)}
BackgroundAlternate={z(alt)}
ForegroundNormal={z(text)}
ForegroundInactive={z(still or f['mut'])}
ForegroundActive={z(betont)}
ForegroundLink={z(betont)}
ForegroundVisited={z(betont if bg == f['wahl'] else f['besucht'])}
ForegroundNegative={z(f['schlecht'])}
ForegroundNeutral={z(f['mittel'])}
ForegroundPositive={z(f['gut'])}
DecorationFocus={z(f['akz'])}
DecorationHover={z(f['akz'])}
"""
def farben(f):
    return "\n".join([EFFEKTE,
        gruppe("Colors:Window", f, f['bg'], f['karte'], f['ink']), gruppe("Colors:View", f, f['karte'], f['bg'], f['ink']),
        gruppe("Colors:Button", f, f['taste'], f['sanft'], f['ink']), gruppe("Colors:Header", f, f['karte'], f['bg'], f['ink']),
        gruppe("Colors:Header][Inactive", f, f['karte'], f['bg'], f['mut']), gruppe("Colors:Selection", f, f['wahl'], f['sanft'], f['wahltext'], f['wahltext']),
        gruppe("Colors:Tooltip", f, f['taste'], f['bg'], f['ink']), gruppe("Colors:Complementary", f, "#17181C", "#292B31", "#F4F5F7", "#B9BDC7")])
def wm(f): k, t, m = z(f['karte'] if f is HELL else f['taste']), z(f['ink']), z(f['mut']); return f"[WM]\nactiveBackground={k}\nactiveBlend={k}\nactiveForeground={t}\ninactiveBackground={k}\ninactiveBlend={k}\ninactiveForeground={m}\n"
for datei, name, f, texte in (("SuisseTux", "SuisseTux", HELL, "Name=SuisseTux Light\nName[de]=SuisseTux Hell\nName[fr]=SuisseTux clair\nName[it]=SuisseTux chiaro"), ("SuisseTuxDunkel", "SuisseTuxDunkel", DUNKEL, "Name=SuisseTux Dark\nName[de]=SuisseTux Dunkel\nName[fr]=SuisseTux sombre\nName[it]=SuisseTux scuro")):
    (W / "usr/share/color-schemes" / f"{datei}.colors").write_text(farben(f) + f"\n[General]\nColorScheme={name}\n{texte}\nshadeSortColumn=true\n\n[KDE]\ncontrast=4\nframeContrast=0.25\n\n" + wm(f))
def schrift(name, gr, staerke=400): return f"{name},{gr},-1,5,{staerke},0,0,0,0,0,0,0,0,0,0,1"
(W / "etc/xdg/kdeglobals").write_text("# SuisseTux: Vorgaben für Programme von KDE. Eigene Werte stehen in ~/.config/kdeglobals.\n[General]\nColorScheme=SuisseTux\n"
    f"font={schrift('Figtree', 10)}\nmenuFont={schrift('Figtree', 10)}\ntoolBarFont={schrift('Figtree', 10)}\nsmallestReadableFont={schrift('Figtree', 8)}\nfixed={schrift('Monaspace Neon Var', 10)}\nTerminalApplication=konsole\nTerminalService=org.kde.konsole.desktop\nBrowserApplication=firefox.desktop\n\n"
    "[Icons]\nTheme=suissetux\n\n[KDE]\nwidgetStyle=SuisseTux\nSingleClick=false\nAnimationDurationFactor=1\ncontrast=4\nframeContrast=0.25\nShowIconsOnPushButtons=false\n\n" + farben(HELL) + "\n" + wm(HELL).rstrip() + f"\nactiveFont={schrift('Figtree', 10, 500)}\n")
