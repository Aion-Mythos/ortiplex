use crate::cli::ScreenshotArgs;
use crate::hypr::Hypr;
use crate::paths::Paths;
use crate::runner::Runner;
use crate::timefmt;
use anyhow::{Context, Result, anyhow};
/// Shows the "Screenshot saved" notification in a detached shell so the
/// command can exit right after the capture is stored.
const ACTION_HANDLER: &str = r#"
dest=$1
action=$(notify-send -a ortiplex \
    -i image-x-generic-symbolic \
    -h "STRING:image-path:$dest" \
    --action=open=Open \
    "Screenshot saved" \
    "Saved to $dest and copied to clipboard") || exit 0

case "$action" in
    open) swappy -f "$dest" ;;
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
    let dest = store(paths, "region", &data)?;
    // swappy is a GUI that outlives us.
    r.spawn_detached(&["swappy", "-f", &dest]).map(|_| ())
}

/// Writes the capture into the screenshots folder and returns its path.
fn store(paths: &Paths, prefix: &str, data: &[u8]) -> Result<String> {
    let dir = &paths.screenshots_dir;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let dest = dir.join(format!("{prefix}{}.png", timefmt::now("%Y%m%d%H%M%S")));
    std::fs::write(&dest, data).with_context(|| format!("writing {}", dest.display()))?;
    Ok(dest.to_string_lossy().into_owned())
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

    let dest = store(paths, "", &data)?;

    r.spawn_detached(&["sh", "-c", ACTION_HANDLER, "sh", &dest])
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
        assert_eq!(dest.parent().unwrap(), p.screenshots_dir);
        assert_eq!(dest.extension().unwrap(), "png");
        assert_eq!(std::fs::read(&dest).unwrap(), b"PNG");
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
