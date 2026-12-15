import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

RowLayout {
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
