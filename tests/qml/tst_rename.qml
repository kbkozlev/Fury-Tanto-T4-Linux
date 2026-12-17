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
        compare(control("renameError").text, "A profile with this name already exists.")
        compare(Object.keys(editor.files).sort(), [games, work])
        typeName("Play")
        compare(control("renameError").text, "The file is renamed too.")
    }

    function test_names_are_shown_with_a_capital_letter() {
        const lower = "file:///profiles/élan one.json"
        editor.saveProfile(lower, editor.mainProfile())
        compare(app.savedProfiles[1].name, "Élan one")
        compare(app.savedProfiles[1].url, lower)
        app.openProfile(lower)
        compare(app.profileName, "Élan one")
        sentWrites()
        openRename()
        compare(control("newProfileName").text, "Élan one")
        typeName("work")
        keyClick(Qt.Key_Return)
        tryCompare(control("renameProfileDialog"), "visible", false)
        compare(app.profileName, "Work")
        compare(Object.keys(editor.files), ["file:///profiles/work.json"], "the file keeps the name as typed")
    }

    function test_main_cannot_be_renamed() {
        click("profilePicker")
        const list = control("profilesList")
        tryVerify(() => list.activeFocus)
        tryVerify(() => list.itemAtIndex(0))
        compare(findChild(list.itemAtIndex(0), "renameProfileButton").visible, false)
    }
}
