import QtQuick
import QtTest

AppTest {
    name: "Battery"

    function test_hidden_until_known() {
        compare(control("batteryLevel").visible, false)
    }

    function test_level_and_charging() {
        editor.batteryPercent = 98
        compare(control("batteryLevel").visible, true)
        compare(control("batteryLevel").text, "98%")
        editor.batteryCharging = true
        compare(control("batteryLevel").text, "98% · charging")
        editor.batteryPercent = 0
        compare(control("batteryLevel").text, "0% · charging")
    }

    function test_mouse_replaces_the_level_from_the_system() {
        connectMouse(Object.assign({}, editor.bluetooth, {
            battery_percent: 90
        }))
        compare(control("batteryLevel").text, "90%")
        editor.batteryPercent = 89
        compare(control("batteryLevel").text, "89%")
    }

    function test_another_mouse_clears_the_level() {
        editor.batteryPercent = 98
        connectMouse(editor.bluetooth)
        compare(control("batteryLevel").visible, false)
    }

    function test_fits_in_the_smallest_window() {
        app.width = app.minimumWidth
        connectMouse(Object.assign({}, editor.usb, {
            connection: "2.4 GHz receiver"
        }))
        editor.batteryPercent = 100
        editor.batteryCharging = true
        const last = control("aboutButton")
        waitForRendering(app.contentItem)
        wait(50)
        const right = last.mapToItem(null, last.width, 0).x
        verify(right <= app.width, "the header ends at " + right + " of " + app.width)
        verify(control("devicePicker").width >= 150)
    }
}
