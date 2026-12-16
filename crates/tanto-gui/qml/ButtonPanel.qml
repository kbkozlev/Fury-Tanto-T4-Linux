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
    clip: true
    contentWidth: availableWidth
    ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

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

                    SettingChoice {
                        visible: app.actionCode(buttonRow.controlIndex) === 17
                        Layout.leftMargin: 34
                        Layout.bottomMargin: 8
                        label: "Macro"
                        help: "Records the macro for this button in the profile only. The mouse cannot run it yet."
                        labelWidth: 45
                        choices: ["None"].concat(app.profile.macros.map(entry => entry.name))
                        selection: Math.max(0, choices.indexOf(app.profile.macro_bindings[buttonRow.controlIndex]))
                        onChosen: choice => app.edit(updated => {
                                updated.macro_bindings[buttonRow.controlIndex] = choice ? updated.macros[choice - 1].name : null
                            })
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
                ToolTip.text: "Create or edit sequences of key presses and clicks stored in your profile."
                onClicked: panel.macrosRequested()
            }
        }
    }
}
