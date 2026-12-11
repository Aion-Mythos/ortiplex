// SPDX-License-Identifier: MIT
// 16 px stroke icons on a 16 x 16 grid, drawn at 1.5 px.
import QtQuick
import QtQuick.Shapes

Item {
    id: root
    property string name: ""
    property color color: Leix.ink
    property real size: 16
    implicitWidth: size
    implicitHeight: size

    readonly property var _paths: ({
        "overview": "M2 2h5v5H2z M9 2h5v5H9z M2 9h5v5H2z M9 9h5v5H9z",
        "snapshots": "M2 8a6 6 0 1 0 2-4.5 M2 2v3h3 M8 5v3l2 2",
        "shell": "M3.5 3h9A1.5 1.5 0 0 1 14 4.5v7a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5v-7A1.5 1.5 0 0 1 3.5 3z M2 6h12",
        "windows": "M2 2h7v7H2z M7 7h7v7H7z",
        "capture": "M2 5h2.5L6 3h4l1.5 2H14v8H2z M10.2 9a2.2 2.2 0 1 1-4.4 0a2.2 2.2 0 1 1 4.4 0",
        "commands": "M3 5l3 3-3 3 M8 11h5",
        "plus": "M8 3v10 M3 8h10",
        "copy": "M6 6h7v7H6z M10 6V3H3v7h3",
        "terminal": "M2 3h12v10H2z M4.5 6.5L6.5 8l-2 1.5 M8 10h3",
        "search": "M11 7a4 4 0 1 1-8 0a4 4 0 1 1 8 0 M10 10l4 4",
        "check": "M3 8.5l3 3 7-7",
        "close": "M4 4l8 8 M12 4l-8 8",
        "warning": "M8 2l6.5 12h-13z M8 6.5v3.5 M8 11.8v.4",
        "info": "M14 8a6 6 0 1 1-12 0a6 6 0 1 1 12 0 M8 7v4.5 M8 4.8v.4",
        "restart": "M13 8a5 5 0 1 1-1.5-3.5 M13 2v3h-3",
        "stop": "M4 4h8v8H4z",
        "trash": "M3 4.5h10 M6.5 4.5V3h3v1.5 M4.5 4.5l.7 8.5h5.6l.7-8.5",
        "folder": "M2 4.5V12.5h12V5.5H8L6.5 4H2z",
        "chevron": "M6 3.5L10.5 8 6 12.5",
        "back": "M10 3.5L5.5 8 10 12.5"
    })

    Shape {
        anchors.centerIn: parent
        width: 16
        height: 16
        scale: root.size / 16
        layer.enabled: true
        layer.samples: 4
        ShapePath {
            fillColor: "transparent"
            strokeColor: root.color
            strokeWidth: 1.5
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: root._paths[root.name] || "" }
        }
    }
}
