// SPDX-License-Identifier: MIT
// A small status label. tone: "neutral" | "success" | "warning" | "danger" | "info" | "accent"
import QtQuick

ContinuousRect {
    id: badge
    property string text: ""
    property string tone: "neutral"
    readonly property var _t: Leix.tone(tone)
    radius: Leix.radiusSm
    color: _t.bg
    implicitHeight: 24
    implicitWidth: label.implicitWidth + 2 * Leix.s3 + 2
    Text {
        id: label
        anchors.centerIn: parent
        text: badge.text
        color: badge._t.fg
        font.family: Leix.fontUi
        font.pixelSize: Leix.caption.size
        font.weight: Font.DemiBold
    }
}
