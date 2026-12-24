// SPDX-License-Identifier: MIT
// A text field set into a sunken well. Set `search: true` for a search well.
import QtQuick
import QtQuick.Controls.Basic as T

T.TextField {
    id: control
    property bool search: false
    property bool mono: false
    property bool invalid: false
    readonly property real radius: Leix.radiusMd
    implicitHeight: 44
    leftPadding: search ? 40 : Leix.s4 + 2
    rightPadding: Leix.s4 + 2
    color: Leix.ink
    placeholderTextColor: Leix.inkFaint
    selectionColor: Leix.accentWash
    selectedTextColor: Leix.ink
    font.family: mono ? Leix.fontMono : Leix.fontUi
    font.pixelSize: mono ? Leix.mono.size : Leix.body.size
    verticalAlignment: TextInput.AlignVCenter

    background: ContinuousRect {
        radius: control.radius
        color: Leix.sheetSunken
        borderWidth: 1
        borderColor: control.invalid ? Leix.danger
                   : control.activeFocus ? Leix.focus : Leix.edge
        LeixIcon {
            visible: control.search
            name: "search"
            color: Leix.inkFaint
            x: 14
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}
