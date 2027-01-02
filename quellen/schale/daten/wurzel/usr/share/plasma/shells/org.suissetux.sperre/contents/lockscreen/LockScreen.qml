/* SuisseTux: Sperrbildschirm für kscreenlocker nach dem Entwurf „Sperrbildschirm“.
   Prüfung und Sperre selbst macht kscreenlocker (PAM). Das Passwort geht immer, der Finger zusätzlich.
   Lässt sich diese Datei nicht laden, nimmt kscreenlocker seine eingebaute einfache Abfrage.
   SPDX-License-Identifier: GPL-3.0-or-later */
import QtCore
import QtQuick
import QtQuick.Effects
import QtQuick.Window

Rectangle {
    id: bild
    // Schnittstelle, die kscreenlocker erwartet
    property bool debug: false
    property string notification
    property bool viewVisible: false
    property bool suspendToRamSupported: false
    property bool suspendToDiskSupported: false
    property bool locked: false
    signal suspendToDisk()
    signal suspendToRam()
    signal clearPassword()
    signal notificationRepeated()

    implicitWidth: 1440; implicitHeight: 960
    readonly property var texte: ({
        de: { passwort: "Passwort", auf: "Entsperren", falsch: "Das Passwort stimmt nicht. Bitte noch einmal versuchen.", pruefe: "Einen Moment …", finger: "Oder Finger auf den Sensor legen", fingerFalsch: "Finger nicht erkannt. Das Passwort geht immer.", fingerNochmal: "Bitte den Finger noch einmal auflegen.", fingerPause: "Zu viele Versuche. Kurz warten oder das Passwort eingeben.", fingerGesperrt: "Der Fingerabdruck ist gesperrt. Bitte das Passwort eingeben.", ruhe: "Standby" },
        fr: { passwort: "Mot de passe", auf: "Déverrouiller", falsch: "Mot de passe incorrect. Veuillez réessayer.", pruefe: "Un instant…", finger: "Ou posez le doigt sur le capteur", fingerFalsch: "Doigt non reconnu. Le mot de passe fonctionne toujours.", fingerNochmal: "Veuillez reposer le doigt sur le capteur.", fingerPause: "Trop d’essais. Patientez un instant ou saisissez le mot de passe.", fingerGesperrt: "L’empreinte digitale est bloquée. Veuillez saisir le mot de passe.", ruhe: "Mettre en veille" },
        it: { passwort: "Password", auf: "Sblocca", falsch: "Password errata. Riprovare.", pruefe: "Un momento…", finger: "Oppure appoggiare il dito sul sensore", fingerFalsch: "Dito non riconosciuto. La password funziona sempre.", fingerNochmal: "Appoggiare di nuovo il dito.", fingerPause: "Troppi tentativi. Attendere un momento o inserire la password.", fingerGesperrt: "L’impronta digitale è bloccata. Inserire la password.", ruhe: "Sospendi" },
        en: { passwort: "Password", auf: "Unlock", falsch: "That password is not correct. Please try again.", pruefe: "One moment…", finger: "Or place your finger on the sensor", fingerFalsch: "Finger not recognised. Your password always works.", fingerNochmal: "Please place your finger again.", fingerPause: "Too many attempts. Wait a moment or enter your password.", fingerGesperrt: "The fingerprint is locked. Please enter your password.", ruhe: "Sleep" } })
    readonly property var t: texte[Qt.locale().name.slice(0, 2)] || texte.en
    readonly property real s: Math.max(0.6, Math.min(width / 1440, height / 960, 1.6))
    SystemPalette { id: palette }
    readonly property bool dunkel: palette.window.hslLightness < 0.5
    readonly property string art: dunkel ? "dunkel" : "hell"   // kscreenlocker lädt nur Dateien, keine data:-Adressen
    readonly property var f: eigen || grundfarben
    // Gewähltes Design: Die Farben kommen aus dem Farbschema. Mit dem Grunddesign (leer) gelten die festen darunter, mit demselben Blau wie der Desktop; dunkel markiert es in „sanft“.
    function misch(a, b, t) { return Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1); }
    readonly property var werk: ["#0B5FCC", "#E3EDFB", "#6CB1FF", "#37465C"]   // Auswahlfarben des Grunddesigns in den KDE-Farbschemas
    readonly property var eigen: {
        const p = palette, a = p.highlight, g = grundfarben;
        if (werk.some(w => Qt.colorEqual(a, w)) || Qt.colorEqual(p.base, p.text)) return null;
        const w = misch(p.base, a, dunkel ? 0.2 : 0.12), b = dunkel ? [misch(w, p.window, 0.45), misch(w, p.window, 0.62), misch(w, p.window, 0.8)] : [misch(p.window, w, 0.7), misch(w, a, 0.1), misch(w, a, 0.22)];
        return { grund: p.window, karte: p.base, text: p.text, leise: misch(p.text, p.base, dunkel ? 0.27 : 0.28), linie: misch(p.base, p.text, dunkel ? 0.13 : 0.12), akzent: a, aufAkzent: p.highlightedText, sanft: w,
                 berg1: b[0], berg2: b[1], berg3: b[2], warnung: g.warnung, schatten: dunkel ? g.schatten : "#2E0A1222" };
    }
    readonly property var grundfarben: dunkel
        ? ({ grund: "#1A1B33", karte: "#23243F", text: "#F4F5F7", leise: "#C6CBE2", linie: "#3C3E63", akzent: "#6CB1FF", aufAkzent: "#0A1A2E", sanft: "#37465C", warnung: "#FFB3A7", schatten: "#80000000" })
        : ({ grund: "#F7F8FA", karte: "#FFFFFF", text: "#1B1B1F", leise: "#4D5468", linie: "#E1E3E8", akzent: "#0B5FCC", aufAkzent: "#FFFFFF", sanft: "#E3EDFB", warnung: "#B3261E", schatten: "#47303A78" })
    color: eigen ? f.grund : dunkel ? "#0F1024" : "#E9ECFC"

    // ---- Standby
    // Der Sperrbildschirm von KWin ab 6.8 bietet das nicht mehr selbst an. Der Desktop läuft dahinter weiter: Er schreibt in diese Datei, ob Standby geht, und führt es aus, wenn hier jemand darum bittet
    Settings { id: wunsch; location: StandardPaths.writableLocation(StandardPaths.RuntimeLocation) + "/suissetux/sperre.ini"; property bool standby: false; property string bitte: "" }
    readonly property bool ruhen: suspendToRamSupported || wunsch.standby
    function ruhe() { if (suspendToRamSupported) suspendToRam(); else { wunsch.bitte = String(Date.now()); wunsch.sync(); } }

    // ---- Prüfung
    property bool laeuft: false
    property string hinweis: ""
    // Das Programm hinter dem Finger (fingerabdruck-sperre) meldet, was der Sensor macht. Nach dem Standby öffnet es ihn von selbst neu.
    property bool finger: false
    property string fingerText: ""
    function fingerMeldung(m) {
        finger = m === "bereit" || (finger && (m === "falsch" || m === "nochmal"));
        fingerText = m === "falsch" ? t.fingerFalsch : m === "nochmal" ? t.fingerNochmal : m === "pause" ? t.fingerPause : m === "gesperrt" ? t.fingerGesperrt : "";
        if (m === "falsch" || m === "nochmal") fingerWeg.restart(); else fingerWeg.stop();
    }
    Timer { id: fingerWeg; interval: 5000; onTriggered: bild.fingerText = "" }
    readonly property string person: typeof kscreenlocker_userName === "undefined" ? "" : kscreenlocker_userName
    readonly property string foto: typeof kscreenlocker_userImage === "undefined" ? "" : String(kscreenlocker_userImage)
    // PAM bremst nach einem Fehler einige Sekunden. Wer schon wieder tippt, muss nicht warten: Die Eingabe wird dann nachgereicht.
    property bool nachreichen: false
    // Wahr, solange PAM auf das Passwort wartet. Nur dann kommt eine Antwort auch an.
    property bool offen: false
    function antworten() { offen = false; nachreichen = false; authenticator.respond(feld.text); }
    function los() { if (laeuft || feld.text === "") return; laeuft = true; hinweis = ""; if (offen) antworten(); else { nachreichen = true; if (!neu.running) authenticator.startAuthenticating(); } }
    function bereit() { offen = true; if (nachreichen) antworten(); else laeuft = false; feld.forceActiveFocus(); }
    Connections {
        target: authenticator
        function onSucceeded() { Qt.quit(); }
        function onFailed(art) {
            if (art !== 0) { if (art & 1) bild.finger = false; return; }
            bild.offen = false; bild.laeuft = false; bild.nachreichen = false; bild.hinweis = bild.t.falsch; feld.clear(); wackeln.restart(); neu.restart();
        }
        function onNoninteractiveInfo(art, wer) { if (art & 1) bild.fingerMeldung(wer.infoMessage.trim()); }
        function onPromptForSecretChanged() { if (authenticator.promptForSecret) bild.bereit(); }
        function onPromptChanged() { if (authenticator.prompt) bild.bereit(); }
        function onErrorMessageChanged() { if (authenticator.errorMessage) bild.hinweis = authenticator.errorMessage; }
    }
    Timer { id: neu; interval: 3000; onTriggered: authenticator.startAuthenticating() }
    // Nach der automatischen Sperre lehnt kscreenlocker den Start während der Schonzeit still ab. Darum so lange anstossen, bis PAM fragt.
    Timer { interval: 700; repeat: true; running: !bild.offen && !neu.running && (!bild.laeuft || bild.nachreichen); onTriggered: authenticator.startAuthenticating() }
    // Bleibt eine Antwort aus, wird das Feld wieder frei: Niemand soll ausgesperrt sein
    Timer { interval: 30000; running: bild.laeuft; onTriggered: { bild.offen = false; bild.laeuft = false; bild.nachreichen = false; authenticator.startAuthenticating(); } }
    onClearPassword: { feld.clear(); feld.forceActiveFocus(); }
    Component.onCompleted: { herein.start(); authenticator.startAuthenticating(); feld.forceActiveFocus(); }

    // ---- Landschaft: füllt jeden Bildschirm. Auf sehr breiten wird unten abgeschnitten, so bleibt der Himmel für die Uhr frei
    Image {
        anchors.fill: parent
        source: "landschaft-" + bild.art + ".jpg"; visible: !bild.eigen; fillMode: Image.PreserveAspectCrop; verticalAlignment: Image.AlignTop
    }
    // Dieselben Berge, gezeichnet in den Farben des Designs (Linien wie in quellen/designs/src/landschaft.rs)
    Canvas {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: Math.min(parent.width * 560 / 1440, parent.height * 0.622); visible: !!bild.eigen
        readonly property var farben: bild.f
        onFarbenChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"); c.reset(); if (!bild.eigen) return; c.scale(width / 1440, height / 560);
            const m = bild.misch, a = farben.berg1, b = farben.berg2, d = farben.berg3, hell = Qt.rgba(1, 1, 1, 1), stufen = [a, m(a, b, 0.5), b, m(b, d, 0.5), d];
            [
                "M0 140C6 141 32 142 45 146C58 150 59 172 91 171C123 169 221 148 272 137C323 126 416 106 456 91C496 76 524 32 557 33C589 34 661 85 688 99C715 112 734 131 752 131C770 130 792 91 816 94C840 97 896 148 925 149C954 151 998 115 1024 105C1050 95 1085 74 1109 77C1132 80 1159 115 1192 125C1225 135 1313 151 1344 149C1375 148 1403 117 1416 114C1429 110 1437 123 1440 125V560H0Z",
                "M0 158C13 160 67 180 96 172C125 164 177 125 208 102C239 78 286 7 315 2C345 -2 392 54 419 69C446 85 490 107 509 112C527 118 534 100 552 109C570 118 614 158 640 177C666 195 700 241 736 243C772 244 857 189 896 189C935 189 985 245 1016 240C1047 234 1087 172 1120 152C1153 132 1219 96 1253 97C1286 98 1334 149 1360 161C1386 174 1429 182 1440 186V560H0Z",
                "M0 195C8 192 36 168 56 174C76 179 120 217 144 235C168 252 199 288 224 299C249 310 292 320 320 315C348 309 391 261 427 261C463 261 537 319 576 318C615 317 668 272 704 253C740 235 796 188 832 187C868 187 933 233 960 247C987 262 1010 287 1024 292C1038 296 1035 274 1059 278C1084 282 1162 323 1200 321C1238 318 1294 279 1328 261C1362 243 1424 199 1440 189V560H0Z",
                "M0 385C13 387 67 402 96 399C125 396 177 372 208 362C239 352 284 327 320 330C356 333 426 368 464 382C502 395 554 424 592 426C630 429 700 399 736 397C772 396 812 418 848 414C884 410 952 380 992 367C1032 353 1098 319 1136 319C1174 319 1228 354 1264 367C1300 379 1367 404 1392 410C1417 415 1433 404 1440 403V560H0Z",
                "M0 440C16 443 78 454 112 460C146 466 202 479 240 486C278 493 332 512 384 512C436 512 545 486 608 485C671 483 778 503 832 504C886 506 947 492 992 492C1037 492 1112 506 1152 504C1192 503 1240 487 1280 478C1320 470 1418 448 1440 443V560H0Z"
            ].forEach((k, i) => { c.path = k; c.fillStyle = m(stufen[i], hell, bild.dunkel ? 0.09 : 0.22); c.fill(); c.translate(0, 7); c.path = k; c.fillStyle = stufen[i]; c.fill(); c.translate(0, -7); });
        }
    }
    MouseArea { anchors.fill: parent; onPressed: feld.forceActiveFocus() }

    Item {
        id: inhalt
        anchors.fill: parent
        opacity: 0
        NumberAnimation { id: herein; target: inhalt; property: "opacity"; to: 1; duration: 320; easing.type: Easing.OutCubic }

        Column {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 88 * bild.s }
            spacing: 14 * bild.s
            Text { id: uhr; anchors.horizontalCenter: parent.horizontalCenter; color: bild.f.text; font { family: "Figtree"; pixelSize: 148 * bild.s; weight: Font.DemiBold; features: ({ "tnum": 1 }) } }
            Text { id: datum; anchors.horizontalCenter: parent.horizontalCenter; color: bild.f.text; font { family: "Figtree"; pixelSize: 28 * bild.s } }
            Timer {
                // Weckt nur zur vollen Minute
                id: takt; interval: 1; running: true; repeat: true; triggeredOnStart: true
                onTriggered: { const j = new Date(), l = Qt.locale(); uhr.text = l.toString(j, l.timeFormat(Locale.ShortFormat)); datum.text = l.toString(j, l.name.startsWith("en") ? "dddd, d MMMM" : l.name.startsWith("de") ? "dddd, d. MMMM" : "dddd d MMMM"); takt.interval = 60050 - j.getSeconds() * 1000 - j.getMilliseconds(); }
            }
        }

        Rectangle {
            id: karte
            property real versatz: 0
            width: 520 * bild.s; height: spalte.implicitHeight + 64 * bild.s; radius: 24 * bild.s
            color: bild.f.karte; border { width: 1; color: bild.f.linie }
            anchors { horizontalCenter: parent.horizontalCenter; horizontalCenterOffset: versatz }
            y: 392 * bild.s + (parent.height - 960 * bild.s) * 0.5 + (1 - inhalt.opacity) * 24 * bild.s
            layer.enabled: true
            layer.effect: MultiEffect { shadowEnabled: true; shadowBlur: 1; shadowVerticalOffset: 12 * bild.s; shadowColor: bild.f.schatten; autoPaddingEnabled: true }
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
                    Text { anchors.centerIn: parent; visible: gesicht.status !== Image.Ready; text: (bild.person || "?").charAt(0).toUpperCase(); color: bild.f.aufAkzent; font { family: "Figtree"; pixelSize: 42 * bild.s; weight: Font.DemiBold } }
                    Image {
                        id: gesicht
                        anchors.fill: parent; fillMode: Image.PreserveAspectCrop; sourceSize: Qt.size(192, 192); source: bild.foto; visible: status === Image.Ready
                        layer.enabled: visible; layer.effect: MultiEffect { maskEnabled: true; maskSource: kreis; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }
                    }
                    Item { id: kreis; anchors.fill: parent; layer.enabled: true; visible: false; Rectangle { anchors.fill: parent; radius: width / 2 } }
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(implicitWidth, parent.width); elide: Text.ElideRight; textFormat: Text.PlainText
                    text: bild.person; color: bild.f.text; font { family: "Figtree"; pixelSize: 26 * bild.s; weight: Font.DemiBold }
                }
                Row {
                    width: parent.width; spacing: 10 * bild.s
                    Rectangle {
                        width: parent.width - 74 * bild.s; height: 64 * bild.s; radius: 12 * bild.s; color: bild.f.grund; clip: true
                        border { width: 1; color: feld.activeFocus ? bild.f.akzent : bild.f.leise }
                        Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 6 * bild.s; rightMargin: 6 * bild.s } height: 3 * bild.s; radius: height / 2; color: bild.f.akzent; visible: feld.activeFocus }
                        Text { anchors { left: parent.left; leftMargin: 20 * bild.s; verticalCenter: parent.verticalCenter } visible: feld.text === ""; text: bild.t.passwort; color: bild.f.leise; font { family: "Figtree"; pixelSize: 20 * bild.s } }
                        TextInput {
                            id: feld
                            anchors { fill: parent; leftMargin: 20 * bild.s; rightMargin: 20 * bild.s }
                            verticalAlignment: TextInput.AlignVCenter; clip: true; color: bild.f.text; selectionColor: bild.f.akzent; selectedTextColor: bild.f.aufAkzent
                            font { family: "Figtree"; pixelSize: 20 * bild.s }
                            echoMode: TextInput.Password; passwordCharacter: "●"; inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                            focus: true; activeFocusOnTab: true; readOnly: bild.laeuft
                            onAccepted: bild.los()
                            onTextEdited: bild.hinweis = ""
                            Keys.onEscapePressed: clear()
                        }
                    }
                    Rectangle {
                        width: 64 * bild.s; height: width; radius: 12 * bild.s
                        color: maus.containsMouse || activeFocus ? Qt.darker(bild.f.akzent, 1.12) : bild.f.akzent
                        scale: maus.pressed ? 0.95 : 1; activeFocusOnTab: true
                        Accessible.role: Accessible.Button; Accessible.name: bild.t.auf
                        Behavior on color { ColorAnimation { duration: 140 } }
                        Behavior on scale { NumberAnimation { duration: 120 } }
                        Keys.onReturnPressed: bild.los()
                        Keys.onSpacePressed: bild.los()
                        Image {
                            anchors.centerIn: parent; width: 28 * bild.s; height: width; sourceSize: Qt.size(width * 2, height * 2)
                            source: "pfeil-" + bild.art + ".svg"
                        }
                        MouseArea { id: maus; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bild.los() }
                    }
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; textFormat: Text.PlainText
                    text: bild.hinweis || (bild.laeuft ? bild.t.pruefe : bild.fingerText || (bild.finger ? bild.t.finger : " "))
                    color: bild.hinweis || (!bild.laeuft && bild.fingerText) ? bild.f.warnung : bild.f.leise
                    font { family: "Figtree"; pixelSize: 16 * bild.s }
                }
            }
        }
        Knopf {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 64 * bild.s }
            f: bild.f; s: bild.s; visible: bild.ruhen; text: bild.t.ruhe; zeichen: "ruhe-" + bild.art + ".svg"
            onGewaehlt: bild.ruhe()
        }
    }
}
