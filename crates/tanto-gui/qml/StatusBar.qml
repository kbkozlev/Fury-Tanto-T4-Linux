import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

ToolBar {
    required property var app
    required property var controller
    leftPadding: 0
    rightPadding: 0
    topPadding: 0
    bottomPadding: 0

    background: Rectangle {
        color: Theme.window
    }

    contentItem: ColumnLayout {
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: Theme.mid
        }
        RowLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 24
            Layout.rightMargin: 20
            Layout.topMargin: 14
            Layout.bottomMargin: 14
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                spacing: 3

                Label {
                    Layout.fillWidth: true
                    color: app.dirty || app.macroChanged ? Theme.highlight : Theme.windowText
                    font.weight: Font.DemiBold
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    text: "Editing " + app.profileName
                        + (app.dirty || app.macroChanged ? " · Unsaved" : "")
                        + (app.mouseOutdated ? " · Not applied" : "")
                }
                Label {
                    objectName: "statusMessage"
                    visible: text.length > 0
                    Layout.fillWidth: true
                    color: Theme.midlight
                    textFormat: Text.PlainText
                    text: app.liveQueue.length > 0 && !app.mouseOutdated && !app.asking && !controller.busy
                        ? "Saving…" : controller.status
                    wrapMode: Text.Wrap
                }
                Label {
                    objectName: "deviceHint"
                    visible: text.length > 0
                    Layout.fillWidth: true
                    color: app.canWrite ? Theme.midlight : Theme.warning
                    text: app.deviceWriteHint
                    wrapMode: Text.Wrap
                }
                Label {
                    objectName: "readWarning"
                    visible: text.length > 0
                    Layout.fillWidth: true
                    color: Theme.warning
                    text: app.readWarning
                    wrapMode: Text.Wrap
                }
            }
            BusyIndicator {
                visible: running
                running: controller.liveWriting
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
            }
            WorkbenchButton {
                objectName: "retryApply"
                visible: app.mouseOutdated && app.canWrite
                text: "Apply now"
                highlighted: true
                enabled: !controller.busy
                ToolTip.visible: hovered
                ToolTip.delay: 450
                ToolTip.text: "Send the waiting settings to the mouse."
                onClicked: app.resumeLiveQueue()
            }
        }
    }
}
