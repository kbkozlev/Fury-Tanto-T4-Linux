import QtQuick

// The earlier states of the profile, as JSON text, for undo and redo.
QtObject {
    id: history
    property var undoSteps: []
    property var redoSteps: []
    readonly property int limit: 100
    // All changes between beginGroup and endGroup are one step, such as a slider drag.
    property bool grouping: false
    property bool groupRecorded: false

    // Call this with the state before each change.
    function record(before) {
        if (grouping && groupRecorded)
            return
        groupRecorded = grouping
        undoSteps = undoSteps.concat(before).slice(-limit)
        redoSteps = []
    }

    function beginGroup() {
        grouping = true
        groupRecorded = false
    }

    function endGroup(current) {
        // A slider that is back where it started changed nothing.
        if (groupRecorded && undoSteps[undoSteps.length - 1] === current)
            undoSteps = undoSteps.slice(0, -1)
        grouping = false
        groupRecorded = false
    }

    function undo(current) {
        undoSteps = undoSteps.slice(0, -1)
        redoSteps = redoSteps.concat(current)
    }

    function redo(current) {
        redoSteps = redoSteps.slice(0, -1)
        undoSteps = undoSteps.concat(current)
    }

    function clear() {
        undoSteps = []
        redoSteps = []
    }
}
