//! Named btrfs snapshots of the root subvolume and rolling back to one.
//!
//! Snapshots live in a top-level `@snapshots` subvolume. Every snapshot also
//! carries the kernel and initramfs files from /boot (a vfat partition no
//! snapshot covers), so a fallback boots the exact kernel that matched that root.
//! Runs as root, from the daemon.

use crate::runner::Runner;
use anyhow::{Context, Result, anyhow, bail};
use std::path::{Path, PathBuf};

const SNAP_DIR: &str = "@snapshots";
/// Where, inside the root subvolume, a snapshot keeps its copy of /boot.
const BOOT_COPY: &str = "var/lib/ortiplex/boot";

pub struct Layout<'a> {
    /// The mounted /boot.
    pub boot: &'a Path,
    /// Where the btrfs top level (subvolid 5) gets mounted.
    pub mnt: &'a Path,
    /// The live root; "/" outside tests.
    pub live_root: &'a Path,
}

pub fn valid_name(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !n.starts_with(['.', '-'])
}

/// `/dev/nvme0n1p2[/@]` -> ("/dev/nvme0n1p2", "@").
fn parse_source(s: &str) -> Result<(String, String)> {
    let s = s.trim();
    let (dev, rest) = s
        .split_once('[')
        .ok_or_else(|| anyhow!("root is not a btrfs subvolume ({s})"))?;
    let sub = rest.trim_end_matches(']').trim_start_matches('/');
    if sub.is_empty() || sub.contains('/') {
        bail!("unsupported root subvolume layout ({s})");
    }
    Ok((dev.to_string(), sub.to_string()))
}

fn root_source(r: &dyn Runner) -> Result<(String, String)> {
    let out = r.output(&["findmnt", "-no", "SOURCE", "/"], None)?;
    parse_source(&String::from_utf8_lossy(&out))
}

/// Mount the btrfs top level, run `f` on it, always unmount.
fn with_top<T>(
    r: &dyn Runner,
    l: &Layout,
    dev: &str,
    f: impl FnOnce(&Path) -> Result<T>,
) -> Result<T> {
    std::fs::create_dir_all(l.mnt)?;
    let mnt = l.mnt.to_string_lossy();
    r.output(&["mount", "-o", "subvolid=5", dev, &mnt], None)?;
    let res = f(l.mnt);
    let un = r.output(&["umount", &mnt], None);
    let res = res?;
    un.context("unmounting the btrfs top level")?;
    Ok(res)
}

fn is_boot_file(name: &str) -> bool {
    name.starts_with("vmlinuz") || name.starts_with("initramfs") || name.ends_with("ucode.img")
}

/// Copy kernels, initramfs and microcode (top level only) from `from` to `to`.
fn copy_boot(from: &Path, to: &Path) -> Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)
        .with_context(|| format!("reading {}", from.display()))?
        .flatten()
    {
        let name = e.file_name().to_string_lossy().into_owned();
        if e.file_type().is_ok_and(|t| t.is_file()) && is_boot_file(&name) {
            // Copy aside, then rename: a cut copy must never look like a kernel.
            let tmp = to.join(format!(".{name}.ortiplex-tmp"));
            std::fs::copy(e.path(), &tmp)?;
            std::fs::rename(&tmp, to.join(&name))?;
            n += 1;
        }
    }
    Ok(n)
}

pub fn create(r: &dyn Runner, l: &Layout, name: &str) -> Result<String> {
    if !valid_name(name) {
        bail!("bad snapshot name '{name}': use 1-64 of A-Z a-z 0-9 . _ -");
    }
    let (dev, sub) = root_source(r)?;
    with_top(r, l, &dev, |top| {
        let snaps = top.join(SNAP_DIR);
        if !snaps.exists() {
            r.output(
                &["btrfs", "subvolume", "create", &snaps.to_string_lossy()],
                None,
            )?;
        }
        let dest = snaps.join(name);
        if dest.exists() {
            bail!("a snapshot named '{name}' already exists");
        }
        // The copy goes into the live root so the snapshot below contains it.
        let copy = l.live_root.join(BOOT_COPY).join(name);
        let saved = copy_boot(l.boot, &copy);
        let snap = saved.and_then(|n| {
            r.output(&["sync"], None)?;
            r.output(
                &[
                    "btrfs",
                    "subvolume",
                    "snapshot",
                    "-r",
                    &top.join(&sub).to_string_lossy(),
                    &dest.to_string_lossy(),
                ],
                None,
            )?;
            Ok(n)
        });
        let _ = std::fs::remove_dir_all(&copy); // live root doesn't need it
        let n = snap?;
        Ok(if n == 0 {
            format!("snapshot '{name}' created (no kernel files found in /boot to save)")
        } else {
            format!("snapshot '{name}' created ({n} kernel files saved)")
        })
    })
}

pub fn list(r: &dyn Runner, l: &Layout) -> Result<String> {
    let (dev, _) = root_source(r)?;
    with_top(r, l, &dev, |top| {
        let mut names: Vec<_> = std::fs::read_dir(top.join(SNAP_DIR))
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        Ok(names.join("\n"))
    })
}

/// Make `name` the root at the next boot. The current root is kept, renamed
/// `<root>.before-<name>-<stamp>`; `stamp` makes the names unique.
pub fn fallback(r: &dyn Runner, l: &Layout, name: &str, stamp: &str) -> Result<String> {
    if !valid_name(name) {
        bail!("bad snapshot name '{name}'");
    }
    let (dev, sub) = root_source(r)?;
    with_top(r, l, &dev, |top| {
        let src = top.join(SNAP_DIR).join(name);
        if !src.exists() {
            bail!("no snapshot named '{name}'");
        }
        // Build the new root next to the old one first; nothing live is touched yet.
        let new: PathBuf = top.join(format!("{sub}.new-{stamp}"));
        r.output(
            &[
                "btrfs",
                "subvolume",
                "snapshot",
                &src.to_string_lossy(),
                &new.to_string_lossy(),
            ],
            None,
        )?;
        let saved = src.join(BOOT_COPY).join(name);
        let kernels = if saved.is_dir() {
            copy_boot(&saved, l.boot)?
        } else {
            0
        };
        let old = top.join(format!("{sub}.before-{name}-{stamp}"));
        std::fs::rename(top.join(&sub), &old)?;
        if let Err(e) = std::fs::rename(&new, top.join(&sub)) {
            let _ = std::fs::rename(&old, top.join(&sub)); // put the old root back
            return Err(e).context("switching the root subvolume");
        }
        Ok(format!(
            "'{name}' is the root at the next boot ({kernels} kernel files restored); \
             the previous root is kept as {}",
            old.file_name().unwrap_or_default().to_string_lossy()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::FakeRunner;
    use std::fs;

    #[test]
    fn names() {
        assert!(valid_name("x3") && valid_name("letmeripp-20261129.1"));
        for bad in ["", ".hidden", "-rf", "a/b", "a b", "../x", &"a".repeat(65)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn source_parsing() {
        assert_eq!(
            parse_source("/dev/nvme0n1p2[/@]\n").unwrap(),
            ("/dev/nvme0n1p2".into(), "@".into())
        );
        assert!(parse_source("/dev/sda1").is_err());
        assert!(parse_source("/dev/sda1[/a/b]").is_err());
    }

    #[test]
    fn copies_only_boot_files() {
        let t = tempfile::tempdir().unwrap();
        let (b, c) = (t.path().join("boot"), t.path().join("copy"));
        fs::create_dir_all(b.join("EFI")).unwrap();
        for f in [
            "vmlinuz-linux",
            "initramfs-linux.img",
            "intel-ucode.img",
            "limine.conf",
        ] {
            fs::write(b.join(f), f).unwrap();
        }
        assert_eq!(copy_boot(&b, &c).unwrap(), 3);
        assert!(c.join("vmlinuz-linux").is_file() && !c.join("limine.conf").exists());
        assert_eq!(fs::read_dir(&c).unwrap().count(), 3, "no temp files left");
    }

    fn layout(t: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let (boot, mnt, root) = (t.join("boot"), t.join("mnt"), t.join("root"));
        for d in [&boot, &mnt, &root] {
            fs::create_dir_all(d).unwrap();
        }
        (boot, mnt, root)
    }

    #[test]
    fn create_runs_btrfs_and_cleans_live_copy() {
        let t = tempfile::tempdir().unwrap();
        let (boot, mnt, root) = layout(t.path());
        fs::write(boot.join("vmlinuz-linux"), "k").unwrap();
        fs::create_dir_all(mnt.join("@snapshots")).unwrap();
        let r = FakeRunner::default();
        r.push_output(b"/dev/x[/@]\n".to_vec());
        let l = Layout {
            boot: &boot,
            mnt: &mnt,
            live_root: &root,
        };
        let msg = create(&r, &l, "x3").unwrap();
        assert!(msg.contains("1 kernel files saved"), "{msg}");
        let calls = r.calls();
        assert_eq!(calls[1][..4], ["mount", "-o", "subvolid=5", "/dev/x"]);
        assert_eq!(
            calls[3][..5],
            [
                "btrfs",
                "subvolume",
                "snapshot",
                "-r",
                &format!("{}/@", mnt.display())
            ]
        );
        assert_eq!(calls.last().unwrap()[0], "umount");
        assert!(!root.join(BOOT_COPY).join("x3").exists());
        // An existing name is refused.
        fs::create_dir_all(mnt.join("@snapshots/x3")).unwrap();
        r.push_output(b"/dev/x[/@]\n".to_vec());
        assert!(
            create(&r, &l, "x3")
                .unwrap_err()
                .to_string()
                .contains("already exists")
        );
        assert!(create(&r, &l, "../x").is_err());
    }

    #[test]
    fn fallback_swaps_root_and_restores_kernels() {
        let t = tempfile::tempdir().unwrap();
        let (boot, mnt, root) = layout(t.path());
        fs::create_dir_all(mnt.join("@")).unwrap();
        fs::write(mnt.join("@/live"), "live").unwrap();
        let saved = mnt.join("@snapshots/x3").join(BOOT_COPY).join("x3");
        fs::create_dir_all(&saved).unwrap();
        fs::write(saved.join("vmlinuz-linux"), "old kernel").unwrap();
        // What `btrfs subvolume snapshot` would have made:
        fs::create_dir_all(mnt.join("@.new-S")).unwrap();
        fs::write(mnt.join("@.new-S/from-x3"), "x3").unwrap();
        let r = FakeRunner::default();
        r.push_output(b"/dev/x[/@]\n".to_vec());
        let l = Layout {
            boot: &boot,
            mnt: &mnt,
            live_root: &root,
        };
        let msg = fallback(&r, &l, "x3", "S").unwrap();
        assert!(msg.contains("@.before-x3-S"), "{msg}");
        assert!(mnt.join("@/from-x3").is_file());
        assert!(mnt.join("@.before-x3-S/live").is_file());
        assert_eq!(
            fs::read_to_string(boot.join("vmlinuz-linux")).unwrap(),
            "old kernel"
        );
        r.push_output(b"/dev/x[/@]\n".to_vec());
        assert!(
            fallback(&r, &l, "nope", "S")
                .unwrap_err()
                .to_string()
                .contains("no snapshot")
        );
    }
}
