import QtQuick
import QtQuick.Controls
import Tanto.Workbench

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
        color: notice.warning ? "#3a3023" : Theme.selectionSurface
        border.color: notice.warning ? Theme.warning : Theme.highlight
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
