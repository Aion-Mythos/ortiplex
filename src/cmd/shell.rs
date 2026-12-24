use crate::cli::ShellArgs;
use crate::runner::Runner;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const QS: [&str; 3] = ["qs", "-c", "wernixshell"];
const POLL: Duration = Duration::from_millis(100);
/// 5 s of 100 ms polls for a graceful exit.
const GRACEFUL_POLLS: u32 = 50;
/// 2 s of 100 ms polls after SIGKILL.
const FORCE_POLLS: u32 = 20;

pub fn run(r: &dyn Runner, cache_dir: &Path, args: &ShellArgs) -> Result<()> {
    let real_sleep = || std::thread::sleep(POLL);
    let real_kill = |pid: i32| {
        // SAFETY: kill has no memory-safety preconditions; a stale pid just fails (ESRCH).
        unsafe { libc::kill(pid, libc::SIGKILL) };
    };
    let print_line = |l: &str| println!("{l}");
    if args.show {
        print!("{}", qs(r, &["ipc", "show"])?);
    } else if args.log {
        let out = match &args.log_rules {
            Some(rules) => qs(r, &["log", "-r", rules])?,
            None => qs(r, &["log"])?,
        };
        out.lines()
            .filter(|l| keep_log_line(l, cache_dir))
            .for_each(print_line);
    } else if args.kill {
        stop_instances(r, &real_sleep, &real_kill)?;
    } else if args.restart {
        // Wait for the old instances to exit first, otherwise `-n` silently skips the relaunch.
        stop_instances(r, &real_sleep, &real_kill)?;
        start_shell(r, cache_dir, args, &mut print_line.clone())?;
    } else if !args.message.is_empty() {
        let mut cmd = vec!["ipc", "call"];
        cmd.extend(args.message.iter().map(String::as_str));
        print!("{}", qs(r, &cmd)?);
    } else {
        start_shell(r, cache_dir, args, &mut print_line.clone())?;
    }
    Ok(())
}

/// Whether any instance of the shell is running.
pub fn is_running(r: &dyn Runner) -> Result<bool> {
    Ok(!instance_pids(r)?.is_empty())
}

/// The shell's log, with the noisy lines dropped.
pub fn log_text(r: &dyn Runner, cache_dir: &Path) -> Result<String> {
    let out = qs(r, &["log"])?;
    Ok(out
        .lines()
        .filter(|l| keep_log_line(l, cache_dir))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Stop every instance, then start one detached (`ortiplex shell -r -d`).
pub fn restart_detached(r: &dyn Runner, cache_dir: &Path) -> Result<()> {
    let args = ShellArgs {
        message: vec![],
        daemon: true,
        restart: true,
        show: false,
        log: false,
        kill: false,
        log_rules: None,
    };
    run(r, cache_dir, &args)
}

/// Stop every instance (`ortiplex shell -k`).
pub fn kill(r: &dyn Runner) -> Result<()> {
    let real_kill = |pid: i32| {
        // SAFETY: kill has no memory-safety preconditions; a stale pid just fails (ESRCH).
        unsafe { libc::kill(pid, libc::SIGKILL) };
    };
    stop_instances(r, &|| std::thread::sleep(POLL), &real_kill)
}

fn qs(r: &dyn Runner, args: &[&str]) -> Result<String> {
    let mut cmd = QS.to_vec();
    cmd.extend_from_slice(args);
    Ok(String::from_utf8_lossy(&r.output(&cmd, None)?).into_owned())
}

/// Drop quickshell's noisy image cache warnings.
pub fn keep_log_line(line: &str, cache_dir: &Path) -> bool {
    !line.contains(&format!(
        "Cannot open: file://{}/imagecache/",
        cache_dir.display()
    ))
}

fn start_shell(
    r: &dyn Runner,
    cache_dir: &Path,
    args: &ShellArgs,
    on_line: &mut dyn FnMut(&str),
) -> Result<()> {
    let mut cmd = QS.to_vec();
    cmd.push("-n");
    if let Some(rules) = &args.log_rules {
        cmd.extend(["--log-rules", rules]);
    }
    if args.daemon {
        cmd.push("-d");
        r.status(&cmd)?;
    } else {
        r.spawn_lines(&cmd, &mut |l| {
            if keep_log_line(l, cache_dir) {
                on_line(l);
            }
        })?;
    }
    Ok(())
}

fn instance_pids(r: &dyn Runner) -> Result<Vec<i32>> {
    let out = qs(r, &["list", "-j"]).context("failed to list shell instances")?;
    let out = out.trim();
    // `qs list` exits 0 with a plain text notice when there are no instances.
    if out.starts_with("No running instances") {
        return Ok(vec![]);
    }
    let v: Value = serde_json::from_str(out)
        .with_context(|| format!("failed to parse shell instance list: {out}"))?;
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["pid"].as_i64())
        .filter(|p| *p > 0) // never let kill(0)/kill(-1) hit a process group or everything
        .filter_map(|p| i32::try_from(p).ok())
        .collect())
}

fn wait_for_exit(r: &dyn Runner, polls: u32, sleep: &dyn Fn()) -> Result<bool> {
    for _ in 0..polls {
        if instance_pids(r)?.is_empty() {
            return Ok(true);
        }
        sleep();
    }
    Ok(false)
}

fn stop_instances(r: &dyn Runner, sleep: &dyn Fn(), kill: &dyn Fn(i32)) -> Result<()> {
    let pids = instance_pids(r)?;
    if pids.is_empty() {
        return Ok(());
    }
    // Without `--pid`, `qs kill` only kills one instance. A failed kill is not
    // fatal: the force kill below is the fallback.
    for pid in &pids {
        let _ = qs(r, &["kill", "--pid", &pid.to_string()]);
    }
    if wait_for_exit(r, GRACEFUL_POLLS, sleep)? {
        return Ok(());
    }
    eprintln!("warning: shell did not exit gracefully, killing");
    for pid in instance_pids(r)? {
        kill(pid);
    }
    if !wait_for_exit(r, FORCE_POLLS, sleep)? {
        bail!("an instance of the shell is still running");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::ShellArgs;
    use crate::runner::FakeRunner;
    use std::cell::Cell;
    use std::path::Path;

    fn args() -> ShellArgs {
        ShellArgs {
            message: vec![],
            daemon: false,
            restart: false,
            show: false,
            log: false,
            kill: false,
            log_rules: None,
        }
    }

    const CACHE: &str = "/c/wernixshell";

    #[test]
    fn shell_start_args() {
        let f = FakeRunner::default();
        run(&f, Path::new(CACHE), &args()).unwrap();
        let mut a = args();
        a.daemon = true;
        a.log_rules = Some("R".into());
        run(&f, Path::new(CACHE), &a).unwrap();
        assert_eq!(
            f.calls(),
            vec![
                vec!["qs", "-c", "wernixshell", "-n"],
                vec!["qs", "-c", "wernixshell", "-n", "--log-rules", "R", "-d"],
            ]
        );
        let f = FakeRunner::default();
        let mut a = args();
        a.daemon = true;
        run(&f, Path::new(CACHE), &a).unwrap();
        assert_eq!(f.calls(), vec![vec!["qs", "-c", "wernixshell", "-n", "-d"]]);
    }

    #[test]
    fn running_and_log() {
        let f = FakeRunner::default();
        f.push_output(b"No running instances for wernixshell\n".to_vec());
        assert!(!is_running(&f).unwrap());
        f.push_output(br#"[{"pid": 42}]"#.to_vec());
        assert!(is_running(&f).unwrap());
        f.push_output(
            format!("ok line\nCannot open: file://{CACHE}/imagecache/x.png\nlast\n").into_bytes(),
        );
        assert_eq!(log_text(&f, Path::new(CACHE)).unwrap(), "ok line\nlast");
    }

    #[test]
    fn shell_message() {
        let f = FakeRunner::default();
        let mut a = args();
        a.message = vec!["drawers".into(), "toggle".into()];
        run(&f, Path::new(CACHE), &a).unwrap();
        assert_eq!(
            f.calls(),
            vec![vec![
                "qs",
                "-c",
                "wernixshell",
                "ipc",
                "call",
                "drawers",
                "toggle"
            ]]
        );
    }

    #[test]
    fn shell_show_and_log() {
        let f = FakeRunner::default();
        let mut a = args();
        a.show = true;
        run(&f, Path::new(CACHE), &a).unwrap();
        let mut a = args();
        a.log = true;
        a.log_rules = Some("R".into());
        run(&f, Path::new(CACHE), &a).unwrap();
        assert_eq!(
            f.calls(),
            vec![
                vec!["qs", "-c", "wernixshell", "ipc", "show"],
                vec!["qs", "-c", "wernixshell", "log", "-r", "R"],
            ]
        );
    }

    #[test]
    fn keep_log_line_filters_imagecache() {
        let bad = "WARN: Cannot open: file:///c/wernixshell/imagecache/x.png";
        assert!(!keep_log_line(bad, Path::new(CACHE)));
        assert!(keep_log_line("INFO: hello", Path::new(CACHE)));
        assert!(keep_log_line(
            "Cannot open: file:///other/imagecache/x",
            Path::new(CACHE)
        ));
    }

    #[test]
    fn foreground_start_drops_filtered_lines() {
        let f = FakeRunner::default();
        f.push_lines(&[
            "keep",
            "Cannot open: file:///c/wernixshell/imagecache/a",
            "keep2",
        ]);
        let mut out = Vec::new();
        start_shell(&f, Path::new(CACHE), &args(), &mut |l| {
            out.push(l.to_string())
        })
        .unwrap();
        assert_eq!(out, vec!["keep", "keep2"]);
    }

    fn noop_kill() -> impl Fn(i32) {
        |_| {}
    }

    #[test]
    fn shell_kill_no_instances() {
        let f = FakeRunner::default();
        f.push_output(b"No running instances for config\n".to_vec());
        let mut a = args();
        a.kill = true;
        run(&f, Path::new(CACHE), &a).unwrap();
        assert_eq!(
            f.calls(),
            vec![vec!["qs", "-c", "wernixshell", "list", "-j"]]
        );
    }

    #[test]
    fn non_positive_pids_are_never_killed() {
        let f = FakeRunner::default();
        let stuck = br#"[{"pid":0},{"pid":-1},{"pid":7}]"#.to_vec();
        f.push_output(stuck.clone());
        f.push_output(vec![]); // kill --pid 7
        for _ in 0..GRACEFUL_POLLS {
            f.push_output(stuck.clone());
        }
        f.push_output(stuck); // pids for SIGKILL
        f.push_output(b"No running instances".to_vec());
        let killed = std::cell::RefCell::new(vec![]);
        stop_instances(&f, &|| {}, &|pid| killed.borrow_mut().push(pid)).unwrap();
        assert_eq!(*killed.borrow(), vec![7]);
        assert!(
            f.calls()
                .iter()
                .all(|c| !c.contains(&"0".to_string()) && !c.contains(&"-1".to_string()))
        );
    }

    #[test]
    fn kill_graceful() {
        let f = FakeRunner::default();
        f.push_output(br#"[{"pid":11},{"pid":22}]"#.to_vec()); // list
        f.push_output(vec![]); // kill 11
        f.push_output(vec![]); // kill 22
        f.push_output(br#"[{"pid":11}]"#.to_vec()); // poll 1
        f.push_output(b"No running instances".to_vec()); // poll 2
        let sleeps = Cell::new(0);
        stop_instances(&f, &|| sleeps.set(sleeps.get() + 1), &noop_kill()).unwrap();
        let c = f.calls();
        assert_eq!(c[1], vec!["qs", "-c", "wernixshell", "kill", "--pid", "11"]);
        assert_eq!(c[2], vec!["qs", "-c", "wernixshell", "kill", "--pid", "22"]);
        assert_eq!(c.len(), 5);
        assert_eq!(sleeps.get(), 1);
    }

    #[test]
    fn kill_escalates_to_sigkill_then_bails() {
        let f = FakeRunner::default();
        let stuck = br#"[{"pid":7}]"#.to_vec();
        f.push_output(stuck.clone()); // initial list
        f.push_output(vec![]); // kill --pid
        for _ in 0..GRACEFUL_POLLS {
            f.push_output(stuck.clone());
        }
        f.push_output(stuck.clone()); // pids for SIGKILL
        for _ in 0..FORCE_POLLS {
            f.push_output(stuck.clone());
        }
        let killed = std::cell::RefCell::new(vec![]);
        let err = stop_instances(&f, &|| {}, &|pid| killed.borrow_mut().push(pid)).unwrap_err();
        assert_eq!(err.to_string(), "an instance of the shell is still running");
        assert_eq!(*killed.borrow(), vec![7]);
    }

    #[test]
    fn kill_escalates_then_succeeds() {
        let f = FakeRunner::default();
        let stuck = br#"[{"pid":7}]"#.to_vec();
        f.push_output(stuck.clone());
        f.push_output(vec![]);
        for _ in 0..GRACEFUL_POLLS {
            f.push_output(stuck.clone());
        }
        f.push_output(stuck); // pids for SIGKILL
        f.push_output(b"No running instances".to_vec()); // after SIGKILL
        stop_instances(&f, &|| {}, &noop_kill()).unwrap();
    }
}
