import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

ScrollView {
    id: panel
    required property var app
    required property var controller
    signal shortcutRequested(int controlIndex)
    signal macrosRequested
    // Finer steps at the low end, where a temporary DPI is used most.
    readonly property var temporaryDpiSteps: {
        const values = []
        for (let dpi = 50; dpi <= 10000; dpi += dpi < 1000 ? 50 : dpi < 3000 ? 100 : 500)
            values.push(dpi)
        return values
    }
    clip: true
    contentWidth: availableWidth
    ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
    // The style hides the bar until something scrolls, so nothing would show that
    // there is more below.
    ScrollBar.vertical.policy: contentHeight > height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded

    // Scrolls to the button's row and opens its menu.
    function edit(controlIndex) {
        const row = buttonRows.itemAt(app.buttonOrder.indexOf(controlIndex))
        if (!row)
            return
        const viewport = contentItem
        const rowTop = row.mapToItem(viewport.contentItem, 0, 0).y
        if (rowTop < viewport.contentY || rowTop + row.height > viewport.contentY + viewport.height)
            viewport.contentY = Math.max(0, Math.min(rowTop, viewport.contentHeight - viewport.height))
        row.picker.forceActiveFocus()
        row.picker.openMenu()
    }

    ActionMenu {
        id: actionMenu
        app: panel.app
    }

    ColumnLayout {
        width: panel.availableWidth

        WorkbenchPanel {
            title: "Button assignments"
            separator: false

            Repeater {
                id: buttonRows
                model: app.buttonOrder

                ColumnLayout {
                    id: buttonRow
                    required property int index
                    required property int modelData
                    readonly property int controlIndex: modelData
                    readonly property string name: app.controls.buttons[controlIndex]
                    readonly property bool selected: app.selectedButton === controlIndex
                    property alias picker: actionPicker
                    Layout.fillWidth: true
                    spacing: 0

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: 7
                        Layout.bottomMargin: 7
                        spacing: 9

                        ToolButton {
                            id: marker
                            Layout.preferredWidth: 25
                            Layout.preferredHeight: 25
                            text: buttonRow.index + 1
                            Accessible.name: "Edit " + buttonRow.name
                            onClicked: app.pickButton(buttonRow.controlIndex)

                            contentItem: Label {
                                text: marker.text
                                color: buttonRow.selected ? Theme.highlightedText : Theme.midlight
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                                font.pixelSize: 12
                                font.weight: Font.Bold
                            }
                            background: Rectangle {
                                color: buttonRow.selected ? Theme.highlight : Theme.base
                                radius: width / 2
                                border.color: marker.hovered || marker.activeFocus || buttonRow.selected
                                    ? Theme.highlight : Theme.buttonOutline
                                border.width: marker.activeFocus ? 2 : 1
                            }
                        }

                        Label {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Layout.preferredWidth: 132
                            text: buttonRow.name
                            elide: Text.ElideRight
                            color: buttonRow.selected ? Theme.highlight : Theme.windowText
                        }
                        ActionPicker {
                            id: actionPicker
                            objectName: "buttonAssignment" + buttonRow.controlIndex
                            app: panel.app
                            menu: actionMenu
                            controlIndex: buttonRow.controlIndex
                            Layout.fillWidth: true
                            Layout.minimumWidth: 86
                            Layout.preferredWidth: 127
                            Accessible.name: buttonRow.name + " action: " + text
                            Accessible.description: "Choose what this mouse button does."
                        }
                    }

                    RowLayout {
                        visible: app.actionCode(buttonRow.controlIndex) === 16
                        Layout.fillWidth: true
                        Layout.leftMargin: 34
                        Layout.bottomMargin: 8
                        spacing: 7

                        Label {
                            text: "Keys"
                            Layout.preferredWidth: 45
                        }
                        WorkbenchButton {
                            objectName: "shortcutKeys" + buttonRow.controlIndex
                            Layout.fillWidth: true
                            text: app.shortcutLabel(app.profile.shortcuts[buttonRow.controlIndex])
                            Accessible.name: buttonRow.name + " shortcut: " + text
                            ToolTip.visible: hovered
                            ToolTip.delay: 450
                            ToolTip.text: "Change the shortcut"
                            onClicked: panel.shortcutRequested(buttonRow.controlIndex)
                        }
                    }

                    MacroSetting {
                        app: panel.app
                        controlIndex: buttonRow.controlIndex
                        visible: app.actionCode(buttonRow.controlIndex) === 17
                        Layout.fillWidth: true
                        Layout.leftMargin: 34
                        Layout.bottomMargin: 8
                    }

                    ActionSetting {
                        app: panel.app
                        name: "temporaryDpi" + buttonRow.controlIndex
                        visible: app.actionCode(buttonRow.controlIndex) === 22
                        label: "DPI"
                        help: "The DPI while you hold this button, from 50 to 10,000. Letting go returns to the DPI stage in use."
                        steps: panel.temporaryDpiSteps
                        number: app.temporaryDpi(buttonRow.controlIndex)
                        onEdited: value => app.setTemporaryDpi(buttonRow.controlIndex, value)
                        Layout.fillWidth: true
                        Layout.leftMargin: 34
                        Layout.bottomMargin: 8
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.mid
                    }
                }
            }

            WorkbenchButton {
                objectName: "openMacroManager"
                text: "Macro manager…"
                Layout.topMargin: 8
                enabled: !controller.busy
                ToolTip.visible: hovered
                ToolTip.delay: 450
                ToolTip.text: "Create or edit sequences of key presses and clicks."
                onClicked: panel.macrosRequested()
            }
        }
    }
}
