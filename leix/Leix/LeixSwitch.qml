// SPDX-License-Identifier: MIT
// On/off switch. The thumb travels on the bounce spring, the track fills with the accent.
import QtQuick
import QtQuick.Controls.Basic as T

T.AbstractButton {
    id: control
    checkable: true
    implicitWidth: 44
    implicitHeight: 28
    focusPolicy: Qt.StrongFocus
    hoverEnabled: true
    readonly property real radius: 14
    Accessible.role: Accessible.CheckBox
    Accessible.checked: checked

    background: ContinuousRect {
        radius: control.radius
        color: control.checked ? Leix.accentFill : Leix.sheetSunken
        borderWidth: control.checked ? 0 : 1
        borderColor: Leix.edgeStrong
        Behavior on color { ColorAnimation { duration: 120 } }
        LeixFocusRing { target: parent; show: control.visualFocus }
    }
    contentItem: Item {
        Rectangle {
            id: thumb
            width: control.down ? 24 : 20
            height: 20
            radius: 10
            y: (control.height - height) / 2
            x: control.checked ? control.width - width - 4 : 4
            color: control.checked ? Leix.inkOnAccent : Leix.inkMuted
            Behavior on x {
                enabled: !Leix.reducedMotion
                SpringAnimation { spring: Leix.springBounce.spring; damping: Leix.springBounce.damping }
            }
            Behavior on width {
                enabled: !Leix.reducedMotion
                SpringAnimation { spring: Leix.springQuick.spring; damping: Leix.springQuick.damping }
            }
        }
    }
}
