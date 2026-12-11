// SPDX-License-Identifier: MIT
// One item in a sidebar. The current item sits on a raised sheet.
import QtQuick
import QtQuick.Controls.Basic as T
import QtQuick.Layouts

T.AbstractButton {
    id: control
    property string iconName: ""
    property bool current: false
    readonly property real radius: Leix.radiusMd
    implicitHeight: 44
    focusPolicy: Qt.StrongFocus
    hoverEnabled: true
    Layout.fillWidth: true
    Accessible.role: Accessible.PageTab
    Accessible.selected: current

    background: ContinuousRect {
        radius: control.radius
        color: control.current ? Leix.sheetRaised
             : control.hovered ? Leix.sheet : "transparent"
        depth: control.current ? "raised" : "none"
        Behavior on color { ColorAnimation { duration: 90 } }
        LeixFocusRing { target: parent; show: control.visualFocus }
    }
    contentItem: RowLayout {
        spacing: Leix.s4
        anchors.leftMargin: Leix.s4
        LeixIcon {
            Layout.leftMargin: Leix.s4
            name: control.iconName
            color: control.current ? Leix.ink : Leix.inkMuted
        }
        Text {
            Layout.fillWidth: true
            text: control.text
            elide: Text.ElideRight
            color: control.current ? Leix.ink : Leix.inkMuted
            font.family: Leix.fontUi
            font.pixelSize: Leix.body.size - 1
            font.weight: control.current ? Font.DemiBold : Font.Medium
        }
    }
}
