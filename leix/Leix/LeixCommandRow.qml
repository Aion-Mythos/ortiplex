// SPDX-License-Identifier: MIT
// A command the person runs in a terminal: the command in mono, a Copy button,
// and, where the app allows it, Open in terminal. The GUI never runs it itself.
import QtQuick
import QtQuick.Layouts

Item {
    id: row
    property string command: ""
    property string description: ""
    property bool divider: true
    /// Show Open in terminal. Leave false for commands with placeholders to fill in.
    property bool canOpen: false
    signal openRequested(string command)
    signal copied(string command)
    Layout.fillWidth: true
    implicitHeight: Math.max(56, body.implicitHeight + 2 * Leix.s4)

    TextEdit { id: clip; visible: false }
    function copy() {
        clip.text = command
        clip.selectAll()
        clip.copy()
        copyLabel.done = true
        resetTimer.restart()
        copied(command)
    }
    Timer { id: resetTimer; interval: 1600; onTriggered: copyLabel.done = false }

    RowLayout {
        id: body
        anchors.fill: parent
        anchors.leftMargin: Leix.s6 - 4
        anchors.rightMargin: Leix.s4
        spacing: Leix.s4
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                Layout.fillWidth: true
                text: row.command
                color: Leix.ink
                elide: Text.ElideRight
                font.family: Leix.fontMono
                font.pixelSize: Leix.mono.size
            }
            Text {
                Layout.fillWidth: true
                visible: row.description !== ""
                text: row.description
                color: Leix.inkMuted
                elide: Text.ElideRight
                font.family: Leix.fontUi
                font.pixelSize: Leix.bodySmall.size
            }
        }
        LeixButton {
            visible: row.canOpen
            kind: "quiet"
            compact: true
            iconName: "terminal"
            text: "Open in terminal"
            onClicked: row.openRequested(row.command)
        }
        LeixButton {
            id: copyLabel
            property bool done: false
            kind: "quiet"
            compact: true
            iconName: done ? "check" : "copy"
            text: done ? "Copied" : "Copy"
            Accessible.name: "Copy " + row.command
            onClicked: row.copy()
        }
    }
    Rectangle {
        visible: row.divider
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: Leix.s6 - 4
        height: 1
        color: Leix.edge
    }
}
