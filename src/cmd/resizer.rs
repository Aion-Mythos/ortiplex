use crate::cli::ResizerArgs;
use crate::config::{Config, RuleConfig};
use crate::hypr::{Hypr, SocketHypr};
use anyhow::{Result, bail};
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::io::BufRead;
use std::time::{Duration, Instant};

pub use crate::cli::MatchType;

impl MatchType {
    fn parse(s: &str) -> Option<MatchType> {
        Some(match s {
            "initialTitle" => MatchType::InitialTitle,
            "titleContains" => MatchType::TitleContains,
            "titleExact" => MatchType::TitleExact,
            "titleRegex" => MatchType::TitleRegex,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            MatchType::InitialTitle => "initialTitle",
            MatchType::TitleContains => "titleContains",
            MatchType::TitleExact => "titleExact",
            MatchType::TitleRegex => "titleRegex",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub match_type: MatchType,
    pub width: String,
    pub height: String,
    pub actions: Vec<String>,
}

impl Rule {
    fn new(name: &str, match_type: MatchType, width: &str, height: &str, actions: &[&str]) -> Rule {
        Rule {
            name: name.into(),
            match_type,
            width: width.into(),
            height: height.into(),
            actions: actions.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// None (with a warning) when the config names an unknown match type.
    fn from_config(c: &RuleConfig) -> Option<Rule> {
        let Some(match_type) = MatchType::parse(&c.match_type) else {
            warn(&format!(
                "ignoring rule '{}': unknown matchType '{}'",
                c.name, c.match_type
            ));
            return None;
        };
        Some(Rule {
            name: c.name.clone(),
            match_type,
            width: c.width.clone(),
            height: c.height.clone(),
            actions: c.actions.clone(),
        })
    }
}

impl From<&Rule> for RuleConfig {
    fn from(r: &Rule) -> RuleConfig {
        RuleConfig {
            name: r.name.clone(),
            match_type: r.match_type.as_str().into(),
            width: r.width.clone(),
            height: r.height.clone(),
            actions: r.actions.clone(),
        }
    }
}

/// The built-in rules; the single source of truth (`Config::default` uses it).
pub fn default_rules() -> Vec<Rule> {
    vec![
        Rule::new(
            "(Bitwarden",
            MatchType::TitleContains,
            "20%",
            "54%",
            &["float", "center"],
        ),
        Rule::new(
            "^[Pp]icture(-| )in(-| )[Pp]icture$",
            MatchType::TitleRegex,
            "",
            "",
            &["pip"],
        ),
    ]
}

fn info(m: &str) {
    eprintln!("info: {m}");
}
fn warn(m: &str) {
    eprintln!("warning: {m}");
}
fn error(m: &str) {
    eprintln!("error: {m}");
}

/// Whether `rule` matches; Err on an invalid regex.
fn rule_matches(rule: &Rule, title: &str, initial_title: &str) -> Result<bool, regex::Error> {
    Ok(match rule.match_type {
        MatchType::InitialTitle => initial_title == rule.name,
        MatchType::TitleContains => title.contains(&rule.name),
        MatchType::TitleExact => title == rule.name,
        MatchType::TitleRegex => Regex::new(&rule.name)?.is_match(title),
    })
}

/// First matching rule; rules with an invalid regex are skipped with a warning.
pub fn match_rule<'a>(rules: &'a [Rule], title: &str, initial_title: &str) -> Option<&'a Rule> {
    rules
        .iter()
        .find(|r| match rule_matches(r, title, initial_title) {
            Ok(m) => m,
            Err(_) => {
                warn(&format!("invalid regex pattern in rule '{}'", r.name));
                false
            }
        })
}

#[derive(Debug, Clone, Copy)]
pub struct Monitor {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub scale: f64,
}

/// Quarter-monitor-height PiP size in the bottom-right corner: (w, h, x, y).
pub fn pip_geometry(win_w: f64, win_h: f64, mon: &Monitor) -> (i64, i64, i64, i64) {
    let mh = mon.h / mon.scale;
    let mw = mon.w / mon.scale;
    let f = mh / 4.0 / win_h;
    let sw = ((win_w * f) as i64).max(200);
    let sh = ((win_h * f) as i64).max(150);
    let off = mw.min(mh) * 0.03;
    let x = mon.x + mw - sw as f64 - off;
    let y = mon.y + mh - sh as f64 - off;
    (sw, sh, x as i64, y as i64)
}

pub fn make_resize(lua: bool, width: &str, height: &str, address: &str) -> String {
    if lua {
        format!(
            "dispatch hl.dsp.window.resize({{x = {width}, y = {height}, exact = true, window = \"address:{address}\"}})"
        )
    } else {
        format!("dispatch resizewindowpixel exact {width} {height},address:{address}")
    }
}

pub fn make_move(lua: bool, x: i64, y: i64, address: &str) -> String {
    if lua {
        format!("dispatch hl.dsp.window.move({{x = {x}, y = {y}, window = \"address:{address}\"}})")
    } else {
        format!("dispatch movewindowpixel exact {x} {y},address:{address}")
    }
}

pub fn make_float(lua: bool, address: &str) -> String {
    if lua {
        format!(
            "dispatch hl.dsp.window.float({{action = \"toggle\", window = \"address:{address}\"}})"
        )
    } else {
        format!("dispatch togglefloating address:{address}")
    }
}

pub fn make_center(lua: bool) -> String {
    if lua {
        "dispatch hl.dsp.window.center()".into()
    } else {
        "dispatch centerwindow".into()
    }
}

/// The same key is ignored for one second after it last passed.
#[derive(Default)]
pub struct RateLimiter {
    last: HashMap<String, Instant>,
}

impl RateLimiter {
    pub fn is_limited(&mut self, key: &str) -> bool {
        self.is_limited_at(key, Instant::now())
    }

    fn is_limited_at(&mut self, key: &str, now: Instant) -> bool {
        if let Some(&t) = self.last.get(key)
            && now < t + Duration::from_secs(1)
        {
            return true;
        }
        self.last.insert(key.to_string(), now);
        false
    }
}

fn clients(h: &dyn Hypr) -> Option<Vec<Value>> {
    match h.json("clients") {
        Ok(Value::Array(a)) => Some(a),
        _ => None,
    }
}

fn find_client(h: &dyn Hypr, address: &str) -> Option<Value> {
    clients(h)?
        .into_iter()
        .find(|c| c["address"].as_str() == Some(address))
}

fn find_in(h: &dyn Hypr, msg: &str, key: &str, want: &Value) -> Option<Value> {
    match h.json(msg) {
        Ok(Value::Array(a)) => a.into_iter().find(|v| &v[key] == want && !want.is_null()),
        _ => None,
    }
}

fn apply_pip(h: &dyn Hypr, window_id: &str) {
    let address = format!("0x{window_id}");
    let Some(window) = find_client(h, &address) else {
        return;
    };
    if window["floating"].as_bool() != Some(true) {
        return;
    }
    let Some(workspace) = find_in(h, "workspaces", "name", &window["workspace"]["name"]) else {
        return;
    };
    let Some(mon) = find_in(h, "monitors", "id", &workspace["monitorID"]) else {
        return;
    };
    let (Some(ww), Some(wh)) = (window["size"][0].as_f64(), window["size"][1].as_f64()) else {
        return;
    };
    if wh <= 0.0 {
        return;
    }
    let g = |k: &str| mon[k].as_f64();
    let (Some(x), Some(y), Some(w), Some(hh), Some(scale)) =
        (g("x"), g("y"), g("width"), g("height"), g("scale"))
    else {
        return;
    };
    if scale <= 0.0 {
        return;
    }
    let monitor = Monitor {
        x,
        y,
        w,
        h: hh,
        scale,
    };
    let (sw, sh, mx, my) = pip_geometry(ww, wh, &monitor);
    let lua = h.is_lua();
    let cmds = [
        make_resize(lua, &sw.to_string(), &sh.to_string(), &address),
        make_move(lua, mx, my, &address),
    ];
    match h.batch(&cmds) {
        Ok(_) => info(&format!(
            "Applied PiP action to window {address}: {sw}x{sh} at ({mx}, {my})"
        )),
        Err(e) => error(&format!(
            "failed to apply PiP action to window {address}: {e}"
        )),
    }
}

/// Returns false when the batch failed.
fn apply_actions(
    h: &dyn Hypr,
    window_id: &str,
    width: &str,
    height: &str,
    actions: &[String],
) -> bool {
    let has = |a: &str| actions.iter().any(|x| x == a);
    let address = format!("0x{window_id}");
    let lua = h.is_lua();
    let mut cmds = Vec::new();

    if has("float")
        && let Some(c) = find_client(h, &address)
        && c["floating"].as_bool() != Some(true)
    {
        cmds.push(make_float(lua, &address));
    }
    if has("pip") {
        // PiP only works on floating windows: send the queued float first.
        if !cmds.is_empty()
            && let Err(e) = h.batch(&cmds)
        {
            error(&format!("failed to float window {address}: {e}"));
            return false;
        }
        apply_pip(h, window_id);
        return true;
    }
    cmds.push(make_resize(lua, width, height, &address));
    if has("center") {
        cmds.push(make_center(lua));
    }
    match h.batch(&cmds) {
        Ok(_) => {
            info(&format!(
                "Applied actions to window {address}: {width} x {height} ({})",
                actions.join(", ")
            ));
            true
        }
        Err(e) => {
            error(&format!(
                "failed to apply window actions for window {address}: {e}"
            ));
            false
        }
    }
}

fn valid_id(id: &str) -> bool {
    id.chars().all(|c| c.is_ascii_hexdigit())
}

/// Handle one socket2 event line (`windowtitlev2...` or `openwindow...`).
pub fn handle_event(h: &dyn Hypr, rules: &[Rule], limiter: &mut RateLimiter, event: &str) {
    // Hyprland sends `windowtitle` and `windowtitlev2` for one change; use only v2.
    if event.starts_with("windowtitlev2>>") {
        handle_title_event(h, rules, limiter, event);
    } else if event.starts_with("openwindow") {
        handle_open_event(h, rules, limiter, event);
    }
}

/// The payload after `name>>` (or `name>>>` on some Hyprland versions).
fn payload(event: &str) -> Option<&str> {
    let (_, rest) = event.split_once(">>")?;
    Some(rest.trim_start_matches('>'))
}

fn handle_title_event(h: &dyn Hypr, rules: &[Rule], limiter: &mut RateLimiter, event: &str) {
    let Some(data) = payload(event) else {
        warn("failed to parse window title event");
        return;
    };
    let id = data.split(',').next().unwrap_or("");
    if !valid_id(id) {
        warn(&format!("invalid window ID format: {id}"));
        return;
    }
    let Some(w) = find_client(h, &format!("0x{id}")) else {
        return;
    };
    let title = w["title"].as_str().unwrap_or("");
    let initial = w["initialTitle"].as_str().unwrap_or("");
    if let Some(rule) = match_rule(rules, title, initial) {
        if limiter.is_limited(id) {
            return;
        }
        info(&format!("Matched rule '{}' for window 0x{id}", rule.name));
        apply_actions(h, id, &rule.width, &rule.height, &rule.actions);
    }
}

fn handle_open_event(h: &dyn Hypr, rules: &[Rule], limiter: &mut RateLimiter, event: &str) {
    let parsed = payload(event).and_then(|d| {
        let mut p = d.splitn(4, ',');
        Some((p.next()?, p.next()?, p.next()?, p.next()?))
    });
    let Some((id, _workspace, _class, title)) = parsed else {
        warn("failed to parse window open event");
        return;
    };
    if !valid_id(id) {
        warn(&format!("invalid window ID format: {id}"));
        return;
    }
    if let Some(rule) = match_rule(rules, title, title) {
        if limiter.is_limited(id) {
            return;
        }
        info(&format!(
            "Matched rule '{}' for new window 0x{id}",
            rule.name
        ));
        apply_actions(h, id, &rule.width, &rule.height, &rule.actions);
    }
}

fn run_daemon(h: &SocketHypr, rules: &[Rule]) -> Result<()> {
    info("Hyprland window resizer started");
    info(&format!("Loaded {} window rules", rules.len()));
    let stream = h.event_stream()?;
    info("Connected to Hyprland socket, listening for events...");
    let mut limiter = RateLimiter::default();
    // Lossy: a window title that isn't UTF-8 must not end the daemon.
    for line in stream.split(b'\n') {
        let line = String::from_utf8_lossy(&line?).into_owned();
        if !line.is_empty() {
            handle_event(h, rules, &mut limiter, &line);
        }
    }
    bail!("Hyprland event socket closed")
}

/// The active window's (address without 0x, title, floating).
fn active_window(h: &dyn Hypr, failed: &str) -> Option<(String, String, bool)> {
    let w = match h.json("activewindow") {
        Ok(w) => w,
        Err(e) => {
            error(&format!("{failed}: {e}"));
            return None;
        }
    };
    if w["address"].as_str().is_none_or(str::is_empty) {
        error("no active window found");
        return None;
    }
    let Some(id) = w["address"].as_str().and_then(|a| a.strip_prefix("0x")) else {
        error("invalid window address");
        return None;
    };
    Some((
        id.to_string(),
        w["title"].as_str().unwrap_or("").to_string(),
        w["floating"].as_bool() == Some(true),
    ))
}

fn run_pip_mode(h: &dyn Hypr) {
    let Some((id, title, floating)) = active_window(h, "failed to apply PiP to active window")
    else {
        return;
    };
    if !floating {
        warn(&format!(
            "window '{title}' is not floating; PiP only works on floating windows."
        ));
        return;
    }
    info(&format!("Applying PiP to active window: '{title}'"));
    apply_pip(h, &id);
    info("PiP applied successfully");
}

/// None when the clients query failed (already reported).
fn find_matching_windows(h: &dyn Hypr, rule: &Rule) -> Option<Vec<Value>> {
    let all = match h.json("clients") {
        Ok(Value::Array(a)) => a,
        Ok(_) => Vec::new(),
        Err(e) => {
            error(&format!("failed to find matching windows: {e}"));
            return None;
        }
    };
    let mut out = Vec::new();
    for w in all {
        let title = w["title"].as_str().unwrap_or("");
        let initial = w["initialTitle"].as_str().unwrap_or("");
        match rule_matches(rule, title, initial) {
            Ok(true) => out.push(w),
            Ok(false) => {}
            Err(_) => {
                warn(&format!("invalid regex pattern '{}'", rule.name));
                return Some(Vec::new());
            }
        }
    }
    Some(out)
}

fn run_active_mode(h: &dyn Hypr, rule: &Rule) {
    if rule.name.eq_ignore_ascii_case("active") {
        let Some((id, title, _)) = active_window(h, "failed to apply rule") else {
            return;
        };
        info(&format!("Applying rule to active window 0x{id}: '{title}'"));
        if apply_actions(h, &id, &rule.width, &rule.height, &rule.actions) {
            info("Rule applied successfully");
        } else {
            error("failed to apply rule");
        }
        return;
    }
    let Some(windows) = find_matching_windows(h, rule) else {
        return;
    };
    if windows.is_empty() {
        warn(&format!(
            "no windows found matching pattern '{}' with match type '{}'",
            rule.name,
            rule.match_type.as_str()
        ));
        return;
    }
    info(&format!("Found {} matching window(s)", windows.len()));
    let mut ok = 0;
    for w in &windows {
        let Some(id) = w["address"].as_str().and_then(|a| a.strip_prefix("0x")) else {
            continue;
        };
        info(&format!(
            "Applying rule to window 0x{id}: '{}'",
            w["title"].as_str().unwrap_or("")
        ));
        if apply_actions(h, id, &rule.width, &rule.height, &rule.actions) {
            ok += 1;
        }
    }
    info(&format!(
        "Successfully applied rule to {ok}/{} windows",
        windows.len()
    ));
}

pub fn run(h: &SocketHypr, config: &Config, args: &ResizerArgs) -> Result<()> {
    let non_empty = |s: &Option<String>| s.clone().filter(|s| !s.is_empty());
    if args.daemon {
        let rules: Vec<Rule> = config
            .resizer_rules
            .iter()
            .filter_map(Rule::from_config)
            .collect();
        return run_daemon(h, &rules);
    }
    let pattern = non_empty(&args.pattern);
    if pattern.as_deref() == Some("pip") {
        run_pip_mode(h);
    } else if let (Some(name), Some(mt), Some(width), Some(height), Some(actions)) = (
        pattern,
        args.match_type,
        non_empty(&args.width),
        non_empty(&args.height),
        non_empty(&args.actions),
    ) {
        let rule = Rule {
            name,
            match_type: mt,
            width,
            height,
            actions: actions.split(',').map(String::from).collect(),
        };
        run_active_mode(h, &rule);
    } else {
        info(
            "Resizer daemon - use --daemon to start, 'pip' for quick pip mode, or provide pattern, match_type, width, height, and actions for active mode",
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::FakeHypr;
    use serde_json::json;

    fn rule(name: &str, mt: MatchType) -> Rule {
        Rule::new(name, mt, "10", "20", &["float"])
    }

    #[test]
    fn match_rule_kinds() {
        let r = [rule("Foo", MatchType::InitialTitle)];
        assert!(match_rule(&r, "x", "Foo").is_some());
        assert!(match_rule(&r, "Foo", "x").is_none());
        let r = [rule("oo", MatchType::TitleContains)];
        assert!(match_rule(&r, "Foo bar", "").is_some());
        assert!(match_rule(&r, "bar", "").is_none());
        let r = [rule("Foo", MatchType::TitleExact)];
        assert!(match_rule(&r, "Foo", "").is_some());
        assert!(match_rule(&r, "Foo ", "").is_none());
        let r = default_rules();
        assert_eq!(
            match_rule(&r, "Picture-in-Picture", "").unwrap().actions,
            vec!["pip"]
        );
        assert!(match_rule(&r, "xPicture in Picture", "").is_none());
        assert_eq!(
            match_rule(&r, "x (Bitwarden y", "").unwrap().name,
            "(Bitwarden"
        );
    }

    #[test]
    fn invalid_regex_skipped() {
        let r = [
            rule("(unclosed", MatchType::TitleRegex),
            rule("ok", MatchType::TitleContains),
        ];
        assert_eq!(match_rule(&r, "ok (unclosed", "").unwrap().name, "ok");
    }

    #[test]
    fn pip_geometry_1080p() {
        let m = Monitor {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1080.0,
            scale: 1.0,
        };
        assert_eq!(pip_geometry(1280.0, 720.0, &m), (480, 270, 1407, 777));
    }

    #[test]
    fn pip_min_size() {
        let m = Monitor {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1080.0,
            scale: 1.0,
        };
        // Tiny window scales up to a quarter of the monitor height.
        let (w, h, ..) = pip_geometry(10.0, 10.0, &m);
        assert_eq!((w, h), (270, 270));
        let small = Monitor {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 400.0,
            scale: 1.0,
        };
        let (w, h, ..) = pip_geometry(1000.0, 1000.0, &small);
        assert_eq!((w, h), (200, 150));
    }

    #[test]
    fn resize_cmd_classic_and_lua() {
        assert_eq!(
            make_resize(false, "20%", "54%", "0xab"),
            "dispatch resizewindowpixel exact 20% 54%,address:0xab"
        );
        assert_eq!(
            make_resize(true, "20%", "54%", "0xab"),
            "dispatch hl.dsp.window.resize({x = 20%, y = 54%, exact = true, window = \"address:0xab\"})"
        );
        assert_eq!(
            make_move(false, 1, 2, "0xab"),
            "dispatch movewindowpixel exact 1 2,address:0xab"
        );
        assert_eq!(
            make_move(true, 1, 2, "0xab"),
            "dispatch hl.dsp.window.move({x = 1, y = 2, window = \"address:0xab\"})"
        );
        assert_eq!(
            make_float(false, "0xab"),
            "dispatch togglefloating address:0xab"
        );
        assert_eq!(
            make_float(true, "0xab"),
            "dispatch hl.dsp.window.float({action = \"toggle\", window = \"address:0xab\"})"
        );
        assert_eq!(make_center(false), "dispatch centerwindow");
        assert_eq!(make_center(true), "dispatch hl.dsp.window.center()");
    }

    #[test]
    fn rate_limit_within_second() {
        let mut l = RateLimiter::default();
        let t = Instant::now();
        assert!(!l.is_limited_at("a", t));
        assert!(l.is_limited_at("a", t + Duration::from_millis(999)));
        assert!(!l.is_limited_at("b", t + Duration::from_millis(10)));
        assert!(!l.is_limited_at("a", t + Duration::from_millis(1000)));
    }

    fn client(floating: bool) -> Value {
        json!([{"address": "0xab", "title": "x (Bitwarden", "initialTitle": "i", "floating": floating}])
    }

    #[test]
    fn float_only_when_not_floating() {
        let rules = default_rules();
        let f = FakeHypr::default();
        f.set_json("clients", client(false));
        handle_event(&f, &rules, &mut RateLimiter::default(), "windowtitlev2>>ab");
        assert_eq!(
            f.batches.borrow()[0],
            vec![
                "dispatch togglefloating address:0xab",
                "dispatch resizewindowpixel exact 20% 54%,address:0xab",
                "dispatch centerwindow",
            ]
        );

        let f = FakeHypr::default();
        f.set_json("clients", client(true));
        handle_event(
            &f,
            &rules,
            &mut RateLimiter::default(),
            "windowtitlev2>>>ab",
        );
        assert_eq!(
            f.batches.borrow()[0],
            vec![
                "dispatch resizewindowpixel exact 20% 54%,address:0xab",
                "dispatch centerwindow",
            ]
        );
    }

    #[test]
    fn open_event_matches_title_and_rate_limits() {
        let rules = default_rules();
        let f = FakeHypr::default();
        f.set_json("clients", client(true));
        let mut l = RateLimiter::default();
        let ev = "openwindow>>ab,1,cls,my (Bitwarden, x";
        handle_event(&f, &rules, &mut l, ev);
        handle_event(&f, &rules, &mut l, ev);
        assert_eq!(f.batches.borrow().len(), 1);
        handle_event(&f, &rules, &mut l, "openwindow>>zz,1,cls,(Bitwarden");
        handle_event(&f, &rules, &mut l, "openwindow>>ab");
        assert_eq!(f.batches.borrow().len(), 1);
    }

    #[test]
    fn pip_event_resizes_and_moves() {
        let rules = default_rules();
        let f = FakeHypr::default();
        f.set_json(
            "clients",
            json!([{"address": "0xab", "title": "Picture-in-Picture", "initialTitle": "",
                    "floating": true, "workspace": {"name": "1"}, "size": [1280, 720]}]),
        );
        f.set_json("workspaces", json!([{"name": "1", "monitorID": 0}]));
        f.set_json(
            "monitors",
            json!([{"id": 0, "x": 0, "y": 0, "width": 1920, "height": 1080, "scale": 1.0}]),
        );
        handle_event(&f, &rules, &mut RateLimiter::default(), "windowtitlev2>>ab");
        assert_eq!(
            f.batches.borrow()[0],
            vec![
                "dispatch resizewindowpixel exact 480 270,address:0xab",
                "dispatch movewindowpixel exact 1407 777,address:0xab",
            ]
        );
    }

    #[test]
    fn active_mode_filters_and_applies() {
        let f = FakeHypr::default();
        f.set_json(
            "clients",
            json!([
                {"address": "0x1", "title": "foo", "initialTitle": ""},
                {"address": "0x2", "title": "bar", "initialTitle": ""},
            ]),
        );
        let r = Rule::new("foo", MatchType::TitleExact, "100", "200", &["center"]);
        run_active_mode(&f, &r);
        assert_eq!(
            f.batches.borrow().as_slice(),
            [vec![
                "dispatch resizewindowpixel exact 100 200,address:0x1".to_string(),
                "dispatch centerwindow".to_string()
            ]]
        );
    }

    #[test]
    fn float_is_sent_before_pip() {
        let f = FakeHypr::default();
        f.set_json("clients", json!([{"address": "0xab", "floating": false}]));
        let actions = ["float".to_string(), "pip".to_string()];
        assert!(apply_actions(&f, "ab", "", "", &actions));
        assert_eq!(
            f.batches.borrow()[0],
            ["dispatch togglefloating address:0xab"]
        );
    }

    #[test]
    fn plain_windowtitle_event_is_ignored() {
        let f = FakeHypr::default();
        f.set_json("clients", client(true));
        let rules = [rule("Bitwarden", MatchType::TitleContains)];
        handle_event(&f, &rules, &mut RateLimiter::default(), "windowtitle>>ab,x");
        assert!(f.batches.borrow().is_empty());
    }

    #[test]
    fn ipc_errors_are_not_swallowed() {
        let f = FakeHypr::default(); // no canned replies: every query errors
        assert!(active_window(&f, "x").is_none());
        let r = Rule::new("foo", MatchType::TitleExact, "1", "2", &[]);
        assert!(find_matching_windows(&f, &r).is_none());
    }

    #[test]
    fn config_defaults_roundtrip_to_rules() {
        let back: Vec<Rule> = Config::default()
            .resizer_rules
            .iter()
            .filter_map(Rule::from_config)
            .collect();
        assert_eq!(back, default_rules());
    }
}
