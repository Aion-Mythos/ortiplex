# ortiplex

The Wernix OS system manager. One Rust binary: package basics over `yay`
(`install`, `remove`, `search`, `update`, `get`, `cheat`) and the backend for
Wernix Shell (`shell`, `toggle`, `screenshot`, `record`, `clipboard`, `emoji`,
`wallpaper`, `resizer`). Run `ortiplex cheat` for the full command list.

## Install

```sh
cd packaging
makepkg -si
```

It installs next to `caelestia-cli` (no shared files); remove that once
nothing calls `caelestia` any more. Don't run ortiplex as root; it calls sudo
itself through yay.

## Config

`~/.config/ortiplex/config.json`, all keys optional: `toggles`,
`record.extraArgs`, `resizer.rules`, `wallpaper.postHook`.

## Develop

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```
