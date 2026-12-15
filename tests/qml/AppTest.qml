import QtQuick
import QtQuick.Controls
import QtTest
import Tanto.Workbench

// Base for the window tests. Each test starts with a new app window, a mouse
// connected by USB and the built-in Main profile.
TestCase {
    id: testCase
    when: windowShown
    visible: true

    readonly property int dpi: 0x04
    readonly property int power: 0x05
    readonly property int polling: 0x06
    readonly property int buttons: 0x08
    property var app: null
    property var editor: null

    Component {
        id: appComponent
        Main {}
    }

    function init() {
        failOnWarning(/TypeError|ReferenceError|Unable to assign/)
        app = createTemporaryObject(appComponent, null)
        verify(app)
        waitForRendering(app.contentItem)
        for (let index = 0; index < app.contentData.length; ++index) {
            if (app.contentData[index].objectName === "editor")
                editor = app.contentData[index]
        }
        verify(editor)
        tryCompare(app, "canWrite", true)
        compare(editor.writes.length, 0, "starting the app must not write to the mouse")
    }

    // Finds a control by its objectName, also in the header, footer and popups.
    function control(name) {
        const roots = [app.contentItem, app.header, app.footer, app.Overlay.overlay]
        for (const root of roots) {
            const found = findChild(root, name)
            if (found)
                return found
        }
        fail("No control named " + name)
    }

    function click(name) {
        clickItem(control(name))
    }

    // Popups and menus take a few frames to place their content.
    function clickItem(item) {
        verify(item)
        tryVerify(() => item.visible && item.enabled && item.width > 0)
        let last = null
        tryVerify(() => {
            waitForRendering(app.contentItem, 50)
            const position = item.mapToItem(null, 0, 0)
            const settled = last !== null && last.x === position.x && last.y === position.y
            last = position
            return settled
        })
        mouseClick(item)
    }

    function connectMouse(mouse) {
        editor.inventory = mouse ? [mouse] : []
        editor.refresh()
        wait(0)
    }

    // Waits until nothing is left to send, then returns and clears the writes.
    function sentWrites() {
        tryVerify(() => app.liveQueue.length === 0 && !editor.busy, 5000, "settings are still waiting")
        const writes = editor.writes
        editor.writes = []
        return writes
    }

    function sentReports() {
        return sentWrites().map(write => write.report)
    }

    // Long enough for a wrong write to show up: changes are sent after 500 ms.
    function verifyNothingSent() {
        wait(700)
        compare(editor.writes.length, 0)
    }
}
