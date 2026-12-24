// SPDX-License-Identifier: MIT
// A section title over a list, with an optional muted line.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: section
    property string title: ""
    property string subtitle: ""
    default property alias actions: acts.data
    Layout.fillWidth: true
    Layout.topMargin: Leix.s5
    spacing: 4
    RowLayout {
        Layout.fillWidth: true
        Text {
            Layout.fillWidth: true
            text: section.title
            color: Leix.ink
            wrapMode: Text.Wrap
            font.family: Leix.fontDisplay
            font.pixelSize: Leix.subtitle.size
            font.weight: Font.DemiBold
        }
        RowLayout { id: acts; spacing: Leix.s3 }
    }
    Text {
        Layout.fillWidth: true
        visible: section.subtitle !== ""
        text: section.subtitle
        color: Leix.inkMuted
        wrapMode: Text.Wrap
        font.family: Leix.fontUi
        font.pixelSize: Leix.bodySmall.size
        lineHeight: Leix.bodySmall.line
        lineHeightMode: Text.FixedHeight
    }
}
