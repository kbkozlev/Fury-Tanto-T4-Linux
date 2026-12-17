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
                // This line stays when it is empty, so that the footer keeps its height.
                Label {
                    objectName: "statusMessage"
                    Layout.fillWidth: true
                    color: Theme.midlight
                    textFormat: Text.PlainText
                    text: app.liveQueue.length > 0 && !app.mouseOutdated && !app.asking && !controller.busy
                        ? "Saving…" : controller.status
                    maximumLineCount: 1
                    elide: Text.ElideRight
                    ToolTip.visible: truncated && statusHover.hovered
                    ToolTip.delay: 450
                    ToolTip.text: text

                    HoverHandler {
                        id: statusHover
                    }
                }
            }
            Warning {
                objectName: "deviceHint"
                color: app.canWrite ? Theme.midlight : Theme.warning
                text: app.deviceWriteHint
            }
            Warning {
                objectName: "readWarning"
                text: app.readWarning
            }
            // The button and the indicator share one place and are never shown together.
            Item {
                Layout.preferredWidth: retryApply.implicitWidth
                Layout.preferredHeight: retryApply.implicitHeight

                BusyIndicator {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: 24
                    height: 24
                    visible: running
                    running: controller.liveWriting && !retryApply.visible
                }
                WorkbenchButton {
                    id: retryApply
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

    component Warning: Label {
        visible: text.length > 0
        Layout.maximumWidth: app.width / 2 - 30
        color: Theme.warning
        horizontalAlignment: Text.AlignRight
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        maximumLineCount: 2
        elide: Text.ElideRight
    }
}
