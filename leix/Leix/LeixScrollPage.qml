// SPDX-License-Identifier: MIT
// A page body: scrolls, centres its column at up to 1000 px, pads 32 / 40.
import QtQuick
import QtQuick.Controls.Basic as T
import QtQuick.Layouts

T.ScrollView {
    id: page
    default property alias content: column.data
    property real maxWidth: 1000
    clip: true
    contentWidth: availableWidth
    T.ScrollBar.horizontal.policy: T.ScrollBar.AlwaysOff

    Item {
        width: page.availableWidth
        implicitHeight: column.implicitHeight + 2 * Leix.s7
        ColumnLayout {
            id: column
            width: Math.min(page.maxWidth, parent.width - 2 * 40)
            x: (parent.width - width) / 2
            y: Leix.s7
            spacing: Leix.s5
        }
    }
}
