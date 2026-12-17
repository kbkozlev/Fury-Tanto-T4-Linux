import QtQuick

// Nothing moves when a text appears or something is clicked. Only whole rows of settings,
// such as those of a macro or the Apply buttons, push the ones below them down.
AppTest {
    name: "Steady"
    readonly property var names: ["undoButton", "redoButton", "profilePicker", "saveProfileButton", "devicePicker",
        "openMacroManager", "buttonAssignment0", "buttonAssignment3", "dpiSlider1", "dpiValue7",
        "polling125", "polling250", "polling500", "polling1000", "pointerPanel"]

    function places() {
        wait(100)
        const found = {
            footer: [app.footer.y, app.footer.height]
        }
        for (const name of names) {
            const item = control(name)
            const position = item.mapToItem(null, 0, 0)
            found[name] = [position.x, position.y, item.width, item.height]
        }
        return found
    }

    function verifySteady(change) {
        const before = places()
        change()
        const after = places()
        for (const name in before)
            compare(after[name], before[name], name + " moved")
    }

    function test_window_data() {
        return [
            { tag: "normal", width: 1240, height: 790 },
            { tag: "smallest", width: 990, height: 640 }
        ]
    }

    function test_window(size) {
        app.width = size.width
        app.height = size.height
        verifySteady(() => editor.batteryPercent = 100)
        verifySteady(() => editor.batteryCharging = true)
        verifySteady(() => editor.status = "Saved to the mouse.")
        verifySteady(() => editor.status = "A long message about something that did not work. ".repeat(8))
        verifySteady(() => editor.liveWriting = true)
        editor.liveWriting = false
        verifySteady(() => app.edit(profile => profile.polling_hz = 500, polling))
        sentWrites()
        verifySteady(() => app.setAction(4, 2))
        sentWrites()
        verifySteady(() => editor.watchingDpi = true)
        verifySteady(() => editor.liveDpiStage = 3)
        verifySteady(() => connectMouse(null))
        app.edit(profile => profile.advanced.sleep_seconds = 60, power)
        verifySteady(() => connectMouse(editor.bluetooth))
        compare(control("retryApply").visible, true)
        compare(control("readWarning").visible, true)
        compare(control("readWarning").truncated, false)
    }

    function test_top_bar_fits_the_smallest_window() {
        app.width = app.minimumWidth
        editor.batteryPercent = 100
        editor.batteryCharging = true
        wait(100)
        const battery = control("batteryLevel")
        verify(battery.width <= battery.parent.width)
        const end = control("aboutButton").mapToItem(null, control("aboutButton").width, 0).x
        verify(end <= app.width)
        verify(control("undoButton").mapToItem(null, 0, 0).x > 24 + control("windowTitle").contentWidth)
    }

    function test_macro_message_keeps_the_window_in_place() {
        click("openMacroManager")
        tryCompare(control("macroManager"), "opened", true)
        wait(100)
        const button = control("keepMacro")
        const list = control("macroSteps")
        const before = [button.mapToItem(null, 0, 0).y, list.height]
        click("addStep")
        click("stepRemove1")
        verify(control("macroProblem").text.length > 0)
        wait(100)
        compare([button.mapToItem(null, 0, 0).y, list.height], before)
    }
}
