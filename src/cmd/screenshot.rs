use crate::cli::ScreenshotArgs;
use crate::hypr::Hypr;
use crate::paths::Paths;
use crate::runner::Runner;
use crate::timefmt;
use anyhow::{Context, Result, anyhow};
/// Handles the "Screenshot taken" notification actions in a detached shell so
/// the command can exit right after the capture is stored.
const ACTION_HANDLER: &str = r#"
dest=$1
new_dest=$2
# The cache copy is only a hand-off: drop it however the notification ends.
trap 'rm -f -- "$dest"' EXIT
action=$(notify-send -a ortiplex \
    -i image-x-generic-symbolic \
    -h "STRING:image-path:$dest" \
    --action=open=Open \
    --action=save=Save \
    "Screenshot taken" \
    "Screenshot stored in $dest and copied to clipboard") || exit 0

case "$action" in
    open)
        swappy -f "$dest"
        ;;
    save)
        mkdir -p -- "$(dirname -- "$new_dest")" && mv -- "$dest" "$new_dest" || exit 1
        notify-send -a ortiplex "Screenshot saved" "Saved to $new_dest"
        ;;
esac
"#;

pub fn run(r: &dyn Runner, h: &dyn Hypr, paths: &Paths, args: &ScreenshotArgs) -> Result<()> {
    match args.region.as_deref() {
        Some("slurp") => {
            let mode = if args.freeze { "openFreeze" } else { "open" };
            // Like Python, the picker's exit code is not our concern.
            r.status(&["qs", "-c", "wernixshell", "ipc", "call", "picker", mode])?;
            Ok(())
        }
        Some(geom) => region(r, paths, geom),
        None => fullscreen(r, h, paths),
    }
}

fn region(r: &dyn Runner, paths: &Paths, geom: &str) -> Result<()> {
    let data = r.output(&["grim", "-l", "0", "-g", geom.trim(), "-"], None)?;
    let dir = paths.cache_dir.join("screenshots");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let tmp = dir.join(format!("region-{}.png", std::process::id()));
    std::fs::write(&tmp, data).with_context(|| format!("writing {}", tmp.display()))?;
    // swappy is a GUI that outlives us; it reads the capture then we clean up.
    let tmp = tmp.to_string_lossy();
    r.spawn_detached(&[
        "sh",
        "-c",
        r#"swappy -f - < "$1"; rm -f -- "$1""#,
        "sh",
        &tmp,
    ])
    .map(|_| ())
}

fn fullscreen(r: &dyn Runner, h: &dyn Hypr, paths: &Paths) -> Result<()> {
    let monitors = h.json("monitors")?;
    let name = monitors
        .as_array()
        .and_then(|a| a.iter().find(|m| m["focused"] == true))
        .and_then(|m| m["name"].as_str())
        .ok_or_else(|| anyhow!("no focused monitor"))?;
    let data = r.output(&["grim", "-o", name, "-"], None)?;

    r.run_stdin(&["wl-copy"], &data)?;

    let dir = paths.cache_dir.join("screenshots");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let stem = timefmt::now("%Y%m%d%H%M%S");
    let dest = dir.join(&stem);
    std::fs::write(&dest, &data).with_context(|| format!("writing {}", dest.display()))?;
    let new_dest = paths.screenshots_dir.join(format!("{stem}.png"));

    r.spawn_detached(&[
        "sh",
        "-c",
        ACTION_HANDLER,
        "sh",
        &dest.to_string_lossy(),
        &new_dest.to_string_lossy(),
    ])
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::FakeHypr;
    use crate::runner::FakeRunner;
    use serde_json::json;
    use std::path::Path;

    fn paths(home: &Path) -> Paths {
        Paths::from_env(&|_| None, home)
    }

    #[test]
    fn screenshot_region_opens_picker() {
        let f = FakeRunner::default();
        let h = FakeHypr::default();
        let dir = tempfile::tempdir().unwrap();
        let args = ScreenshotArgs {
            region: Some("slurp".into()),
            freeze: true,
        };
        run(&f, &h, &paths(dir.path()), &args).unwrap();
        assert_eq!(
            f.calls(),
            vec![vec![
                "qs",
                "-c",
                "wernixshell",
                "ipc",
                "call",
                "picker",
                "openFreeze"
            ]]
        );
        let args = ScreenshotArgs {
            region: Some("slurp".into()),
            freeze: false,
        };
        run(&f, &h, &paths(dir.path()), &args).unwrap();
        assert_eq!(f.calls()[1].last().unwrap(), "open");
    }

    #[test]
    fn screenshot_fullscreen_targets_focused_monitor() {
        let f = FakeRunner::default();
        f.push_output(b"PNG".to_vec());
        let h = FakeHypr::default();
        h.set_json(
            "monitors",
            json!([{"name": "HDMI-A-1", "focused": false}, {"name": "DP-1", "focused": true}]),
        );
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        let args = ScreenshotArgs {
            region: None,
            freeze: false,
        };
        run(&f, &h, &p, &args).unwrap();
        let calls = f.calls();
        assert_eq!(calls[0], vec!["grim", "-o", "DP-1", "-"]);
        assert_eq!(calls[1], vec!["wl-copy"]);
        assert_eq!(f.stdins()[1].as_deref(), Some(&b"PNG"[..]));
        assert_eq!(calls[2][..3], ["sh", "-c", ACTION_HANDLER]);
        let dest = std::path::PathBuf::from(&calls[2][4]);
        assert_eq!(dest.parent().unwrap(), p.cache_dir.join("screenshots"));
        assert_eq!(std::fs::read(&dest).unwrap(), b"PNG");
        let new_dest = &calls[2][5];
        assert_eq!(
            *new_dest,
            format!(
                "{}/{}.png",
                p.screenshots_dir.display(),
                dest.file_name().unwrap().to_str().unwrap()
            )
        );
    }

    #[test]
    fn fullscreen_without_focused_monitor_errors() {
        let f = FakeRunner::default();
        let h = FakeHypr::default();
        h.set_json("monitors", json!([{"name": "DP-1", "focused": false}]));
        let dir = tempfile::tempdir().unwrap();
        let args = ScreenshotArgs {
            region: None,
            freeze: false,
        };
        assert!(run(&f, &h, &paths(dir.path()), &args).is_err());
    }
}
