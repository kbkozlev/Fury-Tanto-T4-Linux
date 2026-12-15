import QtQuick
import QtQuick.Controls
import Tanto.Workbench

Button {
    id: picker
    required property var app
    required property ActionMenu menu
    required property int controlIndex
    readonly property bool menuOpen: menu.visible && menu.buttonIndex === controlIndex
    implicitHeight: 36
    leftPadding: 10
    rightPadding: 28
    hoverEnabled: true
    text: app.actionLabel(app.actionCode(controlIndex))
    ToolTip.visible: hovered && !menuOpen
    ToolTip.delay: 450
    ToolTip.text: text

    function openMenu() {
        app.selectedButton = controlIndex
        menu.buttonIndex = controlIndex
        menu.popup(picker, 0, height)
        menu.selectCurrent()
    }

    onClicked: menuOpen ? menu.close() : openMenu()
    onActiveFocusChanged: {
        if (activeFocus)
            app.selectedButton = controlIndex
    }
    Keys.onReturnPressed: openMenu()
    Keys.onEnterPressed: openMenu()
    Keys.onDownPressed: openMenu()

    contentItem: Label {
        text: picker.text
        textFormat: Text.PlainText
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        color: picker.enabled ? Theme.buttonText : Theme.disabledText
    }
    indicator: Label {
        x: picker.width - width - 10
        y: (picker.height - height) / 2
        text: "▾"
        color: Theme.midlight
    }
    background: Rectangle {
        radius: 5
        color: picker.hovered || picker.down || picker.menuOpen ? Theme.alternateBase : Theme.button
        border.color: picker.activeFocus || picker.menuOpen ? Theme.highlight : Theme.buttonOutline
        border.width: picker.activeFocus ? 2 : 1
    }
}
