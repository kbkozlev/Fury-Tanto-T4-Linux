import QtQuick
import QtQuick.Controls
import QtTest

AppTest {
    name: "Pointer"

    // At the default size, the opened section does not fit below the others.
    function test_opened_section_is_scrolled_into_view() {
        const panel = control("settingsPanel")
        const section = control("pointerPanel")
        const bottom = () => section.mapToItem(panel, 0, section.height).y
        editor.status = "Saved."
        waitForRendering(app.contentItem)
        verify(bottom() <= panel.height, "the closed sections fit")
        compare(panel.contentItem.contentY, 0)
        section.expanded = true
        tryVerify(() => panel.contentItem.contentY > 0)
        tryVerify(() => bottom() <= panel.height + 1)
        // The bar stays visible, also when nothing moves.
        wait(1500)
        verify(panel.ScrollBar.vertical.contentItem.opacity > 0.5)
        section.expanded = false
        tryVerify(() => panel.contentItem.contentY === 0)
    }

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
