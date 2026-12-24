// SPDX-License-Identifier: MIT
// Leix's busy indicator: a row of square pixels that step in 70 ms frames,
// the one place Leix moves in hard steps on purpose.
import QtQuick

Row {
    id: bar
    property bool running: true
    property int count: 6
    property color color: Leix.accentInk
    property int frame: 0
    spacing: 3
    visible: running
    Repeater {
        model: bar.count
        Rectangle {
            width: 5
            height: 5
            color: bar.color
            opacity: Math.abs(index - (bar.frame % (bar.count + 2)) + 1) < 1 ? 1 : 0.22
        }
    }
    Timer {
        interval: Leix.timePixel
        repeat: true
        running: bar.running && bar.visible && !Leix.reducedMotion
        onTriggered: bar.frame++
    }
}
