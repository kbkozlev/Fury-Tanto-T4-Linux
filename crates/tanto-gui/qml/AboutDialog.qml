import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Tanto.Workbench

Dialog {
    id: aboutDialog
    readonly property string project: "https://github.com/kbkozlev/Fury-Tanto-T4-Linux"
    objectName: "aboutDialog"
    anchors.centerIn: parent
    width: 430
    title: "About " + Qt.application.name
    modal: true

    onOpened: closeAbout.forceActiveFocus()

    contentItem: ColumnLayout {
        spacing: 12

        RowLayout {
            spacing: 14

            Image {
                source: "../assets/io.github.kbkozlev.FuryTantoT4.svg"
                sourceSize: Qt.size(56, 56)
            }
            ColumnLayout {
                spacing: 3

                Label {
                    text: Qt.application.name
                    font.pixelSize: 18
                    font.weight: Font.DemiBold
                    Accessible.role: Accessible.Heading
                }
                // Selectable, so that it can be copied into a bug report.
                TextEdit {
                    objectName: "aboutVersion"
                    text: "Version " + Qt.application.version
                    color: Theme.windowText
                    selectionColor: Theme.highlight
                    selectedTextColor: Theme.highlightedText
                    font: aboutDialog.font
                    readOnly: true
                    selectByMouse: true
                    Accessible.name: text
                }
            }
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: "Configures the Fury Tanto T4 Wireless mouse on Linux. This is not an official Fury product."
        }
        Label {
            objectName: "aboutLinks"
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.StyledText
            linkColor: Theme.highlight
            text: "<a href=\"" + aboutDialog.project + "\">Project page</a> · "
                + "<a href=\"" + aboutDialog.project + "/blob/master/docs/user-guide.md\">User guide</a> · "
                + "<a href=\"" + aboutDialog.project + "/issues\">Report a problem</a>"
            onLinkActivated: link => Qt.openUrlExternally(link)

            HoverHandler {
                enabled: parent.hoveredLink !== ""
                cursorShape: Qt.PointingHandCursor
            }
        }
        Label {
            objectName: "aboutLicense"
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            textFormat: Text.StyledText
            linkColor: Theme.highlight
            color: Theme.midlight
            text: "<a href=\"https://www.gnu.org/licenses/gpl-3.0.html\">GNU GPL</a> version 3 or later · No warranty"
            onLinkActivated: link => Qt.openUrlExternally(link)

            HoverHandler {
                enabled: parent.hoveredLink !== ""
                cursorShape: Qt.PointingHandCursor
            }
        }
        Button {
            id: closeAbout
            objectName: "closeAbout"
            Layout.alignment: Qt.AlignRight
            text: "Close"
            onClicked: aboutDialog.close()
        }
    }
}
