import QtQuick

AppTest {
    name: "Profiles"

    readonly property string games: "file:///profiles/Games.json"

    function addGames() {
        const profile = JSON.parse(editor.mainProfile())
        profile.polling_hz = 500
        editor.saveProfile(games, JSON.stringify(profile))
    }

    function openGames() {
        addGames()
        app.openProfile(games)
        compare(sentReports(), [dpi, power, polling, buttons])
        compare(app.profileName, "Games")
    }

    function chooseProfile(index) {
        click("profilePicker")
        const list = control("profilesList")
        tryVerify(() => list.activeFocus)
        list.currentIndex = index
        keyClick(Qt.Key_Return)
    }

    function test_choosing_a_profile_applies_it() {
        addGames()
        chooseProfile(1)
        const writes = sentWrites()
        compare(writes.length, 4)
        compare(writes[2].profile.polling_hz, 500)
        compare(app.profileName, "Games")
    }

    function test_saving_clears_the_unsaved_mark() {
        click("polling500")
        compare(app.dirty, true)
        sentWrites()
        click("saveProfileButton")
        compare(editor.pickers, ["save"])
        editor.filePicked("save", games)
        compare(app.dirty, false)
        compare(app.profileName, "Games")
        compare(JSON.parse(editor.files[games]).polling_hz, 500)
    }

    // The suggested name is that of the file, not the one shown with a capital letter.
    function test_export_suggests_the_name_of_the_profile_data() {
        return [
            { tag: "saved", url: "file:///profiles/testing.json", name: "testing" },
            { tag: "space", url: "file:///profiles/My%20profile.json", name: "My profile" },
            { tag: "windows", url: "file:///profiles/old.PRO", name: "old" },
            { tag: "main", url: "", name: "Main" }
        ]
    }

    function test_export_suggests_the_name_of_the_profile(data) {
        if (data.url) {
            editor.files = {
                [data.url]: app.serialise()
            }
            app.openProfile(data.url)
            sentWrites()
        }
        click("profilePicker")
        click("exportProfileButton")
        compare(editor.suggestedName, data.name)
    }

    // The export holds the settings as they are now. It does not replace saving them.
    function test_export_for_windows() {
        click("polling500")
        sentWrites()
        click("profilePicker")
        click("exportProfileButton")
        compare(editor.pickers, ["export-profile"])
        editor.filePicked("export-profile", "file:///tmp/a.pro")
        compare(editor.exports, [{
                url: "file:///tmp/a.pro",
                polling: 500
            }])
        compare(app.dirty, true)
        compare(app.profileName, "Main")
        verifyNothingSent()
    }

    function test_unsaved_edits_are_not_lost_silently() {
        addGames()
        click("polling250")
        sentWrites()
        chooseProfile(1)
        tryCompare(control("discardDialog"), "opened", true)
        compare(app.profileName, "Main")
        control("discardDialog").discarded()
        compare(sentReports(), [dpi, power, polling, buttons])
        compare(app.profileName, "Games")
    }

    function test_removing_the_active_profile_applies_main() {
        openGames()
        click("profilePicker")
        const list = control("profilesList")
        tryVerify(() => list.activeFocus)
        clickItem(findChild(list.itemAtIndex(1), "removeProfileButton"))
        tryCompare(control("removeProfileDialog"), "opened", true)
        compare(control("removeProfileDialog").inUse, true)
        click("removeFromList")
        compare(editor.removals, [
            {
                url: games,
                trash: false
            }
        ])
        compare(sentReports(), [dpi, power, polling, buttons])
        compare(app.profileName, "Main")
    }

    function test_unreadable_profile_changes_nothing() {
        app.openProfile("file:///profiles/Missing.json")
        compare(app.profileName, "Main")
        compare(control("notice").warning, true)
        verifyNothingSent()
    }
}
