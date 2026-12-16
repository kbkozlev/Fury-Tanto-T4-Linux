import QtQuick
import QtQuick.Controls
import Tanto.Workbench

Menu {
    // Fit the widest entry; Menu itself keeps a fixed width.
    width: {
        let widest = 190
        for (let index = 0; index < count; ++index) {
            const item = itemAt(index)
            if (item && item.listed !== false)
                widest = Math.max(widest, item.implicitWidth)
        }
        return Math.ceil(widest) + leftPadding + rightPadding
    }
    padding: 1
    background: Rectangle {
        color: Theme.base
        border.color: Theme.buttonOutline
    }
}
