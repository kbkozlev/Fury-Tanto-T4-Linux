import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts
import Tanto.Workbench

ApplicationWindow {
    id: window
    visible: true
    width: 900
    height: 760
    minimumWidth: 690
    minimumHeight: 610
    title: "Fury Tanto T4"

    readonly property color ink: "#eef8f7"
    readonly property color mutedInk: "#b1cfcd"
    readonly property color teal: "#153939"
    readonly property var controls: JSON.parse(editor.controls())
    readonly property var devices: JSON.parse(editor.devicesJson)
    property var profile: JSON.parse(editor.mainProfile())
    property string profileName: "Main"
    property bool dirty: false
    property string discardAction: ""
    property int macroIndex: -1
    property bool macroChanged: false

    function serialise() {
        return JSON.stringify(profile)
    }

    function edit(transform) {
        const updated = JSON.parse(serialise())
        transform(updated)
        profile = updated
        dirty = true
    }

    function loadLocal(data, name, changed) {
        if (data.length === 0)
            return false
        profile = JSON.parse(data)
        profileName = name
        dirty = changed
        selectMacro(Math.min(macroIndex, profile.macros.length - 1))
        return true
    }

    function displayFileName(url) {
        const name = url.toString().split("/").pop()
        try {
            return decodeURIComponent(name)
        } catch (error) {
            return name
        }
    }

    function requestDiscard(action) {
        if (dirty || macroChanged) {
            discardAction = action
            discardDialog.open()
        } else {
            runDiscard(action)
        }
    }

    function runDiscard(action) {
        if (action === "open") {
            openDialog.open()
        } else if (action === "reset") {
            loadLocal(editor.mainProfile(), "Main", false)
            editor.status = "Main restored in the editor; mouse unchanged."
        } else {
            dirty = false
            macroChanged = false
            close()
        }
    }

    function actionCode(index) {
        if (index < 4)
            return profile.other_actions[index]
        return index === 4 ? profile.forward_action : profile.back_action
    }

    function actionOptions(code) {
        const options = [
            {
                code: -1,
                label: "Not set"
            }
        ]
        for (const action of controls.actions) {
            if (action.writable || action.code === 17 || action.code === code) {
                options.push({
                    code: action.code,
                    label: action.label + (action.writable ? "" : " · local only")
                })
            }
        }
        if (code !== null && !options.some(action => action.code === code))
            options.push({
                code: code,
                label: "Imported action " + code + " · local only"
            })
        return options
    }

    function setAction(index, action) {
        edit(updated => {
            const code = action < 0 ? null : action
            if (index < 4)
                updated.other_actions[index] = code
            else if (index === 4)
                updated.forward_action = code
            else
                updated.back_action = code
            if (code !== 17)
                updated.macro_bindings[index] = null
        })
    }

    function selectMacro(index) {
        macroIndex = index
        const macroDraft = index < 0 ? null : profile.macros[index]
        macroName.text = macroDraft ? macroDraft.name : ""
        macroEvents.text = macroDraft ? macroDraft.events.map(event => {
            const code = event.code.toString(16).toUpperCase().padStart(2, "0")
            return (event.pressed ? "press " : "release ") + "0x" + code + " " + event.delay_ms
        }).join("\n") : ""
        macroChanged = false
    }

    onClosing: function (event) {
        if (editor.busy) {
            event.accepted = false
        } else if (dirty || macroChanged) {
            event.accepted = false
            requestDiscard("close")
        }
    }

    Editor {
        id: editor
        Component.onCompleted: refresh()
    }

    Timer {
        interval: 50
        repeat: true
        running: editor.busy
        onTriggered: editor.pollJob()
    }

    header: Rectangle {
        color: window.teal
        implicitHeight: headerLayout.implicitHeight + 36

        ColumnLayout {
            id: headerLayout
            anchors.fill: parent
            anchors.margins: 18
            anchors.leftMargin: 30
            anchors.rightMargin: 30
            spacing: 13

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Label {
                    text: "Fury Tanto T4"
                    font.pixelSize: 28
                    font.weight: Font.DemiBold
                    color: window.ink
                    Layout.fillWidth: true
                }

                Button {
                    text: "Open profile…"
                    enabled: !editor.busy
                    onClicked: window.requestDiscard("open")
                }
                Button {
                    text: "Reset to Main"
                    enabled: !editor.busy
                    onClicked: window.requestDiscard("reset")
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Label {
                    text: "Device"
                    color: window.ink
                }
                ComboBox {
                    id: devicePicker
                    Layout.preferredWidth: 420
                    Layout.maximumWidth: 420
                    Layout.fillWidth: true
                    Accessible.name: "Select device"
                    model: window.devices
                    textRole: "label"
                    displayText: count > 0 ? currentText : (editor.busy ? "Checking devices…" : "No device selected")
                    enabled: count > 0 && !editor.busy
                }
                Button {
                    text: "Refresh"
                    enabled: !editor.busy
                    onClicked: {
                        devicePicker.currentIndex = 0
                        editor.refresh()
                    }
                }
                Item {
                    Layout.fillWidth: true
                }
            }

            Label {
                Layout.fillWidth: true
                elide: Text.ElideRight
                color: window.mutedInk
                text: "Editing " + window.profileName + (window.dirty || window.macroChanged ? " • Unsaved" : "") + " · Local profile, not mouse readback"
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        TabBar {
            id: tabs
            Layout.fillWidth: true
            TabButton {
                text: "Sensitivity"
            }
            TabButton {
                text: "Buttons"
            }
            TabButton {
                text: "Power & sensor"
            }
            TabButton {
                text: "Macros"
            }
        }

        StackLayout {
            currentIndex: tabs.currentIndex
            Layout.fillWidth: true
            Layout.fillHeight: true

            PageScroll {
                SectionTitle {
                    title: "DPI stages"
                    subtitle: "The DPI button cycles through enabled stages."
                }
                Repeater {
                    model: 8
                    RowLayout {
                        id: stageRow
                        required property int index
                        readonly property var stage: window.profile.stages[index]
                        Layout.fillWidth: true
                        spacing: 14

                        CheckBox {
                            text: "Stage " + (stageRow.index + 1)
                            Layout.preferredWidth: 106
                            checked: stageRow.stage.enabled
                            onToggled: window.edit(updated => updated.stages[stageRow.index].enabled = checked)
                        }
                        NumericInput {
                            Accessible.name: "DPI for stage " + (stageRow.index + 1)
                            number: stageRow.stage.dpi
                            onValueEdited: value => window.edit(updated => updated.stages[stageRow.index].dpi = value)
                        }
                        Label {
                            text: "DPI"
                        }
                        Label {
                            visible: window.profile.active_stage === stageRow.index + 1
                            text: "Selected in profile"
                            font.weight: Font.DemiBold
                        }
                        Item {
                            Layout.fillWidth: true
                        }
                    }
                }

                SettingChoice {
                    label: "Active stage"
                    choices: ["Not set", "Stage 1", "Stage 2", "Stage 3", "Stage 4", "Stage 5", "Stage 6", "Stage 7", "Stage 8"]
                    selection: window.profile.active_stage ?? 0
                    onChosen: choice => window.edit(updated => updated.active_stage = choice || null)
                }
                SettingChoice {
                    label: "Polling rate"
                    choices: ["Not set", "125 Hz", "250 Hz", "500 Hz", "1,000 Hz"]
                    selection: [null, 125, 250, 500, 1000].indexOf(window.profile.polling_hz)
                    onChosen: choice => window.edit(updated => updated.polling_hz = [null, 125, 250, 500, 1000][choice])
                }
            }

            PageScroll {
                SectionTitle {
                    title: "Button assignments"
                    subtitle: "Assignments apply to the physical controls named below. Macros stay in the local profile."
                }
                Repeater {
                    model: window.controls.buttons
                    ColumnLayout {
                        id: buttonRow
                        required property int index
                        required property string modelData
                        spacing: 4
                        Layout.fillWidth: true

                        RowLayout {
                            Layout.fillWidth: true

                            Label {
                                text: buttonRow.modelData
                                Layout.preferredWidth: 190
                            }
                            ComboBox {
                                id: actionPicker
                                Layout.preferredWidth: 330
                                Accessible.name: buttonRow.modelData + " action"
                                model: window.actionOptions(window.actionCode(buttonRow.index))
                                textRole: "label"
                                valueRole: "code"
                                currentIndex: indexOfValue(window.actionCode(buttonRow.index) ?? -1)
                                onActivated: window.setAction(buttonRow.index, currentValue)
                            }
                        }

                        SettingChoice {
                            visible: window.actionCode(buttonRow.index) === 17
                            label: "Attached macro"
                            choices: ["None"].concat(window.profile.macros.map(entry => entry.name))
                            selection: Math.max(0, choices.indexOf(window.profile.macro_bindings[buttonRow.index]))
                            onChosen: choice => window.edit(updated => {
                                    updated.macro_bindings[buttonRow.index] = choice ? updated.macros[choice - 1].name : null
                                })
                        }
                    }
                }
            }

            PageScroll {
                SectionTitle {
                    title: "Power & sensor"
                    subtitle: "Power, debounce and sensor changes are sent over wired USB. Lift-off distance is local only."
                }
                Repeater {
                    model: [
                        {
                            key: "sleep_seconds",
                            label: "Sleep",
                            units: "seconds · 30–1,800, in steps of 30"
                        },
                        {
                            key: "hibernation_minutes",
                            label: "Hibernation",
                            units: "minutes · 1–60"
                        },
                        {
                            key: "debounce_ms",
                            label: "Debounce",
                            units: "ms · 4–50, in steps of 2"
                        }
                    ]
                    RowLayout {
                        id: powerRow
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 12

                        Label {
                            text: powerRow.modelData.label
                            Layout.preferredWidth: 173
                        }
                        NumericInput {
                            Accessible.name: powerRow.modelData.label
                            number: window.profile.advanced[powerRow.modelData.key]
                            onValueEdited: value => window.edit(updated => updated.advanced[powerRow.modelData.key] = value)
                        }
                        Label {
                            text: powerRow.modelData.units
                        }
                    }
                }
                Repeater {
                    model: [
                        {
                            key: "ripple_control",
                            label: "Jitter control"
                        },
                        {
                            key: "angle_snapping",
                            label: "Angle snapping"
                        }
                    ]
                    SettingChoice {
                        id: sensorRow
                        required property var modelData
                        label: modelData.label
                        choices: ["Not set", "Off", "On"]
                        selection: [null, false, true].indexOf(window.profile.advanced[modelData.key])
                        onChosen: choice => window.edit(updated => {
                                updated.advanced[sensorRow.modelData.key] = [null, false, true][choice]
                            })
                    }
                }
                SettingChoice {
                    label: "Lift-off distance"
                    choices: ["Not set", "1 mm · local only", "2 mm · local only"]
                    selection: window.profile.advanced.lift_off_mm ?? 0
                    onChosen: choice => window.edit(updated => updated.advanced.lift_off_mm = choice || null)
                }
            }

            PageScroll {
                SectionTitle {
                    title: "Local macros"
                    subtitle: "Import or edit event sequences. The app does not upload or play macros."
                }
                RowLayout {
                    Layout.fillWidth: true
                    ComboBox {
                        id: macroPicker
                        Layout.fillWidth: true
                        Accessible.name: "Select local macro"
                        model: ["New macro"].concat(window.profile.macros.map(entry => entry.name))
                        currentIndex: window.macroIndex + 1
                        onActivated: {
                            if (window.macroChanged) {
                                currentIndex = window.macroIndex + 1
                                editor.status = "Keep or discard the macro edits before selecting another macro."
                            } else {
                                window.selectMacro(currentIndex - 1)
                            }
                        }
                    }
                    Button {
                        text: "Import .macro…"
                        enabled: !window.macroChanged
                        onClicked: macroDialog.open()
                    }
                }
                TextField {
                    id: macroName
                    Layout.fillWidth: true
                    Accessible.name: "Macro name"
                    placeholderText: "Macro name"
                    maximumLength: 80
                    onTextEdited: window.macroChanged = true
                }
                ScrollView {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 170
                    TextArea {
                        id: macroEvents
                        Accessible.name: "Macro events"
                        font.family: "monospace"
                        placeholderText: "press 0x04 0\nrelease 0x04 40"
                        onTextChanged: {
                            if (activeFocus)
                                window.macroChanged = true
                        }
                    }
                }
                Label {
                    text: "One event per line: press or release, hex key code, delay in milliseconds."
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                }
                RowLayout {
                    Button {
                        text: "Keep macro in profile"
                        enabled: window.macroChanged
                        onClicked: {
                            const index = window.macroIndex < 0 ? window.profile.macros.length : window.macroIndex
                            const result = editor.editMacro(window.serialise(), window.macroIndex, macroName.text, macroEvents.text)
                            if (window.loadLocal(result, window.profileName, true))
                                window.selectMacro(index)
                        }
                    }
                    Button {
                        text: "Discard macro edits"
                        enabled: window.macroChanged
                        onClicked: window.selectMacro(window.macroIndex)
                    }
                    Button {
                        text: "Remove from profile"
                        enabled: window.macroIndex >= 0 && !window.macroChanged
                        onClicked: window.loadLocal(editor.removeMacro(window.serialise(), window.macroIndex), window.profileName, true)
                    }
                }
            }
        }
    }

    footer: ToolBar {
        implicitHeight: footerLayout.implicitHeight + 18

        RowLayout {
            id: footerLayout
            anchors.fill: parent
            anchors.margins: 9
            anchors.leftMargin: 24
            anchors.rightMargin: 24
            spacing: 12

            Label {
                Layout.fillWidth: true
                text: editor.status
                wrapMode: Text.Wrap
                Accessible.ignored: text.length === 0
            }
            Button {
                text: "Save profile…"
                enabled: !editor.busy && !window.macroChanged
                onClicked: saveDialog.open()
            }
            Button {
                text: editor.isDemo() ? "Simulate save…" : "Save to mouse…"
                highlighted: true
                enabled: !editor.busy && !window.macroChanged && devicePicker.currentIndex >= 0 && window.devices[devicePicker.currentIndex]?.writable === true
                onClicked: {
                    if (editor.prepare(devicePicker.currentIndex, window.serialise()))
                        applyDialog.open()
                }
            }
        }
    }

    FileDialog {
        id: openDialog
        title: "Open profile"
        nameFilters: ["Tanto profiles (*.json *.pro)", "All files (*)"]
        onAccepted: window.loadLocal(editor.loadProfile(selectedFile), window.displayFileName(selectedFile), false)
    }

    FileDialog {
        id: saveDialog
        title: "Save local profile"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "json"
        nameFilters: ["Tanto profiles (*.json)"]
        onAccepted: {
            if (editor.saveProfile(selectedFile, window.serialise())) {
                window.profileName = window.displayFileName(selectedFile)
                window.dirty = false
            }
        }
    }

    FileDialog {
        id: macroDialog
        title: "Import Windows macro"
        nameFilters: ["Windows macros (*.macro)", "All files (*)"]
        onAccepted: {
            if (window.loadLocal(editor.importMacro(selectedFile, window.serialise()), window.profileName, true))
                window.selectMacro(window.profile.macros.length - 1)
        }
    }

    Dialog {
        id: discardDialog
        anchors.centerIn: parent
        title: "Discard unsaved edits?"
        modal: true
        standardButtons: Dialog.Discard | Dialog.Cancel
        Label {
            text: "This changes the editor only. It will not write to the mouse."
            wrapMode: Text.Wrap
            width: 385
        }
        onDiscarded: {
            close()
            window.runDiscard(window.discardAction)
        }
    }

    Dialog {
        id: applyDialog
        anchors.centerIn: parent
        title: editor.isDemo() ? "Simulate a profile write?" : "Write this profile to the mouse?"
        modal: true
        standardButtons: Dialog.Ok | Dialog.Cancel

        Label {
            text: editor.isDemo() ? "Validate all four reports without sending anything to a mouse." : "This replaces DPI, power, polling and button settings on " + devicePicker.currentText + ". Unset values use Main, not current mouse settings. A failed transfer can leave a partial update."
            width: 410
            wrapMode: Text.Wrap
        }

        onOpened: {
            standardButton(Dialog.Ok).text = editor.isDemo() ? "Simulate" : "Write profile"
            standardButton(Dialog.Cancel).forceActiveFocus()
        }
        onAccepted: editor.applyPrepared()
        onRejected: editor.cancelPrepared()
    }

    component PageScroll: ScrollView {
        id: scroll
        default property alias pageContent: page.data
        clip: true
        contentWidth: availableWidth

        Item {
            width: scroll.availableWidth
            implicitHeight: page.implicitHeight + 44

            ColumnLayout {
                id: page
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 22
                anchors.leftMargin: 30
                anchors.rightMargin: 30
                spacing: 9
            }
        }
    }

    component SectionTitle: ColumnLayout {
        id: sectionTitle
        property string title
        property string subtitle
        Layout.fillWidth: true
        Layout.bottomMargin: 8

        Label {
            text: sectionTitle.title
            font.pixelSize: 23
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        Label {
            text: sectionTitle.subtitle
            Layout.fillWidth: true
            wrapMode: Text.Wrap
        }
    }

    component NumericInput: TextField {
        property var number
        signal valueEdited(var value)
        Layout.preferredWidth: 96
        placeholderText: "Not set"
        inputMethodHints: Qt.ImhDigitsOnly
        validator: RegularExpressionValidator {
            regularExpression: /[0-9]{0,5}/
        }
        text: number ?? ""
        onTextEdited: valueEdited(text.length ? Number(text) : null)
    }

    component SettingChoice: RowLayout {
        id: setting
        property string label
        property var choices
        property int selection
        signal chosen(int choice)
        Layout.fillWidth: true
        spacing: 12

        Label {
            text: setting.label
            Layout.preferredWidth: 173
        }
        ComboBox {
            Layout.preferredWidth: 230
            Accessible.name: setting.label
            model: setting.choices
            currentIndex: setting.selection
            onActivated: index => setting.chosen(index)
        }
    }
}
