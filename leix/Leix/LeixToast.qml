// SPDX-License-Identifier: MIT
// A short message at the bottom of the window. Call show("text", "success").
import QtQuick
import QtQuick.Layouts

ContinuousRect {
    id: toast
    property string message: ""
    property string tone: "neutral"
    readonly property var _t: Leix.tone(tone)
    radius: Leix.radiusMd
    color: Leix.sheetRaised
    borderWidth: 1
    borderColor: Leix.edge
    depth: "raised"
    implicitWidth: Math.min(560, row.implicitWidth + 2 * Leix.s5)
    implicitHeight: 48
    anchors.horizontalCenter: parent ? parent.horizontalCenter : undefined
    property real shownY: parent ? parent.height - height - Leix.s6 : 0
    y: shown ? shownY : (parent ? parent.height + 8 : 0)
    opacity: shown ? 1 : 0
    visible: opacity > 0
    property bool shown: false
    z: 1000

    Behavior on y {
        enabled: !Leix.reducedMotion
        SpringAnimation { spring: Leix.springSettle.spring; damping: Leix.springSettle.damping }
    }
    Behavior on opacity { NumberAnimation { duration: toast.shown ? 120 : Leix.timeExit } }

    function show(text, kind) {
        message = text
        tone = kind || "neutral"
        shown = true
        hideTimer.restart()
    }
    Timer { id: hideTimer; interval: 3200; onTriggered: toast.shown = false }

    RowLayout {
        id: row
        anchors.centerIn: parent
        spacing: Leix.s3
        Rectangle {
            Layout.preferredWidth: 8
            Layout.preferredHeight: 8
            radius: 4
            color: toast.tone === "neutral" ? Leix.inkFaint : toast._t.fg
        }
        Text {
            text: toast.message
            color: Leix.ink
            elide: Text.ElideRight
            Layout.maximumWidth: 500
            font.family: Leix.fontUi
            font.pixelSize: Leix.bodySmall.size
            font.weight: Font.Medium
        }
    }
}
