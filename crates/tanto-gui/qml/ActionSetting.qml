import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

// A number that belongs to a button's action, with a slider and a field.
RowLayout {
    id: setting
    required property var app
    required property string name
    required property string label
    required property string help
    // The values of the slider. The field takes any number; the owner rounds it.
    required property var steps
    required property int number
    signal edited(int value)
    spacing: 7
    ToolTip.visible: hover.hovered && !slider.pressed
    ToolTip.delay: 450
    ToolTip.text: help

    HoverHandler {
        id: hover
    }

    Label {
        text: setting.label
        Layout.preferredWidth: 45
    }
    Slider {
        id: slider
        objectName: setting.name + "Slider"
        Layout.fillWidth: true
        Layout.minimumWidth: 40
        from: 0
        to: setting.steps.length - 1
        stepSize: 1
        snapMode: Slider.SnapAlways
        value: setting.steps.filter(step => step <= setting.number).length - 1
        Accessible.name: setting.label + " slider"
        Accessible.description: setting.help
        onMoved: setting.edited(setting.steps[value])
        onPressedChanged: app.sliderActivityChanged(pressed)
    }
    TextField {
        id: field
        objectName: setting.name + "Field"
        Layout.preferredWidth: 66
        text: setting.number
        horizontalAlignment: TextInput.AlignHCenter
        Accessible.name: setting.label + " value"
        Accessible.description: setting.help
        inputMethodHints: Qt.ImhDigitsOnly
        validator: RegularExpressionValidator {
            regularExpression: /[0-9]{0,5}/
        }
        onEditingFinished: {
            if (text.length)
                setting.edited(Number(text))
            // Show the rounded value, also when it did not change.
            text = Qt.binding(() => setting.number)
        }
    }
}
