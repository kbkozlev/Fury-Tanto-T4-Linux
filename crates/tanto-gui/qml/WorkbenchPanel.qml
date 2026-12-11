import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Control {
    id: panel
    required property string title
    property bool collapsible: false
    property bool expanded: true
    default property alias panelContent: body.data

    Layout.fillWidth: true
    padding: 11

    background: Rectangle {
        color: panel.palette.window
        border.color: panel.palette.mid
        radius: 11
    }

    contentItem: ColumnLayout {
        spacing: 9

        Button {
            id: disclosure
            visible: panel.collapsible
            Layout.fillWidth: true
            Accessible.name: panel.title
            Accessible.description: panel.expanded ? "Collapse section" : "Expand section"
            flat: true
            leftPadding: 0
            rightPadding: 4
            topPadding: 4
            bottomPadding: 4
            onClicked: panel.expanded = !panel.expanded

            contentItem: RowLayout {
                SectionLabel {
                    text: panel.title
                    Layout.fillWidth: true
                }
                Label {
                    text: panel.expanded ? "−" : "+"
                    color: disclosure.palette.highlight
                    font.pixelSize: 17
                }
            }
        }

        SectionLabel {
            visible: !panel.collapsible
            text: panel.title
        }

        Rectangle {
            visible: panel.expanded
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: panel.palette.mid
        }

        ColumnLayout {
            id: body
            visible: panel.expanded
            Layout.fillWidth: true
            spacing: 7
        }
    }

    component SectionLabel: Label {
        font.pixelSize: 15
        font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading
    }
}
