import QtQuick

AppTest {
    name: "Rename"

    readonly property string games: "file:///profiles/Games.json"
    readonly property string work: "file:///profiles/Work.json"

    function openRename() {
        click("profilePicker")
        const list = control("profilesList")
        tryVerify(() => list.activeFocus)
        clickItem(findChild(list.itemAtIndex(1), "renameProfileButton"))
        tryCompare(control("renameProfileDialog"), "opened", true)
    }

    function typeName(text) {
        const field = control("newProfileName")
        tryCompare(field, "activeFocus", true)
        field.selectAll()
        for (const letter of text)
            keyClick(letter)
    }

    function test_rename_active_profile() {
        editor.saveProfile(games, editor.mainProfile())
        app.openProfile(games)
        sentWrites()
        click("polling500")
        sentWrites()
        openRename()
        compare(control("newProfileName").text, "Games")
        compare(control("acceptRename").enabled, false, "the name has not changed")
        typeName("Work")
        keyClick(Qt.Key_Return)
        tryCompare(control("renameProfileDialog"), "visible", false)
        compare(Object.keys(editor.files), [work])
        compare(app.profileName, "Work")
        compare(app.profileUrl, work)
        compare(app.dirty, true, "unsaved edits are kept")
        verifyNothingSent()
    }

    function test_rename_another_profile() {
        editor.saveProfile(games, editor.mainProfile())
        openRename()
        typeName("Work")
        click("acceptRename")
        tryCompare(control("renameProfileDialog"), "visible", false)
        compare(Object.keys(editor.files), [work])
        compare(app.profileName, "Main")
        verifyNothingSent()
    }

    function test_existing_name_is_refused() {
        editor.saveProfile(games, editor.mainProfile())
        editor.saveProfile(work, editor.mainProfile())
        openRename()
        typeName("Work")
        click("acceptRename")
        compare(control("renameProfileDialog").opened, true)
        verify(control("renameError").text.length > 0)
        compare(Object.keys(editor.files).sort(), [games, work])
        typeName("Play")
        compare(control("renameError").text, "")
    }

    function test_main_cannot_be_renamed() {
        click("profilePicker")
        const list = control("profilesList")
        tryVerify(() => list.activeFocus)
        tryVerify(() => list.itemAtIndex(0))
        compare(findChild(list.itemAtIndex(0), "renameProfileButton").visible, false)
    }
}
