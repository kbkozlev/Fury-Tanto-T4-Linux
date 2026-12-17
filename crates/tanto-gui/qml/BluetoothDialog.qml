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
    title: "Use the settings shown here?"
    modal: true

    onOpened: cancelChange.forceActiveFocus()

    contentItem: ColumnLayout {
        spacing: 12

        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: "The app can’t read the mouse’s settings over Bluetooth. Your change may also replace other settings on the mouse with the ones shown here."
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
                text: "Use these settings"
                onClicked: bluetoothDialog.accept()
            }
        }
    }
}
