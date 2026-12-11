// SPDX-License-Identifier: MIT
// Windows: resizer rules and special workspace apps. Edits config.json.
import QtQuick
import QtQuick.Layouts
import Leix

LeixScrollPage {
    id: page
    property var cfg: win.call("config")
    property var rules: cfg ? cfg.rules : []

    function saveRules(list) {
        const r = win.call("saveRules", JSON.stringify(list))
        if (r !== undefined) {
            page.cfg = win.call("config")
            win.notify("Saved. The resizer picks this up when it next starts.", "success")
            return true
        }
        return false
    }

    LeixPageHeader {
        title: "Windows"
        subtitle: "Size and place windows by their title, and choose the apps in each special workspace."
        LeixButton {
            kind: "accent"
            iconName: "plus"
            text: "Add rule"
            onClicked: ruleDialog.edit(-1)
        }
    }

    LeixSectionHeader {
        title: "Resizer rules"
        subtitle: "Matching windows get this size and these actions."
    }
    LeixListGroup {
        LeixListRow {
            visible: page.rules.length === 0
            title: "No rules"
            subtitle: "Add one to float, centre or pin a window."
            divider: false
        }
        Repeater {
            model: page.rules
            LeixListRow {
                title: modelData.name
                monoTitle: true
                subtitle: [modelData.matchType,
                           modelData.width !== "" || modelData.height !== "" ? modelData.width + " × " + modelData.height : "",
                           modelData.actions.join(", ")].filter(function(x) { return x !== "" }).join(" · ")
                divider: index < page.rules.length - 1
                LeixButton { compact: true; text: "Edit"; onClicked: ruleDialog.edit(index) }
                LeixButton {
                    compact: true
                    kind: "quiet"
                    iconName: "trash"
                    Accessible.name: "Remove rule " + modelData.name
                    onClicked: {
                        const list = page.rules.slice()
                        list.splice(index, 1)
                        page.saveRules(list)
                    }
                }
            }
        }
    }

    LeixSectionHeader {
        title: "Special workspaces"
        subtitle: "The apps that open when you toggle each workspace."
    }
    Repeater {
        model: page.cfg ? page.cfg.workspaces : []
        Column {
            id: wsCol
            Layout.fillWidth: true
            spacing: Leix.s3
            property var ws: modelData
            Text {
                text: ws.workspace
                color: Leix.inkMuted
                font.family: Leix.fontUi
                font.pixelSize: Leix.label.size
                font.weight: Font.DemiBold
                font.capitalization: Font.Capitalize
            }
            LeixListGroup {
                width: wsCol.width
                Repeater {
                    model: ws.apps
                    LeixListRow {
                        title: modelData.app
                        divider: index < ws.apps.length - 1
                        LeixSwitch {
                            checked: modelData.enabled
                            Accessible.name: modelData.app + " in " + ws.workspace
                            onToggled: {
                                const r = win.call("setToggle", JSON.stringify({ workspace: ws.workspace, app: modelData.app, on: checked }))
                                if (r === undefined)
                                    checked = !checked
                            }
                        }
                    }
                }
            }
        }
    }

    Text {
        Layout.fillWidth: true
        Layout.topMargin: Leix.s3
        text: page.cfg ? "Saved in " + page.cfg.configFile : ""
        color: Leix.inkFaint
        font.family: Leix.fontUi
        font.pixelSize: Leix.caption.size
    }

    LeixDialog {
        id: ruleDialog
        parent: win.contentItem
        property int index: -1
        title: index < 0 ? "Add a rule" : "Edit rule"
        function edit(i) {
            index = i
            const r = i >= 0 ? page.rules[i] : { name: "", matchType: "titleContains", width: "50%", height: "50%", actions: ["float", "center"] }
            nameField.text = r.name
            matchSeg.currentIndex = Math.max(0, page.cfg.matchTypes.indexOf(r.matchType))
            widthField.text = r.width
            heightField.text = r.height
            for (let k = 0; k < actionRep.count; k++)
                actionRep.itemAt(k).checked = r.actions.indexOf(page.cfg.actions[k]) >= 0
            problem.text = ""
            open()
        }
        function current() {
            const acts = []
            for (let k = 0; k < actionRep.count; k++)
                if (actionRep.itemAt(k).checked)
                    acts.push(page.cfg.actions[k])
            return { name: nameField.text, matchType: page.cfg.matchTypes[matchSeg.currentIndex],
                     width: widthField.text, height: heightField.text, actions: acts }
        }

        LeixTextField { id: nameField; Layout.fillWidth: true; mono: true; placeholderText: "Window title or pattern" }
        LeixSegmented {
            id: matchSeg
            model: ["Contains", "Exact", "Regex", "First title"]
        }
        RowLayout {
            spacing: Leix.s3
            LeixTextField { id: widthField; Layout.fillWidth: true; placeholderText: "Width, like 50%" }
            LeixTextField { id: heightField; Layout.fillWidth: true; placeholderText: "Height, like 54%" }
        }
        RowLayout {
            spacing: Leix.s5
            Repeater {
                id: actionRep
                model: page.cfg ? page.cfg.actions : []
                LeixCheck { text: modelData }
            }
        }
        Text {
            id: problem
            Layout.fillWidth: true
            visible: text !== ""
            color: Leix.danger
            wrapMode: Text.Wrap
            font.family: Leix.fontUi
            font.pixelSize: Leix.bodySmall.size
        }
        footer: [
            LeixButton { text: "Cancel"; kind: "quiet"; onClicked: ruleDialog.close() },
            LeixButton {
                text: "Save rule"
                kind: "accent"
                onClicked: {
                    const r = ruleDialog.current()
                    const check = win.call("checkRule", JSON.stringify(r))
                    if (check && check.problem) { problem.text = check.problem; return }
                    const list = page.rules.slice()
                    if (ruleDialog.index < 0) list.push(r)
                    else list[ruleDialog.index] = r
                    if (page.saveRules(list))
                        ruleDialog.close()
                }
            }
        ]
    }
}
