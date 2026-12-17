import QtQuick
import QtTest

AppTest {
    name: "Macros"

    readonly property int macro: 0x11
    readonly property int copy: 0x21

    function addMacro(name) {
        app.macroChanged = true
        control("macroName").text = name
        control("macroEvents").text = "press 0x04 20\nrelease 0x04 20"
        click("keepMacro")
        compare(app.profile.macros[app.profile.macros.length - 1].name, name)
        app.macroChanged = false
    }

    function openManager() {
        click("openMacroManager")
        tryCompare(control("macroManager"), "opened", true)
    }

    function pick(name, choice) {
        const picker = control(name).picker
        picker.currentIndex = choice
        picker.activated(choice)
    }

    function sentButtons() {
        const writes = sentWrites()
        compare(writes.map(write => write.report), [buttons])
        return writes[0].profile
    }

    // Main has no macro, so the manager opens. Nothing can be sent before a choice.
    function test_choose_a_macro_for_a_button() {
        app.setAction(5, macro)
        tryCompare(control("macroManager"), "opened", true)
        addMacro("Type A")
        verifyNothingSent()
        control("macroManager").close()
        pick("macroChoice5", 1)
        const sent = sentButtons()
        compare(sent.back_action, macro)
        compare(sent.macro_bindings[5], "Type A")
        compare(sent.macro_repeats[5].times, 1)
    }

    function test_repeat_settings() {
        openManager()
        addMacro("Type A")
        control("macroManager").close()
        app.setAction(5, macro)
        pick("macroChoice5", 1)
        sentButtons()
        compare(control("macroTimes5").visible, true)
        control("macroTimes5").increase()
        control("macroTimes5").valueModified()
        compare(sentButtons().macro_repeats[5].times, 2)
        pick("macroRepeat5", 2)
        compare(sentButtons().macro_repeats[5], "while_held")
        compare(control("macroTimes5").visible, false)
        pick("macroRepeat5", 1)
        compare(sentButtons().macro_repeats[5], "until_pressed")
        app.setAction(5, copy)
        const sent = sentButtons()
        compare(sent.macro_bindings[5], null)
        compare(sent.macro_repeats[5].times, 1)
    }

    // Only a macro that is saved in the profile can be exported.
    function test_export_the_selected_macro() {
        openManager()
        compare(control("exportMacro").enabled, false)
        addMacro("Type A")
        app.selectMacro(-1)
        addMacro("Type B")
        app.selectMacro(0)
        app.macroChanged = true
        compare(control("exportMacro").enabled, false)
        app.macroChanged = false
        click("exportMacro")
        compare(editor.pickers, ["export-macro"])
        compare(editor.suggestedName, "Type A")
        compare(editor.exports.length, 0)
        editor.filePicked("export-macro", "file:///tmp/a.macro")
        compare(editor.exports, [{
                url: "file:///tmp/a.macro",
                name: "Type A"
            }])
        verifyNothingSent()
    }

    function test_only_an_edited_macro_in_use_is_sent_again() {
        openManager()
        addMacro("Type A")
        editMacro("press 0x05 20\nrelease 0x05 20")
        verifyNothingSent()
        control("macroManager").close()
        app.setAction(5, macro)
        pick("macroChoice5", 1)
        sentButtons()
        openManager()
        editMacro("press 0x06 20\nrelease 0x06 20")
        compare(sentButtons().macros[0].events[0].code, 6)
    }

    function editMacro(text) {
        control("macroEvents").text = text
        app.macroChanged = true
        click("keepMacro")
    }

    function code() {
        return control("macroEvents").text
    }

    // A part of a step's row. The list creates its rows a moment later.
    function step(name) {
        tryVerify(() => findChild(control("macroSteps"), name))
        return findChild(control("macroSteps"), name)
    }

    function typeDelay(index, text) {
        clickItem(step("stepDelay" + index))
        keySequence(StandardKey.SelectAll)
        for (const digit of text)
            keyClick(digit)
    }

    function choose(name, index) {
        const picker = step(name)
        picker.currentIndex = index
        picker.activated(index)
    }

    function test_build_a_macro_from_steps() {
        openManager()
        compare(control("keepMacro").enabled, false)
        click("addStep")
        compare(code(), "press 0x04 50\nrelease 0x04 50")
        const keys = control("newStepKey")
        keys.currentIndex = keys.find("Left Shift")
        click("addStep")
        // Shift + A: move the press of Shift to the front.
        clickItem(step("stepUp2"))
        clickItem(step("stepUp1"))
        compare(code(), "press 0xE1 50\npress 0x04 50\nrelease 0x04 50\nrelease 0xE1 50")
        compare(control("macroProblem").text, "")

        choose("stepKey1", keys.find("B"))
        choose("stepKey2", keys.find("B"))
        typeDelay(3, "60")
        compare(code(), "press 0xE1 50\npress 0x05 50\nrelease 0x05 50\nrelease 0xE1 60")
        choose("stepAction2", 0)
        verify(control("macroProblem").text.length > 0)
        clickItem(step("stepRemove2"))
        clickItem(step("stepRemove1"))
        compare(code(), "press 0xE1 50\nrelease 0xE1 60")

        control("macroName").text = "Shift"
        click("keepMacro")
        compare(app.profile.macros[0].events.map(event => event.delay_ms), [50, 60])
        compare(app.macroChanged, false)
        verifyNothingSent()
    }

    function test_typed_delay_counts_at_once() {
        openManager()
        addMacro("Type A")
        typeDelay(0, "1500")
        compare(step("stepDelay0").text, "1500")
        compare(code(), "press 0x04 1500\nrelease 0x04 20")
        compare(control("keepMacro").enabled, true)
    }

    function test_pasted_code_appears_as_steps() {
        openManager()
        click("codeTab")
        clickItem(control("macroEvents"))
        control("macroEvents").insert(0, "press 0xF1 30\nrelease 0xF1 40")
        compare(app.macroChanged, true)
        click("stepsTab")
        compare(control("macroStepList").count, 2)
        compare(step("stepKey0").displayText, "Left click")
        compare(step("stepDelay1").text, "40")
        compare(code(), "press 0xF1 30\nrelease 0xF1 40", "showing the steps does not change the code")
    }

    function test_mistake_in_code_must_be_fixed() {
        openManager()
        click("codeTab")
        clickItem(control("macroEvents"))
        control("macroEvents").insert(0, "press 0x04")
        verify(control("macroProblem").text.length > 0)
        compare(control("stepsTab").enabled, false)
        compare(control("keepMacro").enabled, false)
        control("macroEvents").insert(10, " 20")
        compare(control("stepsTab").enabled, true)
        compare(control("keepMacro").enabled, true)
        click("discardMacro")
        compare(code(), "")
        compare(app.macroChanged, false)
    }

    function test_step_limit() {
        openManager()
        const list = control("macroStepList")
        for (let pair = 0; pair < 23; ++pair)
            list.add(4, 10)
        compare(list.count, 46)
        compare(control("addStep").enabled, false)
    }

    // Simulated key events have no key code, so these go to the recorder itself.
    function recorder() {
        return control("recordArea").parent
    }

    function test_record_keys() {
        openManager()
        click("recordTab")
        click("recordButton")
        compare(recorder().recording, true)
        for (const [code, pressed, time] of [[0xe1, true, 1000], [4, true, 1104], [4, true, 1200], [4, false, 1251], [0xe1, false, 2000]])
            recorder().input(code, pressed, time)
        click("recordButton")
        compare(recorder().recording, false)
        compare(code(), "press 0xE1 100\npress 0x04 150\nrelease 0x04 750\nrelease 0xE1 10")
        compare(control("macroStepList").visible, true, "the result is shown as steps")
        compare(control("macroStepList").count, 4)
        compare(control("keepMacro").enabled, true)
        click("discardMacro")
        compare(code(), "")
    }

    function test_record_delay_options() {
        openManager()
        click("recordTab")
        for (const [timing, expected] of [[1, "press 0x04 50\nrelease 0x04 50"], [2, "press 0x04 200\nrelease 0x04 50"]]) {
            click("recordTab")
            control("recordTiming").currentIndex = timing
            click("recordButton")
            recorder().input(4, true, 1000)
            recorder().input(4, false, 1200)
            click("recordButton")
            compare(code(), expected)
        }
    }

    function test_record_clicks_and_special_keys() {
        openManager()
        click("recordTab")
        click("recordButton")
        // These keys must not close the dialog or move the focus.
        keyClick(Qt.Key_Escape)
        keyClick(Qt.Key_Tab)
        compare(recorder().recording, true)
        mouseClick(control("recordArea"), 30, 30, Qt.RightButton)
        click("recordButton")
        compare(app.profile.macros.length, 0)
        compare(code().split("\n").map(line => line.split(" ").slice(0, 2).join(" ")), ["press 0xF2", "release 0xF2"])
    }

    function test_recording_never_leaves_a_key_held() {
        openManager()
        click("recordTab")
        click("recordButton")
        recorder().input(5, false, 900)
        recorder().input(4, true, 1000)
        // Another control takes the keyboard.
        control("macroName").forceActiveFocus()
        compare(recorder().recording, false)
        compare(code().split("\n").length, 2)
        compare(control("macroProblem").text, "")

        click("recordTab")
        click("recordButton")
        recorder().input(0xe1, true, 0)
        for (let time = 1; time < 100; ++time)
            recorder().input(4, time % 2 === 1, time * 10)
        compare(recorder().recording, false, "stops at the limit")
        compare(code().split("\n").length, 46)
        compare(control("macroProblem").text, "")
    }

    function test_stopping_an_empty_recording_changes_nothing() {
        openManager()
        addMacro("Type A")
        click("recordTab")
        click("recordButton")
        click("recordButton")
        compare(code(), "press 0x04 20\nrelease 0x04 20")
        compare(app.macroChanged, false)
    }
}
