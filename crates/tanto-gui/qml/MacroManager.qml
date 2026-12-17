import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

// Edits one macro at a time, as a list of steps, by recording it or as code. The code is what is
// kept; the list is filled from it and writes it again after each change.
Dialog {
    id: macroManager
    required property var app
    required property var controller
    readonly property var reading: JSON.parse(controller.readMacro(macroEvents.text))
    readonly property string error: reading.error ?? ""
    readonly property string problem: reading.events?.length ? reading.problem ?? "" : ""
    objectName: "macroManager"
    anchors.centerIn: parent
    width: Math.min(app.width - 80, 720)
    height: Math.min(app.height - 60, 620)
    title: "Macro manager"
    modal: true
    closePolicy: app.macroChanged ? Popup.NoAutoClose : Popup.CloseOnEscape

    function showMacro(macroDraft) {
        macroName.text = macroDraft ? macroDraft.name : ""
        macroEvents.text = macroDraft ? code(macroDraft.events) : ""
        fillSteps()
    }

    function code(events) {
        return events.map(event => {
            const key = event.code.toString(16).toUpperCase().padStart(2, "0")
            return (event.pressed ? "press " : "release ") + "0x" + key + " " + event.delay_ms
        }).join("\n")
    }

    function replaceSteps(events) {
        macroEvents.text = code(events)
        app.macroChanged = true
    }

    function fillSteps() {
        if (!error)
            macroSteps.load(reading.events)
    }

    contentItem: ColumnLayout {
        spacing: 9
        enabled: !controller.busy

        Label {
            text: "To use a macro, set a button to Macro and choose it there."
            Layout.fillWidth: true
            wrapMode: Text.Wrap
        }
        RowLayout {
            Layout.fillWidth: true
            WorkbenchCombo {
                id: macroPicker
                objectName: "macroPicker"
                Layout.fillWidth: true
                Accessible.name: "Select macro"
                model: ["New macro"].concat(app.profile.macros.map(entry => entry.name))
                currentIndex: app.macroIndex + 1
                // Qt goes back to the first entry when the list changes.
                onModelChanged: currentIndex = Qt.binding(() => app.macroIndex + 1)
                onActivated: {
                    if (app.macroChanged) {
                        currentIndex = Qt.binding(() => app.macroIndex + 1)
                        controller.status = "Keep or discard the macro edits before selecting another macro."
                    } else {
                        app.selectMacro(currentIndex - 1)
                    }
                }
            }
            WorkbenchButton {
                text: "Import .macro…"
                enabled: !app.macroChanged && !controller.busy
                onClicked: controller.chooseFile("macro", "")
            }
            WorkbenchButton {
                objectName: "exportMacro"
                text: "Export .macro…"
                enabled: app.macroIndex >= 0 && !app.macroChanged && !controller.busy
                onClicked: controller.chooseFile("export-macro", app.profile.macros[app.macroIndex].name)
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
        TabBar {
            id: view
            Layout.fillWidth: true
            onCurrentIndexChanged: {
                if (currentIndex === 0)
                    macroManager.fillSteps()
            }

            TabButton {
                objectName: "stepsTab"
                text: "Steps"
                // The list cannot show code with a mistake in it.
                enabled: !macroManager.error
            }
            TabButton {
                objectName: "recordTab"
                text: "Record"
            }
            TabButton {
                objectName: "codeTab"
                text: "Code"
            }
        }
        StackLayout {
            currentIndex: view.currentIndex
            Layout.fillWidth: true
            Layout.fillHeight: true

            MacroSteps {
                id: macroSteps
                objectName: "macroStepList"
                keys: app.controls.macro_keys
                onEdited: macroManager.replaceSteps(events())
            }
            MacroRecorder {
                linuxKeys: app.controls.linux_keys
                onRecorded: events => {
                    macroManager.replaceSteps(events)
                    view.currentIndex = 0
                }
            }
            ColumnLayout {
                spacing: 7

                ScrollView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    TextArea {
                        id: macroEvents
                        objectName: "macroEvents"
                        Accessible.name: "Macro code"
                        font.family: "monospace"
                        placeholderText: "press 0x04 50\nrelease 0x04 50"
                        onTextChanged: {
                            if (activeFocus)
                                app.macroChanged = true
                        }
                    }
                }
                Label {
                    text: "One step per line: press or release, hex key code, delay in milliseconds. Up to 46 steps. The user guide lists the key codes."
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Theme.midlight
                }
            }
        }
        Label {
            // This line stays when it is empty, so that nothing moves.
            objectName: "macroProblem"
            text: macroManager.error ? macroManager.error
                : macroManager.problem ? "The mouse cannot play this macro: " + macroManager.problem : ""
            textFormat: Text.PlainText
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Theme.highlight
        }
        RowLayout {
            Layout.fillWidth: true
            WorkbenchButton {
                objectName: "keepMacro"
                text: "Keep macro in profile"
                highlighted: true
                enabled: app.macroChanged && !macroManager.error
                onClicked: {
                    const index = app.macroIndex < 0 ? app.profile.macros.length : app.macroIndex
                    const result = controller.editMacro(app.serialise(), app.macroIndex, macroName.text, macroEvents.text)
                    if (app.loadLocal(result, app.profileName, true)) {
                        app.selectMacro(index)
                        app.macroEdited(app.profile.macros[index].name)
                    }
                }
            }
            WorkbenchButton {
                objectName: "discardMacro"
                text: "Discard edits"
                enabled: app.macroChanged
                onClicked: app.selectMacro(app.macroIndex)
            }
            WorkbenchButton {
                text: "Remove macro"
                enabled: app.macroIndex >= 0 && !app.macroChanged
                onClicked: app.loadLocal(controller.removeMacro(app.serialise(), app.macroIndex), app.profileName, true)
            }
            Item {
                Layout.fillWidth: true
            }
            WorkbenchButton {
                text: "Done"
                enabled: !app.macroChanged
                onClicked: macroManager.close()
            }
        }
    }
}
