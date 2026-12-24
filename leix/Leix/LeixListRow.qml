// SPDX-License-Identifier: MIT
// One row of a boxed list: a title, an optional muted line, and trailing controls.
import QtQuick
import QtQuick.Layouts

Item {
    id: row
    property string title: ""
    property string subtitle: ""
    property bool monoTitle: false
    property bool divider: true
    property string iconName: ""
    property bool highlighted: false
    default property alias trailing: trail.data
    Layout.fillWidth: true
    implicitHeight: Math.max(row.subtitle !== "" ? 72 : 56, body.implicitHeight + 2 * Leix.s4)

    Rectangle {
        anchors.fill: parent
        color: Leix.sheetRaised
        opacity: row.highlighted ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 120 } }
    }

    RowLayout {
        id: body
        anchors.fill: parent
        anchors.leftMargin: Leix.s6 - 4
        anchors.rightMargin: Leix.s6 - 4
        spacing: Leix.s4

        LeixIcon {
            visible: row.iconName !== ""
            name: row.iconName
            color: Leix.inkMuted
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                Layout.fillWidth: true
                text: row.title
                color: Leix.ink
                elide: Text.ElideRight
                font.family: row.monoTitle ? Leix.fontMono : Leix.fontUi
                font.pixelSize: row.monoTitle ? Leix.mono.size : Leix.body.size
                font.weight: row.monoTitle ? Font.Normal : Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                visible: row.subtitle !== ""
                text: row.subtitle
                color: Leix.inkMuted
                wrapMode: Text.Wrap
                font.family: Leix.fontUi
                font.pixelSize: Leix.bodySmall.size
                lineHeight: Leix.bodySmall.line
                lineHeightMode: Text.FixedHeight
            }
        }
        RowLayout {
            id: trail
            spacing: Leix.s3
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
