# Leix for Qt Quick

The Leix design system as a QML module, shared by Wernix apps (Ortiplex now,
opix later). Import it with `import Leix` after adding this folder (or
`qrc:/leix` when it is compiled in) to the engine's import paths.

- `Leix` (singleton): colour, type, space, radius and motion tokens. Set
  `Leix.accent` to `"ember"` or `"frost"`; Wernix apps use Frost. `Leix.dark`
  picks the theme, dark by default; `--light` on the command line flips it.
- Springs: Qt's `SpringAnimation` counts in its own units, so the Leix springs
  (stiffness and damping ratio, mass 1) were fitted by measuring Qt 6.4:
  `spring = k / 110`, `damping = 0.02256 × ζ × √k`. Use `Leix.springSettle`
  and friends rather than raw numbers. Exits are 160 ms and never bounce.
- `ContinuousRect` draws Leix's continuous corners (smoothing 0.6) and the
  dark-mode top edge light; every other component is built on it.
- Components: `LeixButton`, `LeixSwitch`, `LeixCheck`, `LeixSegmented`,
  `LeixTextField`, `LeixListGroup`, `LeixListRow`, `LeixCommandRow`,
  `LeixBadge`, `LeixBanner`, `LeixDialog`, `LeixToast`, `LeixNavItem`,
  `LeixPageHeader`, `LeixSectionHeader`, `LeixPixelProgress`, `LeixLogView`,
  `LeixScrollPage`, `LeixIcon`, `LeixFocusRing`.

Fonts: Space Grotesk, Inter and JetBrains Mono when installed, otherwise the
system's sans and monospace faces.
