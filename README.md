# ortiplex

The Wernix OS system manager. One Rust binary: package basics over `yay`
(`install`, `remove`, `search`, `update`, `get`, `cheat`) and the backend for
Wernix Shell (`shell`, `toggle`, `screenshot`, `record`, `clipboard`, `emoji`,
`wallpaper`, `resizer`). Run `ortiplex cheat` for the full command list.

## Install

```sh
git clone https://github.com/Aion-Mythos/ortiplex
cd ortiplex/packaging
makepkg -si
```

`makepkg` builds the release tagged in the PKGBUILD (`v0.1.0`). To hack on the
code, use `cargo build --release` in the repo root instead.

It installs next to `caelestia-cli` (no shared files); remove that once
nothing calls `caelestia` any more. Don't run ortiplex as root; it calls sudo
itself through yay.

Then start the root daemon (pacman, snapshots) once:

```sh
sudo systemctl enable --now ortiplexd
```

## Desktop window (ortiplex-gui)

`ortiplex-gui` is an optional window for the parts of ortiplex that are easier
to see than to type: snapshots, Wernix Shell, window rules, special workspace
apps and capture settings. It is built with Qt Quick (through cxx-qt) on the
shared [Leix](leix/README.md) component library.

Installing apps stays in the terminal. The window shows package commands
(`install`, `update`, `get`, `remove`, `search`, `letmeripp`) only as text to
copy; it has no button that runs them.

![Snapshots](docs/gui/snapshots.png)

It needs Qt 6 (`qt6-base`, `qt6-declarative`). The CLI does not: a plain
`cargo build` and the PKGBUILD build only `ortiplex`.

```sh
cargo build --release -p ortiplex-gui
./target/release/ortiplex-gui            # --light for the light theme, --page snapshots to open a page
install -Dm644 gui/ortiplex-gui.desktop ~/.local/share/applications/ortiplex-gui.desktop
```

While editing QML, `LEIX_QML_DIR=$PWD/leix ORTIPLEX_GUI_QML=$PWD/gui/qml` loads
the files from disk instead of the copies built into the binary.

## Root daemon

`ortiplexd` runs as root and listens on `/run/ortiplex.sock` (group `wheel`).
yay runs as you with `--sudo ortiplex-root`, which forwards each `pacman`
call to the daemon. Installing needs no password; removing and updating ask
through polkit. The daemon only accepts a short allowlist of pacman options.

## Snapshots and gaming setup

```sh
ortiplex snap x3          # named btrfs snapshot (also saves /boot's kernels)
ortiplex snaps            # list them
ortiplex fallback x3      # root becomes x3 at the next reboot; old root kept
ortiplex letmeripp [-sn]  # probe GPU, snapshot, install steam, vulkan, prism, gzdoom, freedoom
```

`-sn` (sadly nvidia) also installs the NVIDIA drivers.

## Config

`~/.config/ortiplex/config.json`, all keys optional: `toggles`,
`record.extraArgs`, `resizer.rules`, `wallpaper.postHook`.

## Develop

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

## Licence

MIT, see `LICENSE`.
