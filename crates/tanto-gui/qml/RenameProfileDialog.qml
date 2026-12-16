import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

Dialog {
    id: renameProfileDialog
    required property var app
    required property var controller
    objectName: "renameProfileDialog"
    property var entry: null
    property string error: ""
    anchors.centerIn: parent
    width: Math.min(app.width - 80, 430)
    title: "Rename profile"
    modal: true

    function edit(profile) {
        entry = profile
        error = ""
        newName.text = profile.name
        open()
    }

    function rename() {
        if (!acceptRename.enabled)
            return
        const file = controller.renameProfile(entry.url, newName.text)
        if (file.toString().length > 0) {
            app.profileRenamed(entry.url, file)
            close()
        } else {
            error = controller.status
            newName.forceActiveFocus()
        }
    }

    onOpened: {
        newName.forceActiveFocus()
        newName.selectAll()
    }

    contentItem: ColumnLayout {
        spacing: 12

        TextField {
            id: newName
            objectName: "newProfileName"
            Layout.fillWidth: true
            Accessible.name: "New profile name"
            onTextEdited: renameProfileDialog.error = ""
            onAccepted: renameProfileDialog.rename()
        }
        Label {
            objectName: "renameError"
            visible: text.length > 0
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            color: "#e0b36a"
            text: renameProfileDialog.error
            Accessible.role: Accessible.AlertMessage
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Theme.midlight
            text: "The profile's file is renamed too. It stays in the same folder."
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            Button {
                text: "Cancel"
                onClicked: renameProfileDialog.reject()
            }
            Button {
                id: acceptRename
                objectName: "acceptRename"
                text: "Rename"
                enabled: newName.text.trim().length > 0 && newName.text.trim() !== renameProfileDialog.entry?.name
                onClicked: renameProfileDialog.rename()
            }
        }
    }
}
