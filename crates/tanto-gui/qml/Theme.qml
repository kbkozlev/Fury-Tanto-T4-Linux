pragma Singleton
import QtQuick

// The colours of the app. Main.qml also uses them for the window's palette.
QtObject {
    readonly property color background: "#191c1d"
    readonly property color window: "#1e2223"
    readonly property color windowText: "#edf0ef"
    readonly property color base: "#171a1b"
    readonly property color alternateBase: "#272d2d"
    readonly property color button: "#272b2c"
    readonly property color buttonText: "#edf0ef"
    readonly property color disabledText: "#a1adab"
    readonly property color placeholderText: "#aeb9b7"
    readonly property color highlight: "#9cebc3"
    readonly property color highlightedText: "#14251d"
    readonly property color mid: "#42494a"
    readonly property color midlight: "#b3bdbc"
    readonly property color buttonOutline: "#656e6d"
    readonly property color selectionSurface: "#25332d"
    readonly property color warning: "#e0b36a"
}
