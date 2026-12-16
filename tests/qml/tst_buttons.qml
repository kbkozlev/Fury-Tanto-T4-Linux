import QtQuick

AppTest {
    name: "Buttons"

    readonly property int disabled: 0
    readonly property int leftClick: 1
    readonly property int rightClick: 2
    readonly property int copy: 0x21
    readonly property int customShortcut: 0x10

    function item(menu, matches) {
        for (let index = 0; index < menu.count; ++index) {
            if (matches(menu.itemAt(index)))
                return menu.itemAt(index)
        }
        fail("No such menu entry")
    }

    function choose(button, submenu, code) {
        click("buttonAssignment" + button)
        const menu = control("buttonAssignment" + button).menu
        tryCompare(menu, "opened", true)
        let owner = menu
        if (submenu) {
            const entry = item(menu, entry => entry.subMenu?.title === submenu)
            clickItem(entry)
            owner = entry.subMenu
            tryCompare(owner, "opened", true)
        }
        clickItem(item(owner, entry => entry.code === code))
        tryCompare(menu, "visible", false)
    }

    function sentButtons() {
        const writes = sentWrites()
        compare(writes.map(write => write.report), [buttons])
        return writes[0].profile
    }

    function test_choose_from_menu() {
        choose(3, "", disabled)
        compare(sentButtons().other_actions[3], disabled)
    }

    function test_choose_from_submenu() {
        choose(4, "Shortcuts", copy)
        compare(sentButtons().forward_action, copy)
        compare(control("buttonAssignment4").text, "Copy (Ctrl+C)")
    }

    function test_repeated_click() {
        choose(4, "Main functions", 0x0a)
        compare(sentButtons().forward_action, 0x0a)
        compare(control("buttonAssignment4").text, "Repeated click")
    }

    function test_last_left_click_cannot_be_removed() {
        choose(0, "Main functions", rightClick)
        compare(app.actionCode(0), leftClick)
        compare(control("notice").warning, true)
        verifyNothingSent()
    }

    function test_left_click_can_move_to_another_button() {
        choose(1, "Main functions", leftClick)
        choose(0, "Main functions", rightClick)
        compare(sentButtons().other_actions.slice(0, 2), [rightClick, leftClick])
    }

    function test_custom_shortcut() {
        choose(5, "Shortcuts", customShortcut)
        tryCompare(control("shortcutDialog"), "opened", true)
        compare(control("shortcutAccept").enabled, false, "an empty shortcut is not allowed")
        click("shortcutModifier0")
        click("shortcutModifier2")
        const keys = control("shortcutKey")
        keys.currentIndex = keys.find("T")
        click("shortcutAccept")
        const sent = sentButtons()
        compare(sent.back_action, customShortcut)
        compare(sent.shortcuts[5], {
            modifiers: 5,
            key: 0x17
        })
        compare(control("shortcutKeys5").text, "Ctrl + Alt + T")
    }
}
