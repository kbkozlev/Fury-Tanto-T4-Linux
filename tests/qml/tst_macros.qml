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
}
