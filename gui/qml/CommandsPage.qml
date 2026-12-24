// SPDX-License-Identifier: MIT
// Commands: the cheat sheet, searchable. Package commands can only be copied.
import QtQuick
import QtQuick.Layouts
import Leix

LeixScrollPage {
    id: page
    property var sections: win.call("cheat") || []
    property string query: ""

    function matches(e) {
        const q = query.trim().toLowerCase()
        return q === "" || e.command.toLowerCase().indexOf(q) >= 0 || e.description.toLowerCase().indexOf(q) >= 0
    }
    function filtered(s) { return s.entries.filter(matches) }

    LeixPageHeader {
        title: "Commands"
        subtitle: "Everything ortiplex does from a terminal. Package commands can only be copied, to run yourself."
    }

    LeixTextField {
        Layout.fillWidth: true
        search: true
        placeholderText: "Search commands"
        onTextChanged: page.query = text
        Component.onCompleted: forceActiveFocus()
    }

    Repeater {
        model: page.sections
        // A plain Column, not a ColumnLayout: nested layouts inside a Repeater
        // keep stale heights for wrapped text in Qt 6.4.
        Column {
            id: sec
            Layout.fillWidth: true
            spacing: Leix.s3
            topPadding: index > 0 ? Leix.s4 : 0
            property var rows: page.filtered(modelData)
            visible: rows.length > 0
            LeixSectionHeader {
                width: sec.width
                title: modelData.title
                subtitle: modelData.title === "Packages" ? "These download or install, so they stay in the terminal." : ""
            }
            LeixListGroup {
                width: sec.width
                Repeater {
                    model: sec.rows
                    LeixCommandRow {
                        command: modelData.command
                        description: modelData.description
                        canOpen: modelData.run !== null && modelData.run !== undefined
                        divider: index < sec.rows.length - 1
                        onCopied: win.notify("Copied. Paste it in a terminal to run it.", "success")
                        onOpenRequested: {
                            const r = win.call("openInTerminal", modelData.run)
                            if (r !== undefined)
                                win.notify("Opened in " + r.terminal + ".", "success")
                        }
                    }
                }
            }
        }
    }

    Text {
        Layout.fillWidth: true
        visible: page.sections.every(function(s) { return page.filtered(s).length === 0 })
        text: "No command matches “" + page.query + "”."
        color: Leix.inkMuted
        font.family: Leix.fontUi
        font.pixelSize: Leix.body.size
    }
}
