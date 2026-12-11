// SPDX-License-Identifier: MIT
// Overview: the system at a glance. No accent here; nothing to do but look.
import QtQuick
import QtQuick.Layouts
import Leix

LeixScrollPage {
    id: page
    property var info: null
    readonly property var snaps: info ? info.snapshots : null
    property string pending: (win.call("pending") || {}).name || ""

    Component.onCompleted: {
        win.start("overview", "", function(ok, d) { if (ok) page.info = d })
    }

    LeixPageHeader {
        title: "Overview"
        subtitle: "How this Wernix system is doing."
    }

    LeixBanner {
        visible: page.pending !== ""
        tone: "warning"
        title: "Booting into " + page.pending + " at the next restart"
        text: "Ortiplex keeps the current system as a snapshot first."
    }

    LeixListGroup {
        LeixListRow {
            iconName: "overview"
            title: "System"
            subtitle: page.info ? page.info.os : "Checking…"
        }
        LeixListRow {
            iconName: "snapshots"
            title: "Ortiplex service"
            subtitle: page.info === null ? "Checking…"
                    : page.info.daemon ? "Running. Snapshots and rollbacks are ready."
                    : page.info.daemonError === win.noService ? "Not running. Snapshots need it." : page.info.daemonError
            LeixBadge {
                visible: page.info !== null
                text: page.info && page.info.daemon ? "Running" : "Stopped"
                tone: page.info && page.info.daemon ? "success" : "warning"
            }
        }
        LeixListRow {
            iconName: "snapshots"
            title: "Snapshots"
            subtitle: page.snaps !== null
                      ? (page.snaps.length === 0 ? "None yet."
                         : page.snaps.length + (page.snaps.length === 1 ? " snapshot. Newest: " : " snapshots. Newest: ")
                           + page.snaps[page.snaps.length - 1])
                      : page.info !== null ? "Can't list them without the service." : "Checking…"
        }
        LeixListRow {
            iconName: "shell"
            title: "Wernix Shell"
            divider: false
            subtitle: page.info === null ? "Checking…" : page.info.shellRunning ? "Running." : "Not running."
            LeixBadge {
                visible: page.info !== null
                text: page.info && page.info.shellRunning ? "Running" : "Stopped"
                tone: page.info && page.info.shellRunning ? "success" : "neutral"
            }
        }
    }

    DaemonBanner { visible: page.info !== null && !page.info.daemon }

    TerminalCard {}
}
