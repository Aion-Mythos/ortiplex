//! Everything the Ortiplex window asks for, in plain Rust so it can be tested
//! without Qt. The QML side talks to this through the bridge as JSON.
//!
//! Hard rule: nothing here installs, updates, removes or downloads packages.
//! Package commands only ever reach the person as text to copy and run in a
//! terminal themselves.

use anyhow::{Context, Result, anyhow, bail};
use ortiplex::cmd::{shell, toggle};
use ortiplex::config::{self, Config, RuleConfig};
use ortiplex::daemon::{self, Request};
use ortiplex::paths::Paths;
use ortiplex::runner::Runner;
use ortiplex::{cheat, snap};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

/// Subcommands that download, install or remove software. The GUI shows these
/// as text to copy, never with a button that runs them.
pub const PACKAGE_COMMANDS: [&str; 6] =
    ["install", "remove", "search", "update", "get", "letmeripp"];

/// The commands on the Overview and Snapshots pages' "stay in the terminal" card.
pub const TERMINAL_CARD: [(&str, &str); 3] = [
    (
        "ortiplex install <package>",
        "Install apps and packages with yay",
    ),
    ("ortiplex update", "Update the whole system"),
    (
        "ortiplex get plasma",
        "Install a bundle, like the Plasma desktop",
    ),
];

/// The subcommand of an `ortiplex ...` line.
fn subcommand(command: &str) -> Option<&str> {
    let mut words = command.split_whitespace();
    (words.next() == Some("ortiplex"))
        .then(|| words.next())
        .flatten()
}

pub fn is_package_command(command: &str) -> bool {
    subcommand(command).is_some_and(|s| PACKAGE_COMMANDS.contains(&s))
}

/// The form of a cheat-sheet line that can be run as is: optional `[...]`
/// parts dropped. None when it needs something filled in (`<...>`) or it is a
/// package command.
pub fn runnable_form(command: &str) -> Option<String> {
    if is_package_command(command) || command.contains('<') {
        return None;
    }
    let mut out = Vec::new();
    let mut depth = 0usize;
    for word in command.split_whitespace() {
        let opens = word.matches('[').count();
        let closes = word.matches(']').count();
        if depth == 0 && opens == 0 {
            out.push(word);
        }
        depth = (depth + opens).saturating_sub(closes);
    }
    Some(out.join(" "))
}

/// The cheat sheet as the Commands page shows it.
pub fn cheat_json() -> Value {
    let sections: Vec<Value> = cheat::sections()
        .into_iter()
        .map(|s| {
            let entries: Vec<Value> = s
                .entries
                .iter()
                .map(|e| {
                    json!({
                        "command": e.command,
                        "description": e.description,
                        "terminalOnly": is_package_command(&e.command),
                        "run": runnable_form(&e.command),
                    })
                })
                .collect();
            json!({ "title": s.title, "entries": entries })
        })
        .collect();
    json!(sections)
}

pub fn terminal_card_json() -> Value {
    json!(
        TERMINAL_CARD
            .iter()
            .map(|(c, d)| json!({ "command": c, "description": d }))
            .collect::<Vec<_>>()
    )
}

/// `PRETTY_NAME` (or `NAME VERSION_ID`) from an os-release file.
pub fn os_name(os_release: &str) -> String {
    let mut fields = std::collections::HashMap::new();
    for line in os_release.lines() {
        if let Some((k, v)) = line.split_once('=') {
            fields.insert(k.trim(), v.trim().trim_matches('"').to_string());
        }
    }
    if let Some(p) = fields.get("PRETTY_NAME").filter(|p| !p.is_empty()) {
        return p.clone();
    }
    let name = fields
        .get("NAME")
        .cloned()
        .unwrap_or_else(|| "Linux".into());
    match fields.get("VERSION_ID") {
        Some(v) => format!("{name} {v}"),
        None => name,
    }
}

/// The settings the Windows and Capture pages edit.
pub fn config_json(paths: &Paths) -> Value {
    let cfg = Config::load(&paths.config_file);
    let toggles = toggle::deep_merge(&cfg.toggles, &toggle::defaults());
    let workspaces: Vec<Value> = toggles
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(ws, apps)| {
                    let apps: Vec<Value> = apps
                        .as_object()
                        .map(|a| {
                            a.iter()
                                .map(|(app, v)| {
                                    let on =
                                        v.get("enable").and_then(Value::as_bool).unwrap_or(false);
                                    json!({ "app": app, "enabled": on })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({ "workspace": ws, "apps": apps })
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "configFile": paths.config_file.display().to_string(),
        "rules": cfg.resizer_rules,
        "matchTypes": config::MATCH_TYPES,
        "actions": config::RULE_ACTIONS,
        "workspaces": workspaces,
        "extraArgs": cfg.record_extra_args,
        "postHook": cfg.wallpaper_post_hook.unwrap_or_default(),
        "wallpapersDir": paths.wallpapers_dir.display().to_string(),
        "screenshotsDir": paths.screenshots_dir.display().to_string(),
        "recordingsDir": paths.recordings_dir.display().to_string(),
    })
}

pub fn save_rules(paths: &Paths, arg: &str) -> Result<Value> {
    let rules: Vec<RuleConfig> = serde_json::from_str(arg).context("rules are not valid JSON")?;
    config::save_resizer_rules(&paths.config_file, &rules)?;
    Ok(json!({ "saved": rules.len() }))
}

/// Problems with one rule, for the rule editor to show before saving.
pub fn check_rule(arg: &str) -> Result<Value> {
    let rule: RuleConfig = serde_json::from_str(arg).context("rule is not valid JSON")?;
    Ok(json!({ "problem": rule.problem() }))
}

#[derive(Deserialize)]
struct ToggleArg {
    workspace: String,
    app: String,
    on: bool,
}

pub fn set_toggle(paths: &Paths, arg: &str) -> Result<Value> {
    let t: ToggleArg = serde_json::from_str(arg)?;
    config::set_toggle_enabled(&paths.config_file, &t.workspace, &t.app, t.on)?;
    Ok(json!({}))
}

#[derive(Deserialize)]
struct CaptureArg {
    #[serde(rename = "extraArgs")]
    extra_args: String,
    #[serde(rename = "postHook")]
    post_hook: String,
}

pub fn save_capture(paths: &Paths, arg: &str) -> Result<Value> {
    let c: CaptureArg = serde_json::from_str(arg)?;
    let args = shlex::split(&c.extra_args)
        .ok_or_else(|| anyhow!("the record arguments have an unclosed quote"))?;
    config::save_capture(&paths.config_file, &args, c.post_hook.trim())?;
    Ok(json!({ "extraArgs": args }))
}

// ----- pending rollback -----
//
// The daemon has no way to report which snapshot boots next, so the GUI keeps
// its own note when you pick one, tied to this boot. After a reboot it clears.

const PENDING_FILE: &str = "gui-pending-fallback.json";

fn current_boot() -> String {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn read_pending(state_dir: &Path, boot_id: &str) -> Option<String> {
    let text = std::fs::read_to_string(state_dir.join(PENDING_FILE)).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    if v.get("boot").and_then(Value::as_str) != Some(boot_id) {
        let _ = std::fs::remove_file(state_dir.join(PENDING_FILE));
        return None;
    }
    v.get("name").and_then(Value::as_str).map(str::to_string)
}

pub fn write_pending(state_dir: &Path, boot_id: &str, name: &str) -> Result<()> {
    std::fs::create_dir_all(state_dir)?;
    let text = serde_json::to_string(&json!({ "name": name, "boot": boot_id }))?;
    std::fs::write(state_dir.join(PENDING_FILE), text)?;
    Ok(())
}

pub fn pending_json(paths: &Paths) -> Value {
    json!({ "name": read_pending(&paths.state_dir, &current_boot()) })
}

pub fn valid_snapshot_name(name: &str) -> bool {
    snap::valid_name(name)
}

// ----- the root daemon (run off the GUI thread) -----

/// The message pages look for to offer the command that starts the service.
pub const NO_SERVICE: &str = "the Ortiplex service isn't running";

fn need_daemon() -> Result<()> {
    if !daemon::available() {
        bail!(NO_SERVICE);
    }
    Ok(())
}

/// A socket file left behind by a stopped service still exists, so a refused
/// connection means the same as no socket at all.
fn service_error(e: anyhow::Error) -> anyhow::Error {
    if format!("{e:#}").contains("cannot reach the ortiplex daemon") {
        anyhow!(NO_SERVICE)
    } else {
        e
    }
}

pub fn snapshots() -> Result<Value> {
    need_daemon()?;
    Ok(json!(daemon::snapshots().map_err(service_error)?))
}

pub fn take_snapshot(name: &str) -> Result<Value> {
    if !valid_snapshot_name(name) {
        bail!("use 1 to 64 letters, digits, dots, dashes or underscores");
    }
    need_daemon()?;
    daemon::ask(&Request::Snap {
        name: name.to_string(),
    })
    .map_err(service_error)?;
    Ok(json!({ "name": name }))
}

pub fn fallback(paths: &Paths, name: &str) -> Result<Value> {
    need_daemon()?;
    daemon::ask(&Request::Fallback {
        name: name.to_string(),
    })
    .map_err(service_error)?;
    write_pending(&paths.state_dir, &current_boot(), name)?;
    Ok(json!({ "name": name }))
}

pub fn overview(r: &dyn Runner) -> Value {
    let os = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
        .map(|t| os_name(&t))
        .unwrap_or_else(|_| "Linux".into());
    // Asking for the snapshot list is the honest test of whether the service answers.
    let snaps = snapshots();
    json!({
        "os": os,
        "daemon": snaps.is_ok(),
        "snapshots": snaps.as_ref().ok(),
        "daemonError": snaps.as_ref().err().map(|e| format!("{e:#}")),
        "shellRunning": shell::is_running(r).unwrap_or(false),
        "terminalCard": terminal_card_json(),
    })
}

pub fn shell_status(r: &dyn Runner) -> Result<Value> {
    Ok(json!({ "running": shell::is_running(r)? }))
}

pub fn shell_log(r: &dyn Runner, paths: &Paths) -> Result<Value> {
    Ok(json!(shell::log_text(r, &paths.shell_cache_dir)?))
}

pub fn shell_restart(r: &dyn Runner, paths: &Paths) -> Result<Value> {
    shell::restart_detached(r, &paths.shell_cache_dir)?;
    Ok(json!({}))
}

pub fn shell_kill(r: &dyn Runner) -> Result<Value> {
    shell::kill(r)?;
    Ok(json!({}))
}

// ----- Open in terminal -----

/// Terminals tried in order when `$TERMINAL` isn't set or isn't installed.
const TERMINALS: [&str; 8] = [
    "foot",
    "kitty",
    "alacritty",
    "wezterm",
    "ghostty",
    "konsole",
    "gnome-terminal",
    "xterm",
];

/// Shows the command, runs it, then waits for Enter so the output stays readable.
const HOLD_SCRIPT: &str =
    r#"printf '$ %s\n\n' "$1"; sh -c "$1"; printf '\nPress Enter to close. '; read -r _"#;

/// The argv that opens `terminal` running `command` (passed as an argument,
/// never spliced into the script).
pub fn terminal_argv(terminal: &str, command: &str) -> Vec<String> {
    let name = Path::new(terminal)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(terminal);
    let mut argv: Vec<String> = vec![terminal.to_string()];
    match name {
        "gnome-terminal" | "ptyxis" => argv.push("--".into()),
        "wezterm" => argv.extend(["start".into(), "--".into()]),
        "foot" | "kitty" | "ghostty" => {}
        _ => argv.push("-e".into()),
    }
    argv.extend([
        "sh".into(),
        "-c".into(),
        HOLD_SCRIPT.into(),
        "sh".into(),
        command.into(),
    ]);
    argv
}

pub fn pick_terminal(env_terminal: Option<&str>, which: &dyn Fn(&str) -> bool) -> Option<String> {
    if let Some(t) = env_terminal.filter(|t| !t.is_empty())
        && which(t)
    {
        return Some(t.to_string());
    }
    TERMINALS.iter().find(|t| which(t)).map(|t| t.to_string())
}

/// Only runnable, non-package lines from the cheat sheet may be opened, so the
/// window can never be made to run anything else.
pub fn allowed_in_terminal(command: &str) -> bool {
    cheat::sections()
        .iter()
        .flat_map(|s| s.entries.iter())
        .filter_map(|e| runnable_form(&e.command))
        .any(|c| c == command)
}

pub fn open_in_terminal(r: &dyn Runner, command: &str) -> Result<Value> {
    if !allowed_in_terminal(command) {
        bail!("that command can only be copied");
    }
    let env = std::env::var("TERMINAL").ok();
    let term = pick_terminal(env.as_deref(), &|p| r.which(p))
        .ok_or_else(|| anyhow!("no terminal found; set $TERMINAL"))?;
    let argv = terminal_argv(&term, command);
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    r.spawn_detached(&refs)?;
    Ok(json!({ "terminal": term }))
}

/// Wraps a result for QML: `{"ok": true, "data": ...}` or `{"ok": false, "error": "..."}`.
pub fn wrap(r: Result<Value>) -> String {
    match r {
        Ok(data) => json!({ "ok": true, "data": data }).to_string(),
        Err(e) => json!({ "ok": false, "error": format!("{e:#}") }).to_string(),
    }
}

/// Quick calls, answered on the GUI thread.
pub fn call(r: &dyn Runner, paths: &Paths, method: &str, arg: &str) -> String {
    wrap(match method {
        "cheat" => Ok(cheat_json()),
        "terminalCard" => Ok(terminal_card_json()),
        "config" => Ok(config_json(paths)),
        "checkRule" => check_rule(arg),
        "saveRules" => save_rules(paths, arg),
        "setToggle" => set_toggle(paths, arg),
        "saveCapture" => save_capture(paths, arg),
        "pending" => Ok(pending_json(paths)),
        "validName" => Ok(json!(valid_snapshot_name(arg))),
        "openInTerminal" => open_in_terminal(r, arg),
        _ => Err(anyhow!("unknown call {method}")),
    })
}

/// Slow calls (the daemon, the shell), run on a worker thread.
pub fn call_slow(r: &dyn Runner, paths: &Paths, method: &str, arg: &str) -> String {
    wrap(match method {
        "overview" => Ok(overview(r)),
        "snapshots" => snapshots(),
        "takeSnapshot" => take_snapshot(arg),
        "fallback" => fallback(paths, arg),
        "shellStatus" => shell_status(r),
        "shellLog" => shell_log(r, paths),
        "shellRestart" => shell_restart(r, paths),
        "shellKill" => shell_kill(r),
        _ => Err(anyhow!("unknown call {method}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ortiplex::runner::FakeRunner;

    fn test_paths(dir: &Path) -> Paths {
        Paths::from_env(&|_| None, dir)
    }

    #[test]
    fn package_commands_are_never_runnable() {
        for c in [
            "ortiplex install [-y] <pkg>...",
            "ortiplex update [-y]",
            "ortiplex get [bundle]",
            "ortiplex letmeripp [-sn] [-y]",
            "ortiplex search <term>",
            "ortiplex remove [-y] <pkg>...",
        ] {
            assert!(is_package_command(c), "{c}");
            assert_eq!(runnable_form(c), None, "{c}");
            assert!(!allowed_in_terminal(&runnable_form(c).unwrap_or_default()));
        }
        assert!(!allowed_in_terminal("ortiplex update"));
        assert!(!allowed_in_terminal("ortiplex install firefox"));
    }

    #[test]
    fn every_package_line_in_the_cheat_sheet_is_terminal_only() {
        let v = cheat_json();
        for s in v.as_array().unwrap() {
            for e in s["entries"].as_array().unwrap() {
                let cmd = e["command"].as_str().unwrap();
                if is_package_command(cmd) {
                    assert_eq!(e["terminalOnly"], true, "{cmd}");
                    assert!(e["run"].is_null(), "{cmd}");
                }
            }
        }
    }

    #[test]
    fn runnable_forms() {
        assert_eq!(
            runnable_form("ortiplex screenshot [-r] [-f]").as_deref(),
            Some("ortiplex screenshot")
        );
        assert_eq!(
            runnable_form("ortiplex wallpaper [-r] [-f FILE]").as_deref(),
            Some("ortiplex wallpaper")
        );
        assert_eq!(
            runnable_form("ortiplex snaps").as_deref(),
            Some("ortiplex snaps")
        );
        assert_eq!(runnable_form("ortiplex snap <name>"), None);
        assert!(allowed_in_terminal("ortiplex snaps"));
        assert!(!allowed_in_terminal("ortiplex snaps; rm -rf ~"));
    }

    #[test]
    fn terminal_argv_passes_the_command_as_an_argument() {
        let a = terminal_argv("/usr/bin/kitty", "ortiplex snaps");
        assert_eq!(a[0], "/usr/bin/kitty");
        assert_eq!(&a[1..3], ["sh", "-c"]);
        assert_eq!(a.last().unwrap(), "ortiplex snaps");
        assert_eq!(terminal_argv("alacritty", "x")[1], "-e");
        assert_eq!(&terminal_argv("wezterm", "x")[1..3], ["start", "--"]);
        assert_eq!(terminal_argv("gnome-terminal", "x")[1], "--");
    }

    #[test]
    fn terminal_choice() {
        let have = |p: &str| p == "kitty" || p == "xterm";
        assert_eq!(
            pick_terminal(Some("xterm"), &have).as_deref(),
            Some("xterm")
        );
        assert_eq!(pick_terminal(Some("nope"), &have).as_deref(), Some("kitty"));
        assert_eq!(pick_terminal(None, &|_| false), None);
    }

    #[test]
    fn open_in_terminal_refuses_package_commands() {
        let r = FakeRunner::default();
        r.set_available(&["foot"]);
        let out = call(
            &r,
            &test_paths(Path::new("/nonexistent")),
            "openInTerminal",
            "ortiplex update",
        );
        assert!(out.contains("\"ok\":false"), "{out}");
        assert!(r.calls().is_empty());
        let out = call(
            &r,
            &test_paths(Path::new("/nonexistent")),
            "openInTerminal",
            "ortiplex snaps",
        );
        assert!(out.contains("\"ok\":true"), "{out}");
        assert_eq!(r.calls()[0][0], "foot");
    }

    #[test]
    fn os_names() {
        assert_eq!(
            os_name("NAME=\"Wernix\"\nPRETTY_NAME=\"Wernix OS 1.2\"\n"),
            "Wernix OS 1.2"
        );
        assert_eq!(os_name("NAME=Arch\nVERSION_ID=2026\n"), "Arch 2026");
        assert_eq!(os_name(""), "Linux");
    }

    #[test]
    fn pending_is_tied_to_the_boot() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_pending(dir.path(), "a"), None);
        write_pending(dir.path(), "a", "before-update").unwrap();
        assert_eq!(
            read_pending(dir.path(), "a").as_deref(),
            Some("before-update")
        );
        assert_eq!(read_pending(dir.path(), "b"), None);
        assert_eq!(read_pending(dir.path(), "a"), None, "a new boot clears it");
    }

    #[test]
    fn config_round_trip_through_calls() {
        let dir = tempfile::tempdir().unwrap();
        let paths = test_paths(dir.path());
        let cfg: Value =
            serde_json::from_str(&call(&FakeRunner::default(), &paths, "config", "")).unwrap();
        assert_eq!(cfg["ok"], true);
        assert!(
            cfg["data"]["rules"].as_array().unwrap().len() >= 2,
            "defaults show"
        );
        assert!(
            cfg["data"]["workspaces"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["workspace"] == "music")
        );

        let r = FakeRunner::default();
        let ok = call(
            &r,
            &paths,
            "setToggle",
            r#"{"workspace":"music","app":"spotify","on":false}"#,
        );
        assert!(ok.contains("\"ok\":true"), "{ok}");
        let ok = call(
            &r,
            &paths,
            "saveCapture",
            r#"{"extraArgs":"--codec 'h264 high'","postHook":" notify "}"#,
        );
        assert!(ok.contains("h264 high"), "{ok}");
        let bad = call(
            &r,
            &paths,
            "saveRules",
            r#"[{"name":"","matchType":"titleContains","width":"1","height":"1","actions":["float"]}]"#,
        );
        assert!(bad.contains("\"ok\":false"), "{bad}");

        let cfg: Value = serde_json::from_str(&call(&r, &paths, "config", "")).unwrap();
        let music = cfg["data"]["workspaces"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["workspace"] == "music")
            .unwrap()
            .clone();
        assert!(
            music["apps"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["app"] == "spotify" && a["enabled"] == false)
        );
        assert_eq!(cfg["data"]["extraArgs"], json!(["--codec", "h264 high"]));
        assert_eq!(cfg["data"]["postHook"], "notify");
    }

    #[test]
    fn refused_connections_read_as_no_service() {
        let e = service_error(anyhow!(
            "cannot reach the ortiplex daemon at /run/ortiplex.sock; run: x"
        ));
        assert_eq!(e.to_string(), NO_SERVICE);
        assert_eq!(
            service_error(anyhow!("snapshot exists")).to_string(),
            "snapshot exists"
        );
    }

    #[test]
    fn snapshot_names_are_checked_before_the_daemon() {
        let out = wrap(take_snapshot("-bad"));
        assert!(out.contains("letters"), "{out}");
    }
}
