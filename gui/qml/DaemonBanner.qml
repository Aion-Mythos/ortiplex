// SPDX-License-Identifier: MIT
// Shown when the root service isn't running, with the command that starts it.
import QtQuick
import QtQuick.Layouts
import Leix

ColumnLayout {
    Layout.fillWidth: true
    spacing: Leix.s3
    LeixBanner {
        tone: "warning"
        title: "The Ortiplex service isn't running"
        text: "Snapshots need it. Start it once from a terminal and it comes back on every boot."
    }
    LeixListGroup {
        LeixCommandRow {
            command: "sudo systemctl enable --now ortiplexd"
            divider: false
            onCopied: win.notify("Copied. Run it in a terminal.", "success")
        }
    }
}
