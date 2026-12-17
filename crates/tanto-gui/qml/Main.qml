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

    color: Theme.background
    font.pixelSize: 14
    palette.window: Theme.window
    palette.windowText: Theme.windowText
    palette.base: Theme.base
    palette.alternateBase: Theme.alternateBase
    palette.button: Theme.button
    palette.highlight: Theme.highlight
    palette.highlightedText: Theme.highlightedText
    palette.mid: Theme.mid
    palette.midlight: Theme.midlight
    palette.placeholderText: Theme.placeholderText
    // Set each group: a colour for all groups could replace the disabled one.
    palette.active.text: Theme.windowText
    palette.inactive.text: Theme.windowText
    palette.disabled.text: Theme.disabledText
    palette.active.buttonText: Theme.buttonText
    palette.inactive.buttonText: Theme.buttonText
    palette.disabled.buttonText: Theme.disabledText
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
    ].concat(JSON.parse(editor.profilesJson).map(entry => Object.assign(entry, {
        name: capitalised(entry.name)
    })))
    property bool dirty: false
    // The profile as it was loaded or saved last.
    property string savedState: JSON.stringify(mainPreset)
    readonly property bool canEdit: !editor.busy || editor.liveWriting || reading
    readonly property bool canStep: canEdit && activeSliders === 0 && !macroChanged
    property string discardAction: ""
    property string discardProfileUrl: ""
    property int macroIndex: -1
    property bool macroChanged: false
    // Settings blocks the mouse has not accepted yet. They stay queued while no
    // writable device is selected, and after a failure until the next user action.
    property var liveQueue: []
    property bool livePaused: false
    // The mouse was silent when settings were sent: send them when it is heard.
    property bool waitingForMouse: false
    // Changes that did not arrive at first. Say so once they have.
    property bool confirmApplied: false
    // The device selected now, and the one whose mouse was last heard in normal use.
    property string selectedId: ""
    property string heardId: ""
    // The connection whose settings were read, or are not needed any more, and how
    // often reading them failed.
    property string readId: ""
    property int readFailures: 0
    property bool reading: false
    // The Bluetooth mouse whose settings may be replaced with those shown.
    property string knownId: ""
    // What to go back to when the first change over Bluetooth is cancelled.
    property var beforeChange: null
    readonly property bool mustAsk: canWrite && selectedDevice?.connection === "Bluetooth" && selectedId !== knownId
    readonly property bool asking: bluetoothDialog.visible
    property int inFlightReport: 0
    property bool applying: false
    property var rejectedBlocks: []
    property string applyingProfile: ""
    // The stage the mouse is on, or 0 while unknown, and the stage edited last.
    property int mouseStage: 0
    property int editedStage: 0
    // Without a button for it, the stage can be switched only in the app.
    readonly property bool hasDpiButton: buttonOrder.some(index => [6, 7, 8].includes(actionCode(index)))
    // The stage the mouse reported, or without a DPI button the one sent last.
    readonly property int knownStage: {
        const pending = liveQueue.includes(0x04) || editor.liveWriting && inFlightReport === 0x04
        return editor.liveDpiStage || (hasDpiButton || pending ? 0 : mouseStage)
    }
    readonly property bool canWrite: selectedDevice?.writable === true
    readonly property bool mouseOutdated: liveQueue.length > 0 && (livePaused || !canWrite)
    property int activeSliders: 0
    readonly property var buttonOrder: [0, 1, 2, 4, 5, 3]
    property int selectedButton: 0
    readonly property var selectedDevice: devices[devicePicker.currentIndex] ?? null
    readonly property bool canSetPolling: selectedDevice?.polling_write !== false
    // The level the mouse reports, or the one the system knows until then.
    readonly property var batteryPercent: editor.batteryPercent >= 0 ? editor.batteryPercent
                                                                     : selectedDevice?.battery_percent ?? null
    readonly property string deviceWriteHint: selectedDevice?.write_hint ?? ""
    readonly property string readWarning: canWrite && selectedDevice.connection === "Bluetooth"
        ? "Settings can’t be read over Bluetooth. The mouse may have other settings than shown." : ""

    onSelectedDeviceChanged: {
        // Do not write to a newly found device until the user asks for it.
        livePaused = liveQueue.length > 0
        mouseStage = 0
        Qt.callLater(window.watchSelectedDevice)
        const id = selectedDevice?.id ?? ""
        if (id === selectedId)
            return
        selectedId = id
        readId = ""
        readFailures = 0
        waitingForMouse = false
        beforeChange = null
        bluetoothDialog.close()
        // A mouse that hibernates disconnects from Bluetooth. When the same one is
        // back, send what was changed in the meantime.
        if (livePaused && id !== "" && id === heardId && selectedDevice.connection === "Bluetooth") {
            confirmApplied = true
            Qt.callLater(window.resumeLiveQueue)
        }
    }

    function flushLiveQueue() {
        if (livePaused || !canWrite || editor.busy || activeSliders > 0
                || liveApplyTimer.running || discardDialog.visible || asking)
            return
        if (liveQueue.length > 0 && mustAsk && !applyingProfile) {
            bluetoothDialog.open()
            return
        }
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

    function rememberBeforeChange() {
        if (mustAsk && !beforeChange)
            beforeChange = {
                profile: serialise(),
                dirty: dirty,
                mouseStage: mouseStage,
                editedStage: editedStage,
                queue: liveQueue,
                undoSteps: history.undoSteps,
                redoSteps: history.redoSteps
            }
    }

    function replaceMouseSettings() {
        knownId = selectedId
        beforeChange = null
        Qt.callLater(window.flushLiveQueue)
    }

    // Changes from before the mouse was connected, and macros, keep waiting.
    function cancelChange() {
        if (beforeChange) {
            const before = beforeChange
            beforeChange = null
            profile = JSON.parse(before.profile)
            dirty = before.dirty
            mouseStage = before.mouseStage
            editedStage = before.editedStage
            liveQueue = before.queue
            history.undoSteps = before.undoSteps
            history.redoSteps = before.redoSteps
        }
        livePaused = liveQueue.length > 0
    }

    function finishApplying() {
        const problems = rejectedBlocks.join(" ")
        const name = applyingProfile
        const confirm = confirmApplied
        applying = false
        rejectedBlocks = []
        applyingProfile = ""
        confirmApplied = false
        // All settings of the mouse are now the ones shown.
        if (name && !problems)
            knownId = selectedId
        if (name) {
            const result = "“" + name + "” " + (editor.isDemo() ? "applied (demo)" : "applied")
            editor.status = problems ? result + ", except: " + problems : result + "."
            notice.show(editor.status, problems.length > 0)
        } else if (problems) {
            editor.status = problems
            notice.show(problems, true)
        } else if (confirm) {
            notice.show("Saved to the mouse.", false)
        }
    }

    function mouseHeard() {
        readMouse()
        if (waitingForMouse)
            resumeLiveQueue()
        else if (!livePaused)
            heardId = selectedId
    }

    function liveWriteFailed(message, silent) {
        if (!liveQueue.includes(inFlightReport))
            liveQueue = [inFlightReport].concat(liveQueue)
        livePaused = true
        waitingForMouse = silent
        confirmApplied = true
        applying = false
        rejectedBlocks = []
        notice.show(applyingProfile ? "“" + applyingProfile + "” not applied. " + message : message, true)
    }

    function resumeLiveQueue() {
        livePaused = false
        waitingForMouse = false
        flushLiveQueue()
    }

    function applyWholeProfile() {
        liveApplyTimer.stop()
        liveQueue = canSetPolling ? [0x04, 0x05, 0x06, 0x08] : [0x04, 0x05, 0x08]
        livePaused = false
        rejectedBlocks = []
        applyingProfile = profileName
        beforeChange = null
        editedStage = 0
        readId = selectedId
        if (canWrite) {
            Qt.callLater(window.flushLiveQueue)
        } else {
            editor.status = "Not applied. " + (deviceWriteHint || "Connect the mouse.")
            notice.show(editor.status, true)
        }
    }

    function sliderActivityChanged(active) {
        if (active)
            history.beginGroup()
        else
            history.endGroup(serialise())
        activeSliders = Math.max(0, activeSliders + (active ? 1 : -1))
        if (activeSliders === 0 && liveQueue.length)
            liveApplyTimer.restart()
    }

    function watchSelectedDevice() {
        editor.watchDevice(devicePicker.currentIndex)
        readMouse()
    }

    // Show what is on a newly connected mouse. Anything the user changed or applied
    // before that comes first.
    function readMouse() {
        if (!selectedDevice?.readable || selectedId === readId || editor.busy)
            return
        if (dirty || macroChanged || liveQueue.length > 0)
            readId = selectedId
        else if (editor.readMouse(devicePicker.currentIndex, serialise())) {
            readId = selectedId
            reading = true
        }
    }

    function showMouseSettings(found) {
        // The user did not wait for the answer.
        if (dirty || macroChanged || liveQueue.length > 0)
            return
        if (found.source === "main") {
            loadLocal(JSON.stringify(mainPreset), "Main", false)
            profileUrl = ""
        } else if (found.source === "file") {
            loadLocal(JSON.stringify(found.profile), displayProfileName(found.url), false)
            profileUrl = editor.profileKey(found.url)
        } else if (found.source === "mouse") {
            loadLocal(JSON.stringify(found.profile), "Mouse settings", false)
            profileUrl = "mouse"
        }
    }

    // The mouse may be asleep: try again when it is heard, but not forever.
    function readFailed() {
        ++readFailures
        if (readFailures < 3)
            readId = ""
    }

    function pickButton(controlIndex) {
        selectedButton = controlIndex
        buttonPanel.edit(controlIndex)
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
        if (report)
            rememberBeforeChange()
        history.record(before)
        profile = updated
        dirty = true
        if (report)
            queueReport(report)
    }

    function undo() {
        if (canStep && history.undoSteps.length > 0)
            showState(history.undoSteps, () => history.undo(serialise()))
    }

    function redo() {
        if (canStep && history.redoSteps.length > 0)
            showState(history.redoSteps, () => history.redo(serialise()))
    }

    function showState(steps, takeStep) {
        const state = steps[steps.length - 1]
        const previous = profile
        const reports = changedReports(previous, JSON.parse(state))
        if (reports.length > 0)
            rememberBeforeChange()
        takeStep()
        profile = JSON.parse(state)
        dirty = state !== savedState
        selectMacro(Math.min(macroIndex, profile.macros.length - 1))
        const stage = profile.stages.findIndex((stage, index) => differs(stage, previous.stages[index]))
        if (stage >= 0)
            editedStage = stage + 1
        reports.forEach(queueReport)
    }

    function differs(one, other) {
        return JSON.stringify(one) !== JSON.stringify(other)
    }

    // The settings blocks that differ between two profiles.
    function changedReports(one, other) {
        const changed = read => differs(read(one), read(other))
        const reports = []
        if (changed(data => [data.stages, data.active_stage])
                || selectedDevice?.limited_write !== true
                && changed(data => [data.advanced.ripple_control, data.advanced.angle_snapping]))
            reports.push(0x04)
        if (changed(data => [data.advanced.sleep_seconds, data.advanced.hibernation_minutes, data.advanced.debounce_ms]))
            reports.push(0x05)
        if (canSetPolling && changed(data => data.polling_hz))
            reports.push(0x06)
        // A button set to Macro is sent once its macro is chosen.
        const waiting = buttonOrder.some(index => (index < 4 ? other.other_actions[index]
            : index === 4 ? other.forward_action : other.back_action) === 17 && !other.macro_bindings[index])
        if (!waiting && changed(data => [data.other_actions, data.forward_action, data.back_action, data.shortcuts,
                    data.temporary_dpi, data.macro_repeats, data.macro_bindings,
                    data.macros.filter(entry => data.macro_bindings.includes(entry.name))]))
            reports.push(0x08)
        return reports
    }

    function chooseSaveFile() {
        // Take over a value that is still being typed.
        if (activeFocusItem)
            activeFocusItem.focus = false
        editor.chooseFile("save", "")
    }

    function queueReport(report) {
        readId = selectedId
        if (!liveQueue.includes(report))
            liveQueue = liveQueue.concat(report)
        livePaused = false
        liveApplyTimer.restart()
    }

    function loadLocal(data, name, changed) {
        if (data.length === 0)
            return false
        const before = serialise()
        profile = JSON.parse(data)
        profileName = name
        dirty = changed
        if (changed) {
            history.record(before)
        } else {
            history.clear()
            savedState = serialise()
        }
        selectMacro(Math.min(macroIndex, profile.macros.length - 1))
        return true
    }

    // Only for display. The file on disk keeps its own name.
    function capitalised(name) {
        const first = Array.from(name)[0] ?? ""
        return first.toUpperCase() + name.slice(first.length)
    }

    function displayProfileName(url) {
        return capitalised(fileName(url))
    }

    // The name that an exported file gets.
    function exportName() {
        return profileUrl.startsWith("file:") ? fileName(profileUrl) : profileName
    }

    // Without the folder and the ending.
    function fileName(url) {
        let name = url.toString().split("/").pop()
        try {
            name = decodeURIComponent(name)
        } catch (error) {
            // Show a name that is not valid UTF-8 as it is.
        }
        return name.replace(/\.(json|pro)$/i, "")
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
            editor.chooseFile("open", "")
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

    function profileRenamed(from, to) {
        if (profileUrl !== from)
            return
        profileName = displayProfileName(to)
        profileUrl = editor.profileKey(to)
    }

    function editDpi(index, dpi, enabled) {
        const previous = profile.stages[index]
        if (previous.dpi === dpi && previous.enabled === enabled)
            return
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
        editedStage = index + 1
    }

    // Unset buttons are written with Main's action, so show that one.
    function applyStage(number) {
        rememberBeforeChange()
        mouseStage = number
        editedStage = number
        queueReport(0x04)
    }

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
        notice.show("One button must be Left click. Set another one first.", true)
        return false
    }

    function writeAction(updated, index, code) {
        if (index < 4)
            updated.other_actions[index] = code
        else if (index === 4)
            updated.forward_action = code
        else
            updated.back_action = code
        if (code !== 17) {
            updated.macro_bindings[index] = null
            updated.macro_repeats[index] = {
                times: 1
            }
        }
        if (code !== 16)
            updated.shortcuts[index] = null
        if (code !== 22)
            updated.temporary_dpi[index] = null
        else if (actionCode(index) !== 22)
            updated.temporary_dpi[index] = 400
    }

    // Without a value the driver sends the one of the Windows app.
    function temporaryDpi(index) {
        return profile.temporary_dpi[index] ?? 150
    }

    function setTemporaryDpi(index, value) {
        const dpi = Math.min(10000, Math.max(50, Math.round(value / 50) * 50))
        if (dpi === temporaryDpi(index))
            return
        edit(updated => {
            updated.temporary_dpi[index] = dpi
        }, 0x08)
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
        // A macro is sent once it is chosen; see setMacro.
        edit(updated => {
            writeAction(updated, index, action)
        }, action === 17 ? 0 : 0x08)
        if (action === 17 && profile.macros.length === 0)
            macroManager.open()
    }

    function setMacro(index, name) {
        edit(updated => {
            updated.macro_bindings[index] = name
        }, name ? 0x08 : 0)
    }

    function setMacroRepeat(index, repeat) {
        edit(updated => {
            updated.macro_repeats[index] = repeat
        }, profile.macro_bindings[index] ? 0x08 : 0)
    }

    // The mouse has its own copy of each macro that a button plays.
    function macroEdited(name) {
        if (profile.macro_bindings.includes(name))
            queueReport(0x08)
    }

    function selectMacro(index) {
        macroIndex = index
        macroManager.showMacro(index < 0 ? null : profile.macros[index])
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
        onDevicesRefreshed: Qt.callLater(window.watchSelectedDevice)
        onWriteFailed: (message, silent) => window.liveWriteFailed(message, silent)
        onMouseHeard: window.mouseHeard()
        onMouseRead: found => window.showMouseSettings(JSON.parse(found))
        onReadFailed: window.readFailed()
        onLiveDpiStageChanged: {
            if (liveDpiStage > 0)
                window.mouseStage = liveDpiStage
        }
        onBusyChanged: {
            if (!busy) {
                window.reading = false
                Qt.callLater(window.flushLiveQueue)
            }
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
                    window.savedState = window.serialise()
                    window.dirty = false
                }
            } else if (kind === "macro") {
                if (window.loadLocal(importMacro(file, window.serialise()), window.profileName, true))
                    window.selectMacro(window.profile.macros.length - 1)
            } else if (kind === "export-profile") {
                exportProfile(file, window.serialise())
            } else if (kind === "export-macro") {
                exportMacro(file, window.serialise(), window.macroIndex)
            }
        }
        onProfileRemoved: file => {
            if (window.profileUrl === profileKey(file))
                window.openMain()
        }
    }

    EditHistory {
        id: history
        objectName: "editHistory"
    }

    Shortcut {
        sequence: "Ctrl+Z"
        onActivated: window.undo()
    }
    Shortcut {
        sequence: "Ctrl+Shift+Z"
        onActivated: window.redo()
    }
    Shortcut {
        sequence: "Ctrl+S"
        enabled: saveProfileButton.enabled
        onActivated: window.chooseSaveFile()
    }
    Shortcut {
        sequence: "Ctrl+O"
        enabled: !editor.busy
        onActivated: window.requestDiscard("open")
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
        onTriggered: editor.pollMouse()
    }

    header: Rectangle {
        color: Theme.window
        implicitHeight: 58

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 24
            anchors.rightMargin: 20
            spacing: 12

            Label {
                Layout.fillWidth: true
                objectName: "windowTitle"
                text: window.title
                font.pixelSize: 23
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: 15
                font.weight: Font.Bold
                Accessible.role: Accessible.Heading
            }

            Row {
                spacing: 2

                StepButton {
                    objectName: "undoButton"
                    help: "Undo"
                    keys: "Ctrl+Z"
                    icon.source: "../assets/undo.svg"
                    enabled: window.canStep && history.undoSteps.length > 0
                    onClicked: window.undo()
                }
                StepButton {
                    objectName: "redoButton"
                    help: "Redo"
                    keys: "Ctrl+Shift+Z"
                    icon.source: "../assets/redo.svg"
                    enabled: window.canStep && history.redoSteps.length > 0
                    onClicked: window.redo()
                }
            }
            ProfilePicker {
                app: window
                controller: editor
                onRenameRequested: entry => renameProfileDialog.edit(entry)
                onRemovalRequested: entry => {
                    removeProfileDialog.entry = entry
                    removeProfileDialog.open()
                }
            }
            WorkbenchButton {
                id: saveProfileButton
                objectName: "saveProfileButton"
                text: "Save profile…"
                highlighted: window.dirty
                enabled: !editor.busy && !window.macroChanged
                ToolTip.visible: hovered
                ToolTip.delay: 450
                ToolTip.text: "Save these settings to a file (Ctrl+S)."
                onClicked: window.chooseSaveFile()
            }

            Rectangle {
                Layout.preferredWidth: 1
                Layout.preferredHeight: 26
                color: Theme.mid
            }

            Rectangle {
                Layout.preferredWidth: 8
                Layout.preferredHeight: 8
                radius: 4
                color: window.selectedDevice?.writable ? Theme.highlight : Theme.buttonOutline
            }
            WorkbenchCombo {
                id: devicePicker
                objectName: "devicePicker"
                Layout.preferredWidth: 170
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
            // This place stays free while there is no battery level, so that nothing moves.
            Item {
                Layout.preferredWidth: Math.ceil(longestBattery.advanceWidth)
                implicitHeight: batteryLevel.implicitHeight

                TextMetrics {
                    id: longestBattery
                    font: batteryLevel.font
                    text: "100% · charging"
                }
                Label {
                    id: batteryLevel
                    objectName: "batteryLevel"
                    visible: window.batteryPercent !== null
                    text: window.batteryPercent + "%" + (editor.batteryCharging ? " · charging" : "")
                    color: Theme.midlight
                    Accessible.name: "Battery charge: " + text
                }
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
                onClicked: {
                    window.readId = ""
                    window.readFailures = 0
                    editor.refresh()
                }
            }
            WorkbenchButton {
                objectName: "aboutButton"
                Layout.preferredWidth: 36
                flat: true
                Accessible.name: "About " + window.title
                ToolTip.visible: hovered
                ToolTip.delay: 450
                ToolTip.text: Accessible.name
                onClicked: aboutDialog.open()

                Image {
                    anchors.centerIn: parent
                    source: "../assets/info.svg"
                    sourceSize: Qt.size(20, 20)
                }
            }
        }

        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: Theme.mid
        }
    }

    RowLayout {
        anchors.fill: parent
        enabled: window.canEdit
        spacing: 0

        ButtonPanel {
            id: buttonPanel
            app: window
            controller: editor
            Layout.preferredWidth: window.width * 0.352
            Layout.minimumWidth: 310
            Layout.fillHeight: true
            onShortcutRequested: index => shortcutDialog.edit(index)
            onMacrosRequested: macroManager.open()
        }

        Rectangle {
            Layout.preferredWidth: 1
            Layout.fillHeight: true
            color: Theme.mid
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
                accent: Theme.highlight
                onPicked: buttonIndex => window.pickButton(buttonIndex)
            }
        }

        Rectangle {
            Layout.preferredWidth: 1
            Layout.fillHeight: true
            color: Theme.mid
        }

        SettingsPanel {
            app: window
            controller: editor
            Layout.preferredWidth: window.width * 0.398
            Layout.minimumWidth: 376
            Layout.fillHeight: true
        }
    }

    footer: StatusBar {
        app: window
        controller: editor
    }

    RenameProfileDialog {
        id: renameProfileDialog
        app: window
        controller: editor
    }

    RemoveProfileDialog {
        id: removeProfileDialog
        app: window
        controller: editor
    }

    ShortcutDialog {
        id: shortcutDialog
        app: window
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
                ? "Your edits are not saved to a file. The mouse keeps its current settings."
                : "Your edits are not saved to a file. The other profile replaces them."
            wrapMode: Text.Wrap
        }
        onDiscarded: {
            close()
            window.runDiscard(window.discardAction, window.discardProfileUrl)
        }
        onClosed: Qt.callLater(window.flushLiveQueue)
    }

    BluetoothDialog {
        id: bluetoothDialog
        app: window
        onAccepted: window.replaceMouseSettings()
        onRejected: window.cancelChange()
    }

    Notice {
        id: notice
    }

    AboutDialog {
        id: aboutDialog
    }

    MacroManager {
        id: macroManager
        app: window
        controller: editor
    }

    component StepButton: WorkbenchButton {
        id: stepButton
        required property string help
        required property string keys
        width: 36
        flat: true
        Accessible.name: help
        ToolTip.visible: hovered
        ToolTip.delay: 450
        ToolTip.text: help + " (" + keys + ")"

        contentItem: Item {
            Image {
                anchors.centerIn: parent
                source: stepButton.icon.source
                sourceSize: Qt.size(20, 20)
                opacity: stepButton.enabled ? 1 : 0.4
            }
        }
    }
}
