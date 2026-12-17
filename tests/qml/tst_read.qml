import QtQuick

// The app shows what is on the mouse, without sending anything to it.
AppTest {
    name: "Read"

    function mouseProfile() {
        const profile = JSON.parse(JSON.stringify(app.mainPreset))
        profile.polling_hz = 250
        return profile
    }

    function connectReadable(source, url = "") {
        editor.onMouse = {
            source: source,
            url: url,
            profile: mouseProfile()
        }
        connectMouse(editor.readableUsb)
        tryCompare(editor, "reads", 1)
        tryCompare(editor, "busy", false)
    }

    function test_unknown_settings_are_shown_without_sending_them() {
        connectReadable("mouse")
        compare(app.profileName, "Mouse settings")
        compare(app.profile.polling_hz, 250)
        compare(app.dirty, false)
        verifyNothingSent()
        compare(editor.reads, 1)
        // The next edit changes these settings, not those of Main.
        app.edit(profile => profile.advanced.sleep_seconds = 60, power)
        compare(sentWrites()[0].profile.polling_hz, 250)
    }

    function test_macro_on_the_mouse_is_chosen() {
        const profile = mouseProfile()
        profile.macros = [
            {
                name: "Greeting",
                events: [
                    {
                        code: 4,
                        pressed: true,
                        delay_ms: 10
                    },
                    {
                        code: 4,
                        pressed: false,
                        delay_ms: 10
                    }
                ]
            }
        ]
        profile.forward_action = 17
        profile.macro_bindings[4] = "Greeting"
        editor.onMouse = {
            source: "mouse",
            profile: profile
        }
        connectMouse(editor.readableUsb)
        tryCompare(app, "profileName", "Mouse settings")
        const choice = control("macroChoice4").picker
        compare(choice.displayText, "Greeting")
        app.selectMacro(0)
        click("openMacroManager")
        compare(control("macroPicker").displayText, "Greeting")
        // It stays chosen when something else changes, and when the list gets longer.
        app.edit(updated => updated.advanced.sleep_seconds = 60, power)
        compare(choice.displayText, "Greeting")
        app.edit(updated => updated.macros.unshift({
                name: "Another",
                events: profile.macros[0].events
            }))
        compare(choice.displayText, "Greeting")
    }

    function test_saved_profile_is_recognised() {
        const url = "file:///profiles/work.json"
        connectReadable("file", url)
        compare(app.profileName, "Work")
        compare(app.profileUrl, url)
        compare(app.dirty, false)
        verifyNothingSent()
    }

    function test_main_is_recognised() {
        app.profileName = "Other"
        connectReadable("main")
        compare(app.profileName, "Main")
        compare(app.profile.polling_hz, app.mainPreset.polling_hz)
    }

    function test_matching_profile_stays() {
        app.profileName = "Other"
        connectReadable("current")
        compare(app.profileName, "Other")
    }

    function test_unsent_and_unsaved_changes_are_kept() {
        connectMouse(null)
        app.edit(profile => profile.advanced.sleep_seconds = 60, power)
        connectMouse(editor.readableUsb)
        verifyNothingSent()
        compare(editor.reads, 0)
        compare(app.profile.advanced.sleep_seconds, 60)
        // Sending and saving them does not bring the question up again.
        click("retryApply")
        compare(sentReports(), [power])
        app.dirty = false
        editor.mouseHeard()
        wait(50)
        compare(editor.reads, 0)
    }

    function test_edit_during_reading_is_kept() {
        editor.onMouse = {
            source: "mouse",
            profile: mouseProfile()
        }
        connectMouse(editor.readableUsb)
        tryCompare(app, "reading", true)
        app.edit(profile => profile.advanced.sleep_seconds = 60, power)
        compare(sentReports(), [power])
        compare(app.profileName, "Main")
        compare(app.profile.advanced.sleep_seconds, 60)
        compare(app.reading, false)
    }

    function test_applied_profile_is_not_replaced() {
        connectMouse(null)
        app.openMain()
        connectMouse(editor.readableUsb)
        wait(50)
        compare(editor.reads, 0)
    }

    function test_sleeping_mouse_is_read_when_heard() {
        editor.mouseAsleep = true
        connectReadable("mouse")
        compare(app.profileName, "Main")
        editor.mouseAsleep = false
        editor.mouseHeard()
        tryCompare(app, "profileName", "Mouse settings")
        compare(editor.reads, 2)
        editor.mouseHeard()
        wait(50)
        compare(editor.reads, 2)
    }

    function test_reading_stops_after_three_failures() {
        editor.mouseAsleep = true
        connectReadable("mouse")
        for (let count = 0; count < 4; ++count) {
            editor.mouseHeard()
            wait(50)
        }
        compare(editor.reads, 3)
    }

    function test_returning_mouse_is_read_again() {
        connectReadable("current")
        connectMouse(null)
        connectMouse(editor.readableUsb)
        tryCompare(editor, "reads", 2)
    }

    function test_bluetooth_is_not_read() {
        connectMouse(editor.bluetooth)
        wait(50)
        compare(editor.reads, 0)
        compare(app.profileName, "Main")
    }

    function connectBluetooth(source, url = "") {
        editor.lastKnown = {
            source: source,
            url: url,
            profile: mouseProfile()
        }
        connectMouse(editor.bluetooth)
        tryCompare(editor, "busy", false)
        wait(50)
    }

    function test_bluetooth_shows_the_last_known_settings() {
        connectBluetooth("last-known")
        compare(app.profileName, "Last known settings")
        compare(app.dirty, false)
        verifyNothingSent()
        // The next edit changes these settings, not those of Main.
        app.edit(profile => profile.advanced.sleep_seconds = 60, power)
        compare(sentWrites()[0].profile.polling_hz, 250)
    }

    function test_bluetooth_recognises_a_saved_profile() {
        const url = "file:///profiles/work.json"
        connectBluetooth("file", url)
        compare(app.profileName, "Work")
        compare(app.profileUrl, url)
        verifyNothingSent()
    }

    function test_bluetooth_keeps_unsaved_changes() {
        connectMouse(null)
        app.edit(profile => profile.advanced.sleep_seconds = 60)
        connectBluetooth("last-known")
        compare(app.profileName, "Main")
        compare(app.profile.advanced.sleep_seconds, 60)
    }
}
