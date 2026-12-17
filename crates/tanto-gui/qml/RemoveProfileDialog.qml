import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: removeProfileDialog
    required property var app
    required property var controller
    objectName: "removeProfileDialog"
    property var entry: null
    readonly property bool inUse: entry !== null && entry.url === app.profileUrl
    anchors.centerIn: parent
    width: Math.min(app.width - 80, 460)
    title: inUse ? "This profile is in use" : "Remove profile?"
    modal: true

    function remove(trash) {
        const file = entry.url
        close()
        controller.removeProfile(file, trash)
    }

    onOpened: cancelRemoval.forceActiveFocus()
    onClosed: entry = null

    contentItem: ColumnLayout {
        spacing: 12

        Label {
            visible: removeProfileDialog.inUse
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            font.weight: Font.DemiBold
            text: "Main is applied instead."
                + (app.dirty || app.macroChanged ? " Unsaved edits are lost." : "")
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: "Remove “" + (removeProfileDialog.entry?.name ?? "") + "” from the list, or also move its file to Trash?"
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WrapAnywhere
            textFormat: Text.PlainText
            color: palette.midlight
            text: removeProfileDialog.entry?.location ?? ""
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            Button {
                id: cancelRemoval
                text: "Cancel"
                onClicked: removeProfileDialog.reject()
            }
            Button {
                id: removeFromList
                objectName: "removeFromList"
                text: "Remove from list"
                onClicked: removeProfileDialog.remove(false)
            }
            Button {
                id: moveToTrash
                text: "Move to Trash"
                onClicked: removeProfileDialog.remove(true)
            }
        }
    }
}
