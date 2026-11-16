# ortiplex v1 — design

Date: 2026-11-17
Status: draft, awaiting approval

## What it is and why

ortiplex is the system manager for **Wernix OS**, an Arch-based distro for power users (Hyprland desktop "Wernix Shell", installer "isu"). It was previously called vsm. It is a single command-line tool that does two jobs:

1. **Package and system basics** — a simple front end over pacman/yay, so users type `ortiplex install firefox` instead of remembering pacman flags.
2. **Shell backend** — Wernix Shell is a hard fork of Caelestia Shell, which relies on the Python `caelestia` CLI for screenshots, recording, wallpaper, clipboard, etc. ortiplex replaces that CLI so Wernix OS ships one native tool and no Caelestia CLI.

The owner wants v1 to "handle only basic things for now". Feature ideas from the old vsm plan (boot, ai, security, wwnt, oi) wait for a later version. `rai` (recovery AI) is dropped entirely.

## Goals (v1)

- Package commands: `install`, `remove`, `search`, `update`.
- `get` for desktops and UI pieces (e.g. `ortiplex get plasma`).
- `cheat`: prints every command with a one-line example.
- Rust ports of the Caelestia CLI commands Wernix Shell and the Hyprland keybinds use: `shell`, `toggle`, `screenshot`, `record`, `clipboard`, `emoji`, `wallpaper`, `resizer`. Same flags and behaviour as the Python originals unless noted below.
- Wernix Shell's QML and the Hyprland config call `ortiplex ...` instead of `caelestia ...`.

## Non-goals (v1)

- Colours/themes. No `scheme` command, no colour extraction from wallpapers, no recolouring apps. Colours move into Wernix Shell itself (QML), which is a **separate project** designed after this one.
- Caelestia's `install` / `update` (dotfiles installer). isu installs dotfiles.
- Plugins or an SDK. Every feature is built in.
- boot, ai, security, wwnt, oi features. rai is cancelled.
- Its own AUR implementation. yay does AUR work.
- GUI. CLI only.

## Anti-goals (failure even if it works)

- Running as root or wrapping everything in sudo itself. yay refuses to run as root; ortiplex runs as the user and lets pacman/yay ask for sudo.
- Hiding what is happening. Package commands show yay's own output so power users can see exactly what runs.
- Growing into a sprawling tool. Keep it small and simple; the owner explicitly chose minimal over extensible.
- Leaving a half-renamed system where the shell still calls `caelestia` somewhere and silently breaks.

## Constraints

- Language: **Rust**, matching isu. One static binary, `/usr/bin/ortiplex`.
- Target: Arch Linux / Wernix OS, Hyprland, Wayland, UEFI. yay and Chaotic-AUR are always present (isu installs them).
- Runtime tools ortiplex shells out to (same as Caelestia CLI): `yay`, `pacman`, `qs` (Quickshell), `grim`, `slurp`, `swappy`, `wl-clipboard` (`wl-copy`), `cliphist`, `fuzzel`, `gpu-screen-recorder`, `libnotify` (`notify-send`). These are package dependencies of ortiplex.
- Talks to Hyprland over its IPC socket (`$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock`, `.socket2.sock` for events), like the Python CLI. Must support both Hyprland config styles the Python CLI supports (classic dispatchers and the Lua config dispatch syntax; detect via `status` → `configProvider == "lua"`).

## Approaches considered

For the shell-backend half, three ways were considered:

1. **Rewrite in Rust, rename the shell's calls** — *chosen.* Port each command into ortiplex and change Wernix Shell QML + Hyprland binds from `caelestia` to `ortiplex`. No Python, no leftover Caelestia name; fits the renaming already happening in the fork.
2. Rewrite in Rust, install a `caelestia` alias pointing at ortiplex so the shell code doesn't change. Less editing, but the old name lives on in the system.
3. Wrap the Python tool (ortiplex forwards to `caelestia ...`). Fastest, but Python stays and ortiplex doesn't really own anything.

For colours, the owner chose to move colour work into the shell (QML) rather than keep the Python CLI for colours or port colours into ortiplex. That keeps themes out of ortiplex.

For AUR: use yay underneath (chosen) vs. pacman-only vs. own AUR code.

## Command reference (v1)

### Package commands (thin wrappers over yay)

| Command | Runs | Notes |
|---|---|---|
| `ortiplex install <pkg>...` | `yay -S <pkg>...` | repo + AUR |
| `ortiplex remove <pkg>...` | `yay -Rns <pkg>...` | removes unneeded deps and config backups too |
| `ortiplex search <term>` | `yay -Ss <term>` | |
| `ortiplex update` | `yay -Syu` | whole system incl. AUR |

All pass through yay's interactive prompts and output unchanged (inherit stdio). Exit code = yay's exit code. A `-y/--yes` flag passes `--noconfirm`. If run as root, refuse with a clear message.

### `ortiplex get <thing>`

Installs a desktop or UI component as a named bundle. A built-in table maps names to package lists and an optional post-install note. v1 bundles (initial list is the builder's/owner's to fill; at minimum):

- `plasma` — KDE Plasma desktop.
- `wernixshell` — Wernix Shell and its dependencies.

`ortiplex get` with no argument lists available bundles. `get` = UI components, `install` = individual packages; this split is deliberate.

### `ortiplex cheat`

Prints all commands grouped (Packages / Desktop / Shell), each with one example line. The text lives in the repository as a single file compiled into the binary, so the cheat sheet and the repo stay in sync.

### Shell-backend commands (ports of Caelestia CLI)

Ported from caelestia-dots/cli (Python). Keep flags identical so the QML changes are just the program name.

- **`shell [message...]`** `-d/--daemon` `-r/--restart` `-s/--show` `-l/--log` `-k/--kill` `--log-rules RULES` — start/message/kill Wernix Shell via `qs -c <config> ...`. The Quickshell config name is a constant (Caelestia uses `caelestia`; the fork's name is whatever Wernix Shell's config dir is called). Keep the Python logic for kill: ask each instance to exit, wait 5 s, then SIGKILL, fail if still running after 2 s. Keep the log filter that hides the imagecache "Cannot open" noise.
- **`toggle <workspace>`** — toggle a Hyprland special workspace; for known workspaces (communication, music, sysmon, todo) spawn the app if missing and move matching windows in. Defaults come from the Python CLI's table; user overrides deep-merge from the config file's `toggles` key. `toggle specialws` toggles the focused monitor's current special workspace.
- **`screenshot`** `-r/--region [GEOM]` `-f/--freeze` — no region: grim the focused monitor, copy to clipboard, cache, notify with Open/Save actions (Open → swappy, Save → move to Screenshots dir). `-r` with no value asks the shell to open its picker (`qs ... ipc call picker open|openFreeze`); `-r GEOM` grabs that region and opens swappy.
- **`record`** `-r/--region [GEOM]` `-s/--sound` `-p/--pause` `-c/--clipboard` — toggle gpu-screen-recorder (start if not running, stop if running); `-p` sends SIGUSR2. Frame rate = focused monitor refresh rate (or max of monitors the region touches). Region via slurp if no geometry. Notifications match the Python behaviour (started / failed / stopped with Watch/Open/Delete actions). `record.extraArgs` from config are appended.
- **`clipboard`** `-d/--delete` — cliphist list → fuzzel dmenu → decode + wl-copy (or cliphist delete).
- **`emoji`** `-p/--picker` `-f/--fetch` — picker via fuzzel over a local emoji+Nerd Font glyph list; `--fetch` refreshes that list from emojibase and nerd-fonts glyphnames.json (same URLs as the Python CLI).
- **`wallpaper`** `-f/--file PATH` `-r/--random [DIR]` `-n/--no-filter` `-t/--threshold N` (default 0.8) — set a wallpaper or pick a random valid one from the wallpapers dir, filtered by size relative to the largest monitor unless `-n`. Writes the current path and a `current` symlink plus a thumbnail into ortiplex's state dir, which the shell watches. **Removed vs Python:** `-p/--print` (colour scheme output) and `-N/--no-smart` (auto light/dark) because colours are out of scope. With no flags, prints the current wallpaper path.
- **`resizer`** `-d/--daemon`, or one-shot `pattern match_type width height actions` (`active` / `pip` special patterns) — window rules daemon listening on Hyprland's event socket; default rules from the Python CLI (Bitwarden float+center, picture-in-picture → pip); user rules from config `resizer.rules`. Rate-limit per window as the Python version does.

### Global

- `-h/--help`, `-v/--version` (the shell's About page reads the version).

## Files and paths

ortiplex uses its own names instead of `caelestia`:

- Config: `$XDG_CONFIG_HOME/ortiplex/config.json` (keys: `toggles`, `record.extraArgs`, `resizer.rules` — same shapes as Caelestia's `cli.json`).
- State: `$XDG_STATE_HOME/ortiplex/` (wallpaper path/link/thumbnail, recording temp file + notification id).
- Cache: `$XDG_CACHE_HOME/ortiplex/` (screenshots cache, emoji list, wallpaper size cache).
- User dirs, overridable by env vars as in Caelestia: wallpapers `~/Pictures/Wallpapers` (`ORTIPLEX_WALLPAPERS_DIR`), screenshots `~/Pictures/Screenshots` (`ORTIPLEX_SCREENSHOTS_DIR`), recordings `~/Videos/Recordings` (`ORTIPLEX_RECORDINGS_DIR`).

Wernix Shell's `Paths` must point at the new state dir for wallpaper files.

## Changes outside ortiplex

The swap is not done until these call sites move to `ortiplex`:

- Wernix Shell QML (from the Caelestia Shell source): `services/Recorder.qml` (3 calls), `services/Wallpapers.qml` (5 calls; drop `-p` preview and smart flags), `modules/nexus/pages/AboutPage.qml` (`--version`, regex), `utils/SysInfo.qml`, `Picker.qml` (notify app name), and every `qs -c caelestia` reference → `wernixshell`.
- The `caelestia scheme` calls in `services/Colours.qml`, `modules/launcher/services/Schemes.qml`, `M3Variants.qml` are **not** redirected to ortiplex; they belong to the separate colours-into-shell project. Until that lands, those features will not work.
- Hyprland keybinds/exec lines in the owner's dotfiles that call `caelestia` (screenshot, record, clipboard, emoji, toggle, shell, resizer daemon).
- A repo-wide grep for `caelestia` (excluding credits/licence text) must come back clean of CLI calls.

## Decided by the owner

- Rust; yay underneath for AUR; v1 = install/remove/search, update, get, cheat + Caelestia CLI takeover; Rust port with renamed call sites; colours move into the shell; rai removed; other features deferred.
- ortiplex v1 may ship before the colours project: until then, changing the wallpaper recolours nothing and the shell's scheme picker does not work. No stopgap needed.
- Wernix Shell's Quickshell config name is `wernixshell` (`qs -c wernixshell ...`).
- The call-site edits are part of this job: Claude edits the Wernix Shell fork (github.com/Aion-Mythos/-vexilion-vexison) and the owner supplies his Hyprland keybinds for Claude to update. ortiplex and those edits ship together.

## Builder's calls (settled during review)

- `ortiplex --version` prints one line: `ortiplex X.Y.Z`. AboutPage.qml's regex is updated to match.
- `wallpaper` keeps Caelestia's `postHook` (config key `wallpaper.postHook`), passing `WALLPAPER_PATH` and `THUMBNAIL_PATH` only (no `SCHEME_*` vars).
- Video wallpapers stay supported; `ffmpeg` (ffprobe + first-frame extraction) is added as a dependency. Emoji `--fetch` uses an HTTPS client crate with rustls.
- No migration from `~/.config/caelestia/cli.json` or old state; Wernix installs are fresh.
- Only the wallpaper files move to `$XDG_STATE_HOME/ortiplex/`; the rest of the shell's `Paths.state` (notifs, scheme.json, apps db) is untouched by this project.
- `CustomShortcut.qml`'s `appid: "caelestia"` is a Hyprland global-shortcut id, not a CLI call: out of scope for ortiplex, left as is.
- Notifications use app name `ortiplex` (also in `Picker.qml`, which hard-codes `caelestia-cli`).
- PKGBUILD: `conflicts=(caelestia-cli)` / `replaces=(caelestia-cli)`.

## Left to the builder

- Crate layout, CLI library (clap is the obvious fit), error-handling style.
- Exact `get` bundle package lists beyond the two named (confirm with owner).
- Test strategy (unit tests for parsing, region/monitor math, rule matching, config merging; Hyprland IPC behind a trait so it can be faked).
- Packaging (PKGBUILD) for the Wernix OS repo.
