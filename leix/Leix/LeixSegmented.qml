// SPDX-License-Identifier: MIT
// A segmented choice. `model` is a list of strings; `currentIndex` is the choice.
import QtQuick
import QtQuick.Controls.Basic as T

ContinuousRect {
    id: seg
    property var model: []
    property int currentIndex: 0
    signal activated(int index)
    radius: Leix.radiusMd
    color: Leix.sheetSunken
    borderWidth: 1
    borderColor: Leix.edge
    implicitHeight: 36
    implicitWidth: row.implicitWidth + 8

    ContinuousRect {
        id: pill
        radius: Leix.radiusSm
        color: Leix.sheetRaised
        depth: "raised"
        y: 4
        height: seg.height - 8
        property Item cur: rep.count > seg.currentIndex ? rep.itemAt(seg.currentIndex) : null
        x: cur ? cur.x + 4 : 4
        width: cur ? cur.width : 0
        Behavior on x {
            enabled: !Leix.reducedMotion
            SpringAnimation { spring: Leix.springTravel.spring; damping: Leix.springTravel.damping }
        }
        Behavior on width {
            enabled: !Leix.reducedMotion
            SpringAnimation { spring: Leix.springTravel.spring; damping: Leix.springTravel.damping }
        }
    }
    Row {
        id: row
        x: 4
        anchors.verticalCenter: parent.verticalCenter
        Repeater {
            id: rep
            model: seg.model
            T.AbstractButton {
                height: seg.height - 8
                width: label.implicitWidth + 28
                focusPolicy: Qt.StrongFocus
                onClicked: { seg.currentIndex = index; seg.activated(index) }
                background: Item {}
                contentItem: Text {
                    id: label
                    text: modelData
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    color: seg.currentIndex === index ? Leix.ink : Leix.inkMuted
                    font.family: Leix.fontUi
                    font.pixelSize: Leix.label.size
                    font.weight: Font.DemiBold
                }
            }
        }
    }
}
