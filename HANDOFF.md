# ortiplex — handoff (2026-11-17)

Paste this file to Claude Code (or any agent) to continue the work.

## What ortiplex is

The Wernix OS system manager (formerly vsm). One Rust binary, two jobs:

1. Package basics over yay: `install`, `remove`, `search`, `update`, plus `get` (desktop bundles) and `cheat` (command list).
2. Shell backend: Rust ports of the Python `caelestia` CLI commands: `shell`, `toggle`, `screenshot`, `record`, `clipboard`, `emoji`, `wallpaper`, `resizer`.

Out of v1: rai (cancelled); boot, ai, security, wwnt, oi (later); all colour/scheme work (the shell does that).

## Where things are

- Repo: this bundle (`ortiplex.bundle`). Restore with `git clone ortiplex.bundle ortiplex && cd ortiplex && git checkout feat/ortiplex-v1`.
- Branch `feat/ortiplex-v1`, head: the handoff commit, then the resizer and audit fix commits. `main` holds only the design and plan.
- Design: `docs/superpowers/specs/2026-11-17-ortiplex-design.md`
- Plan (11 tasks): `docs/superpowers/plans/2026-11-17-ortiplex-v1.md`
- Python reference being ported: https://github.com/caelestia-dots/cli (`src/caelestia/`)

## Done (Tasks 1–8, each built test-first and reviewed)

| Task | What | State |
|---|---|---|
| 1 | Crate skeleton, clap CLI, paths, config, `Runner` trait | done |
| 2 | Hyprland IPC (`Hypr` trait, classic + Lua dispatch) | done |
| 3 | `install/remove/search/update`, `get`, `cheat`, root refusal | done |
| 4 | `shell`, `clipboard`, `emoji` (+ bundled `data/emojis.txt`), notify | done |
| 5 | `screenshot`, `record` | done |
| 6 | `toggle` | done |
| 7 | `wallpaper` (no colours) | done |
| 8 | `resizer` | done (review fixes applied) |

`cargo test`: 115 unit + 2 integration passing. `cargo clippy --all-targets -- -D warnings`: clean.
Nothing has been run on a real Hyprland session yet. All testing used fakes.

## Open work, in order

### A. Task 8 review fixes: done
Applied: Hyprland errors are printed instead of swallowed (with a test), PiP guards zero height/scale, `regex` pinned. Also done later: Hyprland `dispatch`/`batch` fail on non-`ok` replies; `float`+`pip` floats first; the daemon uses `windowtitlev2` only; screenshot cache copy is always removed; random wallpaper canonicalizes its folder; thumbnails/first frames are written atomically. Not done: compiling regexes once (needs `Rule` reshaped; tiny gain).

Also fixed from a whole-repo audit:
- `ortiplex record` stores its recorder's pid in `$XDG_STATE_HOME/ortiplex/record/pid.txt` and only pauses/stops that pid (checked against `pidof`), so it never kills the shell's recorder. Stop gives up after 10 s.
- `ortiplex wallpaper` writes the shell's `$XDG_STATE_HOME/wernixshell/wallpaper/path.txt` atomically (the shell resets an empty file to its fallback). The `current`/`thumbnail.jpg` symlinks are gone.
- The resizer daemon decodes event lines lossily, so a non-UTF-8 title no longer ends it.

### B. Align ortiplex with the real Wernix Shell (replaces plan Task 10)
The plan assumed the shell (`~/code/vaxison`) still called the `caelestia` CLI. It does not: the fork is already fully rebranded and calls no CLI at all. So there is nothing to rename in the shell. Instead ortiplex must match what the shell does:
- Wallpaper state: done (see A).
- Env vars: done. `WERNIXSHELL_WALLPAPERS_DIR` / `WERNIXSHELL_RECORDINGS_DIR` are the fallback after `ORTIPLEX_*`.
- The shell records with `gpu-screen-recorder` + `gsr-cli` over `$XDG_RUNTIME_DIR/wernixshell-gsr.sock`. `ortiplex record` starts its own recorder, so the two don't know about each other. Decide: keep both, or make `ortiplex record` drive the shell's recorder.
- Shell IPC targets available: audio, brightness, drawers, gameMode, hypr, idleInhibitor, lock, mpris, nexus, notifs, picker (`open/openFreeze/openClip/openFreezeClip`), theme, toaster, wallpaper. GlobalShortcut appid is `wernixshell`.
- Shell cache is `~/.cache/wernixshell` (ortiplex's log filter already uses it).

### C. Task 9: packaging
`packaging/PKGBUILD` + README. depends: yay pacman quickshell grim slurp swappy wl-clipboard cliphist fuzzel gpu-screen-recorder libnotify glib2 ffmpeg. makedepends: cargo, gcc (ureq pulls in `ring`). `conflicts`/`replaces` caelestia-cli. Install `data/emojis.txt` to `/usr/share/ortiplex/emojis.txt`.

### D. Keybinds (plan Task 11, changed)
Owner wants **new** Hyprland keybinds for ortiplex, not edits to old ones. Ask what he wants, then write them (`ortiplex screenshot -r`, `ortiplex record`, `ortiplex clipboard`, `ortiplex emoji -p`, `ortiplex toggle <ws>`, `exec-once = ortiplex resizer -d`, `exec-once = ortiplex shell -d`).

### E. Real-machine test, then final whole-branch review
Build on Arch, run each command inside Hyprland. Things only a real session can prove: `wl-copy` doesn't hang, recorder start/stop notifications, `shell -k`, resizer daemon events.

## Decisions already made (don't reopen)

- Rust, clap 4. yay underneath, never run as root (`error: don't run ortiplex as root; it asks for sudo itself`).
- `ortiplex --version` prints `ortiplex 0.1.0`. Notifications use app name `ortiplex`. Quickshell config name `wernixshell`.
- Config `~/.config/ortiplex/config.json` (keys `toggles`, `record.extraArgs`, `resizer.rules`, `wallpaper.postHook`).
- No plugins/SDK. No migration from caelestia config.
- `get` bundles so far: `plasma` (plasma-meta, sddm), `wernixshell` (hyprland, quickshell, wernixshell). Package names need checking against the real Wernix repo.

## Deferred small findings (for the final review to triage)

- config.json parse is all-or-nothing: one bad resizer rule also drops toggles/extraArgs/postHook.
- Wallpaper thumbnail and symlinks are written non-atomically; no test for "all images too small" or the gif/video first-frame path.
- `ortiplex emoji | head` panics on broken pipe; cancelling fuzzel prints an error.
- Region screenshot temp file can leak if the helper process is killed.
- `shell -k` timeouts are count-based (slightly over 5 s / 2 s).
- `config.rs` and `cmd/resizer.rs` import each other (move `Rule` to a neutral module).
- No socket timeouts on Hyprland IPC (same as Python).

## Added after v1 (2026-11-29)

- Root daemon (`src/daemon.rs`): `ortiplex daemon`, unit `packaging/ortiplexd.service`, polkit actions `org.ortiplex.remove` / `org.ortiplex.update`. yay is run with `--sudo ortiplex-root` (symlink to the binary) when the socket exists; pacman args are allowlisted (`check_pacman`).
- Snapshots (`src/snap.rs`): `snap`, `snaps`, `fallback` on btrfs, stored in top-level `@snapshots`, each with a copy of /boot's vmlinuz/initramfs/ucode. Fallback renames `@` to `@.before-<name>-<stamp>` and snapshots the named one as the new `@`.
- `letmeripp [-sn] [-y]` (`src/cmd/letmeripp.rs`, `src/gpu.rs`): sysfs GPU probe, enables multilib if needed (then asks for `ortiplex update`), snapshots `letmeripp-<time>`, installs the set.
- **Never run as root yet**: snapshot/fallback on the real btrfs, the daemon's pacman path, the polkit prompt, and whether yay forwards every privileged call through `--sudo` (makepkg's own build-dep installs may not).
- Open: the Limine entry must use kernel files at the top level of /boot (not readable by the user, unchecked); `fallback` is not password-protected.
