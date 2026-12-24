// SPDX-License-Identifier: MIT
// Leix design tokens for Qt Quick. Values come from the Leix tokens.json
// (colour, type, space, radius, corner, spring, duration).
pragma Singleton
import QtQuick

QtObject {
    id: leix

    // ----- theme -----
    /// Dark first. Apps may bind this to a setting; LEIX_THEME=light flips the default.
    property bool dark: true
    /// The accent slot: "ember" (Overly, opix) or "frost" (Wernix apps: Wernix Shell, isu, Ortiplex, Quick).
    property string accent: "ember"
    /// Turns springs into instant changes, for people who ask for less motion.
    property bool reducedMotion: false

    // ----- colour -----
    readonly property color canvas: dark ? "#0c090a" : "#f7f3f4"
    readonly property color sheet: dark ? "#151212" : "#fefcfc"
    readonly property color sheetRaised: dark ? "#1e1b1b" : "#ffffff"
    readonly property color sheetSunken: dark ? "#070506" : "#eeeaeb"
    readonly property color edge: dark ? "#2e2a2b" : "#ddd7d8"
    readonly property color edgeStrong: dark ? "#706a6b" : "#8f898a"
    /// The 1 px top edge light of a dark-mode Laminate sheet (depth-sheet / depth-raised).
    readonly property color edgeLight: dark ? "#0fffffff" : "transparent"
    readonly property color edgeLightRaised: dark ? "#1affffff" : "transparent"
    readonly property color ink: dark ? "#efecec" : "#191516"
    readonly property color inkMuted: dark ? "#b8b3b4" : "#5f595a"
    readonly property color inkFaint: dark ? "#7e797a" : "#8a8586"

    readonly property color ember: dark ? "#be346d" : "#ad115c"
    readonly property color emberPress: dark ? "#aa1d5c" : "#93014c"
    readonly property color inkOnEmber: "#ffffff"
    readonly property color emberInk: dark ? "#f796ae" : "#a40b57"
    readonly property color emberWash: dark ? "#421325" : "#fee3e9"
    readonly property color inkOnEmberWash: dark ? "#fedfe5" : "#52102c"

    readonly property color frost: dark ? "#b7bdce" : "#586280"
    readonly property color frostPress: dark ? "#a2a9bd" : "#475070"
    readonly property color inkOnFrost: dark ? "#0c090a" : "#ffffff"
    readonly property color frostWash: dark ? "#23262f" : "#e4e7ef"

    readonly property color danger: dark ? "#f99c7c" : "#a24019"
    readonly property color inkOnDanger: dark ? "#0c090a" : "#ffffff"
    readonly property color dangerWash: dark ? "#3e1b0e" : "#fee5dc"
    readonly property color warning: dark ? "#e7b369" : "#895709"
    readonly property color warningWash: dark ? "#352206" : "#f9e8d2"
    readonly property color success: dark ? "#89cd9b" : "#15733c"
    readonly property color successWash: dark ? "#142d1b" : "#ddf1e1"
    readonly property color info: dark ? "#84c5e4" : "#166989"
    readonly property color infoWash: dark ? "#0f2a36" : "#dbeff9"
    readonly property color scrim: dark ? "#b3000000" : "#80191516"

    // The accent slot, resolved. Use these, not ember/frost, in shared components.
    readonly property bool frostAccent: accent === "frost"
    readonly property color accentFill: frostAccent ? frost : ember
    readonly property color accentPress: frostAccent ? frostPress : emberPress
    readonly property color inkOnAccent: frostAccent ? inkOnFrost : inkOnEmber
    readonly property color accentInk: frostAccent ? frost : emberInk
    readonly property color accentWash: frostAccent ? frostWash : emberWash
    readonly property color focus: accentInk

    function tone(name) {
        switch (name) {
        case "success": return { fg: success, bg: successWash }
        case "warning": return { fg: warning, bg: warningWash }
        case "danger": return { fg: danger, bg: dangerWash }
        case "info": return { fg: info, bg: infoWash }
        case "accent": return { fg: accentInk, bg: accentWash }
        default: return { fg: inkMuted, bg: sheetSunken }
        }
    }

    // ----- type -----
    // Leix fonts, with the system's own faces when one isn't installed.
    readonly property var _families: Qt.fontFamilies()
    function _has(f) { return _families.indexOf(f) >= 0 }
    readonly property string fontUi: _has("Inter") ? "Inter" : (_has("Inter Variable") ? "Inter Variable" : "sans-serif")
    readonly property string fontDisplay: _has("Space Grotesk") ? "Space Grotesk" : fontUi
    readonly property string fontMono: _has("JetBrains Mono") ? "JetBrains Mono" : "monospace"
    // size, line height, weight
    readonly property var display: ({ size: 48, line: 52, weight: Font.Medium })
    readonly property var headline: ({ size: 32, line: 40, weight: Font.Medium })
    readonly property var title: ({ size: 22, line: 28, weight: Font.DemiBold })
    readonly property var subtitle: ({ size: 17, line: 24, weight: Font.DemiBold })
    readonly property var body: ({ size: 15, line: 22, weight: Font.Normal })
    readonly property var bodySmall: ({ size: 13, line: 20, weight: Font.Normal })
    readonly property var label: ({ size: 13, line: 16, weight: Font.DemiBold })
    readonly property var caption: ({ size: 12, line: 16, weight: Font.Medium })
    readonly property var mono: ({ size: 14, line: 20, weight: Font.Normal })

    // ----- space (4 px grid) -----
    readonly property int s0: 0
    readonly property int s1: 2
    readonly property int s2: 4
    readonly property int s3: 8
    readonly property int s4: 12
    readonly property int s5: 16
    readonly property int s6: 24
    readonly property int s7: 32
    readonly property int s8: 48
    readonly property int s9: 64

    // ----- shape -----
    readonly property real radiusXs: 4
    readonly property real radiusSm: 8
    readonly property real radiusMd: 12
    readonly property real radiusLg: 20
    readonly property real radiusXl: 28
    /// Continuous corners blend 60% into each edge; the corner starts 1.6 x radius from the vertex.
    readonly property real cornerSmoothing: 0.6

    // ----- motion -----
    // Leix springs are damped springs with mass 1 (stiffness k, damping ratio z).
    // Qt's SpringAnimation counts in its own units, so these were fitted by
    // measuring Qt 6.4: spring = k / 110, damping = 0.02256 * z * sqrt(k).
    // Measured: ignite 0% overshoot, settles in ~240 ms; bounce ~6% overshoot.
    readonly property var springIgnite: ({ spring: 12.73, damping: 0.844 })  // k 1400, z 1
    readonly property var springQuick: ({ spring: 8.18, damping: 0.609 })    // k 900,  z 0.9
    readonly property var springSettle: ({ spring: 4.55, damping: 0.404 })   // k 500,  z 0.8
    readonly property var springTravel: ({ spring: 2.73, damping: 0.352 })   // k 300,  z 0.9
    readonly property var springBounce: ({ spring: 5.45, damping: 0.359 })   // k 600,  z 0.65
    readonly property int timeExit: 160
    readonly property int timePixel: 70

    Component.onCompleted: {
        const t = Qt.application.arguments.indexOf("--light") >= 0
        if (t)
            dark = false
    }
}
