import QtQuick

// The mouse cannot be read over Bluetooth, so the app asks before the first change.
AppTest {
    name: "Bluetooth"

    function dialog() {
        return control("bluetoothDialog")
    }

    function connectBluetooth() {
        connectMouse(editor.bluetooth)
        editor.mouseHeard()
    }

    function setSleep(seconds) {
        app.edit(profile => profile.advanced.sleep_seconds = seconds, power)
    }

    function verifyNotAsked() {
        verifyNothingSent()
        compare(app.asking, false)
    }

    function test_asks_once_before_sending() {
        connectBluetooth()
        setSleep(60)
        tryCompare(app, "asking", true)
        verifyNothingSent()
        click("bluetoothReplace")
        compare(sentReports(), [power])
        app.setAction(4, 1)
        compare(sentReports(), [buttons])
        compare(app.asking, false)
    }

    function test_cancel_takes_the_change_back() {
        connectBluetooth()
        const before = app.serialise()
        app.setAction(4, 1)
        setSleep(60)
        compare(app.dirty, true)
        tryCompare(app, "asking", true)
        click("bluetoothCancel")
        compare(app.serialise(), before)
        compare(app.dirty, false)
        compare(app.mouseOutdated, false)
        verifyNotAsked()
        // The next change asks again.
        setSleep(90)
        tryCompare(app, "asking", true)
        keyClick(Qt.Key_Escape)
        tryCompare(app, "asking", false)
        compare(app.serialise(), before)
        verifyNotAsked()
    }

    function test_cancelled_stage_is_forgotten() {
        connectBluetooth()
        app.applyStage(5)
        tryCompare(app, "asking", true)
        click("bluetoothCancel")
        compare(app.mouseStage, 0)
        app.editDpi(0, 900, true)
        tryCompare(app, "asking", true)
        click("bluetoothCancel")
        app.edit(profile => profile.advanced.angle_snapping = true, dpi)
        tryCompare(app, "asking", true)
        click("bluetoothReplace")
        const sent = sentWrites()[0].profile
        compare(sent.active_stage, app.mainPreset.active_stage)
        compare(sent.stages[0].dpi, 800)
    }

    function test_does_not_ask_after_a_whole_profile() {
        connectBluetooth()
        app.openMain()
        compare(sentReports(), [dpi, power, buttons])
        setSleep(60)
        compare(sentReports(), [power])
        compare(app.asking, false)
    }

    function test_asks_after_a_profile_that_did_not_arrive() {
        connectBluetooth()
        editor.mouseAsleep = true
        app.openMain()
        tryCompare(app, "mouseOutdated", true)
        compare(app.knownId, "")
    }

    function test_does_not_ask_again_when_the_mouse_wakes_up() {
        connectBluetooth()
        setSleep(60)
        click("bluetoothReplace")
        compare(sentReports(), [power])
        connectMouse(null)
        connectBluetooth()
        setSleep(90)
        compare(sentReports(), [power])
        // Nor when the receiver was selected in the meantime.
        connectMouse(editor.usb)
        connectBluetooth()
        setSleep(120)
        compare(sentReports(), [power])
        connectMouse(Object.assign({}, editor.bluetooth, {
            id: "other"
        }))
        setSleep(150)
        tryCompare(app, "asking", true)
    }

    // These were not made over Bluetooth, so they are not taken back.
    function test_cancel_keeps_earlier_changes_waiting() {
        connectMouse(null)
        setSleep(60)
        connectBluetooth()
        click("retryApply")
        tryCompare(app, "asking", true)
        click("bluetoothCancel")
        compare(app.profile.advanced.sleep_seconds, 60)
        compare(app.mouseOutdated, true)
        verifyNotAsked()
    }

    function test_question_closes_with_the_connection() {
        connectBluetooth()
        setSleep(60)
        tryCompare(app, "asking", true)
        connectMouse(null)
        tryCompare(app, "asking", false)
        compare(app.profile.advanced.sleep_seconds, 60)
        connectMouse(editor.usb)
        click("retryApply")
        compare(sentReports(), [power])
    }

    function test_no_question_over_usb() {
        setSleep(60)
        compare(sentReports(), [power])
        compare(app.asking, false)
    }
}
