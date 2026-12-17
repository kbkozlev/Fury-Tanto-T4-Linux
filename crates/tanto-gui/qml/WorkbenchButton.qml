import QtQuick
import QtQuick.Controls
import Tanto.Workbench

Button {
    id: button
    implicitHeight: 36
    // Wide enough for bold text, so that nothing moves when it is highlighted.
    implicitWidth: Math.ceil(boldText.advanceWidth) + leftPadding + rightPadding
    leftPadding: 13
    rightPadding: 13
    hoverEnabled: true

    TextMetrics {
        id: boldText
        font.family: button.font.family
        font.pixelSize: button.font.pixelSize
        font.weight: Font.DemiBold
        text: button.text
    }

    contentItem: Label {
        color: !button.enabled ? Theme.disabledText
            : button.highlighted ? Theme.highlightedText : Theme.buttonText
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
            ? (button.down ? Qt.darker(Theme.highlight, 1.13) : Theme.highlight)
            : button.down || button.hovered ? Theme.alternateBase
            : button.flat ? "transparent" : Theme.button
        border.color: button.activeFocus ? (button.highlighted ? Theme.highlightedText : Theme.highlight)
            : button.highlighted && button.enabled || button.flat ? "transparent" : Theme.buttonOutline
        border.width: button.activeFocus ? 2 : 1
    }
}
