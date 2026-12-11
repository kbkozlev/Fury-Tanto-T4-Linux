import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

ApplicationWindow {
    id: window
    visible: true
    width: 1240
    height: 850
    minimumWidth: 990
    minimumHeight: 640
    title: "Fury Tanto T4"

    color: "#0f1721"
    palette.window: "#1a2634"
    palette.windowText: "#e5eef7"
    palette.base: "#131f2c"
    palette.alternateBase: "#213042"
    palette.text: "#e5eef7"
    palette.button: "#25374a"
    palette.buttonText: "#e5eef7"
    palette.highlight: "#71e0cb"
    palette.highlightedText: "#0e2527"
    palette.mid: "#3d5063"
    palette.midlight: "#a9bed1"
    palette.placeholderText: "#9bb2c6"
    palette.disabled.text: "#91a4b8"
    palette.disabled.buttonText: "#91a4b8"
    readonly property var controls: JSON.parse(editor.controls())
    readonly property var devices: JSON.parse(editor.devicesJson)
    readonly property var mainPreset: JSON.parse(editor.mainProfile())
    property var profile: mainPreset
    property string profileName: "Main"
    property var profileUrl: ""
    readonly property var savedProfiles: [
        {
            name: "Main",
            url: "",
            location: "Built-in preset"
        }
    ].concat(JSON.parse(editor.profilesJson))
    property bool dirty: false
    property string discardAction: ""
    property string discardProfileUrl: ""
    property int macroIndex: -1
    property bool macroChanged: false
    readonly property var buttonOrder: [0, 1, 2, 4, 5, 3]
    property int selectedButton: 0
    readonly property var selectedDevice: devices[devicePicker.currentIndex] ?? null
    readonly property var batteryPercent: selectedDevice?.battery_percent ?? null

    function pickButton(controlIndex) {
        selectedButton = controlIndex
        buttonPanel.expanded = true
        leftScroll.contentItem.contentY = 0
        const row = buttonRows.itemAt(buttonOrder.indexOf(controlIndex))
        if (row) {
            row.picker.forceActiveFocus()
            row.picker.popup.open()
        }
    }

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

    function displayProfileName(url) {
        const name = url.toString().split("/").pop()
        try {
            return decodeURIComponent(name).replace(/\.(json|pro)$/i, "")
        } catch (error) {
            return name.replace(/\.(json|pro)$/i, "")
        }
    }

    function requestDiscard(action, url = "") {
        if (dirty || macroChanged) {
            discardAction = action
            discardProfileUrl = url
            discardDialog.open()
        } else {
            runDiscard(action, url)
        }
    }

    function runDiscard(action, url = "") {
        if (action === "open") {
            editor.chooseFile("open")
        } else if (action === "select") {
            openProfile(url)
        } else if (action === "reset") {
            loadLocal(JSON.stringify(mainPreset), "Main", false)
            profileUrl = ""
            editor.status = "Main restored in the editor; mouse unchanged."
        } else {
            dirty = false
            macroChanged = false
            close()
        }
    }

    function openProfile(file) {
        if (loadLocal(editor.loadProfile(file), displayProfileName(file), false))
            profileUrl = editor.profileKey(file)
    }

    function editDpi(index, dpi) {
        const enabled = dpi !== null
        const previous = profile.stages[index]
        if (previous.dpi === dpi && previous.enabled === enabled)
            return
        edit(updated => {
            updated.stages[index] = {
                dpi: dpi,
                enabled: enabled
            }
            const active = updated.active_stage ?? mainPreset.active_stage
            if (!updated.stages[active - 1].enabled) {
                const first = updated.stages.findIndex(stage => stage.enabled)
                updated.active_stage = first < 0 ? null : first + 1
            }
        })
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
        Component.onCompleted: {
            refreshProfiles()
            refresh()
        }
        onFilePicked: (kind, file) => {
            if (kind === "open") {
                window.openProfile(file)
            } else if (kind === "save") {
                const saved = saveProfile(file, window.serialise())
                if (saved.toString().length > 0) {
                    window.profileName = window.displayProfileName(saved)
                    window.profileUrl = profileKey(saved)
                    window.dirty = false
                }
            } else if (kind === "macro") {
                if (window.loadLocal(importMacro(file, window.serialise()), window.profileName, true))
                    window.selectMacro(window.profile.macros.length - 1)
            }
        }
        onProfileRemoved: (file, trashed) => {
            if (window.profileUrl === profileKey(file)) {
                window.profileUrl = null
                window.dirty = window.dirty || trashed
            }
        }
    }

    Timer {
        interval: 50
        repeat: true
        running: editor.busy
        onTriggered: editor.pollJob()
    }

    header: Rectangle {
        color: "#152231"
        implicitHeight: 65

        Label {
            x: 24
            anchors.verticalCenter: parent.verticalCenter
            text: "Fury Tanto T4"
            color: window.palette.windowText
            font.pixelSize: 24
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }

        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: window.palette.mid
        }
    }

    RowLayout {
        id: workbench
        anchors.fill: parent
        anchors.margins: 16
        enabled: !editor.busy
        spacing: 14

        ScrollView {
            id: leftScroll
            Layout.preferredWidth: 268
            Layout.minimumWidth: 230
            Layout.fillHeight: true
            clip: true
            contentWidth: availableWidth
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            ColumnLayout {
                width: leftScroll.availableWidth
                spacing: 10

                WorkbenchPanel {
                    id: buttonPanel
                    title: "Buttons"
                    collapsible: true

                    Repeater {
                        id: buttonRows
                        model: window.buttonOrder

                        ColumnLayout {
                            id: buttonRow
                            required property int index
                            required property int modelData
                            readonly property int controlIndex: modelData
                            readonly property string name: window.controls.buttons[controlIndex]
                            readonly property bool selected: window.selectedButton === controlIndex
                            property alias picker: actionPicker
                            Layout.fillWidth: true
                            spacing: 4

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                ToolButton {
                                    id: marker
                                    Layout.preferredWidth: 28
                                    Layout.preferredHeight: 28
                                    text: buttonRow.index + 1
                                    Accessible.name: buttonRow.name
                                    onClicked: window.pickButton(buttonRow.controlIndex)

                                    contentItem: Label {
                                        text: marker.text
                                        color: buttonRow.selected ? "#0e2527" : window.palette.highlight
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                        font.weight: Font.Bold
                                    }
                                    background: Rectangle {
                                        color: buttonRow.selected ? window.palette.highlight : window.palette.base
                                        radius: 5
                                        border.color: marker.hovered || marker.activeFocus ? window.palette.highlight : window.palette.mid
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Label {
                                        text: buttonRow.name
                                        color: buttonRow.selected ? window.palette.highlight : window.palette.midlight
                                        font.pixelSize: 12
                                    }
                                    ComboBox {
                                        id: actionPicker
                                        objectName: "buttonAssignment" + buttonRow.controlIndex
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 28
                                        hoverEnabled: true
                                        Accessible.name: buttonRow.name + " action"
                                        Accessible.description: "Choose what this mouse button does."
                                        ToolTip.visible: hovered && !popup.visible
                                        ToolTip.delay: 450
                                        ToolTip.text: Accessible.description
                                        model: window.actionOptions(window.actionCode(buttonRow.controlIndex))
                                        textRole: "label"
                                        valueRole: "code"
                                        currentIndex: indexOfValue(window.actionCode(buttonRow.controlIndex) ?? -1)
                                        onPressedChanged: {
                                            if (pressed)
                                                window.selectedButton = buttonRow.controlIndex
                                        }
                                        onActivated: {
                                            window.selectedButton = buttonRow.controlIndex
                                            window.setAction(buttonRow.controlIndex, currentValue)
                                        }
                                    }
                                }
                            }

                            SettingChoice {
                                visible: window.actionCode(buttonRow.controlIndex) === 17
                                label: "Macro"
                                help: "Attach a saved sequence of key presses or clicks to this button in the profile."
                                labelWidth: 45
                                choices: ["None"].concat(window.profile.macros.map(entry => entry.name))
                                selection: Math.max(0, choices.indexOf(window.profile.macro_bindings[buttonRow.controlIndex]))
                                onChosen: choice => window.edit(updated => {
                                        updated.macro_bindings[buttonRow.controlIndex] = choice ? updated.macros[choice - 1].name : null
                                    })
                            }
                        }
                    }

                    Button {
                        objectName: "openMacroManager"
                        text: "Macro manager…"
                        Layout.fillWidth: true
                        enabled: !editor.busy
                        hoverEnabled: true
                        ToolTip.visible: hovered
                        ToolTip.delay: 450
                        ToolTip.text: "Create or edit sequences of key presses and clicks stored in your profile."
                        onClicked: macroManager.open()
                    }
                }

                WorkbenchPanel {
                    title: "Profiles"

                    ListView {
                        id: profilesList
                        objectName: "profilesList"
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.min(count, 4) * 30
                        clip: true
                        model: window.savedProfiles
                        ScrollBar.vertical: ScrollBar {}
                        delegate: RowLayout {
                            id: profileRow
                            required property var modelData
                            width: ListView.view.width
                            height: 30
                            spacing: 2

                            ItemDelegate {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Layout.minimumWidth: 0
                                text: profileRow.modelData.name + (highlighted && (window.dirty || window.macroChanged) ? " · Unsaved" : "")
                                highlighted: window.profileUrl === profileRow.modelData.url
                                ToolTip.visible: hovered
                                ToolTip.text: profileRow.modelData.location
                                ToolTip.delay: 450
                                onClicked: {
                                    const url = profileRow.modelData.url
                                    if (!highlighted || (url === "" && (window.dirty || window.macroChanged)))
                                        window.requestDiscard(url ? "select" : "reset", url)
                                }
                            }
                            ToolButton {
                                objectName: "removeProfileButton"
                                visible: profileRow.modelData.url !== ""
                                Layout.preferredWidth: 28
                                Layout.fillHeight: true
                                icon.source: "../assets/trash.svg"
                                icon.width: 16
                                icon.height: 16
                                display: AbstractButton.IconOnly
                                Accessible.name: "Remove " + profileRow.modelData.name
                                ToolTip.visible: hovered
                                ToolTip.text: "Remove profile"
                                ToolTip.delay: 450
                                onClicked: {
                                    removeProfileDialog.entry = profileRow.modelData
                                    removeProfileDialog.open()
                                }
                            }
                        }
                    }
                    Label {
                        visible: window.profileUrl === null
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: "Editing " + window.profileName + (window.dirty || window.macroChanged ? " · Unsaved" : "")
                    }
                    Label {
                        text: "Local profiles · not mouse readback"
                        color: palette.midlight
                        font.pixelSize: 12
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Button {
                            text: "Open / import…"
                            Layout.fillWidth: true
                            enabled: !editor.busy
                            onClicked: window.requestDiscard("open")
                        }
                        Button {
                            text: "Add folder…"
                            Layout.fillWidth: true
                            enabled: !editor.busy
                            onClicked: editor.chooseFile("folder")
                        }
                    }
                }

                WorkbenchPanel {
                    title: "Device & battery"

                    RowLayout {
                        Layout.fillWidth: true
                        ComboBox {
                            id: devicePicker
                            Layout.fillWidth: true
                            Layout.minimumWidth: 100
                            Accessible.name: "Select device"
                            model: window.devices
                            textRole: "label"
                            displayText: count > 0 ? currentText : (editor.busy ? "Checking devices…" : "No device selected")
                            enabled: count > 0 && !editor.busy
                            ToolTip.visible: hovered && count > 0
                            ToolTip.text: currentText
                        }
                        Button {
                            text: "Refresh"
                            enabled: !editor.busy
                            onClicked: editor.refresh()
                        }
                    }

                    RowLayout {
                        visible: window.selectedDevice !== null && !editor.isDemo()
                        Layout.fillWidth: true

                        ProgressBar {
                            visible: window.batteryPercent !== null
                            Layout.fillWidth: true
                            from: 0
                            to: 100
                            value: window.batteryPercent ?? 0
                            Accessible.name: "Battery charge"
                        }
                        Label {
                            text: window.batteryPercent === null ? "Battery unavailable" : window.batteryPercent + "%"
                            color: palette.midlight
                            font.pixelSize: 12
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 204
            color: "#131f2c"
            border.color: window.palette.mid
            radius: 13

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 14
                spacing: 9

                MouseMap {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    buttonNames: window.controls.buttons
                    buttonOrder: window.buttonOrder
                    selectedButton: window.selectedButton
                    accent: window.palette.highlight
                    onPicked: buttonIndex => window.pickButton(buttonIndex)
                }
                Label {
                    text: window.controls.buttons[window.selectedButton]
                    Layout.alignment: Qt.AlignHCenter
                    color: window.palette.highlight
                    font.weight: Font.DemiBold
                }
            }
        }

        ScrollView {
            id: rightScroll
            Layout.preferredWidth: 437
            Layout.minimumWidth: 418
            Layout.fillHeight: true
            clip: true
            contentWidth: availableWidth
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            ColumnLayout {
                width: rightScroll.availableWidth
                spacing: 10

                DpiPanel {
                    stages: window.profile.stages
                    activeStage: window.profile.active_stage
                    onValueEdited: (index, dpi) => window.editDpi(index, dpi)
                }

                WorkbenchPanel {
                    title: "Polling rate"
                    collapsible: true
                    ButtonGroup {
                        id: pollingChoices
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 5
                        Repeater {
                            model: [125, 250, 500, 1000]

                            Button {
                                required property var modelData
                                Layout.fillWidth: true
                                text: modelData + " Hz"
                                checkable: true
                                hoverEnabled: true
                                checked: (window.profile.polling_hz ?? 1000) === modelData
                                highlighted: checked
                                Accessible.description: "Sets how often the mouse sends updates to your computer."
                                ToolTip.visible: hovered && !pressed
                                ToolTip.delay: 450
                                ToolTip.text: modelData + " updates per second. Higher rates can feel more responsive."
                                ButtonGroup.group: pollingChoices
                                onClicked: window.edit(updated => updated.polling_hz = modelData)
                            }
                        }
                    }
                }

                WorkbenchPanel {
                    title: "Power management"
                    collapsible: true

                    NumericSetting {
                        label: "Sleep (seconds)"
                        help: "How long the mouse can sit idle before it goes to sleep."
                        low: 30
                        high: 1800
                        step: 30
                        number: window.profile.advanced.sleep_seconds
                        onValueEdited: value => window.edit(updated => updated.advanced.sleep_seconds = value)
                    }
                    NumericSetting {
                        label: "Hibernation (min)"
                        help: "How long the mouse stays idle before entering deeper power saving."
                        low: 1
                        high: 60
                        step: 1
                        number: window.profile.advanced.hibernation_minutes
                        onValueEdited: value => window.edit(updated => updated.advanced.hibernation_minutes = value)
                    }
                }

                WorkbenchPanel {
                    title: "Sensor & debounce"
                    collapsible: true
                    expanded: false

                    NumericSetting {
                        label: "Debounce (ms)"
                        help: "Helps stop one press from registering as two clicks."
                        low: 4
                        high: 50
                        step: 2
                        number: window.profile.advanced.debounce_ms
                        onValueEdited: value => window.edit(updated => updated.advanced.debounce_ms = value)
                    }
                    Repeater {
                        model: [
                            {
                                key: "ripple_control",
                                label: "Jitter control",
                                help: "Smooths out small, shaky movements."
                            },
                            {
                                key: "angle_snapping",
                                label: "Angle snapping",
                                help: "Straightens movements that are nearly horizontal or vertical."
                            }
                        ]
                        SettingChoice {
                            id: sensorRow
                            required property var modelData
                            label: modelData.label
                            help: modelData.help
                            choices: ["Not set", "Off", "On"]
                            selection: [null, false, true].indexOf(window.profile.advanced[modelData.key])
                            onChosen: choice => window.edit(updated => {
                                    updated.advanced[sensorRow.modelData.key] = [null, false, true][choice]
                                })
                        }
                    }
                    SettingChoice {
                        label: "Lift-off distance"
                        help: "How far the mouse can lift off the surface before it stops tracking. This setting stays in the profile."
                        choices: ["Not set", "1 mm · local only", "2 mm · local only"]
                        selection: window.profile.advanced.lift_off_mm ?? 0
                        onChosen: choice => window.edit(updated => updated.advanced.lift_off_mm = choice || null)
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
                onClicked: editor.chooseFile("save")
            }
            Button {
                text: editor.isDemo() ? "Simulate save…" : "Save to mouse…"
                highlighted: true
                enabled: !editor.busy && !window.macroChanged && window.selectedDevice?.writable === true
                onClicked: {
                    if (editor.prepare(devicePicker.currentIndex, window.serialise()))
                        applyDialog.open()
                }
            }
        }
    }

    Dialog {
        id: removeProfileDialog
        property var entry: null
        anchors.centerIn: parent
        width: Math.min(window.width - 80, 460)
        title: "Remove profile?"
        modal: true

        function remove(trash) {
            const file = entry.url
            close()
            editor.removeProfile(file, trash)
        }

        onOpened: cancelRemoval.forceActiveFocus()
        onClosed: entry = null

        contentItem: ColumnLayout {
            spacing: 12

            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: "Remove “" + (removeProfileDialog.entry?.name ?? "") + "” from the list only, or also move its file to Trash?"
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
            window.runDiscard(window.discardAction, window.discardProfileUrl)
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

    Dialog {
        id: macroManager
        objectName: "macroManager"
        anchors.centerIn: parent
        width: Math.min(window.width - 80, 650)
        title: "Macro manager"
        modal: true
        closePolicy: window.macroChanged ? Popup.NoAutoClose : Popup.CloseOnEscape

        contentItem: ColumnLayout {
            spacing: 9
            enabled: !editor.busy

            Label {
                text: "Macros are stored in the local profile, not sent to the mouse."
                Layout.fillWidth: true
                wrapMode: Text.Wrap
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
                            currentIndex = Qt.binding(() => window.macroIndex + 1)
                            editor.status = "Keep or discard the macro edits before selecting another macro."
                        } else {
                            window.selectMacro(currentIndex - 1)
                        }
                    }
                }
                Button {
                    text: "Import .macro…"
                    enabled: !window.macroChanged && !editor.busy
                    onClicked: editor.chooseFile("macro")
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
                    text: "Remove macro"
                    enabled: window.macroIndex >= 0 && !window.macroChanged
                    onClicked: window.loadLocal(editor.removeMacro(window.serialise(), window.macroIndex), window.profileName, true)
                }
            }
            Button {
                text: "Done"
                Layout.alignment: Qt.AlignRight
                enabled: !window.macroChanged
                onClicked: macroManager.close()
            }
        }
    }

    component NumericSetting: RowLayout {
        id: setting
        required property string label
        required property string help
        required property int low
        required property int high
        required property int step
        required property var number
        signal valueEdited(var value)
        Layout.fillWidth: true
        spacing: 7
        ToolTip.visible: settingHover.hovered && !valueSlider.pressed
        ToolTip.delay: 450
        ToolTip.text: setting.help

        HoverHandler {
            id: settingHover
        }

        Label {
            text: setting.label
            Layout.preferredWidth: 132
        }
        Slider {
            id: valueSlider
            Layout.fillWidth: true
            from: setting.low
            to: setting.high
            stepSize: setting.step
            snapMode: Slider.SnapAlways
            value: setting.number ?? setting.low
            Accessible.name: setting.label + " slider"
            Accessible.description: setting.help
            onMoved: setting.valueEdited(value)
        }
        TextField {
            Layout.preferredWidth: 66
            text: setting.number ?? ""
            placeholderText: "Not set"
            horizontalAlignment: TextInput.AlignHCenter
            Accessible.name: setting.label + " value"
            Accessible.description: setting.help
            inputMethodHints: Qt.ImhDigitsOnly
            validator: RegularExpressionValidator {
                regularExpression: /[0-9]{0,5}/
            }
            onTextEdited: setting.valueEdited(text.length ? Number(text) : null)
        }
    }

    component SettingChoice: RowLayout {
        id: setting
        required property string label
        required property string help
        required property var choices
        required property int selection
        property int labelWidth: 132
        signal chosen(int choice)
        Layout.fillWidth: true
        spacing: 7
        ToolTip.visible: settingHover.hovered && !choicePicker.popup.visible
        ToolTip.delay: 450
        ToolTip.text: setting.help

        HoverHandler {
            id: settingHover
        }

        Label {
            text: setting.label
            Layout.preferredWidth: setting.labelWidth
        }
        ComboBox {
            id: choicePicker
            Layout.fillWidth: true
            Accessible.name: setting.label
            Accessible.description: setting.help
            model: setting.choices
            currentIndex: setting.selection
            onActivated: index => setting.chosen(index)
        }
    }
}
