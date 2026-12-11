import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

WorkbenchPanel {
    id: panel
    title: "DPI stages"
    collapsible: true
    required property var stages
    required property var activeStage
    readonly property string dpiHelp: "Higher DPI moves the pointer farther for the same mouse movement."
    signal valueEdited(int stageIndex, var dpi)

    // The device uses 50-DPI steps up to 10,000 and 100-DPI steps thereafter.
    function stepForDpi(dpi) {
        if (dpi === null)
            return 1
        return Math.round(dpi <= 10000 ? dpi / 50 : dpi / 100 + 100)
    }

    function dpiForStep(step) {
        return step <= 200 ? step * 50 : (step - 100) * 100
    }

    Label {
        text: "50 – 12,000 DPI"
        color: palette.midlight
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 4

        Repeater {
            model: panel.stages.length

            ColumnLayout {
                id: column
                required property int index
                readonly property var stage: panel.stages[index]
                readonly property int stageNumber: index + 1
                readonly property bool active: panel.activeStage === stageNumber
                Layout.fillWidth: true
                Layout.minimumWidth: 42
                spacing: 4
                ToolTip.visible: dpiHover.hovered && !slider.pressed
                ToolTip.delay: 450
                ToolTip.text: panel.dpiHelp

                HoverHandler {
                    id: dpiHover
                }

                Label {
                    text: column.stageNumber
                    color: column.active ? palette.highlight : palette.midlight
                    font.weight: column.active ? Font.Bold : Font.Normal
                    Layout.alignment: Qt.AlignHCenter
                }

                Slider {
                    id: slider
                    objectName: "dpiSlider" + column.stageNumber
                    orientation: Qt.Vertical
                    Layout.preferredHeight: 132
                    Layout.alignment: Qt.AlignHCenter
                    Accessible.name: "Stage " + column.stageNumber + " DPI"
                    Accessible.description: panel.dpiHelp
                    from: 1
                    to: 220
                    stepSize: 1
                    snapMode: Slider.SnapAlways
                    value: panel.stepForDpi(column.stage.dpi)
                    onMoved: panel.valueEdited(column.index, panel.dpiForStep(value))
                    opacity: column.stage.enabled ? 1 : 0.48
                }

                TextField {
                    objectName: "dpiValue" + column.stageNumber
                    Layout.fillWidth: true
                    implicitWidth: 42
                    leftPadding: 1
                    rightPadding: 1
                    horizontalAlignment: TextInput.AlignHCenter
                    font.pixelSize: 12
                    text: column.stage.dpi ?? ""
                    placeholderText: "—"
                    Accessible.name: "DPI value for stage " + column.stageNumber
                    Accessible.description: panel.dpiHelp
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: RegularExpressionValidator {
                        regularExpression: /[0-9]{0,5}/
                    }
                    onTextEdited: {
                        if (text.length)
                            panel.valueEdited(column.index, Number(text))
                    }
                    onEditingFinished: {
                        if (!text.length)
                            panel.valueEdited(column.index, null)
                    }
                }
            }
        }
    }
}
