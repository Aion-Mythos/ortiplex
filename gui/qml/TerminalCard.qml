// SPDX-License-Identifier: MIT
// "Apps and packages stay in the terminal": package commands to copy. These
// rows have no run button; downloading only happens from the command line.
import QtQuick
import QtQuick.Layouts
import Leix

ColumnLayout {
    id: card
    Layout.fillWidth: true
    spacing: Leix.s4
    property var rows: win.call("terminalCard") || []

    LeixSectionHeader {
        title: "Apps and packages stay in the terminal"
        subtitle: "Ortiplex downloads only from the command line. Copy a command and run it there."
    }
    LeixListGroup {
        Repeater {
            model: card.rows
            LeixCommandRow {
                command: modelData.command
                description: modelData.description
                divider: index < card.rows.length - 1
                onCopied: win.notify("Copied. Paste it in a terminal to run it.", "success")
            }
        }
    }
}
