// SPDX-License-Identifier: MIT
// A Laminate sheet: a box with continuous corners, an optional 1 px edge,
// and, in dark mode, the faint top edge light that marks it as raised.
import QtQuick
import QtQuick.Shapes
import "corner.js" as Corner

Item {
    id: root
    property real radius: Leix.radiusMd
    property color color: Leix.sheet
    property color borderColor: "transparent"
    property real borderWidth: 0
    /// "none", "sheet" or "raised": the dark-mode top edge light.
    property string depth: "none"

    readonly property string _path: Corner.path(borderWidth / 2, borderWidth / 2,
                                                width - borderWidth, height - borderWidth,
                                                radius, Leix.cornerSmoothing)

    Shape {
        anchors.fill: parent
        layer.enabled: true
        layer.samples: 4
        layer.smooth: true
        ShapePath {
            fillColor: root.color
            strokeColor: root.borderWidth > 0 ? root.borderColor : "transparent"
            strokeWidth: root.borderWidth > 0 ? root.borderWidth : -1
            PathSvg { path: root._path }
        }
    }

    Rectangle {
        visible: root.depth !== "none" && Leix.dark
        x: root.radius * 1.2
        width: Math.max(0, parent.width - 2 * x)
        y: root.borderWidth
        height: 1
        color: root.depth === "raised" ? Leix.edgeLightRaised : Leix.edgeLight
    }
}
