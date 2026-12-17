import QtQuick

AppTest {
    name: "Apply"

    function setSleep(seconds) {
        app.edit(profile => profile.advanced.sleep_seconds = seconds, power)
    }

    function test_quick_edits_are_sent_together() {
        setSleep(60)
        setSleep(90)
        const writes = sentWrites()
        compare(writes.map(write => write.report), [power])
        compare(writes[0].profile.advanced.sleep_seconds, 90)
    }

    // Only changes that were held back are confirmed with a message.
    function test_normal_edit_shows_no_message() {
        setSleep(60)
        compare(sentReports(), [power])
        compare(control("notice").visible, false)
        tryCompare(control("statusMessage"), "text", "Saved to the mouse.")
    }

    function test_unchanged_value_is_not_sent() {
        setSleep(app.profile.advanced.sleep_seconds)
        verifyNothingSent()
    }

    function test_profile_sends_every_block() {
        app.openMain()
        compare(sentReports(), [dpi, power, polling, buttons])
        tryCompare(control("notice"), "message", "“Main” applied.")
        compare(control("notice").warning, false)
    }

    function test_profile_says_why_it_was_not_applied() {
        editor.mouseAsleep = true
        app.openMain()
        tryCompare(control("notice"), "message", "“Main” not applied. The mouse is not answering. Move it to wake it.")
        compare(control("notice").warning, true)
    }

    function test_profile_without_a_mouse_is_not_applied() {
        connectMouse(null)
        app.openMain()
        compare(control("notice").message, "Not applied. Connect the mouse.")
        compare(control("notice").warning, true)
        verifyNothingSent()
    }

    function test_bluetooth_leaves_out_polling() {
        connectMouse(editor.bluetooth)
        compare(control("polling500").enabled, false)
        compare(control("pollingPanel").note, "Always about 133 Hz over Bluetooth")
        app.openMain()
        compare(sentReports(), [dpi, power, buttons])
    }

    function test_polling_rate() {
        click("polling500")
        const writes = sentWrites()
        compare(writes.map(write => write.report), [polling])
        compare(writes[0].profile.polling_hz, 500)
    }

    function test_failed_write_waits_for_apply_now() {
        editor.failNextWrite = true
        setSleep(60)
        tryCompare(app, "mouseOutdated", true)
        compare(control("notice").message, "The mouse is not answering. Move it to wake it.")
        compare(control("notice").warning, true)
        editor.writes = []
        verifyNothingSent()
        click("retryApply")
        compare(sentReports(), [power])
        compare(app.mouseOutdated, false)
        verifyConfirmed()
    }

    function test_new_mouse_is_not_written_until_asked() {
        connectMouse(null)
        setSleep(60)
        verifyNothingSent()
        compare(app.mouseOutdated, true)
        connectMouse(editor.usb)
        verifyNothingSent()
        click("retryApply")
        compare(sentReports(), [power])
    }

    // The controller reports a new connection by itself while the window is open.
    function test_swapped_connection_waits_for_apply_now() {
        setSleep(60)
        connectMouse(editor.bluetooth)
        compare(app.selectedDevice.connection, "Bluetooth")
        verifyNothingSent()
        compare(app.mouseOutdated, true)
        click("retryApply")
        click("bluetoothReplace")
        compare(sentReports(), [power])
        setSleep(90)
        compare(sentReports(), [power])
    }

    function verifyConfirmed() {
        tryCompare(control("notice"), "message", "Saved to the mouse.")
        compare(control("notice").warning, false)
    }

    function changeSleepWhileAsleep(seconds) {
        editor.mouseAsleep = true
        setSleep(seconds)
        tryCompare(app, "mouseOutdated", true)
        tryCompare(editor, "busy", false)
        editor.writes = []
        verifyNothingSent()
    }

    function test_sleeping_mouse_gets_the_settings_when_it_wakes() {
        changeSleepWhileAsleep(60)
        editor.mouseAsleep = false
        editor.mouseHeard()
        const writes = sentWrites()
        compare(writes.map(write => write.report), [power])
        compare(writes[0].profile.advanced.sleep_seconds, 60)
        compare(app.mouseOutdated, false)
        verifyConfirmed()
        editor.mouseHeard()
        verifyNothingSent()
    }

    function test_interrupted_profile_continues_when_the_mouse_wakes() {
        editor.mouseAsleep = true
        app.openMain()
        tryCompare(app, "mouseOutdated", true)
        editor.mouseAsleep = false
        editor.writes = []
        editor.mouseHeard()
        compare(sentReports(), [dpi, power, polling, buttons])
        tryCompare(control("notice"), "warning", false)
    }

    // The mouse is awake and keeps sending messages, so it must not be asked again.
    function test_rejected_settings_wait_for_apply_now() {
        editor.failNextWrite = true
        setSleep(60)
        tryCompare(app, "mouseOutdated", true)
        editor.writes = []
        editor.mouseHeard()
        verifyNothingSent()
        compare(app.mouseOutdated, true)
    }

    function test_settings_for_a_sleeping_mouse_are_not_sent_to_another_connection() {
        changeSleepWhileAsleep(60)
        editor.mouseAsleep = false
        connectMouse(editor.bluetooth)
        editor.mouseHeard()
        verifyNothingSent()
        click("retryApply")
        click("bluetoothReplace")
        compare(sentReports(), [power])
    }

    // A change to the list of devices must not end the wait.
    function test_device_list_changes_while_the_mouse_sleeps() {
        changeSleepWhileAsleep(60)
        connectMouse(Object.assign({}, editor.usb, {
            battery_percent: 50
        }))
        verifyNothingSent()
        editor.mouseAsleep = false
        editor.mouseHeard()
        compare(sentReports(), [power])
    }

    function test_bluetooth_mouse_gets_the_settings_when_it_reconnects() {
        connectMouse(editor.bluetooth)
        app.openMain()
        compare(sentReports(), [dpi, power, buttons])
        editor.mouseHeard()
        connectMouse(null)
        setSleep(60)
        verifyNothingSent()
        connectMouse(editor.bluetooth)
        compare(sentReports(), [power])
        verifyConfirmed()
    }

    // With the receiver plugged in, the app selects it while Bluetooth is away.
    function test_bluetooth_mouse_returns_after_the_receiver_was_tried() {
        connectMouse(editor.bluetooth)
        app.openMain()
        compare(sentReports(), [dpi, power, buttons])
        editor.mouseHeard()
        connectMouse(editor.usb)
        changeSleepWhileAsleep(60)
        editor.mouseAsleep = false
        connectMouse(editor.bluetooth)
        compare(sentReports(), [power])
    }

    function test_another_bluetooth_mouse_waits_for_apply_now() {
        connectMouse(editor.bluetooth)
        editor.mouseHeard()
        connectMouse(null)
        setSleep(60)
        connectMouse(Object.assign({}, editor.bluetooth, {
            id: "other"
        }))
        editor.mouseHeard()
        verifyNothingSent()
        compare(app.mouseOutdated, true)
    }

    function test_no_access_to_the_mouse() {
        const hint = "No access to the mouse. Reconnect it."
        const refused = Object.assign({}, editor.usb, {
            id: null,
            connection: null,
            label: "Wired USB · port 1-2 · no access",
            writable: false,
            write_hint: hint
        })
        connectMouse(refused)
        compare(control("deviceHint").visible, true)
        compare(control("deviceHint").text, hint)
        app.openMain()
        compare(control("notice").message, "Not applied. " + hint)
        verifyNothingSent()
        // The app looks again when the mouse is reconnected.
        connectMouse(editor.usb)
        compare(control("deviceHint").visible, false)
        compare(control("retryApply").visible, true)
        click("retryApply")
        compare(sentReports().length, 4)
    }
}
