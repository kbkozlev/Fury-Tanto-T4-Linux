import QtQuick
import QtQuick.Controls
import Tanto.Workbench

ComboBox {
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
        color: combo.enabled ? Theme.buttonText : Theme.disabledText
    }
    indicator: Label {
        x: combo.width - width - 10
        y: (combo.height - height) / 2
        text: "▾"
        color: Theme.midlight
    }
    background: Rectangle {
        radius: 5
        color: combo.hovered || combo.down ? Theme.alternateBase
            : combo.flat ? "transparent" : Theme.button
        border.color: combo.activeFocus || combo.down ? Theme.highlight
            : combo.flat ? "transparent" : Theme.buttonOutline
        border.width: combo.activeFocus ? 2 : 1
    }
}
