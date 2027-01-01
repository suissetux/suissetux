// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Ersatz für das gleichnamige Modul aus plasma-workspace, das SuisseTux nicht enthält.
// Ohne dieses Fenster bricht das Portal von KDE bei „Bildschirm freigeben“, „Fernsteuerung“, „Öffnen mit“, Bildschirmfotos und Nachfragen von Flatpak-Apps sofort ab.
// Eigenschaften und Signale heissen wie dort, weil das Portal sie so anspricht.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import QtQuick.Templates as T
import org.kde.kirigami as Kirigami

QQC2.ApplicationWindow {
    id: fenster

    property string mainText: title
    property string subtitle: ""
    property string iconName: ""
    property list<T.Action> actions
    default property Item mainItem
    readonly property alias dialogButtonBox: knoepfe
    property alias standardButtons: knoepfe.standardButtons
    property bool acceptable: true
    property int layout: Qt.Horizontal
    property bool accepted: false

    signal accept()
    signal reject()

    function present() {
        show();
        raise();
        requestActivate();
    }
    function freigeben() {
        const ok = knoepfe.standardButton(QQC2.DialogButtonBox.Ok);
        if (ok) {
            ok.enabled = acceptable;
        }
    }
    function bestaetigen(ereignis) {
        const ok = knoepfe.standardButton(QQC2.DialogButtonBox.Ok);
        ereignis.accepted = ok?.enabled ?? false;
        if (ereignis.accepted) {
            accept();
        }
    }

    visible: false
    flags: Qt.Dialog | Qt.WindowCloseButtonHint | Qt.WindowTitleHint | Qt.WindowSystemMenuHint
    color: Kirigami.Theme.backgroundColor
    minimumWidth: Math.min(aufbau.implicitWidth, Math.round(Screen.width * 0.9))
    minimumHeight: Math.min(aufbau.implicitHeight, Math.round(Screen.height * 0.9))
    width: Math.max(minimumWidth, Kirigami.Units.gridUnit * 22)
    height: minimumHeight

    onAccept: {
        accepted = true;
        close();
    }
    onReject: close()
    // Auch das Kreuz im Fenstertitel ist eine Antwort, sonst wartete das Programm für immer
    onVisibleChanged: {
        if (!visible && !accepted) {
            reject();
        }
    }
    onAcceptableChanged: freigeben()
    onStandardButtonsChanged: freigeben()
    Component.onCompleted: freigeben()

    ColumnLayout {
        id: aufbau
        anchors.fill: parent
        spacing: 0

        Keys.onEscapePressed: fenster.reject()
        Keys.onReturnPressed: ereignis => fenster.bestaetigen(ereignis)
        Keys.onEnterPressed: ereignis => fenster.bestaetigen(ereignis)

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.gridUnit
            Layout.bottomMargin: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.gridUnit

            Kirigami.Icon {
                visible: fenster.iconName.length > 0
                source: fenster.iconName
                implicitWidth: Kirigami.Units.iconSizes.large
                implicitHeight: Kirigami.Units.iconSizes.large
                Layout.alignment: Qt.AlignTop
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.smallSpacing

                // Dateinamen zeichnet das Portal aus (<filename>), alles andere ist gewöhnlicher Text
                Kirigami.Heading {
                    Layout.fillWidth: true
                    Layout.preferredWidth: Kirigami.Units.gridUnit * 18
                    level: 2
                    text: fenster.mainText
                    textFormat: Text.AutoText
                    wrapMode: Text.Wrap
                }
                QQC2.Label {
                    Layout.fillWidth: true
                    Layout.preferredWidth: Kirigami.Units.gridUnit * 18
                    visible: text.length > 0
                    text: fenster.subtitle
                    textFormat: Text.AutoText
                    wrapMode: Text.Wrap
                }
            }
        }
        QQC2.Control {
            Layout.fillWidth: true
            Layout.fillHeight: true
            focus: true
            visible: contentItem !== null
            leftPadding: Kirigami.Units.gridUnit
            rightPadding: Kirigami.Units.gridUnit
            topPadding: 0
            bottomPadding: Kirigami.Units.largeSpacing
            contentItem: fenster.mainItem
        }
        QQC2.DialogButtonBox {
            id: knoepfe
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            Layout.topMargin: 0
            visible: count > 0
            onAccepted: fenster.accept()
            onRejected: fenster.reject()

            Repeater {
                model: fenster.actions
                delegate: QQC2.Button {
                    required property T.Action modelData
                    action: modelData
                }
            }
        }
    }
}
