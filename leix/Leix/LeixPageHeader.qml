// SPDX-License-Identifier: MIT
// A page's headline, a muted line under it, and its actions on the right.
import QtQuick
import QtQuick.Layouts

RowLayout {
    id: header
    property string title: ""
    property string subtitle: ""
    default property alias actions: acts.data
    Layout.fillWidth: true
    spacing: Leix.s6

    ColumnLayout {
        Layout.fillWidth: true
        spacing: Leix.s3
        Text {
            Layout.fillWidth: true
            text: header.title
            color: Leix.ink
            wrapMode: Text.Wrap
            font.family: Leix.fontDisplay
            font.pixelSize: Leix.headline.size
            font.weight: Font.Medium
            font.letterSpacing: -0.3
            lineHeight: Leix.headline.line
            lineHeightMode: Text.FixedHeight
        }
        Text {
            Layout.fillWidth: true
            visible: header.subtitle !== ""
            text: header.subtitle
            color: Leix.inkMuted
            wrapMode: Text.Wrap
            font.family: Leix.fontUi
            font.pixelSize: Leix.body.size
            lineHeight: Leix.body.line
            lineHeightMode: Text.FixedHeight
        }
    }
    RowLayout {
        id: acts
        Layout.alignment: Qt.AlignTop
        spacing: Leix.s3
    }
}
