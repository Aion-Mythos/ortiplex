// SPDX-License-Identifier: MIT
// A modal dialog on a raised sheet over the scrim. Enters on the settle spring,
// leaves in 160 ms with no bounce.
import QtQuick
import QtQuick.Controls.Basic as T
import QtQuick.Templates as QT
import QtQuick.Layouts

T.Popup {
    id: dialog
    property string title: ""
    property string text: ""
    default property alias content: body.data
    property alias footer: foot.data
    modal: true
    focus: true
    anchors.centerIn: QT.Overlay.overlay
    width: Math.min(480, (parent ? parent.width : 480) - 2 * Leix.s7)
    padding: Leix.s6
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside

    QT.Overlay.modal: Rectangle {
        color: Leix.scrim
        Behavior on opacity { NumberAnimation { duration: Leix.timeExit } }
    }

    enter: Transition {
        ParallelAnimation {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 120 }
            SpringAnimation {
                property: "scale"; from: 0.94; to: 1
                spring: Leix.springSettle.spring; damping: Leix.springSettle.damping
            }
        }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; to: 0; duration: Leix.timeExit; easing.type: Easing.InCubic }
    }

    background: ContinuousRect {
        radius: Leix.radiusXl
        color: Leix.sheetRaised
        borderWidth: 1
        borderColor: Leix.edge
        depth: "raised"
    }

    contentItem: ColumnLayout {
        spacing: Leix.s5
        Text {
            Layout.fillWidth: true
            text: dialog.title
            color: Leix.ink
            wrapMode: Text.Wrap
            font.family: Leix.fontDisplay
            font.pixelSize: Leix.title.size
            font.weight: Font.DemiBold
        }
        Text {
            Layout.fillWidth: true
            visible: dialog.text !== ""
            text: dialog.text
            color: Leix.inkMuted
            wrapMode: Text.Wrap
            font.family: Leix.fontUi
            font.pixelSize: Leix.body.size
            lineHeight: Leix.body.line
            lineHeightMode: Text.FixedHeight
        }
        ColumnLayout { id: body; Layout.fillWidth: true; spacing: Leix.s4 }
        RowLayout {
            id: foot
            Layout.alignment: Qt.AlignRight
            Layout.topMargin: Leix.s3
            spacing: Leix.s3
        }
    }
}
