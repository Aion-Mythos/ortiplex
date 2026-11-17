# ortiplex — handoff (2026-11-17)

Paste this file to Claude Code (or any agent) to continue the work.

## What ortiplex is

The Wernix OS system manager (formerly vsm). One Rust binary, two jobs:

1. Package basics over yay: `install`, `remove`, `search`, `update`, plus `get` (desktop bundles) and `cheat` (command list).
2. Shell backend: Rust ports of the Python `caelestia` CLI commands: `shell`, `toggle`, `screenshot`, `record`, `clipboard`, `emoji`, `wallpaper`, `resizer`.

Out of v1: rai (cancelled); boot, ai, security, wwnt, oi (later); all colour/scheme work (the shell does that).

## Where things are

- Repo: this bundle (`ortiplex.bundle`). Restore with `git clone ortiplex.bundle ortiplex && cd ortiplex && git checkout feat/ortiplex-v1`.
- Branch `feat/ortiplex-v1`, head `7c50b40` + this handoff commit. `main` holds only the design and plan.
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
| 8 | `resizer` | built; **review found 2 fixes still open** (below) |

`cargo test`: 108 unit + 2 integration passing. `cargo clippy --all-targets -- -D warnings`: clean.
Nothing has been run on a real Hyprland session yet. All testing used fakes.

## Open work, in order

### A. Task 8 review fixes (not applied yet)
In `src/cmd/resizer.rs`:
1. `active_window` swallows a Hyprland error (`.ok()?`). Print `failed to apply rule: <e>` / `failed to apply PiP to active window: <e>` like the Python.
2. `find_matching_windows` uses `clients(h).unwrap_or_default()`, so an IPC error shows as "no windows found". Print `failed to find matching windows: <e>`.
3. Small: compile regexes once when building rules; guard `win_h == 0` / `scale == 0` in pip; pin `regex` to a full version.
Add a test for 1 and 2 (FakeHypr with no canned reply).

### B. Align ortiplex with the real Wernix Shell (replaces plan Task 10)
The plan assumed the shell (`~/code/vaxison`) still called the `caelestia` CLI. It does not: the fork is already fully rebranded and calls no CLI at all. So there is nothing to rename in the shell. Instead ortiplex must match what the shell does:
- The shell sets wallpapers itself by writing `$XDG_STATE_HOME/wernixshell/wallpaper/path.txt` and watching it (its colours follow from that). ortiplex currently writes to `$XDG_STATE_HOME/ortiplex/wallpaper/`. **Change ortiplex's wallpaper state dir to the `wernixshell` one**, or have `ortiplex wallpaper -f` call the shell: `qs -c wernixshell ipc call wallpaper set <path>` (IPC target `wallpaper` has `get/set/list`).
- Env vars: the shell reads `WERNIXSHELL_WALLPAPERS_DIR` and `WERNIXSHELL_RECORDINGS_DIR`; ortiplex reads `ORTIPLEX_*`. Fall back to the `WERNIXSHELL_*` ones.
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
