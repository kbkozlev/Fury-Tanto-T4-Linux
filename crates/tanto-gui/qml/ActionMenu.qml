import QtQuick
import QtQuick.Controls
import Tanto.Workbench

// The menu for choosing what a mouse button does.
WorkbenchMenu {
    id: actionMenu
    required property var app
    objectName: "actionMenu"
    property int buttonIndex: 0
    readonly property int action: app.actionCode(buttonIndex)
    // The picker that opened the menu closes it itself.
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
    delegate: ActionMenuItem {}

    function selectCurrent() {
        for (let index = 0; index < count; ++index) {
            if (itemAt(index).current === true)
                currentIndex = index
        }
    }

    ActionSeparator {}
    ActionMenuItem {
        code: 17
        text: app.actionLabel(code)
    }
    ActionMenuItem {
        code: 0
        text: app.actionLabel(code)
    }

    Component.onCompleted: app.controls.menu.forEach((entry, index) => insertMenu(index, actionSubmenu.createObject(actionMenu, {
        title: entry.title,
        groups: entry.groups
    })))

    Component {
        id: actionSeparator
        ActionSeparator {}
    }

    Component {
        id: actionEntry
        ActionMenuItem {
            // Actions that cannot be sent yet are only listed while a profile uses them.
            listed: current || app.controls.actions.find(action => action.code === code).writable
        }
    }

    Component {
        id: actionSubmenu
        ActionSubmenu {}
    }

    // Marks the current action and the submenu that contains it.
    component ActionMenuItem: MenuItem {
        id: menuItem
        property int code: -1
        property bool listed: true
        readonly property bool current: subMenu ? subMenu.current === true : code === actionMenu.action
        visible: listed
        implicitHeight: listed ? 30 : 0
        height: implicitHeight
        leftPadding: 8
        rightPadding: subMenu ? 28 : 14
        Accessible.name: text + (current ? ", current" : "")
        onTriggered: {
            if (!subMenu)
                app.setAction(actionMenu.buttonIndex, code)
        }

        contentItem: Label {
            leftPadding: 20
            text: menuItem.text
            textFormat: Text.PlainText
            verticalAlignment: Text.AlignVCenter
            font.weight: menuItem.current ? Font.DemiBold : Font.Normal
            color: menuItem.highlighted ? Theme.highlightedText
                : menuItem.current ? Theme.highlight : Theme.windowText

            Label {
                visible: menuItem.current
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                text: "✓"
                color: parent.color
            }
        }
    }

    component ActionSeparator: MenuSeparator {
        contentItem: Rectangle {
            implicitHeight: 1
            color: Theme.mid
        }
    }

    component ActionSubmenu: WorkbenchMenu {
        id: submenu
        required property var groups
        readonly property bool current: groups.some(group => group.some(entry => entry.code === actionMenu.action))

        Component.onCompleted: {
            groups.forEach((group, index) => {
                if (index > 0)
                    addItem(actionSeparator.createObject(contentItem))
                for (const entry of group)
                    addItem(actionEntry.createObject(contentItem, {
                        code: entry.code,
                        text: entry.label ?? app.actionLabel(entry.code)
                    }))
            })
        }
    }
}
