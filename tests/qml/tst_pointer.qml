import QtQuick
import QtTest

AppTest {
    name: "Pointer"

    function test_open_the_mouse_settings_of_the_desktop() {
        control("pointerPanel").expanded = true
        editor.knownDesktop = false
        compare(control("openMouseSettings").visible, false)
        editor.knownDesktop = true
        control("openMouseSettings").clicked()
        compare(editor.settingsOpened, 1)
        compare(app.dirty, false)
        verifyNothingSent()
    }
}
