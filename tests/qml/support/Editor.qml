import QtQuick

// Stands in for the Rust controller in crates/tanto-gui/src/controller.rs. It has
// the same properties, signals and functions, but records calls instead of
// reaching a mouse or the file system.
QtObject {
    id: editor
    objectName: "editor"

    property string status: ""
    property string devicesJson: "[]"
    property string profilesJson: "[]"
    property bool busy: false
    property int liveDpiStage: 0
    property bool watchingDpi: false
    property int batteryPercent: -1
    property bool batteryCharging: false
    property bool liveWriting: false
    signal devicesRefreshed
    signal writeFailed(string message, bool silent)
    signal mouseHeard
    signal mouseRead(string found)
    signal readFailed
    signal filePicked(string kind, url file)
    signal profileRemoved(url file)

    // Test controls: the mice refresh() finds, profile files by URL, and whether
    // the mouse rejects the next write.
    property var inventory: [usb]
    property var files: ({})
    property bool failNextWrite: false
    // A hibernating mouse sends nothing and takes no settings.
    property bool mouseAsleep: false
    // What is on a mouse that can be read: see find_profile in the controller.
    property var onMouse: ({
            source: "current"
        })
    // The same for what is remembered of a mouse that cannot be read.
    property var lastKnown: null
    property int reads: 0

    // Recorded calls.
    property var writes: []
    property var pickers: []
    property var exports: []
    property bool knownDesktop: true
    property int settingsOpened: 0
    property var removals: []

    readonly property var usb: ({
            id: "usb",
            label: "Test mouse",
            connection: "USB",
            writable: true,
            polling_write: true,
            limited_write: false,
            readable: false,
            battery_percent: null,
            write_hint: null
        })
    readonly property var bluetooth: Object.assign({}, usb, {
        id: "bluetooth",
        connection: "Bluetooth",
        polling_write: false
    })
    readonly property var fixtures: {
        const request = new XMLHttpRequest()
        request.open("GET", Qt.resolvedUrl("fixtures.json"), false)
        request.send()
        return JSON.parse(request.responseText)
    }
    property Timer writeTimer: Timer {
        interval: 20
        onTriggered: {
            const silent = editor.mouseAsleep
            const failed = editor.failNextWrite || silent
            editor.failNextWrite = false
            editor.status = failed ? "The mouse is not answering. Move it to wake it." : "Saved to the mouse."
            if (failed)
                editor.writeFailed(editor.status, silent)
            editor.busy = false
            editor.liveWriting = false
        }
    }

    readonly property var readableUsb: Object.assign({}, usb, {
        id: "readable",
        readable: true
    })
    property var reading: null
    property Timer readTimer: Timer {
        interval: 20
        onTriggered: {
            if (!editor.reading.readable)
                editor.mouseRead(JSON.stringify(editor.lastKnown))
            else if (editor.mouseAsleep)
                editor.readFailed()
            else
                editor.mouseRead(JSON.stringify(editor.onMouse))
            editor.busy = false
        }
    }

    function readMouse(index, current) {
        const device = JSON.parse(devicesJson)[index]
        if (busy || !device.readable && !lastKnown)
            return false
        reading = device
        if (device.readable)
            ++reads
        busy = true
        readTimer.restart()
        return true
    }

    function mainProfile() {
        return JSON.stringify(fixtures.main_profile)
    }

    function controls() {
        return JSON.stringify(fixtures.controls)
    }

    function isDemo() {
        return false
    }

    function hasMouseSettings() {
        return knownDesktop
    }

    function openMouseSettings() {
        ++settingsOpened
    }

    function refresh() {
        devicesJson = JSON.stringify(inventory)
        devicesRefreshed()
    }

    function refreshProfiles() {
        profilesJson = JSON.stringify(Object.keys(files).map(url => ({
                    name: url.split("/").pop().replace(/\.json$/, ""),
                    url: url,
                    location: url
                })))
    }

    function profileKey(url) {
        return url.toString()
    }

    function pollJob() {
    }

    function watchDevice(index) {
        liveDpiStage = 0
        batteryPercent = -1
        batteryCharging = false
    }

    function pollMouse() {
    }

    function chooseFile(kind) {
        pickers = pickers.concat(kind)
    }

    function loadProfile(url) {
        return files[url] ?? ""
    }

    function saveProfile(url, data) {
        files = Object.assign({}, files, {
            [url]: data
        })
        refreshProfiles()
        return url
    }

    function renameProfile(url, name) {
        const target = url.toString().replace(/[^/]+$/, name + ".json")
        if (files[target] !== undefined) {
            status = "A profile with this name already exists."
            return ""
        }
        const renamed = Object.assign({}, files)
        renamed[target] = renamed[url]
        delete renamed[url]
        files = renamed
        refreshProfiles()
        return target
    }

    function removeProfile(url, trash) {
        removals = removals.concat({
            url: url.toString(),
            trash: trash
        })
        const left = Object.assign({}, files)
        delete left[url]
        files = left
        refreshProfiles()
        profileRemoved(url)
    }

    function exportProfile(url, data) {
        exports = exports.concat({
            url: url.toString(),
            polling: JSON.parse(data).polling_hz
        })
    }

    function exportMacro(url, data, index) {
        exports = exports.concat({
            url: url.toString(),
            name: JSON.parse(data).macros[index].name
        })
    }

    // Understands only well-formed steps. The real one is tested in Rust.
    function readMacro(text) {
        const events = []
        for (const line of text.split("\n").filter(line => line.trim())) {
            const fields = line.trim().split(/\s+/)
            if (fields.length !== 3)
                return JSON.stringify({
                    error: "Line " + (events.length + 1) + ": not a step."
                })
            events.push({
                code: Number(fields[1]),
                pressed: fields[0] === "press",
                delay_ms: Number(fields[2])
            })
        }
        const held = events.filter(event => event.pressed).length * 2 !== events.length
        return JSON.stringify({
            events: events,
            problem: held ? "a key stays held." : null
        })
    }

    function editMacro(data, index, name, text) {
        const profile = JSON.parse(data)
        const entry = {
            name: name,
            events: JSON.parse(readMacro(text)).events
        }
        if (index < 0)
            profile.macros.push(entry)
        else
            profile.macros[index] = entry
        return JSON.stringify(profile)
    }

    function applyLive(device, data, report) {
        if (busy)
            return false
        writes = writes.concat({
            report: report,
            profile: JSON.parse(data)
        })
        if (report === 0x04)
            liveDpiStage = 0
        busy = true
        liveWriting = true
        writeTimer.restart()
        return true
    }
}
