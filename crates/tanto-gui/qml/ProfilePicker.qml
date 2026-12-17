import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

WorkbenchButton {
    id: profilePicker
    required property var app
    required property var controller
    signal removalRequested(var entry)
    signal renameRequested(var entry)
    objectName: "profilePicker"
    Layout.preferredWidth: 152
    text: app.profileName
    Accessible.name: "Select local profile: " + text
    enabled: !controller.busy
    onClicked: profilesPopup.open()

    contentItem: RowLayout {
        Label {
            Layout.fillWidth: true
            color: profilePicker.enabled ? Theme.buttonText : Theme.disabledText
            text: profilePicker.text
            textFormat: Text.PlainText
            elide: Text.ElideRight
        }
        Label {
            text: "▾"
            color: Theme.midlight
        }
    }

    Popup {
        id: profilesPopup
        x: profilePicker.width - width
        y: profilePicker.height + 8
        width: 312
        padding: 12
        modal: true
        dim: false
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        onOpened: {
            profilesList.currentIndex = Math.max(0, app.savedProfiles.findIndex(entry => entry.url === app.profileUrl))
            profilesList.forceActiveFocus()
        }

        background: Rectangle {
            color: Theme.window
            border.color: Theme.buttonOutline
            radius: 7
        }

        contentItem: ColumnLayout {
            spacing: 8

            Label {
                text: "Local profiles"
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }

            ListView {
                id: profilesList
                objectName: "profilesList"
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(count, 7) * 34
                clip: true
                model: app.savedProfiles
                keyNavigationEnabled: true
                ScrollBar.vertical: ScrollBar {}
                Keys.onReturnPressed: currentItem?.choose()
                Keys.onSpacePressed: currentItem?.choose()

                delegate: RowLayout {
                    id: profileRow
                    required property var modelData
                    width: ListView.view.width
                    height: 34
                    spacing: 2
                    readonly property bool editing: app.profileUrl === modelData.url

                    function choose() {
                        profilesPopup.close()
                        // Choosing the current profile again reapplies it.
                        const url = modelData.url
                        app.requestDiscard(url ? "select" : "reset", url)
                    }

                    ItemDelegate {
                        id: profileEntry
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.minimumWidth: 0
                        text: profileRow.modelData.name
                        highlighted: profileRow.editing
                        ToolTip.visible: hovered
                        ToolTip.text: profileRow.modelData.location
                        ToolTip.delay: 450
                        onClicked: profileRow.choose()

                        contentItem: Label {
                            text: profileEntry.text
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 4
                            color: profileEntry.highlighted ? Theme.selectionSurface
                                : profileEntry.hovered ? Theme.button : "transparent"
                            border.color: profileEntry.activeFocus
                                || (profileRow.ListView.isCurrentItem && profilesList.activeFocus)
                                ? Theme.highlight : "transparent"
                        }
                    }

                    ToolButton {
                        objectName: "renameProfileButton"
                        visible: profileRow.modelData.url !== ""
                        Layout.preferredWidth: 34
                        Layout.fillHeight: true
                        icon.source: "../assets/rename.svg"
                        icon.width: 16
                        icon.height: 16
                        display: AbstractButton.IconOnly
                        Accessible.name: "Rename " + profileRow.modelData.name
                        ToolTip.visible: hovered
                        ToolTip.text: "Rename profile"
                        ToolTip.delay: 450
                        onClicked: {
                            const entry = profileRow.modelData
                            profilesPopup.close()
                            profilePicker.renameRequested(entry)
                        }
                    }
                    ToolButton {
                        objectName: "removeProfileButton"
                        visible: profileRow.modelData.url !== ""
                        Layout.preferredWidth: 34
                        Layout.fillHeight: true
                        icon.source: "../assets/trash.svg"
                        icon.width: 16
                        icon.height: 16
                        display: AbstractButton.IconOnly
                        Accessible.name: "Remove " + profileRow.modelData.name
                        ToolTip.visible: hovered
                        ToolTip.text: "Remove profile"
                        ToolTip.delay: 450
                        onClicked: {
                            const entry = profileRow.modelData
                            profilesPopup.close()
                            profilePicker.removalRequested(entry)
                        }
                    }
                }
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: Theme.mid
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                WorkbenchButton {
                    objectName: "openProfileButton"
                    Layout.fillWidth: true
                    text: "Open / import…"
                    ToolTip.visible: hovered
                    ToolTip.delay: 450
                    ToolTip.text: "Open a profile from a file (Ctrl+O)."
                    onClicked: {
                        profilesPopup.close()
                        app.requestDiscard("open")
                    }
                }
                WorkbenchButton {
                    objectName: "addFolderButton"
                    Layout.fillWidth: true
                    text: "Add folder…"
                    ToolTip.visible: hovered
                    ToolTip.delay: 450
                    ToolTip.text: "Add all profiles in a folder."
                    onClicked: {
                        profilesPopup.close()
                        controller.chooseFile("folder", "")
                    }
                }
            }
            WorkbenchButton {
                objectName: "exportProfileButton"
                Layout.fillWidth: true
                text: "Export for Windows…"
                ToolTip.visible: hovered
                ToolTip.delay: 450
                ToolTip.text: "Save as a .pro file for the Windows app."
                onClicked: {
                    profilesPopup.close()
                    controller.chooseFile("export-profile", app.exportName())
                }
            }
        }
    }
}
