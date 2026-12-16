import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

ScrollView {
    id: panel
    required property var app
    required property var controller
    clip: true
    contentWidth: availableWidth
    ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

    ColumnLayout {
        width: panel.availableWidth
        spacing: 0

        DpiPanel {
            stages: app.profile.stages
            activeStage: app.profile.active_stage
            liveStage: controller.liveDpiStage
            watchingDpi: controller.watchingDpi
            sliderHeight: Math.max(92, Math.min(224, panel.height - 375))
            onSliderActivityChanged: active => app.sliderActivityChanged(active)
            onValueEdited: (index, dpi) => app.editDpi(index, dpi, dpi !== null)
            onStageToggled: (index, enabled) => {
                const dpi = stages[index].dpi ?? (enabled ? app.mainPreset.stages[index].dpi : null)
                app.editDpi(index, dpi, enabled)
            }
        }

        WorkbenchPanel {
            title: "Polling rate"
            ButtonGroup {
                id: pollingChoices
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 5
                Repeater {
                    model: [125, 250, 500, 1000]

                    WorkbenchButton {
                        required property var modelData
                        objectName: "polling" + modelData
                        Layout.fillWidth: true
                        text: modelData + " Hz"
                        checkable: true
                        enabled: app.canSetPolling
                        checked: (app.profile.polling_hz ?? 1000) === modelData
                        highlighted: checked
                        Accessible.description: "Sets how often the mouse sends updates to your computer."
                        ToolTip.visible: hovered && !pressed
                        ToolTip.delay: 450
                        ToolTip.text: modelData + " updates per second. Higher rates can feel more responsive."
                        ButtonGroup.group: pollingChoices
                        onClicked: app.edit(updated => updated.polling_hz = modelData, 0x06)
                    }
                }
            }
            Label {
                visible: !app.canSetPolling
                Layout.fillWidth: true
                color: Theme.midlight
                font.pixelSize: 12
                wrapMode: Text.Wrap
                objectName: "pollingUnavailable"
                text: "Over Bluetooth the mouse always runs at about 133 Hz. Use the USB cable or the 2.4 GHz receiver for higher rates."
            }
        }

        WorkbenchPanel {
            title: "Power management"
            collapsible: true
            expanded: false

            NumericSetting {
                label: "Sleep (seconds)"
                help: "How long the mouse can sit idle before it goes to sleep."
                low: 30
                high: 1800
                step: 30
                number: app.profile.advanced.sleep_seconds
                onSliderActivityChanged: active => app.sliderActivityChanged(active)
                onValueEdited: value => app.edit(updated => updated.advanced.sleep_seconds = value, 0x05)
            }
            NumericSetting {
                label: "Hibernation (min)"
                help: "How long the mouse sleeps before it turns its radio off. Moving it wakes it up."
                low: 1
                high: 60
                step: 1
                number: app.profile.advanced.hibernation_minutes
                onSliderActivityChanged: active => app.sliderActivityChanged(active)
                onValueEdited: value => app.edit(updated => updated.advanced.hibernation_minutes = value, 0x05)
            }
            // The mouse counts the hibernation time from the moment it falls asleep.
            Label {
                objectName: "powerSummary"
                readonly property var sleep: app.profile.advanced.sleep_seconds
                readonly property var hibernation: app.profile.advanced.hibernation_minutes
                readonly property string sleepText: [
                    sleep >= 60 ? Math.floor(sleep / 60) + " min" : "",
                    sleep % 60 ? sleep % 60 + " s" : ""
                ].filter(part => part).join(" ")
                visible: sleep > 0 && hibernation > 0
                text: "Sleeps after " + sleepText + " without movement, hibernates " + hibernation + " min later."
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Theme.midlight
            }
        }

        WorkbenchPanel {
            title: "Sensor & debounce"
            collapsible: true
            expanded: false

            NumericSetting {
                label: "Debounce (ms)"
                help: "Helps stop one press from registering as two clicks."
                low: 4
                high: 50
                step: 2
                number: app.profile.advanced.debounce_ms
                onSliderActivityChanged: active => app.sliderActivityChanged(active)
                onValueEdited: value => app.edit(updated => updated.advanced.debounce_ms = value, 0x05)
            }
            Repeater {
                model: [
                    {
                        key: "ripple_control",
                        label: "Jitter control",
                        help: "Smooths out small, shaky movements."
                    },
                    {
                        key: "angle_snapping",
                        label: "Angle snapping",
                        help: "Straightens movements that are nearly horizontal or vertical."
                    }
                ]
                SettingChoice {
                    id: sensorRow
                    required property var modelData
                    label: modelData.label
                    help: modelData.help
                    choices: ["Not set", "Off", "On"]
                    selection: [null, false, true].indexOf(app.profile.advanced[modelData.key])
                    onChosen: choice => app.edit(updated => {
                            updated.advanced[sensorRow.modelData.key] = [null, false, true][choice]
                        }, app.selectedDevice?.limited_write === true ? 0 : 0x04)
                }
            }
        }
    }
}
