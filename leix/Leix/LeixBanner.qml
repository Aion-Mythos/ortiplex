// SPDX-License-Identifier: MIT
// An inline notice across the top of a page. tone: "info" | "warning" | "danger" | "success"
import QtQuick
import QtQuick.Layouts

ContinuousRect {
    id: banner
    property string tone: "info"
    property string title: ""
    property string text: ""
    default property alias actions: acts.data
    readonly property var _t: Leix.tone(tone)
    Layout.fillWidth: true
    radius: Leix.radiusLg
    color: _t.bg
    implicitHeight: body.implicitHeight + 2 * Leix.s5

    RowLayout {
        id: body
        anchors.fill: parent
        anchors.margins: Leix.s5
        anchors.leftMargin: Leix.s6 - 4
        spacing: Leix.s4
        LeixIcon {
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: 2
            name: banner.tone === "info" || banner.tone === "success" ? "info" : "warning"
            color: banner._t.fg
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                Layout.fillWidth: true
                text: banner.title
                visible: text !== ""
                color: Leix.ink
                wrapMode: Text.Wrap
                font.family: Leix.fontUi
                font.pixelSize: Leix.body.size
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                text: banner.text
                visible: text !== ""
                color: Leix.inkMuted
                wrapMode: Text.Wrap
                font.family: Leix.fontUi
                font.pixelSize: Leix.bodySmall.size
                lineHeight: Leix.bodySmall.line
                lineHeightMode: Text.FixedHeight
            }
        }
        RowLayout { id: acts; spacing: Leix.s3 }
    }
}
