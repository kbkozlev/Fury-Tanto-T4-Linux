import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: macroManager
    required property var app
    required property var controller
    objectName: "macroManager"
    anchors.centerIn: parent
    width: Math.min(app.width - 80, 650)
    title: "Macro manager"
    modal: true
    closePolicy: app.macroChanged ? Popup.NoAutoClose : Popup.CloseOnEscape

    function showMacro(macroDraft) {
        macroName.text = macroDraft ? macroDraft.name : ""
        macroEvents.text = macroDraft ? macroDraft.events.map(event => {
            const code = event.code.toString(16).toUpperCase().padStart(2, "0")
            return (event.pressed ? "press " : "release ") + "0x" + code + " " + event.delay_ms
        }).join("\n") : ""
    }

    contentItem: ColumnLayout {
        spacing: 9
        enabled: !controller.busy

        Label {
            text: "Macros are saved in the profile. To use one, set a button to Macro and choose it there. The mouse stores its own copy and plays it."
            Layout.fillWidth: true
            wrapMode: Text.Wrap
        }
        RowLayout {
            Layout.fillWidth: true
            ComboBox {
                id: macroPicker
                objectName: "macroPicker"
                Layout.fillWidth: true
                Accessible.name: "Select local macro"
                model: ["New macro"].concat(app.profile.macros.map(entry => entry.name))
                currentIndex: app.macroIndex + 1
                onActivated: {
                    if (app.macroChanged) {
                        currentIndex = Qt.binding(() => app.macroIndex + 1)
                        controller.status = "Keep or discard the macro edits before selecting another macro."
                    } else {
                        app.selectMacro(currentIndex - 1)
                    }
                }
            }
            Button {
                text: "Import .macro…"
                enabled: !app.macroChanged && !controller.busy
                onClicked: controller.chooseFile("macro")
            }
        }
        TextField {
            id: macroName
            objectName: "macroName"
            Layout.fillWidth: true
            Accessible.name: "Macro name"
            placeholderText: "Macro name"
            maximumLength: 80
            onTextEdited: app.macroChanged = true
        }
        ScrollView {
            Layout.fillWidth: true
            Layout.preferredHeight: 170
            TextArea {
                id: macroEvents
                objectName: "macroEvents"
                Accessible.name: "Macro events"
                font.family: "monospace"
                placeholderText: "press 0x04 0\nrelease 0x04 40"
                onTextChanged: {
                    if (activeFocus)
                        app.macroChanged = true
                }
            }
        }
        Label {
            text: "One step per line: press or release, hex key code, and the delay after it in milliseconds, in steps of 10. The mouse takes up to 50 steps; a delay above 1270 ms counts as an extra one."
            Layout.fillWidth: true
            wrapMode: Text.Wrap
        }
        RowLayout {
            Button {
                objectName: "keepMacro"
                text: "Keep macro in profile"
                enabled: app.macroChanged
                onClicked: {
                    const index = app.macroIndex < 0 ? app.profile.macros.length : app.macroIndex
                    const result = controller.editMacro(app.serialise(), app.macroIndex, macroName.text, macroEvents.text)
                    if (app.loadLocal(result, app.profileName, true)) {
                        app.selectMacro(index)
                        app.macroEdited(app.profile.macros[index].name)
                    }
                }
            }
            Button {
                text: "Discard macro edits"
                enabled: app.macroChanged
                onClicked: app.selectMacro(app.macroIndex)
            }
            Button {
                text: "Remove macro"
                enabled: app.macroIndex >= 0 && !app.macroChanged
                onClicked: app.loadLocal(controller.removeMacro(app.serialise(), app.macroIndex), app.profileName, true)
            }
        }
        Button {
            text: "Done"
            Layout.alignment: Qt.AlignRight
            enabled: !app.macroChanged
            onClicked: macroManager.close()
        }
    }
}
