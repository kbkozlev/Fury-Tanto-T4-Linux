import QtQuick

AppTest {
    name: "About"

    function test_about_shows_the_version() {
        // The app sets this from its package version when it starts.
        Qt.application.version = "9.8.7"
        click("aboutButton")
        const dialog = control("aboutDialog")
        tryCompare(dialog, "opened", true)
        compare(control("aboutVersion").text, "Version 9.8.7")
        verify(control("aboutLicense").text.includes("version 3 or later"))
        click("closeAbout")
        tryCompare(dialog, "visible", false)
        compare(editor.writes.length, 0)
    }
}
