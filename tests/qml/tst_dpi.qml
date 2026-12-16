import QtQuick

AppTest {
    name: "Dpi"

    function typeDpi(stage, value) {
        const field = control("dpiValue" + stage)
        mouseClick(field)
        field.selectAll()
        for (const digit of String(value))
            keyClick(digit)
        keyClick(Qt.Key_Return)
    }

    function sentDpi() {
        const writes = sentWrites()
        compare(writes.map(write => write.report), [dpi])
        return writes[0].profile
    }

    function test_typed_value_is_sent() {
        typeDpi(3, 2000)
        compare(sentDpi().stages[2].dpi, 2000)
    }

    function test_slider_sends_once_after_release() {
        const slider = control("dpiSlider2")
        const middle = slider.width / 2
        const start = slider.handle.y + slider.handle.height / 2
        mousePress(slider, middle, start)
        for (let offset = 5; offset <= 40; offset += 5)
            mouseMove(slider, middle, start - offset)
        verifyNothingSent()
        mouseRelease(slider, middle, start - 40)
        verify(sentDpi().stages[1].dpi > 1600)
    }

    // Every DPI write also selects a stage, so a wrong one changes the pointer speed.
    function test_edit_keeps_the_stage_in_use() {
        editor.liveDpiStage = 5
        typeDpi(1, 900)
        compare(sentDpi().active_stage, 5)
        typeDpi(1, 950)
        compare(sentDpi().active_stage, 5, "the stage is still known after a write")
    }

    function test_edit_uses_the_edited_stage_while_unknown() {
        typeDpi(3, 2000)
        compare(sentDpi().active_stage, 3)
        compare(app.profile.active_stage, 2, "the profile keeps its startup stage")
    }

    function test_disabling_the_stage_in_use_selects_another() {
        editor.liveDpiStage = 3
        click("dpiEnabled3")
        const sent = sentDpi()
        compare(sent.stages[2].enabled, false)
        compare(sent.active_stage, 2)
    }

    function test_loading_a_profile_uses_its_startup_stage() {
        editor.liveDpiStage = 5
        app.openMain()
        compare(sentWrites()[0].profile.active_stage, 2)
    }

    function removeDpiButton() {
        app.setAction(3, 0)
        compare(sentReports(), [buttons])
    }

    function test_apply_is_shown_only_without_a_dpi_button() {
        compare(control("applyStage1").visible, false)
        removeDpiButton()
        compare(control("applyStage1").visible, true)
        for (const action of [6, 7, 8]) {
            app.setAction(5, action)
            compare(control("applyStage1").visible, false)
            app.setAction(5, 0)
            compare(control("applyStage1").visible, true)
        }
    }

    function test_apply_switches_the_stage_and_keeps_the_profile() {
        removeDpiButton()
        const before = app.serialise()
        click("applyStage5")
        const sent = sentDpi()
        compare(sent.active_stage, 5)
        compare(sent.stages, app.profile.stages)
        compare(app.serialise(), before)
        tryCompare(app, "knownStage", 5)
        compare(control("applyStage5").enabled, false, "the mouse is on this stage")
        click("applyStage1")
        compare(sentDpi().active_stage, 1)
        typeDpi(3, 2000)
        compare(sentDpi().active_stage, 1, "an edit keeps the applied stage")
    }

    function test_apply_needs_an_enabled_stage_and_a_mouse() {
        removeDpiButton()
        click("dpiEnabled4")
        sentDpi()
        compare(control("applyStage4").enabled, false)
        compare(control("applyStage5").enabled, true)
        connectMouse(null)
        compare(control("applyStage5").enabled, false)
    }

    function test_failed_stage_change_is_sent_again() {
        removeDpiButton()
        editor.failNextWrite = true
        click("applyStage6")
        tryCompare(app, "mouseOutdated", true)
        compare(app.knownStage, 0)
        editor.writes = []
        click("retryApply")
        compare(sentDpi().active_stage, 6)
        tryCompare(app, "knownStage", 6)
    }
}
