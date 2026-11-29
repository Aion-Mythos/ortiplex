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
