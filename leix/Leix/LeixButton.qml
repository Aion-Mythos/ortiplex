// SPDX-License-Identifier: MIT
// Buttons. One accent button per screen at most: the screen's main action.
//   kind: "accent" | "outline" | "quiet" | "danger"
import QtQuick
import QtQuick.Controls.Basic as T
import QtQuick.Layouts

T.AbstractButton {
    id: control
    property string kind: "outline"
    property string iconName: ""
    property bool compact: false
    readonly property real radius: Leix.radiusMd

    implicitHeight: compact ? 36 : 44
    implicitWidth: Math.max(implicitHeight, row.implicitWidth + (compact ? 28 : 40))
    focusPolicy: Qt.StrongFocus
    hoverEnabled: true
    Accessible.name: text

    readonly property color _fill: {
        if (kind === "accent") return down ? Leix.accentPress : Leix.accentFill
        if (kind === "danger") return down ? Qt.darker(Leix.danger, 1.08) : Leix.danger
        if (down) return Leix.sheetSunken
        if (hovered) return Leix.sheetRaised
        return "transparent"
    }
    readonly property color _ink: {
        if (!enabled) return Leix.inkFaint
        if (kind === "accent") return Leix.inkOnAccent
        if (kind === "danger") return Leix.inkOnDanger
        if (kind === "quiet") return Leix.accentInk
        return Leix.ink
    }

    // Leix press: shrink a little on the quick spring, come back on settle.
    scale: down ? 0.97 : 1
    Behavior on scale {
        enabled: !Leix.reducedMotion
        SpringAnimation {
            spring: control.down ? Leix.springQuick.spring : Leix.springSettle.spring
            damping: control.down ? Leix.springQuick.damping : Leix.springSettle.damping
        }
    }
    opacity: enabled ? 1 : 0.55

    background: ContinuousRect {
        radius: control.radius
        color: control._fill
        borderWidth: control.kind === "outline" ? 1 : 0
        borderColor: Leix.edgeStrong
        depth: control.kind === "accent" ? "raised" : "none"
        Behavior on color { ColorAnimation { duration: 90 } }
        LeixFocusRing { target: parent; show: control.visualFocus }
    }

    contentItem: Item {
        implicitWidth: row.implicitWidth
        implicitHeight: row.implicitHeight
        RowLayout {
            id: row
            anchors.centerIn: parent
            spacing: Leix.s3
            LeixIcon {
                visible: control.iconName !== ""
                name: control.iconName
                color: control._ink
            }
            Text {
                text: control.text
                visible: text !== ""
                color: control._ink
                font.family: Leix.fontUi
                font.pixelSize: Leix.label.size + 1
                font.weight: Font.DemiBold
            }
        }
    }
}
