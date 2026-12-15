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
                        + (app.mouseOutdated ? " · Not applied to mouse" : "")
                }
                Label {
                    visible: text.length > 0
                    Layout.fillWidth: true
                    color: Theme.midlight
                    textFormat: Text.PlainText
                    text: app.liveQueue.length > 0 && !app.mouseOutdated && !controller.busy
                        ? "Waiting to apply changes…" : controller.status
                    wrapMode: Text.Wrap
                }
                Label {
                    visible: text.length > 0
                    Layout.fillWidth: true
                    color: Theme.midlight
                    text: app.deviceWriteHint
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
                ToolTip.text: "Send the settings that have not reached the mouse yet."
                onClicked: app.resumeLiveQueue()
            }
        }
    }
}
