import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

// Records key presses, and mouse clicks in its own area, as macro steps.
ColumnLayout {
    id: recorder
    // Pairs of a Linux key code and its HID usage.
    required property var linuxKeys
    property int limit: 46
    property bool recording: false
    property var steps: []
    property var held: []
    readonly property int fixedDelay: 1
    readonly property int minimumDelay: 2
    readonly property bool listening: area.activeFocus && area.Window.active
    signal recorded(var events)
    spacing: 9

    // Another window or control would get the keys.
    onListeningChanged: {
        if (!listening)
            stop()
    }

    function start() {
        steps = []
        held = []
        recording = true
        area.forceActiveFocus()
    }

    function stop() {
        if (!recording)
            return
        recording = false
        const now = Date.now()
        const all = steps.concat(held.map(code => ({
                    code: code,
                    pressed: false,
                    time: now
                })))
        held = []
        if (all.length === 0)
            return
        recorded(all.map((step, index) => ({
                    code: step.code,
                    pressed: step.pressed,
                    delay_ms: delay(all[index + 1]?.time - step.time)
                })))
    }

    // The last step has no time after it.
    function delay(measured) {
        const set = delayField.delay
        if (timing.currentIndex === fixedDelay)
            return set
        const real = Math.min(Math.round((measured || 0) / 10) * 10, 65530)
        return timing.currentIndex === minimumDelay ? Math.max(real, set) : Math.max(real, 10)
    }

    function input(code, pressed, time) {
        // A key that was already down when the recording started has no press.
        if (!recording || held.includes(code) === pressed)
            return
        // Leave room for releasing every key that is still down.
        if (pressed && steps.length + held.length + 2 > limit) {
            stop()
            return
        }
        held = pressed ? held.concat(code) : held.filter(other => other !== code)
        steps = steps.concat({
            code: code,
            pressed: pressed,
            time: time
        })
    }

    function key(event, pressed) {
        if (!recording)
            return
        event.accepted = true
        // Both Wayland and X11 add 8 to the Linux key code.
        const entry = recorder.linuxKeys.find(pair => pair[0] === event.nativeScanCode - 8)
        if (entry && !event.isAutoRepeat)
            input(entry[1], pressed, Date.now())
    }

    function click(event, pressed) {
        const code = {
            [Qt.LeftButton]: 0xf1,
            [Qt.RightButton]: 0xf2,
            [Qt.MiddleButton]: 0xf3,
            [Qt.BackButton]: 0xf4,
            [Qt.ForwardButton]: 0xf5
        }[event.button]
        input(code, pressed, Date.now())
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 7

        Label {
            text: "Delays"
        }
        WorkbenchCombo {
            id: timing
            objectName: "recordTiming"
            Layout.preferredWidth: 210
            enabled: !recorder.recording
            Accessible.name: "Delays of recorded steps"
            model: ["As recorded", "Always the same", "As recorded, but at least"]
        }
        TextField {
            id: delayField
            objectName: "recordDelay"
            property int delay: 50
            visible: timing.currentIndex > 0
            enabled: !recorder.recording
            Layout.preferredWidth: 66
            text: delay
            horizontalAlignment: TextInput.AlignHCenter
            Accessible.name: "Delay in milliseconds"
            inputMethodHints: Qt.ImhDigitsOnly
            validator: RegularExpressionValidator {
                regularExpression: /[0-9]{0,5}/
            }
            onTextEdited: delay = Math.min(Number(text), 65535)
            onEditingFinished: text = Qt.binding(() => delay)
        }
        Label {
            visible: delayField.visible
            text: "ms"
            color: Theme.midlight
        }
        Item {
            Layout.fillWidth: true
        }
        WorkbenchButton {
            objectName: "recordButton"
            text: recorder.recording ? "Stop recording" : "Start recording"
            highlighted: true
            // Taking the focus would end the recording before the click does.
            focusPolicy: Qt.NoFocus
            onClicked: recorder.recording ? recorder.stop() : recorder.start()
        }
    }

    Rectangle {
        id: area
        objectName: "recordArea"
        Layout.fillWidth: true
        Layout.fillHeight: true
        color: Theme.base
        radius: 5
        border.color: recorder.recording ? Theme.highlight : Theme.mid
        border.width: recorder.recording ? 2 : 1
        Accessible.name: "Recording area"
        Keys.onPressed: event => recorder.key(event, true)
        Keys.onReleased: event => recorder.key(event, false)

        MouseArea {
            anchors.fill: parent
            enabled: recorder.recording
            acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton | Qt.BackButton | Qt.ForwardButton
            onPressed: event => recorder.click(event, true)
            onReleased: event => recorder.click(event, false)
        }
        Label {
            anchors.fill: parent
            anchors.margins: 20
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            wrapMode: Text.Wrap
            text: recorder.recording
                ? "Recording: " + recorder.steps.length + (recorder.steps.length === 1 ? " step" : " steps") + "\n\nPress keys, or click in this area."
                : "Start the recording, then press the keys of the macro. Mouse clicks count inside this area.\n\nA recording replaces the current steps."
        }
    }
    Label {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: Theme.midlight
        text: "Only this window is recorded, and switching to another one stops it. Shortcuts of your desktop, such as Alt+Tab, do not reach the app; add them under Steps."
    }
}
