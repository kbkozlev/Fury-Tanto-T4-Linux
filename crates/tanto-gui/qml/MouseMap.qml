import QtQuick
import QtQuick.Controls

Item {
    id: map
    required property var buttonNames
    required property var buttonOrder
    required property int selectedButton
    required property color accent
    signal picked(int buttonIndex)

    // Positions use the supplied SVG's view box, including its nonzero origin.
    readonly property rect viewBox: Qt.rect(150, 10, 220, 390)
    readonly property var locations: [
        {
            x: 213,
            y: 100
        },
        {
            x: 307,
            y: 100
        },
        {
            x: 260,
            y: 88
        },
        {
            // The sixth assignment is the DPI button on the right of the mouse.
            x: 329,
            y: 212
        },
        {
            x: 163,
            y: 159
        },
        {
            x: 169,
            y: 214
        }
    ]

    Image {
        id: diagram
        objectName: "mouseSvg"
        anchors.centerIn: parent
        width: Math.min(parent.width, parent.height * map.viewBox.width / map.viewBox.height)
        height: width * map.viewBox.height / map.viewBox.width
        source: "../assets/tanto-t4-top.svg"
        sourceSize.width: 640
        fillMode: Image.PreserveAspectFit

        Repeater {
            model: map.locations

            ToolButton {
                id: hotspot
                required property int index
                required property var modelData
                objectName: "mouseHotspot" + index
                x: diagram.width * (modelData.x - map.viewBox.x) / map.viewBox.width - width / 2
                y: diagram.height * (modelData.y - map.viewBox.y) / map.viewBox.height - height / 2
                width: 26
                height: width
                hoverEnabled: true
                Accessible.name: map.buttonNames[index]
                Accessible.description: "Edit this button assignment"
                ToolTip.visible: hovered
                ToolTip.text: Accessible.name
                ToolTip.delay: 400
                text: map.buttonOrder.indexOf(index) + 1
                readonly property bool selected: map.selectedButton === index
                onClicked: map.picked(index)

                contentItem: Label {
                    text: hotspot.text
                    color: hotspot.selected || hotspot.hovered ? palette.highlightedText : palette.windowText
                    font.pixelSize: 12
                    font.weight: Font.Bold
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    color: hotspot.selected || hotspot.hovered ? map.accent : hotspot.palette.base
                    radius: width / 2
                    border.width: hotspot.activeFocus ? 2 : 1
                    border.color: map.accent
                }
            }
        }
    }
}
