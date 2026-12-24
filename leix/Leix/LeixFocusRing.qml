// SPDX-License-Identifier: MIT
// The 2 px focus ring, 2 px outside its target, shown only for keyboard focus.
import QtQuick

ContinuousRect {
    id: ring
    property Item target: parent
    property bool show: false
    anchors.fill: target
    anchors.margins: -4
    radius: (target && target.radius !== undefined ? target.radius : Leix.radiusMd) + 4
    color: "transparent"
    borderColor: Leix.focus
    borderWidth: 2
    opacity: show ? 1 : 0
    visible: opacity > 0
    Behavior on opacity { NumberAnimation { duration: ring.show ? 90 : Leix.timeExit } }
}
