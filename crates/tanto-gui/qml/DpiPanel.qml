import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

WorkbenchPanel {
    id: panel
    title: "DPI stages"
    collapsible: true
    required property var stages
    required property var activeStage
    required property int liveStage
    required property bool watchingDpi
    // The button under each stage switches the mouse to it. No mouse button does so.
    required property bool switchable
    required property bool canWrite
    property int sliderHeight: 180
    readonly property color editAccent: "#5baa84"
    readonly property color editSurface: "#253b30"
    readonly property string dpiHelp: "Higher DPI moves the pointer farther for the same mouse movement."
    signal valueEdited(int stageIndex, var dpi)
    signal stageToggled(int stageIndex, bool enabled)
    signal stageApplied(int stageNumber)
    signal sliderActivityChanged(bool active)

    // The device uses 50-DPI steps up to 10,000 and 100-DPI steps thereafter.
    function stepForDpi(dpi) {
        if (dpi === null)
            return 1
        return Math.round(dpi <= 10000 ? dpi / 50 : dpi / 100 + 100)
    }

    function dpiForStep(step) {
        return step <= 200 ? step * 50 : (step - 100) * 100
    }

    RowLayout {
        Layout.fillWidth: true

        Label {
            Layout.fillWidth: true
            text: "50 – 12,000 DPI"
            color: palette.midlight
            font.pixelSize: 12
        }
        Label {
            visible: panel.watchingDpi
            text: panel.liveStage > 0 ? "Mouse stage " + panel.liveStage
                : panel.switchable ? "Use Apply to switch the stage" : "Press the DPI button to detect stage"
            color: panel.liveStage > 0 ? palette.highlight : palette.midlight
            font.pixelSize: 12
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 5

        Repeater {
            model: panel.stages.length

            ColumnLayout {
                id: column
                required property int index
                readonly property var stage: panel.stages[index]
                readonly property int stageNumber: index + 1
                readonly property bool profileActive: panel.activeStage === stageNumber
                readonly property bool live: panel.liveStage === stageNumber
                Layout.fillWidth: true
                Layout.minimumWidth: 40
                spacing: 7
                CheckBox {
                    id: stageToggle
                    objectName: "dpiEnabled" + column.stageNumber
                    Layout.alignment: Qt.AlignHCenter
                    implicitHeight: 24
                    padding: 3
                    spacing: 5
                    text: column.stageNumber
                    checked: column.stage.enabled
                    palette.windowText: column.live ? panel.palette.highlight : panel.palette.midlight
                    font.bold: column.live
                    hoverEnabled: true
                    Accessible.name: "Enable DPI stage " + column.stageNumber
                    Accessible.description: (column.profileActive ? "Startup stage in the local profile. " : "")
                        + "Include this stage when cycling DPI. Its value is kept when disabled."
                    ToolTip.visible: hovered && !pressed
                    ToolTip.delay: 450
                    ToolTip.text: Accessible.description
                    onToggled: panel.stageToggled(column.index, checked)

                    indicator: Rectangle {
                        x: stageToggle.leftPadding
                        y: (stageToggle.height - height) / 2
                        implicitWidth: 17
                        implicitHeight: 17
                        radius: 3
                        color: stageToggle.checked ? panel.palette.alternateBase : panel.palette.base
                        border.color: stageToggle.activeFocus || stageToggle.hovered
                            ? panel.editAccent : panel.palette.midlight
                        border.width: stageToggle.activeFocus ? 2 : 1

                        Label {
                            anchors.centerIn: parent
                            visible: stageToggle.checked
                            text: "✓"
                            color: panel.palette.highlight
                            font.pixelSize: 13
                            Accessible.ignored: true
                        }
                    }
                }

                Slider {
                    id: slider
                    objectName: "dpiSlider" + column.stageNumber
                    orientation: Qt.Vertical
                    implicitWidth: 32
                    padding: 0
                    Layout.preferredHeight: panel.sliderHeight
                    Layout.alignment: Qt.AlignHCenter
                    Accessible.name: "Stage " + column.stageNumber + " DPI"
                    Accessible.description: panel.dpiHelp
                    from: 1
                    to: 220
                    stepSize: 1
                    snapMode: Slider.SnapAlways
                    value: panel.stepForDpi(column.stage.dpi)
                    onMoved: panel.valueEdited(column.index, panel.dpiForStep(value))
                    onPressedChanged: panel.sliderActivityChanged(pressed)
                    enabled: column.stage.enabled
                    opacity: enabled ? 1 : 0.48
                    hoverEnabled: true
                    ToolTip.visible: hovered && !pressed
                    ToolTip.delay: 450
                    ToolTip.text: panel.dpiHelp

                    background: Rectangle {
                        x: (slider.width - width) / 2
                        y: slider.handle.height / 2
                        width: 7
                        height: slider.availableHeight - slider.handle.height
                        radius: width / 2
                        color: slider.palette.mid

                        Rectangle {
                            anchors.bottom: parent.bottom
                            width: parent.width
                            height: parent.height * slider.position
                            radius: width / 2
                            color: slider.palette.highlight
                        }
                    }

                    handle: Rectangle {
                        x: (slider.width - width) / 2
                        y: (1 - slider.position) * (slider.availableHeight - height)
                        implicitWidth: 15
                        implicitHeight: 15
                        radius: width / 2
                        color: slider.pressed ? panel.editAccent : column.live ? slider.palette.highlight : slider.palette.windowText
                        border.color: slider.activeFocus ? panel.editAccent : slider.palette.base
                        border.width: slider.activeFocus ? 2 : 1
                    }
                }

                TextField {
                    id: dpiField
                    objectName: "dpiValue" + column.stageNumber
                    Layout.fillWidth: true
                    implicitWidth: 40
                    implicitHeight: 33
                    leftPadding: 1
                    rightPadding: 1
                    horizontalAlignment: TextInput.AlignHCenter
                    verticalAlignment: TextInput.AlignVCenter
                    font.family: "monospace"
                    font.pixelSize: 12
                    text: column.stage.dpi ?? ""
                    enabled: column.stage.enabled
                    placeholderText: "—"
                    Accessible.name: "DPI value for stage " + column.stageNumber
                    Accessible.description: column.live ? "Current stage reported by the mouse. " + panel.dpiHelp : panel.dpiHelp
                    inputMethodHints: Qt.ImhDigitsOnly
                    background: Rectangle {
                        radius: 4
                        color: dpiField.activeFocus ? panel.editSurface : dpiField.palette.button
                        border.color: column.live ? panel.palette.highlight
                            : dpiField.activeFocus ? panel.editAccent : dpiField.palette.mid
                        border.width: dpiField.activeFocus && !column.live ? 2 : 1

                        Rectangle {
                            visible: column.live && dpiField.activeFocus
                            anchors.fill: parent
                            anchors.margins: 2
                            radius: 2
                            color: "transparent"
                            border.color: panel.editAccent
                        }
                    }
                    validator: RegularExpressionValidator {
                        regularExpression: /[0-9]{0,5}/
                    }
                    onEditingFinished: panel.valueEdited(column.index, text.length ? Number(text) : null)
                }

                Item {
                    Layout.fillWidth: true
                    implicitWidth: 40
                    implicitHeight: 28
                    ToolTip.visible: applyHover.hovered
                    ToolTip.delay: 450
                    ToolTip.text: panel.switchable ? "Switch the mouse to this stage."
                        : "For when no mouse button changes the DPI."

                    HoverHandler {
                        id: applyHover
                    }
                    WorkbenchButton {
                        objectName: "applyStage" + column.stageNumber
                        anchors.fill: parent
                        leftPadding: 1
                        rightPadding: 1
                        font.pixelSize: 12
                        text: "Apply"
                        enabled: panel.switchable && panel.canWrite && column.stage.enabled && !column.live
                        opacity: enabled ? 1 : 0.48
                        Accessible.name: "Switch the mouse to DPI stage " + column.stageNumber
                        onClicked: panel.stageApplied(column.stageNumber)
                    }
                }
            }
        }
    }
}
