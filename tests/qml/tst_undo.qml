import QtQuick

AppTest {
    name: "Undo"

    function setSleep(seconds) {
        app.edit(profile => profile.advanced.sleep_seconds = seconds, power)
    }

    function sleep() {
        return app.profile.advanced.sleep_seconds
    }

    function verifySteps(undo, redo) {
        compare(control("undoButton").enabled, undo)
        compare(control("redoButton").enabled, redo)
    }

    function drag(slider, distance, back) {
        const middle = slider.width / 2
        const start = slider.handle.y + slider.handle.height / 2
        mousePress(slider, middle, start)
        for (let offset = 5; offset <= distance; offset += 5)
            mouseMove(slider, middle, start - offset)
        if (back)
            mouseMove(slider, middle, start)
        mouseRelease(slider, middle, back ? start : start - distance)
    }

    function test_buttons_send_the_earlier_and_the_later_settings() {
        verifySteps(false, false)
        const before = app.serialise()
        setSleep(60)
        compare(sentReports(), [power])
        verifySteps(true, false)
        click("undoButton")
        compare(app.serialise(), before)
        let writes = sentWrites()
        compare(writes.map(write => write.report), [power])
        compare(writes[0].profile.advanced.sleep_seconds, 30)
        verifySteps(false, true)
        click("redoButton")
        writes = sentWrites()
        compare(writes.map(write => write.report), [power])
        compare(writes[0].profile.advanced.sleep_seconds, 60)
        verifySteps(true, false)
    }

    function test_keys() {
        setSleep(60)
        setSleep(90)
        keyClick(Qt.Key_Z, Qt.ControlModifier)
        compare(sleep(), 60)
        keyClick(Qt.Key_Z, Qt.ControlModifier)
        compare(sleep(), 30)
        keyClick(Qt.Key_Z, Qt.ControlModifier)
        compare(sleep(), 30)
        keyClick(Qt.Key_Z, Qt.ControlModifier | Qt.ShiftModifier)
        compare(sleep(), 60)
    }

    function test_each_setting_sends_its_own_block_data() {
        return [
            { tag: "stage", report: dpi, change: () => app.editDpi(2, 2000, true) },
            { tag: "sensor", report: dpi, change: () => app.edit(profile => profile.advanced.angle_snapping = true, dpi) },
            { tag: "debounce", report: power, change: () => app.edit(profile => profile.advanced.debounce_ms = 20, power) },
            { tag: "polling", report: polling, change: () => app.edit(profile => profile.polling_hz = 500, polling) },
            { tag: "button", report: buttons, change: () => app.setAction(4, 2) },
            { tag: "shortcut", report: buttons, change: () => app.setShortcut(5, 1, 6) }
        ]
    }

    function test_each_setting_sends_its_own_block(data) {
        const before = app.serialise()
        data.change()
        compare(sentReports(), [data.report])
        app.undo()
        compare(app.serialise(), before)
        compare(sentReports(), [data.report])
    }

    function test_controls_show_the_earlier_value() {
        app.editDpi(2, 2000, true)
        compare(control("dpiValue3").text, "2000")
        click("dpiEnabled3")
        compare(control("dpiEnabled3").checked, false)
        click("undoButton")
        compare(control("dpiEnabled3").checked, true)
        click("undoButton")
        compare(control("dpiValue3").text, "2400")
        compare(control("dpiSlider3").value, 2400 / 50)
    }

    function test_drag_is_one_step() {
        const before = app.serialise()
        drag(control("dpiSlider2"), 40, false)
        verify(app.profile.stages[1].dpi > 1600)
        app.undo()
        compare(app.serialise(), before)
        verifySteps(false, true)
    }

    function test_drag_back_to_the_start_is_no_step() {
        const before = app.serialise()
        drag(control("dpiSlider2"), 40, true)
        compare(app.serialise(), before)
        verifySteps(false, false)
        setSleep(60)
        setSleep(90)
        app.undo()
        compare(sleep(), 60, "later changes are single steps again")
    }

    function test_new_change_ends_redo() {
        setSleep(60)
        app.undo()
        setSleep(90)
        verifySteps(true, false)
    }

    function test_unsaved_mark_follows_the_saved_profile() {
        setSleep(60)
        compare(app.dirty, true)
        app.undo()
        compare(app.dirty, false)
        app.redo()
        compare(app.dirty, true)
        editor.filePicked("save", "file:///profiles/work.json")
        compare(app.dirty, false)
        app.undo()
        compare(app.dirty, true)
        compare(app.profileName, "Work")
        app.redo()
        compare(app.dirty, false)
    }

    function test_other_profile_starts_over() {
        setSleep(60)
        setSleep(90)
        app.undo()
        verifySteps(true, true)
        app.openMain()
        sentWrites()
        verifySteps(false, false)
        app.undo()
        verifyNothingSent()
    }

    function test_reading_other_settings_starts_over() {
        setSleep(60)
        sentWrites()
        app.savedState = app.serialise()
        app.dirty = false
        const other = JSON.parse(JSON.stringify(app.mainPreset))
        other.polling_hz = 250
        editor.onMouse = {
            source: "mouse",
            profile: other
        }
        connectMouse(editor.readableUsb)
        tryCompare(app, "profileName", "Mouse settings")
        verifySteps(false, false)
    }

    function test_text_field_keeps_its_own_undo() {
        setSleep(60)
        sentWrites()
        const field = control("dpiValue3")
        mouseClick(field)
        field.selectAll()
        keyClick("9")
        compare(field.text, "9")
        keyClick(Qt.Key_Z, Qt.ControlModifier)
        compare(field.text, "2400")
        compare(sleep(), 60)
    }

    function test_macro_changes() {
        const step = pressed => ({
                code: 4,
                pressed: pressed,
                delay_ms: 10
            })
        const keep = delay => {
            const changed = JSON.parse(app.serialise())
            changed.macros = [
                {
                    name: "Greeting",
                    events: [step(true), Object.assign(step(false), {
                            delay_ms: delay
                        })]
                }
            ]
            app.loadLocal(JSON.stringify(changed), app.profileName, true)
            app.selectMacro(0)
            app.macroEdited("Greeting")
        }
        keep(10)
        app.edit(profile => app.writeAction(profile, 4, 17))
        app.setMacro(4, "Greeting")
        compare(sentReports(), [buttons])
        keep(50)
        compare(sentReports(), [buttons])
        app.undo()
        compare(sentWrites()[0].profile.macros[0].events[1].delay_ms, 10)
        // Without a chosen macro there is nothing to send yet.
        app.undo()
        compare(app.profile.macro_bindings[4], null)
        verifyNothingSent()
        app.undo()
        compare(sentReports(), [buttons])
        app.undo()
        compare(app.profile.macros.length, 0)
        compare(app.macroIndex, -1)
        verifyNothingSent()
        compare(app.dirty, false)
    }

    function test_windows_in_front_block_the_keys() {
        setSleep(60)
        sentWrites()
        click("openMacroManager")
        tryCompare(control("macroManager"), "opened", true)
        keyClick(Qt.Key_Z, Qt.ControlModifier)
        keyClick(Qt.Key_S, Qt.ControlModifier)
        compare(sleep(), 60)
        compare(editor.pickers, [])
    }

    function test_save_and_open_keys() {
        const field = control("dpiValue3")
        mouseClick(field)
        field.selectAll()
        for (const digit of "2000")
            keyClick(digit)
        keyClick(Qt.Key_S, Qt.ControlModifier)
        compare(editor.pickers, ["save"])
        compare(app.profile.stages[2].dpi, 2000)
        // Opening asks first, because the change is not saved.
        keyClick(Qt.Key_O, Qt.ControlModifier)
        compare(editor.pickers, ["save"])
        const question = control("discardDialog")
        tryCompare(question, "opened", true)
        question.close()
        tryCompare(question, "visible", false)
        app.dirty = false
        keyClick(Qt.Key_O, Qt.ControlModifier)
        compare(editor.pickers, ["save", "open"])
    }

    function test_undo_over_bluetooth_asks_and_can_be_cancelled() {
        setSleep(60)
        sentWrites()
        connectMouse(editor.bluetooth)
        editor.mouseHeard()
        app.undo()
        compare(sleep(), 30)
        tryCompare(app, "asking", true)
        click("bluetoothCancel")
        compare(sleep(), 60)
        compare(app.dirty, true)
        verifyNothingSent()
        verifySteps(true, false)
    }

    // The polling rate cannot be set over Bluetooth.
    function test_polling_is_not_sent_over_bluetooth() {
        app.edit(profile => profile.polling_hz = 500, polling)
        sentWrites()
        connectMouse(editor.bluetooth)
        app.undo()
        compare(app.profile.polling_hz, 1000)
        compare(app.beforeChange, null)
        verifyNothingSent()
    }

    function test_undo_waits_without_a_mouse() {
        setSleep(60)
        sentWrites()
        connectMouse(null)
        app.undo()
        verifyNothingSent()
        compare(app.liveQueue, [power])
    }
}
