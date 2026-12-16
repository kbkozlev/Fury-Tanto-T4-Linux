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

    function test_unchanged_value_is_not_sent() {
        setSleep(app.profile.advanced.sleep_seconds)
        verifyNothingSent()
    }

    function test_profile_sends_every_block() {
        app.openMain()
        compare(sentReports(), [dpi, power, polling, buttons])
        compare(control("notice").warning, false)
    }

    function test_bluetooth_leaves_out_polling() {
        connectMouse(editor.bluetooth)
        compare(control("polling500").enabled, false)
        compare(control("pollingUnavailable").visible, true)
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
        compare(control("notice").warning, true)
        editor.writes = []
        verifyNothingSent()
        click("retryApply")
        compare(sentReports(), [power])
        compare(app.mouseOutdated, false)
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
        compare(sentReports(), [power])
        setSleep(90)
        compare(sentReports(), [power])
    }
}
