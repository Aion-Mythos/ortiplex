// SPDX-License-Identifier: MIT
// Read-only mono text in a sunken well, for logs.
import QtQuick
import QtQuick.Controls.Basic as T
import QtQuick.Layouts

ContinuousRect {
    id: well
    property string text: ""
    property string emptyText: "Nothing here yet."
    radius: Leix.radiusLg
    color: Leix.sheetSunken
    borderWidth: 1
    borderColor: Leix.edge
    Layout.fillWidth: true

    T.ScrollView {
        id: view
        anchors.fill: parent
        anchors.margins: Leix.s5
        clip: true
        T.TextArea {
            readOnly: true
            selectByMouse: true
            text: well.text !== "" ? well.text : well.emptyText
            color: well.text !== "" ? Leix.ink : Leix.inkFaint
            wrapMode: Text.WrapAnywhere
            font.family: Leix.fontMono
            font.pixelSize: Leix.mono.size - 1
            background: null
            padding: 0
            selectionColor: Leix.accentWash
            selectedTextColor: Leix.ink
        }
    }
}
