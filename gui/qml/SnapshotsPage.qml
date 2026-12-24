// SPDX-License-Identifier: MIT
// Snapshots: take one, or pick one to boot into at the next restart.
import QtQuick
import QtQuick.Layouts
import Leix

LeixScrollPage {
    id: page
    property var snaps: null
    property string error: ""
    property bool busy: false
    property string pending: (win.call("pending") || {}).name || ""

    function refresh() {
        busy = true
        win.start("snapshots", "", function(ok, d) {
            page.busy = false
            if (ok) { page.snaps = d; page.error = "" }
            else { page.snaps = null; page.error = d }
        })
    }
    Component.onCompleted: refresh()

    LeixPageHeader {
        title: "Snapshots"
        subtitle: "Save the system as it is now, or pick one to boot into at the next restart."
        LeixButton {
            kind: "accent"
            iconName: "plus"
            text: "Take snapshot"
            enabled: page.error === ""
            onClicked: { nameField.text = ""; takeDialog.open() }
        }
    }

    LeixBanner {
        visible: page.pending !== ""
        tone: "warning"
        title: "Booting into " + page.pending + " at the next restart"
        text: "The system you're using now is kept as a snapshot before the switch. Pick another snapshot to change it."
    }

    DaemonBanner { visible: page.error === win.noService }
    LeixBanner {
        visible: page.error !== "" && page.error !== win.noService
        tone: "danger"
        title: "Can't list snapshots"
        text: page.error
    }

    LeixPixelProgress { running: page.busy && page.snaps === null }

    LeixListGroup {
        visible: page.snaps !== null
        LeixListRow {
            visible: page.snaps !== null && page.snaps.length === 0
            title: "No snapshots yet"
            subtitle: "Take one before a big change, so you can come back to it."
            divider: false
        }
        Repeater {
            model: page.snaps ? page.snaps.slice().reverse() : []
            LeixListRow {
                title: modelData
                monoTitle: true
                subtitle: index === 0 ? "Newest" : ""
                divider: index < page.snaps.length - 1
                highlighted: modelData === page.pending
                LeixBadge {
                    visible: modelData === page.pending
                    text: "Boots next"
                    tone: "success"
                }
                LeixButton {
                    visible: modelData !== page.pending
                    compact: true
                    text: "Boot into this"
                    onClicked: { bootDialog.target = modelData; bootDialog.open() }
                }
            }
        }
    }

    TerminalCard {}

    LeixDialog {
        id: takeDialog
        parent: win.contentItem
        title: "Take a snapshot"
        text: "Give it a name you'll recognise later, like before-update."
        LeixTextField {
            id: nameField
            Layout.fillWidth: true
            mono: true
            placeholderText: "before-update"
            invalid: text !== "" && !win.call("validName", text)
            onAccepted: if (takeBtn.enabled) takeBtn.clicked()
        }
        Text {
            Layout.fillWidth: true
            visible: nameField.invalid
            text: "Use up to 64 letters, digits, dots, dashes or underscores, not starting with a dot or dash."
            color: Leix.danger
            wrapMode: Text.Wrap
            font.family: Leix.fontUi
            font.pixelSize: Leix.bodySmall.size
        }
        footer: [
            LeixButton { text: "Cancel"; kind: "quiet"; onClicked: takeDialog.close() },
            LeixButton {
                id: takeBtn
                text: "Take snapshot"
                kind: "accent"
                enabled: nameField.text !== "" && !nameField.invalid && !page.busy
                onClicked: {
                    const name = nameField.text
                    page.busy = true
                    takeDialog.close()
                    win.start("takeSnapshot", name, function(ok, d) {
                        page.busy = false
                        win.notify(ok ? "Saved snapshot " + name + "." : d, ok ? "success" : "danger")
                        page.refresh()
                    })
                }
            }
        ]
    }

    LeixDialog {
        id: bootDialog
        property string target: ""
        parent: win.contentItem
        title: "Boot into " + target + " at the next restart?"
        text: "Nothing changes until you restart. The system you're using now is kept as its own snapshot, so you can come back."
        footer: [
            LeixButton { text: "Cancel"; kind: "quiet"; onClicked: bootDialog.close() },
            LeixButton {
                text: "Boot into this"
                kind: "accent"
                onClicked: {
                    const name = bootDialog.target
                    bootDialog.close()
                    page.busy = true
                    win.start("fallback", name, function(ok, d) {
                        page.busy = false
                        if (ok) {
                            page.pending = name
                            win.notify(name + " boots at the next restart.", "success")
                        } else {
                            win.notify(d, "danger")
                        }
                    })
                }
            }
        ]
    }
}
