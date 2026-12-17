import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The mouse cannot be read over Bluetooth, and takes only whole blocks of settings.
Dialog {
    id: bluetoothDialog
    required property var app
    objectName: "bluetoothDialog"
    anchors.centerIn: parent
    width: Math.min(app.width - 80, 460)
    title: "Replace the settings on the mouse?"
    modal: true

    onOpened: cancelChange.forceActiveFocus()

    contentItem: ColumnLayout {
        spacing: 12

        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: "Settings can’t be read over Bluetooth. Changing one button also replaces all other buttons with the ones shown here. DPI and power settings work the same way."
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            color: palette.midlight
            text: "To keep them, first choose the profile that is on the mouse."
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            Button {
                id: cancelChange
                objectName: "bluetoothCancel"
                text: "Cancel"
                onClicked: bluetoothDialog.reject()
            }
            Button {
                objectName: "bluetoothReplace"
                text: "Replace"
                onClicked: bluetoothDialog.accept()
            }
        }
    }
}
