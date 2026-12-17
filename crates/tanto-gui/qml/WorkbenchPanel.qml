import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Control {
    id: panel
    required property string title
    property bool collapsible: false
    property bool expanded: true
    property bool separator: true
    // A short remark next to the title.
    property string note: ""
    default property alias panelContent: body.data

    Layout.fillWidth: true
    padding: 20
    topPadding: collapsible && !expanded ? 11 : 15
    bottomPadding: topPadding

    background: Item {
        Rectangle {
            visible: panel.separator
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.leftMargin: panel.leftPadding
            anchors.rightMargin: panel.rightPadding
            height: 1
            color: panel.palette.mid
        }
    }

    contentItem: ColumnLayout {
        spacing: 10

        Button {
            id: disclosure
            visible: panel.collapsible
            Layout.fillWidth: true
            Accessible.name: panel.title
            Accessible.description: panel.expanded ? "Collapse section" : "Expand section"
            flat: true
            leftPadding: 0
            rightPadding: 3
            topPadding: 4
            bottomPadding: 4
            hoverEnabled: true
            onClicked: panel.expanded = !panel.expanded

            background: Rectangle {
                radius: 4
                color: disclosure.hovered ? panel.palette.button : "transparent"
                border.color: disclosure.activeFocus ? panel.palette.highlight : "transparent"
            }
            contentItem: RowLayout {
                SectionLabel {
                    text: panel.title
                    Layout.fillWidth: true
                }
                Label {
                    text: panel.expanded ? "▴" : "▾"
                    color: panel.palette.midlight
                }
            }
        }

        RowLayout {
            visible: !panel.collapsible
            Layout.fillWidth: true

            SectionLabel {
                text: panel.title
                Layout.fillWidth: true
            }
            Label {
                text: panel.note
                color: panel.palette.midlight
                font.pixelSize: 12
            }
        }

        ColumnLayout {
            id: body
            visible: panel.expanded
            Layout.fillWidth: true
            spacing: 8
        }
    }

    component SectionLabel: Label {
        font.pixelSize: 18
        font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading
    }
}
