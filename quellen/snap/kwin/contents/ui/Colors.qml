// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/*
    SuisseTux Snap – Farben aus dem Plasma-Farbschema (hell/dunkel), wie die bisherige SuisseTux-Leiste.

    SPDX-FileCopyrightText: 2026 SuisseTux
    SPDX-License-Identifier: GPL-3.0-or-later
*/
import QtQuick
import org.kde.kirigami as Kirigami

Item {
    Kirigami.Theme.colorSet: Kirigami.Theme.View
    Kirigami.Theme.inherit: false

    readonly property bool dark: Kirigami.ColorUtils.brightnessForColor(Kirigami.Theme.backgroundColor) !== Kirigami.ColorUtils.Light
    readonly property color background: Kirigami.ColorUtils.tintWithAlpha(Kirigami.Theme.backgroundColor, dark ? "black" : "white", dark ? 0.3 : 0.45)
    readonly property color button: Kirigami.ColorUtils.tintWithAlpha(Kirigami.Theme.backgroundColor, dark ? "white" : "black", dark ? 0.1 : 0.15)
    readonly property color accent: Kirigami.Theme.highlightColor
    readonly property color onAccent: Kirigami.Theme.highlightedTextColor
    readonly property color text: Kirigami.Theme.textColor
    readonly property color shadow: Qt.rgba(0, 0, 0, dark ? 0.4 : 0.2)
    readonly property color previewFill: Qt.rgba(accent.r, accent.g, accent.b, 0.22)

    function border(c) {
        return Kirigami.ColorUtils.tintWithAlpha(c, dark ? "white" : "black", dark ? 0.1 : 0.15);
    }
}
