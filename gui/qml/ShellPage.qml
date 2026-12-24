// SPDX-License-Identifier: MIT
// Shell: is Wernix Shell running, restart or stop it, read its log.
import QtQuick
import QtQuick.Layouts
import Leix

LeixScrollPage {
    id: page
    property var running: null
    property string error: ""
    property string log: ""
    property bool busy: false

    function refresh() {
        win.start("shellStatus", "", function(ok, d) {
            page.running = ok ? d.running : false
            page.error = ok ? "" : d
        })
        win.start("shellLog", "", function(ok, d) { page.log = ok ? d : "" })
    }
    Component.onCompleted: refresh()
    Timer { interval: 4000; repeat: true; running: true; onTriggered: page.refresh() }

    LeixPageHeader {
        title: "Shell"
        subtitle: "Wernix Shell draws your bar, launcher and notifications."
        LeixButton {
            kind: "accent"
            iconName: "restart"
            text: page.running ? "Restart shell" : "Start shell"
            enabled: !page.busy
            onClicked: {
                page.busy = true
                win.start("shellRestart", "", function(ok, d) {
                    page.busy = false
                    win.notify(ok ? "Wernix Shell restarted." : d, ok ? "success" : "danger")
                    page.refresh()
                })
            }
        }
    }

    LeixListGroup {
        LeixListRow {
            iconName: "shell"
            title: "Wernix Shell"
            subtitle: page.error !== "" ? "Can't check it: " + page.error
                    : page.running === null ? "Checking…" : page.running ? "Running." : "Not running."
            divider: false
            LeixPixelProgress { running: page.busy }
            LeixBadge {
                visible: page.running !== null
                text: page.running ? "Running" : "Stopped"
                tone: page.running ? "success" : "neutral"
            }
            LeixButton {
                visible: page.running === true
                compact: true
                iconName: "stop"
                text: "Stop"
                enabled: !page.busy
                onClicked: stopDialog.open()
            }
        }
    }

    LeixSectionHeader {
        title: "Log"
        subtitle: "The shell's recent output. Image cache warnings are hidden."
    }
    LeixLogView {
        Layout.preferredHeight: 360
        text: page.log
        emptyText: "No log yet."
    }

    LeixDialog {
        id: stopDialog
        parent: win.contentItem
        title: "Stop Wernix Shell?"
        text: "Your bar, launcher and notifications go away until you start it again."
        footer: [
            LeixButton { text: "Cancel"; kind: "quiet"; onClicked: stopDialog.close() },
            LeixButton {
                text: "Stop shell"
                kind: "danger"
                onClicked: {
                    stopDialog.close()
                    page.busy = true
                    win.start("shellKill", "", function(ok, d) {
                        page.busy = false
                        win.notify(ok ? "Wernix Shell stopped." : d, ok ? "neutral" : "danger")
                        page.refresh()
                    })
                }
            }
        ]
    }
}
