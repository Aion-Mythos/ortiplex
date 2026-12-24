// SPDX-License-Identifier: MIT
// A small check box with a label.
import QtQuick
import QtQuick.Controls.Basic as T
import QtQuick.Layouts

T.AbstractButton {
    id: control
    checkable: true
    focusPolicy: Qt.StrongFocus
    implicitHeight: 32
    implicitWidth: row.implicitWidth
    readonly property real radius: Leix.radiusXs

    contentItem: RowLayout {
        id: row
        spacing: Leix.s3
        ContinuousRect {
            Layout.preferredWidth: 18
            Layout.preferredHeight: 18
            radius: Leix.radiusXs + 1
            color: control.checked ? Leix.accentFill : "transparent"
            borderWidth: control.checked ? 0 : 1.5
            borderColor: Leix.edgeStrong
            LeixIcon {
                anchors.centerIn: parent
                name: "check"
                size: 14
                color: Leix.inkOnAccent
                visible: control.checked
            }
            LeixFocusRing { target: parent; show: control.visualFocus }
        }
        Text {
            text: control.text
            color: Leix.ink
            font.family: Leix.fontUi
            font.pixelSize: Leix.bodySmall.size
        }
    }
    background: Item {}
}
