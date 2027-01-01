// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Tut absichtlich nichts. Spectacle 6.3 von Debian fragt KWin vor dem Öffnen, ob der Effekt „screenshot“ geladen ist. Seit KWin 6.8 gehören Bildschirmfotos
// fest zu KWin, den Effekt gibt es nicht mehr, und Spectacle ginge mit einer Fehlermeldung wieder zu. Als QML und nicht als JavaScript: So lädt ihn KWin auch ohne Grafikkarte
import QtQuick
import org.kde.kwin as KWinComponents
KWinComponents.SceneEffect { delegate: Item {} }
