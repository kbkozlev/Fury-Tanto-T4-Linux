import QtQuick
import Tanto.Workbench

AppTest {
    name: "Theme"

    function test_disabled_text_is_grey() {
        const dialog = control("shortcutDialog")
        dialog.edit(4)
        tryCompare(dialog, "opened", true)
        const accept = control("shortcutAccept")
        compare(accept.enabled, false)
        compare(accept.palette.buttonText, Theme.disabledText)
        click("shortcutModifier0")
        compare(accept.enabled, true)
        compare(accept.palette.buttonText, Theme.buttonText)
    }
}
