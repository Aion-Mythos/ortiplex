// SPDX-License-Identifier: MIT
// The Ortiplex window: a sidebar of pages on the left, the page on the right.
import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import Leix
import org.wernix.ortiplex

Window {
    id: win
    width: 1180
    height: 780
    minimumWidth: 760
    minimumHeight: 520
    visible: true
    title: "Ortiplex"
    color: Leix.canvas

    // Ortiplex is a Wernix app, so its accent is Frost.
    Component.onCompleted: Leix.accent = "frost"

    Backend { id: backend }
    readonly property string noService: "the Ortiplex service isn't running"

    Rectangle { anchors.fill: parent; color: Leix.canvas }

    /// Quick call: returns the data, or shows the error and returns undefined.
    function call(method, arg) {
        const r = JSON.parse(backend.call(method, arg === undefined ? "" : String(arg)))
        if (!r.ok) {
            toast.show(r.error, "danger")
            return undefined
        }
        return r.data
    }
    /// Slow call: the answer goes to `cb(ok, dataOrError)`.
    property var _waiting: ({})
    function start(method, arg, cb) {
        const a = arg === undefined ? "" : String(arg)
        _waiting[method + "\u0001" + a] = cb
        backend.start(method, a)
    }
    Connections {
        target: backend
        function onDone(method, arg, result) {
            const key = method + "\u0001" + arg
            const cb = win._waiting[key]
            delete win._waiting[key]
            const r = JSON.parse(result)
            if (cb)
                cb(r.ok, r.ok ? r.data : r.error)
        }
    }
    function notify(text, tone) { toast.show(text, tone) }

    readonly property var pages: [
        { name: "Overview", icon: "overview", file: "OverviewPage.qml" },
        { name: "Snapshots", icon: "snapshots", file: "SnapshotsPage.qml" },
        { name: "Shell", icon: "shell", file: "ShellPage.qml" },
        { name: "Windows", icon: "windows", file: "WindowsPage.qml" },
        { name: "Capture and wallpaper", icon: "capture", file: "CapturePage.qml" },
        { name: "Commands", icon: "commands", file: "CommandsPage.qml" }
    ]
    property int current: {
        const want = Qt.application.arguments.indexOf("--page")
        if (want >= 0) {
            const n = Qt.application.arguments[want + 1]
            for (let i = 0; i < pages.length; i++)
                if (pages[i].name.toLowerCase().startsWith(String(n).toLowerCase()))
                    return i
        }
        return 0
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // ----- sidebar -----
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 248
            color: Leix.canvas
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: Leix.s5
                anchors.topMargin: Leix.s6
                spacing: 2
                Text {
                    Layout.leftMargin: Leix.s4
                    Layout.bottomMargin: Leix.s5
                    text: "Ortiplex"
                    color: Leix.ink
                    font.family: Leix.fontDisplay
                    font.pixelSize: Leix.title.size
                    font.weight: Font.DemiBold
                }
                Repeater {
                    model: win.pages
                    LeixNavItem {
                        text: modelData.name
                        iconName: modelData.icon
                        current: win.current === index
                        onClicked: win.current = index
                    }
                }
                Item { Layout.fillHeight: true }
                Text {
                    Layout.leftMargin: Leix.s4
                    Layout.fillWidth: true
                    text: "Apps install from the terminal."
                    color: Leix.inkFaint
                    wrapMode: Text.Wrap
                    font.family: Leix.fontUi
                    font.pixelSize: Leix.caption.size
                }
            }
            Rectangle {
                anchors.right: parent.right
                width: 1
                height: parent.height
                color: Leix.edge
            }
        }

        // ----- page -----
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Loader {
                id: pageLoader
                anchors.fill: parent
                source: win.pages[win.current].file
                // Leix page change: the new page rises a few pixels on the settle spring.
                onLoaded: { rise.y = 8; rise.y = 0; opacity = 0; opacity = 1 }
                transform: Translate { id: rise; Behavior on y { SpringAnimation { spring: Leix.springSettle.spring; damping: Leix.springSettle.damping } } }
                Behavior on opacity { NumberAnimation { duration: 140 } }
            }
        }
    }

    LeixToast { id: toast }

    // `--screenshot FILE` saves the window after it settles and quits (for docs and checks).
    Timer {
        readonly property int at: Qt.application.arguments.indexOf("--screenshot")
        running: at >= 0
        interval: 1800
        onTriggered: win.contentItem.grabToImage(function(r) {
            r.saveToFile(Qt.application.arguments[at + 1])
            Qt.quit()
        })
    }

    Shortcut { sequences: ["Ctrl+Q"]; onActivated: Qt.quit() }
    Shortcut { sequence: "Ctrl+PgDown"; onActivated: win.current = (win.current + 1) % win.pages.length }
    Shortcut { sequence: "Ctrl+PgUp"; onActivated: win.current = (win.current + win.pages.length - 1) % win.pages.length }
}
