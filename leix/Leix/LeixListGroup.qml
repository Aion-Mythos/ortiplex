// SPDX-License-Identifier: MIT
// A boxed list: one sheet with rows separated by hairlines. Put LeixListRow (or
// any Item with a `divider` property) inside.
import QtQuick
import QtQuick.Layouts

ContinuousRect {
    id: group
    default property alias rows: column.data
    radius: Leix.radiusLg
    color: Leix.sheet
    borderWidth: 1
    borderColor: Leix.edge
    depth: "sheet"
    implicitHeight: column.implicitHeight + 2
    Layout.fillWidth: true

    ColumnLayout {
        id: column
        x: 1
        y: 1
        width: parent.width - 2
        spacing: 0
    }
}
