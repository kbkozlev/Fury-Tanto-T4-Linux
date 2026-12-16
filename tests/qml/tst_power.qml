import QtQuick
import QtTest

AppTest {
    name: "Power"

    function setPower(sleep, hibernation) {
        app.edit(profile => {
            profile.advanced.sleep_seconds = sleep
            profile.advanced.hibernation_minutes = hibernation
        }, power)
    }

    // The mouse counts hibernation from the moment it sleeps, so sleep may be longer.
    function test_sleep_may_be_longer_than_hibernation() {
        setPower(120, 1)
        const sent = sentWrites()
        compare(sent.length, 1)
        compare(sent[0].profile.advanced.sleep_seconds, 120)
        compare(sent[0].profile.advanced.hibernation_minutes, 1)
    }
}
