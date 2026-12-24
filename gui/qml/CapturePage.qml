// SPDX-License-Identifier: MIT
// Capture and wallpaper: where files go, recording arguments, the wallpaper hook.
import QtQuick
import QtQuick.Layouts
import Leix

LeixScrollPage {
    id: page
    property var cfg: win.call("config")

    LeixPageHeader {
        title: "Capture and wallpaper"
        subtitle: "Where screenshots and recordings are saved, and what runs after a wallpaper change."
    }

    LeixSectionHeader { title: "Folders" }
    LeixListGroup {
        LeixListRow { iconName: "capture"; title: "Screenshots"; subtitle: page.cfg ? page.cfg.screenshotsDir : "" }
        LeixListRow { iconName: "capture"; title: "Recordings"; subtitle: page.cfg ? page.cfg.recordingsDir : "" }
        LeixListRow { iconName: "folder"; title: "Wallpapers"; subtitle: page.cfg ? page.cfg.wallpapersDir : ""; divider: false }
    }
    Text {
        Layout.fillWidth: true
        text: "Set ORTIPLEX_SCREENSHOTS_DIR, ORTIPLEX_RECORDINGS_DIR or ORTIPLEX_WALLPAPERS_DIR to move these."
        color: Leix.inkFaint
        wrapMode: Text.Wrap
        font.family: Leix.fontUi
        font.pixelSize: Leix.caption.size
    }

    LeixSectionHeader {
        title: "Recording"
        subtitle: "Extra arguments for wf-recorder, written as you'd type them in a terminal."
    }
    LeixTextField {
        id: argsField
        Layout.fillWidth: true
        mono: true
        placeholderText: "--codec libx264"
        text: page.cfg ? page.cfg.extraArgs.map(function(a) { return /[\s'"]/.test(a) ? "'" + a.replace(/'/g, "'\\''") + "'" : a }).join(" ") : ""
    }

    LeixSectionHeader {
        title: "After a wallpaper change"
        subtitle: "A command to run each time the wallpaper changes, for example to regenerate colours. Leave empty for none."
    }
    LeixTextField {
        id: hookField
        Layout.fillWidth: true
        mono: true
        placeholderText: "matugen image \"$WALLPAPER\""
        text: page.cfg ? page.cfg.postHook : ""
    }

    RowLayout {
        Layout.topMargin: Leix.s3
        Item { Layout.fillWidth: true }
        LeixButton {
            text: "Save"
            onClicked: {
                const r = win.call("saveCapture", JSON.stringify({ extraArgs: argsField.text, postHook: hookField.text }))
                if (r !== undefined) {
                    page.cfg = win.call("config")
                    win.notify("Saved.", "success")
                }
            }
        }
    }
}
