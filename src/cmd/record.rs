use crate::cli::RecordArgs;
use crate::config::Config;
use crate::hypr::Hypr;
use crate::notify;
use crate::paths::Paths;
use crate::runner::Runner;
use crate::timefmt;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const RECORDER: &str = "gpu-screen-recorder";

/// Handles the "Recording stopped" notification actions in a tiny detached
/// shell process, so `ortiplex record` can exit as soon as the recording is saved.
const STOPPED_NOTIF_HANDLER: &str = r#"
path=$1
uri=$2
directory=$3

action=$(notify-send -a ortiplex \
    --action=watch=Watch \
    --action=open=Open \
    --action=delete=Delete \
    "Recording stopped" \
    "Recording saved in $path") || exit 0

case "$action" in
    watch)
        exec xdg-open "$path"
        ;;
    open)
        if ! dbus-send --session \
            --dest=org.freedesktop.FileManager1 \
            --type=method_call \
            /org/freedesktop/FileManager1 \
            org.freedesktop.FileManager1.ShowItems \
            "array:string:$uri" \
            "string:"; then
            exec xdg-open "$directory"
        fi
        ;;
    delete)
        rm -f -- "$path"
        ;;
esac
"#;

pub fn run(
    r: &dyn Runner,
    h: &dyn Hypr,
    paths: &Paths,
    config: &Config,
    args: &RecordArgs,
) -> Result<()> {
    let pid = our_recorder(r, paths);
    if args.pause {
        let pid = pid.ok_or_else(|| anyhow!("no recording in progress"))?;
        r.status(&["kill", "-USR2", &pid])?;
        Ok(())
    } else if let Some(pid) = pid {
        stop(r, paths, args, &pid)
    } else {
        start(r, h, paths, config, args, Duration::from_secs(1))
    }
}

fn pid_file(paths: &Paths) -> std::path::PathBuf {
    paths.state_dir.join("record/pid.txt")
}

/// The pid of the recorder `ortiplex record` started, if it is still running.
/// Checked against `pidof` so a stale or reused pid (or the shell's own
/// recorder) is never touched.
fn our_recorder(r: &dyn Runner, paths: &Paths) -> Option<String> {
    let pid = std::fs::read_to_string(pid_file(paths)).ok()?;
    let pid = pid.trim();
    let out = r.output(&["pidof", RECORDER], None).ok()?;
    String::from_utf8_lossy(&out)
        .split_whitespace()
        .any(|p| p == pid)
        .then(|| pid.to_string())
}

struct Parsed {
    w: i64,
    h: i64,
    x: i64,
    y: i64,
}

/// Prefix-match `WxH+X+Y` (X/Y may be negative), like Python's `re.match`.
fn parse_region(s: &str) -> Option<Parsed> {
    fn uint(s: &str) -> Option<(i64, &str)> {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        (n > 0).then(|| s[..n].parse().ok().map(|v| (v, &s[n..])))?
    }
    fn int(s: &str) -> Option<(i64, &str)> {
        match s.strip_prefix('-') {
            Some(rest) => uint(rest).map(|(v, t)| (-v, t)),
            None => uint(s),
        }
    }
    let (w, s) = uint(s)?;
    let (h, s) = uint(s.strip_prefix('x')?)?;
    let (x, s) = int(s.strip_prefix('+')?)?;
    let (y, _) = int(s.strip_prefix('+')?)?;
    Some(Parsed { w, h, x, y })
}

/// Highest refresh rate (rounded) among monitors intersecting `region`.
pub fn region_fps(monitors: &Value, region: &str) -> Result<u32> {
    let p = parse_region(region).ok_or_else(|| anyhow!("Invalid region: {region}"))?;
    let mut max = 0;
    for m in monitors.as_array().map(Vec::as_slice).unwrap_or_default() {
        let geo = |k: &str| m[k].as_i64().unwrap_or(0);
        let (mx, my, mw, mh) = (geo("x"), geo("y"), geo("width"), geo("height"));
        if p.x < mx + mw && p.x + p.w > mx && p.y < my + mh && p.y + p.h > my {
            let rr = m["refreshRate"].as_f64().unwrap_or(0.0).round_ties_even() as u32;
            max = max.max(rr);
        }
    }
    Ok(max)
}

/// Recorder arguments; `region` is an already-resolved geometry string.
pub fn start_args(
    monitors: &Value,
    region: Option<&str>,
    sound: bool,
    extra: &[String],
    out: &Path,
) -> Result<Vec<String>> {
    let mut args = vec!["-w".to_string()];
    match region {
        Some(region) => {
            let fps = region_fps(monitors, region)?;
            args.extend(["region".into(), "-region".into(), region.to_string()]);
            args.extend(["-f".into(), fps.to_string()]);
        }
        None => {
            let m = monitors
                .as_array()
                .and_then(|a| a.iter().find(|m| m["focused"] == true))
                .ok_or_else(|| anyhow!("no focused monitor"))?;
            let name = m["name"].as_str().unwrap_or_default();
            let fps = m["refreshRate"].as_f64().unwrap_or(0.0).round_ties_even() as u32;
            args.extend([name.to_string(), "-f".into(), fps.to_string()]);
        }
    }
    if sound {
        args.extend(["-a".into(), "default_output".into()]);
    }
    args.extend(extra.iter().cloned());
    args.extend(["-o".into(), out.to_string_lossy().into_owned()]);
    Ok(args)
}

fn start(
    r: &dyn Runner,
    h: &dyn Hypr,
    paths: &Paths,
    config: &Config,
    args: &RecordArgs,
    settle: Duration,
) -> Result<()> {
    let monitors = h.json("monitors")?;
    let region = match args.region.as_deref() {
        Some("slurp") => {
            let out = r.output(&["slurp", "-f", "%wx%h+%x+%y"], None)?;
            Some(String::from_utf8_lossy(&out).trim().to_string())
        }
        Some(g) => Some(g.trim().to_string()),
        None => None,
    };
    let dir = paths.state_dir.join("record");
    let recording = dir.join("recording.mp4");
    let rec_args = start_args(
        &monitors,
        region.as_deref(),
        args.sound,
        &config.record_extra_args,
        &recording,
    )?;

    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut cmd = vec![RECORDER];
    cmd.extend(rec_args.iter().map(String::as_str));
    let pid = r.spawn_detached(&cmd)?;
    std::fs::write(pid_file(paths), pid.to_string())
        .with_context(|| format!("writing {}", pid_file(paths).display()))?;

    let notif = notify::notify(r, &["-p", "Recording started", "Recording..."])?;
    let notif_file = dir.join("notifid.txt");
    std::fs::write(&notif_file, &notif)
        .with_context(|| format!("writing {}", notif_file.display()))?;

    // Detect a recorder that dies right away (exit 0 counts as success).
    std::thread::sleep(settle);
    if let Some(code) = r.try_wait(pid)
        && code != 0
    {
        let _ = notify::close(r, &notif);
        notify::notify(
            r,
            &[
                "Recording failed",
                &format!(
                    "An error occurred attempting to start recorder. Command `{}` failed with exit code {code}",
                    cmd.join(" ")
                ),
            ],
        )?;
    }
    Ok(())
}

fn stop(r: &dyn Runner, paths: &Paths, args: &RecordArgs, pid: &str) -> Result<()> {
    r.status(&["kill", pid])?;
    // Wait (up to 10 s) for the recorder to finish to avoid a corrupted video file.
    let mut polls = 0;
    while our_recorder(r, paths).is_some() {
        polls += 1;
        if polls > 100 {
            bail!("recorder (pid {pid}) did not stop");
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let dir = paths.state_dir.join("record");
    let recording = dir.join("recording.mp4");
    let new_path = paths
        .recordings_dir
        .join(format!("recording_{}.mp4", timefmt::now("%Y%m%d_%H-%M-%S")));
    std::fs::create_dir_all(&paths.recordings_dir)
        .with_context(|| format!("creating {}", paths.recordings_dir.display()))?;
    move_file(&recording, &new_path)?;

    if let Ok(id) = std::fs::read_to_string(dir.join("notifid.txt")) {
        let _ = notify::close(r, id.trim());
    }

    let resolved = new_path.canonicalize().unwrap_or(new_path);
    let uri = file_uri(&resolved);
    if args.clipboard {
        r.run_stdin(
            &["wl-copy", "--type", "text/uri-list"],
            format!("{uri}\n").as_bytes(),
        )?;
    }

    let parent = resolved.parent().unwrap_or(Path::new("/"));
    r.spawn_detached(&[
        "sh",
        "-c",
        STOPPED_NOTIF_HANDLER,
        "sh",
        &resolved.to_string_lossy(),
        &uri,
        &parent.to_string_lossy(),
    ])
    .map(|_| ())
}

fn move_file(from: &Path, to: &Path) -> Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Cross-device: copy then remove.
    if !from.exists() {
        bail!("recording not found at {}", from.display());
    }
    std::fs::copy(from, to).with_context(|| format!("copying to {}", to.display()))?;
    std::fs::remove_file(from).with_context(|| format!("removing {}", from.display()))
}

/// `file://` URI for an absolute path, like Python's `as_uri`: everything
/// except unreserved characters and '/' is percent-encoded.
fn file_uri(p: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut s = String::from("file://");
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::FakeHypr;
    use crate::runner::FakeRunner;
    use serde_json::json;

    fn two_monitors() -> Value {
        json!([
            {"name":"A","x":0,"y":0,"width":1920,"height":1080,"refreshRate":60.0,"focused":false},
            {"name":"B","x":1920,"y":0,"width":1920,"height":1080,"refreshRate":143.98,"focused":false},
        ])
    }

    #[test]
    fn region_fps_max_of_intersecting() {
        let m = two_monitors();
        assert_eq!(region_fps(&m, "100x100+1900+0").unwrap(), 144);
        assert_eq!(region_fps(&m, "10x10+0+0").unwrap(), 60);
    }

    #[test]
    fn region_invalid_errors() {
        let e = region_fps(&two_monitors(), "abc").unwrap_err();
        assert!(e.to_string().contains("Invalid region"), "{e}");
        assert!(region_fps(&two_monitors(), "10x10+-5+-5").is_ok());
    }

    #[test]
    fn start_args_fullscreen() {
        let m = json!([
            {"name":"HDMI-A-1","x":0,"y":0,"width":1,"height":1,"refreshRate":60.0,"focused":false},
            {"name":"DP-1","x":0,"y":0,"width":1,"height":1,"refreshRate":165.0,"focused":true},
        ]);
        let out = Path::new("/state/record/recording.mp4");
        let extra = vec!["-q".to_string(), "high".to_string()];
        let a = start_args(&m, None, true, &extra, out).unwrap();
        assert_eq!(
            a,
            [
                "-w",
                "DP-1",
                "-f",
                "165",
                "-a",
                "default_output",
                "-q",
                "high",
                "-o",
                "/state/record/recording.mp4"
            ]
        );
    }

    #[test]
    fn start_args_region() {
        let a = start_args(
            &two_monitors(),
            Some("10x10+0+0"),
            false,
            &[],
            Path::new("/o.mp4"),
        )
        .unwrap();
        assert_eq!(
            a,
            [
                "-w",
                "region",
                "-region",
                "10x10+0+0",
                "-f",
                "60",
                "-o",
                "/o.mp4"
            ]
        );
    }

    fn paths_with_pid(dir: &Path, pid: &str) -> Paths {
        let p = Paths::from_env(&|_| None, dir);
        std::fs::create_dir_all(p.state_dir.join("record")).unwrap();
        std::fs::write(pid_file(&p), pid).unwrap();
        p
    }

    fn pause_args() -> RecordArgs {
        RecordArgs {
            region: None,
            sound: false,
            pause: true,
            clipboard: false,
        }
    }

    #[test]
    fn pause_signals_only_our_recorder() {
        let f = FakeRunner::default();
        f.push_output(b"111 4242\n".to_vec()); // pidof: the shell's recorder and ours
        let dir = tempfile::tempdir().unwrap();
        let p = paths_with_pid(dir.path(), "4242");
        run(
            &f,
            &FakeHypr::default(),
            &p,
            &Config::default(),
            &pause_args(),
        )
        .unwrap();
        assert_eq!(f.calls()[1], ["kill", "-USR2", "4242"]);
    }

    #[test]
    fn stale_pid_is_not_ours() {
        let f = FakeRunner::default();
        f.push_output(b"111\n".to_vec()); // only someone else's recorder runs
        let dir = tempfile::tempdir().unwrap();
        let p = paths_with_pid(dir.path(), "4242");
        let e = run(
            &f,
            &FakeHypr::default(),
            &p,
            &Config::default(),
            &pause_args(),
        )
        .unwrap_err();
        assert_eq!(e.to_string(), "no recording in progress");
        assert!(!f.calls().iter().any(|c| c[0] == "kill"));
    }

    fn start_with_try_wait(code: Option<i32>) -> Vec<Vec<String>> {
        let f = FakeRunner::default();
        f.set_try_wait(code);
        f.push_output(b"7\n".to_vec());
        let h = FakeHypr::default();
        h.set_json("monitors", two_monitors_focused());
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::from_env(&|_| None, dir.path());
        let args = RecordArgs {
            region: None,
            sound: false,
            pause: false,
            clipboard: false,
        };
        start(&f, &h, &p, &Config::default(), &args, Duration::ZERO).unwrap();
        assert_eq!(std::fs::read_to_string(pid_file(&p)).unwrap(), "4242");
        f.calls()
    }

    fn two_monitors_focused() -> Value {
        json!([{"name":"DP-1","x":0,"y":0,"width":1,"height":1,"refreshRate":60.0,"focused":true}])
    }

    #[test]
    fn start_reports_failure_with_exit_code() {
        let calls = start_with_try_wait(Some(1));
        let last = calls.last().unwrap();
        assert_eq!(
            last[..4],
            ["notify-send", "-a", "ortiplex", "Recording failed"]
        );
        assert!(last[4].starts_with(
            "An error occurred attempting to start recorder. Command `gpu-screen-recorder -w DP-1 -f 60 -o "
        ));
        assert!(
            last[4].ends_with("` failed with exit code 1"),
            "{}",
            last[4]
        );
        assert!(
            calls
                .iter()
                .any(|c| c[0] == "gdbus" && c.last().unwrap() == "7")
        );
    }

    #[test]
    fn start_ok_when_still_running() {
        for code in [None, Some(0)] {
            let calls = start_with_try_wait(code);
            assert!(
                !calls
                    .iter()
                    .any(|c| c.contains(&"Recording failed".to_string()))
            );
        }
    }

    #[test]
    fn file_uri_encodes() {
        assert_eq!(file_uri(Path::new("/a b/c.mp4")), "file:///a%20b/c.mp4");
    }
}
