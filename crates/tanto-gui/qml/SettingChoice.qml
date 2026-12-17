import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

RowLayout {
    id: setting
    required property string label
    required property string help
    required property var choices
    required property int selection
    property int labelWidth: 132
    property alias picker: choicePicker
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
        // Qt goes back to the first choice when the list changes.
        onModelChanged: currentIndex = Qt.binding(() => setting.selection)
        onActivated: index => setting.chosen(index)
    }
}
