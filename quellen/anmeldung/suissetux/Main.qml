// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
/* SuisseTux: Anmeldebildschirm für SDDM nach dem Entwurf „Sperrbildschirm“.
   Die Anmeldung mit Passwort ist immer möglich; der Fingerabdruck wird schon vorher beim Start geprüft.
   SPDX-License-Identifier: GPL-3.0-or-later */
import QtQuick
import QtQuick.Effects
import "Texte.js" as Texte

Rectangle {
    id: bild
    width: 1440
    height: 960
    LayoutMirroring.enabled: false

    readonly property var t: Texte.fuer(Qt.locale().name)
    readonly property real s: Math.max(0.6, Math.min(width / 1440, height / 960, 1.6))
    readonly property bool haupt: typeof primaryScreen === "undefined" || primaryScreen
    // Immer Nacht, wie das Startbild: So gibt es beim Start keinen hellen Sprung
    readonly property var f: ({ grund: "#1A1B33", karte: "#23243F", text: "#F4F5F7", leise: "#C6CBE2", linie: "#3C3E63", akzent: "#A79DFF", aufAkzent: "#14152F", sanft: "#34365C", warnung: "#FFB3A7", schatten: "#80000000" })
    color: "#0F1024"

    // ---- Benutzer und Sitzung
    property var leute: []
    property int wer: 0
    readonly property bool vonHand: leute.length === 0
    readonly property var person: vonHand ? { name: nameFeld.text, anzeige: "" } : leute[Math.min(wer, leute.length - 1)]
    // Sitzungen von SuisseTux: das bisherige KWin und, wenn installiert, das neue. Die zuletzt benutzte ist vorgewählt
    property var sitzungen: []
    property int sitzung: sessionModel.lastIndex
    readonly property int welche: sitzungen.findIndex(x => x.nummer === sitzung)
    property bool laeuft: false
    property string hinweis: ""

    Repeater {
        model: userModel
        Item {
            required property string name
            required property string realName
            required property string icon
            Component.onCompleted: {
                const l = bild.leute.slice(); l.push({ name: name, anzeige: realName || name, bild: icon }); bild.leute = l;
                if (name === userModel.lastUser) bild.wer = l.length - 1;
            }
        }
    }
    Repeater {
        model: sessionModel
        Item {
            required property int index
            required property string file
            Component.onCompleted: {
                const datei = String(file).split("/").pop(); if (!datei.startsWith("suissetux")) return;
                const l = bild.sitzungen.slice(); l.push({ nummer: index, neu: datei.startsWith("suissetux-neu") }); bild.sitzungen = l;
            }
        }
    }
    Connections {
        target: sddm
        function onLoginFailed() { bild.laeuft = false; bild.hinweis = bild.t.falsch; feld.clear(); feld.forceActiveFocus(); wackeln.restart(); }
        function onLoginSucceeded() { bild.hinweis = ""; hinaus.start(); }
    }
    // Antwortet SDDM nicht, wird das Feld wieder frei
    Timer { interval: 25000; running: bild.laeuft; onTriggered: bild.laeuft = false }
    function anmelden() {
        if (laeuft || person.name === "") return;
        laeuft = true; hinweis = ""; sddm.login(person.name, feld.text, sitzung);
    }

    // ---- Landschaft: füllt jeden Bildschirm. Auf sehr breiten wird unten abgeschnitten, so bleibt der Himmel für die Uhr frei
    Image {
        anchors.fill: parent
        source: "landschaft.jpg"; fillMode: Image.PreserveAspectCrop; verticalAlignment: Image.AlignTop
    }

    Item {
        id: inhalt
        anchors.fill: parent
        visible: bild.haupt
        opacity: 0
        NumberAnimation on opacity { id: herein; to: 1; duration: 420; easing.type: Easing.OutCubic }
        NumberAnimation { id: hinaus; target: inhalt; property: "opacity"; to: 0; duration: 260 }

        // ---- Logo
        Row {
            anchors { left: parent.left; top: parent.top; leftMargin: 40 * bild.s; topMargin: 32 * bild.s }
            spacing: 13 * bild.s
            Image { width: 50 * bild.s; height: width; sourceSize: Qt.size(Math.ceil(width) * 2, Math.ceil(height) * 2); source: "logo.svg"; anchors.verticalCenter: parent.verticalCenter }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                component Wort: Text { color: bild.f.text; font { family: "Figtree"; pixelSize: 27 * bild.s } }
                Wort { text: "Suisse"; font.weight: Font.Light }
                Wort { text: "Tux"; font.weight: Font.Bold }
            }
        }

        // ---- Uhr
        Column {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 88 * bild.s }
            spacing: 14 * bild.s
            Text { id: uhr; anchors.horizontalCenter: parent.horizontalCenter; color: bild.f.text; font { family: "Figtree"; pixelSize: 148 * bild.s; weight: Font.DemiBold; features: ({ "tnum": 1 }) } }
            Text { id: datum; anchors.horizontalCenter: parent.horizontalCenter; color: bild.f.text; font { family: "Figtree"; pixelSize: 28 * bild.s } }
            Timer {
                interval: 1000; running: true; repeat: true; triggeredOnStart: true
                onTriggered: { const j = new Date(); uhr.text = Qt.locale().toString(j, Qt.locale().timeFormat(Locale.ShortFormat)); datum.text = Qt.locale().toString(j, Qt.locale().name.startsWith("en") ? "dddd, d MMMM" : Qt.locale().name.startsWith("de") ? "dddd, d. MMMM" : "dddd d MMMM"); }
            }
        }

        // ---- Karte
        Rectangle {
            id: karte
            width: 520 * bild.s
            height: spalte.implicitHeight + 64 * bild.s
            radius: 24 * bild.s
            color: bild.f.karte
            border { width: 1; color: bild.f.linie }
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.horizontalCenterOffset: versatz
            property real versatz: 0
            // Mit vielen Benutzern wird die Karte höher: dann rückt sie hinauf, statt die Knöpfe unten zu verdecken
            y: Math.min(392 * bild.s + (parent.height - 960 * bild.s) * 0.5, knoepfe.y - height - 20 * bild.s) + (1 - inhalt.opacity) * 24 * bild.s
            layer.enabled: true
            layer.effect: MultiEffect { shadowEnabled: true; shadowBlur: 1; shadowVerticalOffset: 12 * bild.s; shadowColor: bild.f.schatten; autoPaddingEnabled: true }
            Behavior on height { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            SequentialAnimation {
                id: wackeln
                NumberAnimation { target: karte; property: "versatz"; to: -10 * bild.s; duration: 60 }
                NumberAnimation { target: karte; property: "versatz"; to: 8 * bild.s; duration: 80 }
                NumberAnimation { target: karte; property: "versatz"; to: -4 * bild.s; duration: 70 }
                NumberAnimation { target: karte; property: "versatz"; to: 0; duration: 70 }
            }

            Column {
                id: spalte
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 40 * bild.s; topMargin: 36 * bild.s }
                spacing: 20 * bild.s

                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 96 * bild.s; height: width; radius: width / 2; color: bild.f.akzent
                    Text { anchors.centerIn: parent; visible: gesicht.status !== Image.Ready; text: (bild.person.anzeige || bild.person.name || "?").charAt(0).toUpperCase(); color: bild.f.aufAkzent; font { family: "Figtree"; pixelSize: 42 * bild.s; weight: Font.DemiBold } }
                    Image {
                        id: gesicht
                        anchors.fill: parent; fillMode: Image.PreserveAspectCrop; sourceSize: Qt.size(192, 192)
                        // Das Vorgabebild von SDDM zeigen wir nicht, dafür den Anfangsbuchstaben
                        source: bild.person.bild && !String(bild.person.bild).endsWith("/.face.icon") ? bild.person.bild : ""
                        visible: status === Image.Ready
                        layer.enabled: visible
                        layer.effect: MultiEffect { maskEnabled: true; maskSource: kreis; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }
                    }
                    Item { id: kreis; anchors.fill: parent; layer.enabled: true; visible: false; Rectangle { anchors.fill: parent; radius: width / 2 } }
                }
                Text {
                    visible: !bild.vonHand
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(implicitWidth, parent.width); elide: Text.ElideRight; textFormat: Text.PlainText
                    text: bild.person.anzeige; color: bild.f.text; font { family: "Figtree"; pixelSize: 26 * bild.s; weight: Font.DemiBold }
                }
                // Mehrere Benutzer: nebeneinander in der Mitte; ist es dafür zu eng, in mehreren Reihen, ab der vierten rollt es. Auch mit Tab und Leertaste
                Flickable {
                    id: namen
                    visible: bild.leute.length > 1
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: reihen.width; height: Math.min(reihen.height, 143 * bild.s); contentHeight: reihen.height
                    clip: contentHeight > height; interactive: clip; boundsBehavior: Flickable.StopAtBounds
                    function zeige(k) { contentY = Math.max(0, Math.min(k.y - 17 * bild.s, contentHeight - height)); }
                    Flow {
                        id: reihen
                        property real alle: { let b = -spacing; for (let i = 0; i < reihe.count; i++) { const k = reihe.itemAt(i); if (k) b += k.width + spacing; } return b; }
                        width: Math.max(1, Math.min(spalte.width, Math.ceil(alle)))
                        spacing: 8 * bild.s
                        Repeater {
                            id: reihe
                            model: bild.leute
                            Rectangle {
                                id: wahl
                                required property var modelData
                                required property int index
                                function nimm() { bild.wer = index; bild.hinweis = ""; feld.clear(); feld.forceActiveFocus(); }
                                width: nameText.width + 24 * bild.s; height: 34 * bild.s; radius: height / 2
                                color: index === bild.wer ? bild.f.sanft : "transparent"; border { width: activeFocus ? 2 : 1; color: index === bild.wer || activeFocus ? bild.f.akzent : bild.f.linie }
                                activeFocusOnTab: !bild.laeuft; onActiveFocusChanged: if (activeFocus) namen.zeige(wahl)
                                Keys.onSpacePressed: nimm(); Keys.onReturnPressed: nimm(); Keys.onEnterPressed: nimm()
                                Text { id: nameText; anchors.centerIn: parent; width: Math.min(implicitWidth, 220 * bild.s); elide: Text.ElideRight; text: wahl.modelData.anzeige; textFormat: Text.PlainText; color: bild.f.text; font { family: "Figtree"; pixelSize: 15 * bild.s } }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: if (!bild.laeuft) wahl.nimm() }
                            }
                        }
                    }
                }
                component Eingabe: Rectangle {
                    property alias eingabe: e
                    property string platzhalter
                    height: 64 * bild.s; radius: 12 * bild.s; color: bild.f.grund
                    border { width: 1; color: e.activeFocus ? bild.f.akzent : bild.f.leise }
                    clip: true
                    Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 6 * bild.s; rightMargin: 6 * bild.s } height: 3 * bild.s; radius: height / 2; color: bild.f.akzent; opacity: e.activeFocus ? 1 : 0; Behavior on opacity { NumberAnimation { duration: 140 } } }
                    Text { anchors { left: parent.left; leftMargin: 20 * bild.s; verticalCenter: parent.verticalCenter } visible: e.text === ""; text: parent.platzhalter; color: bild.f.leise; font { family: "Figtree"; pixelSize: 20 * bild.s } }
                    TextInput {
                        id: e
                        anchors { fill: parent; leftMargin: 20 * bild.s; rightMargin: 20 * bild.s }
                        verticalAlignment: TextInput.AlignVCenter; clip: true; color: bild.f.text; selectionColor: bild.f.akzent; selectedTextColor: bild.f.aufAkzent
                        font { family: "Figtree"; pixelSize: 20 * bild.s }
                        activeFocusOnTab: true; enabled: !bild.laeuft
                    }
                }
                Eingabe {
                    id: nameKasten
                    visible: bild.vonHand; width: parent.width; platzhalter: bild.t.name
                    eingabe.onAccepted: feld.forceActiveFocus()
                }
                Row {
                    width: parent.width; spacing: 10 * bild.s
                    Eingabe {
                        id: pwKasten
                        width: parent.width - 74 * bild.s; platzhalter: bild.t.passwort
                        eingabe.echoMode: TextInput.Password; eingabe.passwordCharacter: "●"; eingabe.inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                        eingabe.onAccepted: bild.anmelden()
                        eingabe.onTextEdited: bild.hinweis = ""
                    }
                    Rectangle {
                        id: los
                        width: 64 * bild.s; height: width; radius: 12 * bild.s
                        color: losMaus.containsMouse || activeFocus ? Qt.darker(bild.f.akzent, 1.12) : bild.f.akzent
                        scale: losMaus.pressed ? 0.95 : 1
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button; Accessible.name: bild.t.anmelden
                        Behavior on color { ColorAnimation { duration: 140 } }
                        Behavior on scale { NumberAnimation { duration: 120 } }
                        Keys.onReturnPressed: bild.anmelden()
                        Keys.onSpacePressed: bild.anmelden()
                        Image {
                            anchors.centerIn: parent; width: 28 * bild.s; height: width; sourceSize: Qt.size(width * 2, height * 2); visible: !bild.laeuft
                            source: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='" + encodeURIComponent(bild.f.aufAkzent) + "' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'><path d='M5 12h14M13 6l6 6-6 6'/></svg>"
                        }
                        // Drehender Bogen, solange das Passwort geprüft wird
                        Image {
                            anchors.centerIn: parent; width: 28 * bild.s; height: width; sourceSize: Qt.size(width * 2, height * 2); visible: bild.laeuft
                            source: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='" + encodeURIComponent(bild.f.aufAkzent) + "' stroke-width='2.6' stroke-linecap='round'><path d='M12 3a9 9 0 0 1 9 9'/></svg>"
                            RotationAnimator on rotation { from: 0; to: 360; duration: 900; loops: Animation.Infinite; running: bild.laeuft }
                        }
                        MouseArea { id: losMaus; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bild.anmelden() }
                    }
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                    text: bild.hinweis !== "" ? bild.hinweis : keyboard.capsLock ? bild.t.gross : bild.laeuft ? bild.t.pruefe : " "
                    color: bild.hinweis !== "" || keyboard.capsLock ? bild.f.warnung : bild.f.leise
                    font { family: "Figtree"; pixelSize: 16 * bild.s }
                }
            }
        }

        // ---- Knöpfe
        Row {
            id: knoepfe
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 64 * bild.s }
            spacing: 12 * bild.s
            Knopf {
                f: bild.f; s: bild.s; visible: keyboard.layouts.length > 1
                text: keyboard.layouts.length > 0 ? keyboard.layouts[keyboard.currentLayout].longName || bild.t.tastatur : bild.t.tastatur; zeichen: "M3 7h18v11H3zM7 11h.1M12 11h.1M17 11h.1M8 14.5h8"
                onGewaehlt: { keyboard.currentLayout = (keyboard.currentLayout + 1) % keyboard.layouts.length; feld.forceActiveFocus(); }
            }
            Knopf {
                f: bild.f; s: bild.s; visible: bild.sitzungen.length > 1
                text: bild.welche >= 0 && bild.sitzungen[bild.welche].neu ? bild.t.kwinNeu : bild.t.kwinBisher; zeichen: "M4 5h11v9H4zM9 10h11v9H9zM9 13h11"
                onGewaehlt: { bild.sitzung = bild.sitzungen[(bild.welche + 1) % bild.sitzungen.length].nummer; feld.forceActiveFocus(); }
            }
            Knopf { f: bild.f; s: bild.s; visible: sddm.canReboot; text: bild.t.neustart; frage: bild.t.sicher; zeichen: "M20 11a8 8 0 1 0-2.3 6M20 5v6h-6"; onGewaehlt: sddm.reboot() }
            Knopf { f: bild.f; s: bild.s; visible: sddm.canPowerOff; text: bild.t.aus; frage: bild.t.sicher; zeichen: "M12 3v8M6.6 6.6a8 8 0 1 0 10.8 0"; onGewaehlt: sddm.powerOff() }
        }
    }

    readonly property alias feld: pwKasten.eingabe
    readonly property alias nameFeld: nameKasten.eingabe
    Component.onCompleted: {
        // Nie eine fremde Sitzung ohne Wahl: Gilt die letzte nicht, kommt die erste von SuisseTux
        if (welche < 0 && sitzungen.length > 0) sitzung = sitzungen[0].nummer;
        herein.start(); const k = reihe.itemAt(wer); if (k) namen.zeige(k); (vonHand ? nameFeld : feld).forceActiveFocus(); }
    onVonHandChanged: if (!vonHand) feld.forceActiveFocus()
}
