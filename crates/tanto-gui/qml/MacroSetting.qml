import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

// Which macro a button plays, and how often.
ColumnLayout {
    id: setting
    required property var app
    required property int controlIndex
    readonly property var repeat: app.profile.macro_repeats[controlIndex]
    readonly property var modes: ["times", "until_pressed", "while_held"]
    readonly property string mode: typeof repeat === "string" ? repeat : "times"
    spacing: 7

    SettingChoice {
        objectName: "macroChoice" + setting.controlIndex
        label: "Macro"
        help: "The macro that this button plays. The mouse stores it and plays it itself."
        labelWidth: 55
        choices: ["Choose…"].concat(app.profile.macros.map(entry => entry.name))
        selection: Math.max(0, choices.indexOf(app.profile.macro_bindings[setting.controlIndex]))
        onChosen: choice => app.setMacro(setting.controlIndex, choice ? app.profile.macros[choice - 1].name : null)
    }
    SettingChoice {
        objectName: "macroRepeat" + setting.controlIndex
        label: "Repeat"
        help: "How long the macro runs: a number of times, until you press any mouse button, or while you hold this one."
        labelWidth: 55
        choices: ["Number of times", "Until the next press", "While held"]
        selection: setting.modes.indexOf(setting.mode)
        onChosen: choice => app.setMacroRepeat(setting.controlIndex, choice ? setting.modes[choice] : {
                times: 1
            })
    }
    RowLayout {
        visible: setting.mode === "times"
        spacing: 7

        Label {
            text: "Times"
            Layout.preferredWidth: 55
        }
        SpinBox {
            objectName: "macroTimes" + setting.controlIndex
            from: 1
            to: 255
            editable: true
            value: setting.repeat.times ?? 1
            Accessible.name: "Number of times"
            onValueModified: app.setMacroRepeat(setting.controlIndex, {
                times: value
            })
        }
    }
}
