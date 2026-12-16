import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

// The steps of a macro as a list that can be edited.
ColumnLayout {
    id: editor
    required property var keys
    property int limit: 46
    readonly property alias count: steps.count
    readonly property int keyWidth: 200
    signal edited
    spacing: 7

    function load(events) {
        steps.clear()
        for (const event of events)
            steps.append(event)
    }

    function events() {
        const list = []
        for (let index = 0; index < steps.count; ++index) {
            const step = steps.get(index)
            list.push({
                code: step.code,
                pressed: step.pressed,
                delay_ms: step.delay_ms
            })
        }
        return list
    }

    function change(index, name, value) {
        if (steps.get(index)[name] === value)
            return
        steps.setProperty(index, name, value)
        edited()
    }

    function add(code, delay) {
        for (const pressed of [true, false]) {
            steps.append({
                code: code,
                pressed: pressed,
                delay_ms: delay
            })
        }
        edited()
        list.positionViewAtEnd()
    }

    function move(index, distance) {
        steps.move(index, index + distance, 1)
        edited()
    }

    function remove(index) {
        steps.remove(index)
        edited()
    }

    ListModel {
        id: steps
    }

    ListView {
        id: list
        objectName: "macroSteps"
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        spacing: 5
        model: steps
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {
            id: scrollBar
            policy: list.contentHeight > list.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
        }

        Label {
            anchors.centerIn: parent
            visible: steps.count === 0
            color: Theme.midlight
            text: "No steps yet. Add a key or a click below."
        }

        delegate: RowLayout {
            id: row
            required property int index
            required property int code
            required property bool pressed
            required property int delay_ms
            objectName: "macroStep" + index
            width: list.width - (scrollBar.policy === ScrollBar.AlwaysOn ? scrollBar.width + 4 : 0)
            spacing: 7

            Label {
                text: row.index + 1
                color: Theme.midlight
                horizontalAlignment: Text.AlignRight
                Layout.preferredWidth: 22
            }
            WorkbenchCombo {
                objectName: "stepAction" + row.index
                Layout.preferredWidth: 105
                Accessible.name: "Step " + (row.index + 1) + ", press or release"
                model: ["Press", "Release"]
                currentIndex: row.pressed ? 0 : 1
                onActivated: index => editor.change(row.index, "pressed", index === 0)
            }
            WorkbenchCombo {
                objectName: "stepKey" + row.index
                Layout.fillWidth: true
                Accessible.name: "Step " + (row.index + 1) + ", key"
                model: editor.keys
                textRole: "label"
                currentIndex: editor.keys.findIndex(key => key.code === row.code)
                displayText: editor.keys[currentIndex]?.label ?? "Key 0x" + row.code.toString(16)
                popup.height: Math.min(popup.contentItem.implicitHeight + 2, 320)
                onActivated: index => editor.change(row.index, "code", editor.keys[index].code)
            }
            Label {
                text: "then wait"
                color: Theme.midlight
            }
            DelayField {
                objectName: "stepDelay" + row.index
                delay: row.delay_ms
                Accessible.name: "Step " + (row.index + 1) + ", delay in milliseconds"
                onDelayEdited: delay => editor.change(row.index, "delay_ms", delay)
            }
            Label {
                text: "ms"
                color: Theme.midlight
            }
            StepButton {
                objectName: "stepUp" + row.index
                text: "↑"
                help: "Move this step up"
                enabled: row.index > 0
                onClicked: editor.move(row.index, -1)
            }
            StepButton {
                objectName: "stepDown" + row.index
                text: "↓"
                help: "Move this step down"
                enabled: row.index < steps.count - 1
                onClicked: editor.move(row.index, 1)
            }
            StepButton {
                objectName: "stepRemove" + row.index
                text: "✕"
                help: "Delete this step"
                onClicked: editor.remove(row.index)
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 7

        WorkbenchCombo {
            id: newKey
            objectName: "newStepKey"
            Layout.preferredWidth: editor.keyWidth
            Accessible.name: "Key or click to add"
            model: editor.keys
            textRole: "label"
            popup.height: Math.min(popup.contentItem.implicitHeight + 2, 320)
            Component.onCompleted: currentIndex = Math.max(0, editor.keys.findIndex(key => key.code === 4))
        }
        Label {
            text: "delay"
            color: Theme.midlight
        }
        DelayField {
            id: newDelay
            objectName: "newStepDelay"
            delay: 50
            onDelayEdited: edited => delay = edited
            Accessible.name: "Delay of new steps in milliseconds"
        }
        Label {
            text: "ms"
            color: Theme.midlight
        }
        WorkbenchButton {
            objectName: "addStep"
            text: "Add press and release"
            enabled: steps.count + 2 <= editor.limit
            onClicked: editor.add(editor.keys[newKey.currentIndex].code, newDelay.delay)
        }
        Item {
            Layout.fillWidth: true
        }
        Label {
            text: steps.count + " of " + editor.limit + " steps"
            color: Theme.midlight
        }
    }

    component DelayField: TextField {
        property int delay
        signal delayEdited(int delay)
        Layout.preferredWidth: 66
        text: delay
        horizontalAlignment: TextInput.AlignHCenter
        inputMethodHints: Qt.ImhDigitsOnly
        validator: RegularExpressionValidator {
            regularExpression: /[0-9]{0,5}/
        }
        // Count each digit at once, so that the macro can be kept without leaving the field.
        onTextEdited: delayEdited(Math.min(Number(text), 65535))
        onEditingFinished: text = Qt.binding(() => delay)
    }

    component StepButton: WorkbenchButton {
        required property string help
        Layout.preferredWidth: 32
        leftPadding: 0
        rightPadding: 0
        flat: true
        Accessible.name: help
        ToolTip.visible: hovered
        ToolTip.delay: 450
        ToolTip.text: help
    }
}
