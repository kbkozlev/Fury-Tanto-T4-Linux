import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

ApplicationWindow {
    id: window
    visible: true
    width: 1240
    height: 790
    minimumWidth: 990
    minimumHeight: 640
    title: "Fury Tanto T4"

    color: "#191c1d"
    font.pixelSize: 14
    palette.window: "#1e2223"
    palette.windowText: "#edf0ef"
    palette.base: "#171a1b"
    palette.alternateBase: "#272d2d"
    palette.text: "#edf0ef"
    palette.button: "#272b2c"
    palette.buttonText: "#edf0ef"
    palette.highlight: "#9cebc3"
    palette.highlightedText: "#14251d"
    palette.mid: "#42494a"
    palette.midlight: "#b3bdbc"
    palette.placeholderText: "#aeb9b7"
    palette.disabled.text: "#a1adab"
    palette.disabled.buttonText: "#a1adab"
    readonly property color buttonOutline: "#656e6d"
    readonly property color selectionSurface: "#25332d"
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
    // Settings blocks the mouse has not accepted yet. They stay queued while no
    // writable device is selected, and after a failure until the next user action.
    property var liveQueue: []
    property bool livePaused: false
    property int inFlightReport: 0
    property bool applying: false
    property var rejectedBlocks: []
    property string applyingProfile: ""
    // The stage the mouse is on, or 0 while unknown, and the stage edited last.
    property int mouseStage: 0
    property int editedStage: 0
    readonly property bool canWrite: selectedDevice?.writable === true
    readonly property bool mouseOutdated: liveQueue.length > 0 && (livePaused || !canWrite)
    property int activeSliders: 0
    readonly property var buttonOrder: [0, 1, 2, 4, 5, 3]
    property int selectedButton: 0
    readonly property var selectedDevice: devices[devicePicker.currentIndex] ?? null
    readonly property bool canSetPolling: selectedDevice?.polling_write !== false
    readonly property var batteryPercent: selectedDevice?.battery_percent ?? null
    readonly property string deviceWriteHint: selectedDevice?.write_hint ?? ""

    onSelectedDeviceChanged: {
        // Do not write to a newly found device until the user asks for it.
        livePaused = liveQueue.length > 0
        mouseStage = 0
        Qt.callLater(window.watchSelectedDpiDevice)
    }

    function flushLiveQueue() {
        if (livePaused || !canWrite || editor.busy || activeSliders > 0
                || liveApplyTimer.running || discardDialog.visible)
            return
        while (liveQueue.length > 0) {
            const report = liveQueue[0]
            liveQueue = liveQueue.slice(1)
            applying = true
            const data = report === 0x04 ? dpiWriteData() : serialise()
            if (editor.applyLive(devicePicker.currentIndex, data, report)) {
                inFlightReport = report
                if (report === 0x04)
                    mouseStage = JSON.parse(data).active_stage ?? 0
                return
            }
            // An unsupported block must not hold back the others.
            rejectedBlocks = rejectedBlocks.concat(editor.status)
        }
        if (applying)
            finishApplying()
    }

    // Every DPI write also selects a stage. Loading a profile selects its startup
    // stage, but an edit must not move the mouse away from the stage in use.
    function dpiWriteData() {
        if (applyingProfile)
            return serialise()
        const data = JSON.parse(serialise())
        const stage = [mouseStage, editedStage].find(number => number > 0 && data.stages[number - 1]?.enabled)
        if (stage)
            data.active_stage = stage
        return JSON.stringify(data)
    }

    function finishApplying() {
        const problems = rejectedBlocks.join(" ")
        const name = applyingProfile
        applying = false
        rejectedBlocks = []
        applyingProfile = ""
        if (name) {
            const result = "“" + name + "” " + (editor.isDemo() ? "applied in demo mode" : "applied to the mouse")
            editor.status = problems ? result + ", except: " + problems : result + "."
            notice.show(editor.status, problems.length > 0)
        } else if (problems) {
            editor.status = problems
            notice.show(problems, true)
        }
    }

    function liveWriteFailed(message) {
        if (!liveQueue.includes(inFlightReport))
            liveQueue = [inFlightReport].concat(liveQueue)
        livePaused = true
        applying = false
        rejectedBlocks = []
        notice.show(applyingProfile ? "Could not finish applying “" + applyingProfile + "”. " + message : message, true)
    }

    function resumeLiveQueue() {
        livePaused = false
        flushLiveQueue()
    }

    function applyWholeProfile() {
        liveApplyTimer.stop()
        liveQueue = canSetPolling ? [0x04, 0x05, 0x06, 0x08] : [0x04, 0x05, 0x08]
        livePaused = false
        rejectedBlocks = []
        applyingProfile = profileName
        editedStage = 0
        if (canWrite) {
            Qt.callLater(window.flushLiveQueue)
        } else {
            editor.status = "“" + profileName + "” loaded, but not applied: no writable mouse is selected. Connect it by USB cable, 2.4 GHz receiver or Bluetooth."
            notice.show(editor.status, true)
        }
    }

    function sliderActivityChanged(active) {
        activeSliders = Math.max(0, activeSliders + (active ? 1 : -1))
        if (activeSliders === 0 && liveQueue.length)
            liveApplyTimer.restart()
    }

    function watchSelectedDpiDevice() {
        editor.watchDpiDevice(devicePicker.currentIndex)
    }

    function pickButton(controlIndex) {
        selectedButton = controlIndex
        const row = buttonRows.itemAt(buttonOrder.indexOf(controlIndex))
        if (row) {
            const viewport = leftScroll.contentItem
            const rowTop = row.mapToItem(viewport.contentItem, 0, 0).y
            if (rowTop < viewport.contentY || rowTop + row.height > viewport.contentY + viewport.height)
                viewport.contentY = Math.max(0, Math.min(rowTop, viewport.contentHeight - viewport.height))
            row.picker.forceActiveFocus()
            row.picker.openMenu()
        }
    }

    function serialise() {
        return JSON.stringify(profile)
    }

    function edit(transform, report = 0) {
        const before = serialise()
        const updated = JSON.parse(before)
        transform(updated)
        if (JSON.stringify(updated) === before)
            return
        profile = updated
        dirty = true
        if (report) {
            if (!liveQueue.includes(report))
                liveQueue = liveQueue.concat(report)
            livePaused = false
            liveApplyTimer.restart()
        }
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
            openMain()
        } else {
            dirty = false
            macroChanged = false
            close()
        }
    }

    function openMain() {
        loadLocal(JSON.stringify(mainPreset), "Main", false)
        profileUrl = ""
        applyWholeProfile()
    }

    function openProfile(file) {
        if (loadLocal(editor.loadProfile(file), displayProfileName(file), false)) {
            profileUrl = editor.profileKey(file)
            applyWholeProfile()
        } else {
            notice.show(editor.status, true)
        }
    }

    function editDpi(index, dpi, enabled) {
        const previous = profile.stages[index]
        if (previous.dpi === dpi && previous.enabled === enabled)
            return
        editedStage = index + 1
        edit(updated => {
            updated.stages[index] = {
                dpi: dpi,
                enabled: enabled
            }
            const active = updated.active_stage ?? mainPreset.active_stage
            if (updated.stages[active - 1].enabled) {
                updated.active_stage = active
            } else {
                const first = updated.stages.findIndex(stage => stage.enabled)
                updated.active_stage = first < 0 ? null : first + 1
            }
        }, 0x04)
    }

    // Unset buttons are written with Main's action, so show that one.
    function actionCode(index) {
        const read = source => index < 4 ? source.other_actions[index]
            : index === 4 ? source.forward_action : source.back_action
        return read(profile) ?? read(mainPreset)
    }

    function actionLabel(code) {
        const action = controls.actions.find(entry => entry.code === code)
        return (action?.label ?? "Imported action " + code) + (action?.writable ? "" : " · local only")
    }

    // Unset buttons are written with Main's action.
    function hasLeftClick(profileData) {
        const preset = mainPreset
        return profileData.other_actions.some((code, index) => (code ?? preset.other_actions[index]) === 1)
            || (profileData.forward_action ?? preset.forward_action) === 1
            || (profileData.back_action ?? preset.back_action) === 1
    }

    function keepsLeftClick(index, action) {
        const updated = JSON.parse(serialise())
        writeAction(updated, index, action)
        // Do not block repairs to an imported profile that already has none.
        if (hasLeftClick(updated) || !hasLeftClick(profile))
            return true
        notice.show("At least one button must be set to Left click. Assign it to another button first.", true)
        return false
    }

    function writeAction(updated, index, code) {
        if (index < 4)
            updated.other_actions[index] = code
        else if (index === 4)
            updated.forward_action = code
        else
            updated.back_action = code
        if (code !== 17)
            updated.macro_bindings[index] = null
        if (code !== 16)
            updated.shortcuts[index] = null
    }

    function shortcutLabel(shortcut) {
        if (!shortcut)
            return "Choose keys…"
        const names = ["Ctrl", "Shift", "Alt", "Meta"].filter((name, bit) => shortcut.modifiers & (1 << bit))
        if (shortcut.key)
            names.push(controls.keys.find(key => key.code === shortcut.key)?.label ?? "Key " + shortcut.key)
        return names.join(" + ")
    }

    function setShortcut(index, modifiers, key) {
        edit(updated => {
            writeAction(updated, index, 16)
            updated.shortcuts[index] = {
                modifiers: modifiers,
                key: key
            }
        }, 0x08)
    }

    function setAction(index, action) {
        if (!keepsLeftClick(index, action))
            return
        if (action === 16) {
            shortcutDialog.edit(index)
            return
        }
        edit(updated => {
            writeAction(updated, index, action)
        }, 0x08)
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
        onDevicesRefreshed: Qt.callLater(window.watchSelectedDpiDevice)
        onWriteFailed: message => window.liveWriteFailed(message)
        onLiveDpiStageChanged: {
            if (liveDpiStage > 0)
                window.mouseStage = liveDpiStage
        }
        onBusyChanged: {
            if (!busy)
                Qt.callLater(window.flushLiveQueue)
        }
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
        onProfileRemoved: file => {
            if (window.profileUrl === profileKey(file))
                window.openMain()
        }
    }

    Timer {
        id: liveApplyTimer
        interval: 500
        onTriggered: window.flushLiveQueue()
    }

    Timer {
        interval: 50
        repeat: true
        running: editor.busy
        onTriggered: editor.pollJob()
    }

    Timer {
        interval: 50
        repeat: true
        running: editor.watchingDpi
        onTriggered: editor.pollDpi()
    }

    header: Rectangle {
        color: window.palette.window
        implicitHeight: 58

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 24
            anchors.rightMargin: 20
            spacing: 12

            Label {
                Layout.fillWidth: true
                text: window.title
                font.pixelSize: 23
                font.weight: Font.Bold
                Accessible.role: Accessible.Heading
            }

            WorkbenchButton {
                id: profilePicker
                objectName: "profilePicker"
                Layout.preferredWidth: 152
                text: window.profileName
                Accessible.name: "Select local profile: " + text
                enabled: !editor.busy
                onClicked: profilesPopup.open()

                contentItem: RowLayout {
                    Label {
                        Layout.fillWidth: true
                        color: profilePicker.enabled ? window.palette.buttonText : window.palette.disabled.buttonText
                        text: profilePicker.text
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                    }
                    Label {
                        text: "▾"
                        color: window.palette.midlight
                    }
                }

                Popup {
                    id: profilesPopup
                    x: profilePicker.width - width
                    y: profilePicker.height + 8
                    width: 312
                    padding: 12
                    modal: true
                    dim: false
                    focus: true
                    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
                    onOpened: {
                        profilesList.currentIndex = Math.max(0, window.savedProfiles.findIndex(entry => entry.url === window.profileUrl))
                        profilesList.forceActiveFocus()
                    }

                    background: Rectangle {
                        color: window.palette.window
                        border.color: window.buttonOutline
                        radius: 7
                    }

                    contentItem: ColumnLayout {
                        spacing: 8

                        Label {
                            text: "Local profiles"
                            font.weight: Font.DemiBold
                            Accessible.role: Accessible.Heading
                        }

                        ListView {
                            id: profilesList
                            objectName: "profilesList"
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.min(count, 7) * 34
                            clip: true
                            model: window.savedProfiles
                            keyNavigationEnabled: true
                            ScrollBar.vertical: ScrollBar {}
                            Keys.onReturnPressed: currentItem?.choose()
                            Keys.onSpacePressed: currentItem?.choose()

                            delegate: RowLayout {
                                id: profileRow
                                required property var modelData
                                width: ListView.view.width
                                height: 34
                                spacing: 2
                                readonly property bool editing: window.profileUrl === modelData.url

                                function choose() {
                                    profilesPopup.close()
                                    // Choosing the current profile again reapplies it.
                                    const url = modelData.url
                                    window.requestDiscard(url ? "select" : "reset", url)
                                }

                                ItemDelegate {
                                    id: profileEntry
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    Layout.minimumWidth: 0
                                    text: profileRow.modelData.name
                                    highlighted: profileRow.editing
                                    ToolTip.visible: hovered
                                    ToolTip.text: profileRow.modelData.location
                                    ToolTip.delay: 450
                                    onClicked: profileRow.choose()

                                    contentItem: Label {
                                        text: profileEntry.text
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                    background: Rectangle {
                                        radius: 4
                                        color: profileEntry.highlighted ? window.selectionSurface
                                            : profileEntry.hovered ? window.palette.button : "transparent"
                                        border.color: profileEntry.activeFocus
                                            || (profileRow.ListView.isCurrentItem && profilesList.activeFocus)
                                            ? window.palette.highlight : "transparent"
                                    }
                                }

                                ToolButton {
                                    objectName: "removeProfileButton"
                                    visible: profileRow.modelData.url !== ""
                                    Layout.preferredWidth: 34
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
                                        profilesPopup.close()
                                        removeProfileDialog.open()
                                    }
                                }
                            }
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: window.palette.mid
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            WorkbenchButton {
                                objectName: "openProfileButton"
                                Layout.fillWidth: true
                                text: "Open / import…"
                                onClicked: {
                                    profilesPopup.close()
                                    window.requestDiscard("open")
                                }
                            }
                            WorkbenchButton {
                                objectName: "addFolderButton"
                                Layout.fillWidth: true
                                text: "Add folder…"
                                ToolTip.visible: hovered
                                ToolTip.delay: 450
                                ToolTip.text: "List every Tanto profile in a folder."
                                onClicked: {
                                    profilesPopup.close()
                                    editor.chooseFile("folder")
                                }
                            }
                        }
                    }
                }
            }
            WorkbenchButton {
                objectName: "saveProfileButton"
                text: "Save profile…"
                highlighted: window.dirty
                enabled: !editor.busy && !window.macroChanged
                ToolTip.visible: hovered
                ToolTip.delay: 450
                ToolTip.text: "Save these settings to a profile file on this computer."
                onClicked: editor.chooseFile("save")
            }

            Rectangle {
                Layout.preferredWidth: 1
                Layout.preferredHeight: 26
                color: window.palette.mid
            }

            Rectangle {
                Layout.preferredWidth: 8
                Layout.preferredHeight: 8
                radius: 4
                color: window.selectedDevice?.writable ? window.palette.highlight : window.buttonOutline
            }
            WorkbenchCombo {
                id: devicePicker
                objectName: "devicePicker"
                Layout.preferredWidth: 180
                flat: true
                Accessible.name: "Select device"
                model: window.devices
                textRole: "label"
                displayText: {
                    if (count === 0)
                        return editor.busy ? "Checking devices…" : "No device selected"
                    return window.selectedDevice?.connection ?? currentText
                }
                enabled: count > 0 && !editor.busy
                ToolTip.visible: hovered && count > 0 && !popup.visible
                ToolTip.delay: 450
                ToolTip.text: currentText
                popup.width: Math.max(width, 345)
                popup.x: width - popup.width
            }
            Label {
                visible: window.batteryPercent !== null
                text: window.batteryPercent + "%"
                color: window.palette.midlight
                Accessible.name: "Battery charge: " + text
            }
            WorkbenchButton {
                text: "↻"
                Layout.preferredWidth: 36
                font.pixelSize: 19
                flat: true
                Accessible.name: "Refresh devices"
                ToolTip.visible: hovered
                ToolTip.delay: 450
                ToolTip.text: Accessible.name
                enabled: !editor.busy
                onClicked: editor.refresh()
            }
        }

        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: window.palette.mid
        }
    }

    RowLayout {
        anchors.fill: parent
        enabled: !editor.busy || editor.liveWriting
        spacing: 0

        ScrollView {
            id: leftScroll
            Layout.preferredWidth: window.width * 0.352
            Layout.minimumWidth: 310
            Layout.fillHeight: true
            clip: true
            contentWidth: availableWidth
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            ColumnLayout {
                width: leftScroll.availableWidth

                WorkbenchPanel {
                    title: "Button assignments"
                    separator: false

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
                            spacing: 0

                            RowLayout {
                                Layout.fillWidth: true
                                Layout.topMargin: 7
                                Layout.bottomMargin: 7
                                spacing: 9

                                ToolButton {
                                    id: marker
                                    Layout.preferredWidth: 25
                                    Layout.preferredHeight: 25
                                    text: buttonRow.index + 1
                                    Accessible.name: "Edit " + buttonRow.name
                                    onClicked: window.pickButton(buttonRow.controlIndex)

                                    contentItem: Label {
                                        text: marker.text
                                        color: buttonRow.selected ? window.palette.highlightedText : window.palette.midlight
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                        font.pixelSize: 12
                                        font.weight: Font.Bold
                                    }
                                    background: Rectangle {
                                        color: buttonRow.selected ? window.palette.highlight : window.palette.base
                                        radius: width / 2
                                        border.color: marker.hovered || marker.activeFocus || buttonRow.selected
                                            ? window.palette.highlight : window.buttonOutline
                                        border.width: marker.activeFocus ? 2 : 1
                                    }
                                }

                                Label {
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 0
                                    Layout.preferredWidth: 132
                                    text: buttonRow.name
                                    elide: Text.ElideRight
                                    color: buttonRow.selected ? window.palette.highlight : window.palette.windowText
                                }
                                ActionPicker {
                                    id: actionPicker
                                    objectName: "buttonAssignment" + buttonRow.controlIndex
                                    controlIndex: buttonRow.controlIndex
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 86
                                    Layout.preferredWidth: 127
                                    Accessible.name: buttonRow.name + " action: " + text
                                    Accessible.description: "Choose what this mouse button does."
                                }
                            }

                            RowLayout {
                                visible: window.actionCode(buttonRow.controlIndex) === 16
                                Layout.fillWidth: true
                                Layout.leftMargin: 34
                                Layout.bottomMargin: 8
                                spacing: 7

                                Label {
                                    text: "Keys"
                                    Layout.preferredWidth: 45
                                }
                                WorkbenchButton {
                                    objectName: "shortcutKeys" + buttonRow.controlIndex
                                    Layout.fillWidth: true
                                    text: window.shortcutLabel(window.profile.shortcuts[buttonRow.controlIndex])
                                    Accessible.name: buttonRow.name + " shortcut: " + text
                                    ToolTip.visible: hovered
                                    ToolTip.delay: 450
                                    ToolTip.text: "Change the shortcut"
                                    onClicked: shortcutDialog.edit(buttonRow.controlIndex)
                                }
                            }

                            SettingChoice {
                                visible: window.actionCode(buttonRow.controlIndex) === 17
                                Layout.leftMargin: 34
                                Layout.bottomMargin: 8
                                label: "Macro"
                                help: "Records the macro for this button in the profile only. The mouse cannot run it yet."
                                labelWidth: 45
                                choices: ["None"].concat(window.profile.macros.map(entry => entry.name))
                                selection: Math.max(0, choices.indexOf(window.profile.macro_bindings[buttonRow.controlIndex]))
                                onChosen: choice => window.edit(updated => {
                                        updated.macro_bindings[buttonRow.controlIndex] = choice ? updated.macros[choice - 1].name : null
                                    })
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 1
                                color: window.palette.mid
                            }
                        }
                    }

                    WorkbenchButton {
                        objectName: "openMacroManager"
                        text: "Macro manager…"
                        Layout.topMargin: 8
                        enabled: !editor.busy
                        ToolTip.visible: hovered
                        ToolTip.delay: 450
                        ToolTip.text: "Create or edit sequences of key presses and clicks stored in your profile."
                        onClicked: macroManager.open()
                    }
                }
            }
        }

        Rectangle {
            Layout.preferredWidth: 1
            Layout.fillHeight: true
            color: window.palette.mid
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 195

            MouseMap {
                anchors.centerIn: parent
                width: Math.min(256, parent.width - 44)
                height: Math.min(465, parent.height - 44)
                buttonNames: window.controls.buttons
                buttonOrder: window.buttonOrder
                selectedButton: window.selectedButton
                accent: window.palette.highlight
                onPicked: buttonIndex => window.pickButton(buttonIndex)
            }
        }

        Rectangle {
            Layout.preferredWidth: 1
            Layout.fillHeight: true
            color: window.palette.mid
        }

        ScrollView {
            id: rightScroll
            Layout.preferredWidth: window.width * 0.398
            Layout.minimumWidth: 376
            Layout.fillHeight: true
            clip: true
            contentWidth: availableWidth
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            ColumnLayout {
                width: rightScroll.availableWidth
                spacing: 0

                DpiPanel {
                    stages: window.profile.stages
                    activeStage: window.profile.active_stage
                    liveStage: editor.liveDpiStage
                    watchingDpi: editor.watchingDpi
                    sliderHeight: Math.max(92, Math.min(224, rightScroll.height - 375))
                    onSliderActivityChanged: active => window.sliderActivityChanged(active)
                    onValueEdited: (index, dpi) => window.editDpi(index, dpi, dpi !== null)
                    onStageToggled: (index, enabled) => {
                        const dpi = stages[index].dpi ?? (enabled ? window.mainPreset.stages[index].dpi : null)
                        window.editDpi(index, dpi, enabled)
                    }
                }

                WorkbenchPanel {
                    title: "Polling rate"
                    ButtonGroup {
                        id: pollingChoices
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 5
                        Repeater {
                            model: [125, 250, 500, 1000]

                            WorkbenchButton {
                                required property var modelData
                                objectName: "polling" + modelData
                                Layout.fillWidth: true
                                text: modelData + " Hz"
                                checkable: true
                                enabled: window.canSetPolling
                                checked: (window.profile.polling_hz ?? 1000) === modelData
                                highlighted: checked
                                Accessible.description: "Sets how often the mouse sends updates to your computer."
                                ToolTip.visible: hovered && !pressed
                                ToolTip.delay: 450
                                ToolTip.text: modelData + " updates per second. Higher rates can feel more responsive."
                                ButtonGroup.group: pollingChoices
                                onClicked: window.edit(updated => updated.polling_hz = modelData, 0x06)
                            }
                        }
                    }
                    Label {
                        visible: !window.canSetPolling
                        Layout.fillWidth: true
                        color: window.palette.midlight
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                        text: "Not available over Bluetooth. Use the USB cable or the 2.4 GHz receiver to change it."
                    }
                }

                WorkbenchPanel {
                    title: "Power management"
                    collapsible: true
                    expanded: false

                    NumericSetting {
                        label: "Sleep (seconds)"
                        help: "How long the mouse can sit idle before it goes to sleep."
                        low: 30
                        high: 1800
                        step: 30
                        number: window.profile.advanced.sleep_seconds
                        onSliderActivityChanged: active => window.sliderActivityChanged(active)
                        onValueEdited: value => window.edit(updated => updated.advanced.sleep_seconds = value, 0x05)
                    }
                    NumericSetting {
                        label: "Hibernation (min)"
                        help: "How long the mouse stays idle before entering deeper power saving."
                        low: 1
                        high: 60
                        step: 1
                        number: window.profile.advanced.hibernation_minutes
                        onSliderActivityChanged: active => window.sliderActivityChanged(active)
                        onValueEdited: value => window.edit(updated => updated.advanced.hibernation_minutes = value, 0x05)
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
                        onSliderActivityChanged: active => window.sliderActivityChanged(active)
                        onValueEdited: value => window.edit(updated => updated.advanced.debounce_ms = value, 0x05)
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
                                }, window.selectedDevice?.limited_write === true ? 0 : 0x04)
                        }
                    }
                }
            }
        }
    }

    footer: ToolBar {
        leftPadding: 0
        rightPadding: 0
        topPadding: 0
        bottomPadding: 0

        background: Rectangle {
            color: window.palette.window
        }

        contentItem: ColumnLayout {
            spacing: 0

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: window.palette.mid
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 24
                Layout.rightMargin: 20
                Layout.topMargin: 14
                Layout.bottomMargin: 14
                spacing: 10

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    spacing: 3

                    Label {
                        Layout.fillWidth: true
                        color: window.dirty || window.macroChanged ? window.palette.highlight : window.palette.windowText
                        font.weight: Font.DemiBold
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        text: "Editing " + window.profileName
                            + (window.dirty || window.macroChanged ? " · Unsaved" : "")
                            + (window.mouseOutdated ? " · Not applied to mouse" : "")
                    }
                    Label {
                        visible: text.length > 0
                        Layout.fillWidth: true
                        color: window.palette.midlight
                        textFormat: Text.PlainText
                        text: window.liveQueue.length > 0 && !window.mouseOutdated && !editor.busy
                            ? "Waiting to apply changes…" : editor.status
                        wrapMode: Text.Wrap
                    }
                    Label {
                        visible: text.length > 0
                        Layout.fillWidth: true
                        color: window.palette.midlight
                        text: window.deviceWriteHint
                        wrapMode: Text.Wrap
                    }
                }
                BusyIndicator {
                    visible: running
                    running: editor.liveWriting
                    Layout.preferredWidth: 24
                    Layout.preferredHeight: 24
                }
                WorkbenchButton {
                    objectName: "retryApply"
                    visible: window.mouseOutdated && window.canWrite
                    text: "Apply now"
                    highlighted: true
                    enabled: !editor.busy
                    ToolTip.visible: hovered
                    ToolTip.delay: 450
                    ToolTip.text: "Send the settings that have not reached the mouse yet."
                    onClicked: window.resumeLiveQueue()
                }
            }
        }
    }

    Dialog {
        id: removeProfileDialog
        objectName: "removeProfileDialog"
        property var entry: null
        readonly property bool inUse: entry !== null && entry.url === window.profileUrl
        anchors.centerIn: parent
        width: Math.min(window.width - 80, 460)
        title: inUse ? "This profile is in use" : "Remove profile?"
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
                visible: removeProfileDialog.inUse
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                font.weight: Font.DemiBold
                text: "“" + (removeProfileDialog.entry?.name ?? "") + "” is the active profile. If you remove it, Main will be applied to the mouse instead."
                    + (window.dirty || window.macroChanged ? " Your unsaved edits will be lost." : "")
            }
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

    Dialog {
        id: shortcutDialog
        objectName: "shortcutDialog"
        property int controlIndex: 0
        property int modifiers: 0
        readonly property var keys: [
            {
                code: 0,
                label: "No key"
            }
        ].concat(window.controls.keys)
        readonly property int key: keys[keyPicker.currentIndex]?.code ?? 0
        anchors.centerIn: parent
        width: Math.min(window.width - 80, 430)
        title: "Custom shortcut: " + window.controls.buttons[controlIndex]
        modal: true

        function edit(index) {
            const current = window.profile.shortcuts[index]
            controlIndex = index
            modifiers = current?.modifiers ?? 0
            keyPicker.currentIndex = Math.max(0, keys.findIndex(key => key.code === (current?.key ?? 0)))
            open()
        }

        onOpened: keyPicker.forceActiveFocus()
        onAccepted: window.setShortcut(controlIndex, modifiers, key)

        contentItem: ColumnLayout {
            spacing: 12

            RowLayout {
                spacing: 12
                Repeater {
                    model: ["Ctrl", "Shift", "Alt", "Meta"]
                    CheckBox {
                        id: modifierBox
                        required property int index
                        required property string modelData
                        objectName: "shortcutModifier" + index
                        text: modelData
                        indicator: Rectangle {
                            x: modifierBox.leftPadding
                            y: (modifierBox.height - height) / 2
                            width: 16
                            height: 16
                            radius: 3
                            color: modifierBox.checked ? window.palette.highlight : window.palette.base
                            border.color: modifierBox.checked || modifierBox.hovered || modifierBox.activeFocus
                                ? window.palette.highlight : window.buttonOutline

                            Label {
                                anchors.centerIn: parent
                                visible: modifierBox.checked
                                text: "✓"
                                color: window.palette.highlightedText
                                font.pixelSize: 12
                                font.weight: Font.Bold
                            }
                        }
                        checked: (shortcutDialog.modifiers & (1 << index)) !== 0
                        onClicked: {
                            shortcutDialog.modifiers ^= 1 << index
                            checked = Qt.binding(() => (shortcutDialog.modifiers & (1 << index)) !== 0)
                        }
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                Label {
                    text: "Key"
                }
                WorkbenchCombo {
                    id: keyPicker
                    objectName: "shortcutKey"
                    Layout.fillWidth: true
                    Accessible.name: "Shortcut key"
                    model: shortcutDialog.keys
                    textRole: "label"
                    popup.height: Math.min(popup.contentItem.implicitHeight + 2, 320)
                }
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: palette.midlight
                text: "Key names follow the US layout. With another keyboard layout, the key in the same position is sent. Meta is the Windows key."
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                Button {
                    text: "Cancel"
                    onClicked: shortcutDialog.reject()
                }
                Button {
                    objectName: "shortcutAccept"
                    text: "Use shortcut"
                    enabled: shortcutDialog.modifiers !== 0 || shortcutDialog.key !== 0
                    onClicked: shortcutDialog.accept()
                }
            }
        }
    }

    Dialog {
        id: discardDialog
        objectName: "discardDialog"
        anchors.centerIn: parent
        width: Math.min(window.width - 80, 430)
        title: "Discard unsaved edits?"
        modal: true
        standardButtons: Dialog.Discard | Dialog.Cancel
        contentItem: Label {
            text: window.discardAction === "close"
                ? "Your edits are not saved to a profile file. The mouse keeps the settings already applied."
                : "Your edits are not saved to a profile file. The profile you load next will replace them in the editor and on the mouse."
            wrapMode: Text.Wrap
        }
        onDiscarded: {
            close()
            window.runDiscard(window.discardAction, window.discardProfileUrl)
        }
        onClosed: Qt.callLater(window.flushLiveQueue)
    }

    Popup {
        id: notice
        objectName: "notice"
        property string message: ""
        property bool warning: false
        parent: Overlay.overlay
        x: (parent.width - width) / 2
        y: 74
        width: Math.min(noticeText.implicitWidth + leftPadding + rightPadding, parent.width - 80, 620)
        padding: 14
        leftPadding: 18
        rightPadding: 18
        closePolicy: Popup.NoAutoClose

        function show(text, isWarning) {
            message = text
            warning = isWarning
            open()
            noticeTimer.restart()
        }

        background: Rectangle {
            radius: 7
            color: notice.warning ? "#3a3023" : window.selectionSurface
            border.color: notice.warning ? "#e0b36a" : window.palette.highlight
        }
        contentItem: Label {
            id: noticeText
            text: notice.message
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            Accessible.role: Accessible.AlertMessage
            Accessible.name: text

            TapHandler {
                onTapped: notice.close()
            }
        }

        Timer {
            id: noticeTimer
            interval: notice.warning ? 9000 : 4000
            onTriggered: notice.close()
        }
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
                text: "Macros are only stored in the profile file. They are not sent to the mouse, and this app does not play them, so a button set to Macro will not run one yet."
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

    component WorkbenchButton: Button {
        id: button
        implicitHeight: 36
        leftPadding: 13
        rightPadding: 13
        hoverEnabled: true

        contentItem: Label {
            color: !button.enabled ? window.palette.disabled.buttonText
                : button.highlighted ? window.palette.highlightedText : window.palette.buttonText
            text: button.text
            textFormat: Text.PlainText
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.weight: button.highlighted ? Font.DemiBold : Font.Normal
        }
        background: Rectangle {
            radius: 5
            color: button.highlighted && button.enabled
                ? (button.down ? Qt.darker(window.palette.highlight, 1.13) : window.palette.highlight)
                : button.down || button.hovered ? window.palette.alternateBase
                : button.flat ? "transparent" : window.palette.button
            border.color: button.activeFocus ? (button.highlighted ? window.palette.highlightedText : window.palette.highlight)
                : button.highlighted && button.enabled || button.flat ? "transparent" : window.buttonOutline
            border.width: button.activeFocus ? 2 : 1
        }
    }

    component WorkbenchCombo: ComboBox {
        id: combo
        implicitHeight: 36
        leftPadding: 10
        rightPadding: 28
        hoverEnabled: true

        contentItem: Label {
            text: combo.displayText
            textFormat: Text.PlainText
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            color: combo.enabled ? window.palette.buttonText : window.palette.disabled.buttonText
        }
        indicator: Label {
            x: combo.width - width - 10
            y: (combo.height - height) / 2
            text: "▾"
            color: window.palette.midlight
        }
        background: Rectangle {
            radius: 5
            color: combo.hovered || combo.down ? window.palette.alternateBase
                : combo.flat ? "transparent" : window.palette.button
            border.color: combo.activeFocus || combo.down ? window.palette.highlight
                : combo.flat ? "transparent" : window.buttonOutline
            border.width: combo.activeFocus ? 2 : 1
        }
    }

    component ActionPicker: Button {
        id: picker
        required property int controlIndex
        readonly property bool menuOpen: actionMenu.visible && actionMenu.buttonIndex === controlIndex
        implicitHeight: 36
        leftPadding: 10
        rightPadding: 28
        hoverEnabled: true
        text: window.actionLabel(window.actionCode(controlIndex))
        ToolTip.visible: hovered && !menuOpen
        ToolTip.delay: 450
        ToolTip.text: text

        function openMenu() {
            window.selectedButton = controlIndex
            actionMenu.buttonIndex = controlIndex
            actionMenu.popup(picker, 0, height)
            actionMenu.selectCurrent()
        }

        onClicked: menuOpen ? actionMenu.close() : openMenu()
        onActiveFocusChanged: {
            if (activeFocus)
                window.selectedButton = controlIndex
        }
        Keys.onReturnPressed: openMenu()
        Keys.onEnterPressed: openMenu()
        Keys.onDownPressed: openMenu()

        contentItem: Label {
            text: picker.text
            textFormat: Text.PlainText
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            color: picker.enabled ? window.palette.buttonText : window.palette.disabled.buttonText
        }
        indicator: Label {
            x: picker.width - width - 10
            y: (picker.height - height) / 2
            text: "▾"
            color: window.palette.midlight
        }
        background: Rectangle {
            radius: 5
            color: picker.hovered || picker.down || picker.menuOpen ? window.palette.alternateBase : window.palette.button
            border.color: picker.activeFocus || picker.menuOpen ? window.palette.highlight : window.buttonOutline
            border.width: picker.activeFocus ? 2 : 1
        }
    }

    // Marks the current action and the submenu that contains it.
    component ActionMenuItem: MenuItem {
        id: menuItem
        property int code: -1
        property bool listed: true
        readonly property bool current: subMenu ? subMenu.current === true : code === actionMenu.action
        visible: listed
        implicitHeight: listed ? 30 : 0
        height: implicitHeight
        leftPadding: 8
        rightPadding: subMenu ? 28 : 14
        Accessible.name: text + (current ? ", current" : "")
        onTriggered: {
            if (!subMenu)
                window.setAction(actionMenu.buttonIndex, code)
        }

        contentItem: Label {
            leftPadding: 20
            text: menuItem.text
            textFormat: Text.PlainText
            verticalAlignment: Text.AlignVCenter
            font.weight: menuItem.current ? Font.DemiBold : Font.Normal
            color: menuItem.highlighted ? window.palette.highlightedText
                : menuItem.current ? window.palette.highlight : window.palette.windowText

            Label {
                visible: menuItem.current
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                text: "✓"
                color: parent.color
            }
        }
    }

    component ActionSeparator: MenuSeparator {
        contentItem: Rectangle {
            implicitHeight: 1
            color: window.palette.mid
        }
    }

    component ActionMenu: Menu {
        // Fit the widest entry; Menu itself keeps a fixed width.
        width: {
            let widest = 190
            for (let index = 0; index < count; ++index) {
                const item = itemAt(index)
                if (item && item.listed !== false)
                    widest = Math.max(widest, item.implicitWidth)
            }
            return Math.ceil(widest) + leftPadding + rightPadding
        }
        padding: 1
        background: Rectangle {
            color: window.palette.base
            border.color: window.buttonOutline
        }
    }

    component ActionSubmenu: ActionMenu {
        id: submenu
        required property var groups
        readonly property bool current: groups.some(group => group.some(entry => entry.code === actionMenu.action))

        Component.onCompleted: {
            groups.forEach((group, index) => {
                if (index > 0)
                    addItem(actionSeparator.createObject(contentItem))
                for (const entry of group)
                    addItem(actionEntry.createObject(contentItem, {
                        code: entry.code,
                        text: entry.label ?? window.actionLabel(entry.code)
                    }))
            })
        }
    }

    Component {
        id: actionSeparator
        ActionSeparator {}
    }
    Component {
        id: actionEntry
        ActionMenuItem {
            // Actions that cannot be sent yet are only listed while a profile uses them.
            listed: current || window.controls.actions.find(action => action.code === code).writable
        }
    }
    Component {
        id: actionSubmenu
        ActionSubmenu {}
    }

    ActionMenu {
        id: actionMenu
        objectName: "actionMenu"
        property int buttonIndex: 0
        readonly property int action: window.actionCode(buttonIndex)
        // The picker that opened the menu closes it itself.
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        delegate: ActionMenuItem {}

        function selectCurrent() {
            for (let index = 0; index < count; ++index) {
                if (itemAt(index).current === true)
                    currentIndex = index
            }
        }

        ActionSeparator {}
        ActionMenuItem {
            code: 17
            text: window.actionLabel(code)
        }
        ActionMenuItem {
            code: 0
            text: window.actionLabel(code)
        }

        Component.onCompleted: window.controls.menu.forEach((entry, index) => insertMenu(index, actionSubmenu.createObject(actionMenu, {
            title: entry.title,
            groups: entry.groups
        })))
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
        signal sliderActivityChanged(bool active)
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
            onPressedChanged: setting.sliderActivityChanged(pressed)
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
            onEditingFinished: setting.valueEdited(text.length ? Number(text) : null)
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
        WorkbenchCombo {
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
