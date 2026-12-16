import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

Dialog {
    id: shortcutDialog
    required property var app
    objectName: "shortcutDialog"
    property int controlIndex: 0
    property int modifiers: 0
    readonly property var keys: [
        {
            code: 0,
            label: "No key"
        }
    ].concat(app.controls.keys)
    readonly property int key: keys[keyPicker.currentIndex]?.code ?? 0
    anchors.centerIn: parent
    width: Math.min(app.width - 80, 430)
    title: "Custom shortcut: " + app.controls.buttons[controlIndex]
    modal: true

    function edit(index) {
        const current = app.profile.shortcuts[index]
        controlIndex = index
        modifiers = current?.modifiers ?? 0
        keyPicker.currentIndex = Math.max(0, keys.findIndex(key => key.code === (current?.key ?? 0)))
        open()
    }

    onOpened: keyPicker.forceActiveFocus()
    onAccepted: app.setShortcut(controlIndex, modifiers, key)

    contentItem: ColumnLayout {
        spacing: 12

        RowLayout {
            spacing: 12
            Repeater {
                model: ["Ctrl", "Shift", "Alt", "Meta"]
                CheckBox {
                    id: modifierBox
                    required property int index
                    required property string modelData
                    objectName: "shortcutModifier" + index
                    text: modelData
                    indicator: Rectangle {
                        x: modifierBox.leftPadding
                        y: (modifierBox.height - height) / 2
                        width: 16
                        height: 16
                        radius: 3
                        color: modifierBox.checked ? Theme.highlight : Theme.base
                        border.color: modifierBox.checked || modifierBox.hovered || modifierBox.activeFocus
                            ? Theme.highlight : Theme.buttonOutline

                        Label {
                            anchors.centerIn: parent
                            visible: modifierBox.checked
                            text: "✓"
                            color: Theme.highlightedText
                            font.pixelSize: 12
                            font.weight: Font.Bold
                        }
                    }
                    checked: (shortcutDialog.modifiers & (1 << index)) !== 0
                    onClicked: {
                        shortcutDialog.modifiers ^= 1 << index
                        checked = Qt.binding(() => (shortcutDialog.modifiers & (1 << index)) !== 0)
                    }
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            Label {
                text: "Key"
            }
            WorkbenchCombo {
                id: keyPicker
                objectName: "shortcutKey"
                Layout.fillWidth: true
                Accessible.name: "Shortcut key"
                model: shortcutDialog.keys
                textRole: "label"
                popup.height: Math.min(popup.contentItem.implicitHeight + 2, 320)
            }
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: palette.midlight
            text: "Key names follow the US layout. With another keyboard layout, the key in the same position is sent. Meta is the Windows key."
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            Button {
                text: "Cancel"
                onClicked: shortcutDialog.reject()
            }
            Button {
                objectName: "shortcutAccept"
                text: "Use shortcut"
                enabled: shortcutDialog.modifiers !== 0 || shortcutDialog.key !== 0
                onClicked: shortcutDialog.accept()
            }
        }
    }
}
