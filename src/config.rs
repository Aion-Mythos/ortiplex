use anyhow::{Context, Result, bail};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

/// One window-resizer rule. JSON keys match the Python CLI's `resizer.rules`:
/// `name`, `matchType`, `width`, `height`, `actions`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct RuleConfig {
    pub name: String,
    #[serde(rename = "matchType")]
    pub match_type: String,
    #[serde(deserialize_with = "string_or_number")]
    pub width: String,
    #[serde(deserialize_with = "string_or_number")]
    pub height: String,
    pub actions: Vec<String>,
}

fn string_or_number<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => Ok(s),
        serde_json::Value::Number(n) => Ok(n.to_string()),
        other => Err(serde::de::Error::custom(format!(
            "expected string or number, got {other}"
        ))),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub toggles: serde_json::Value,
    pub record_extra_args: Vec<String>,
    pub resizer_rules: Vec<RuleConfig>,
    pub wallpaper_post_hook: Option<String>,
}

#[derive(Default, Deserialize)]
struct RawConfig {
    #[serde(default)]
    toggles: Option<serde_json::Value>,
    #[serde(default)]
    record: RawRecord,
    #[serde(default)]
    wallpaper: RawWallpaper,
    #[serde(default)]
    resizer: RawResizer,
}

#[derive(Default, Deserialize)]
struct RawRecord {
    #[serde(default, rename = "extraArgs")]
    extra_args: Vec<String>,
}

#[derive(Default, Deserialize)]
struct RawWallpaper {
    #[serde(default, rename = "postHook")]
    post_hook: Option<String>,
}

#[derive(Default, Deserialize)]
struct RawResizer {
    #[serde(default)]
    rules: Option<Vec<RuleConfig>>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            toggles: serde_json::Value::Object(Default::default()),
            record_extra_args: Vec::new(),
            resizer_rules: crate::cmd::resizer::default_rules()
                .iter()
                .map(RuleConfig::from)
                .collect(),
            wallpaper_post_hook: None,
        }
    }
}

impl Config {
    /// Missing file gives defaults silently; unreadable or invalid JSON warns
    /// once on stderr and gives defaults.
    pub fn load(path: &Path) -> Config {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Config::default(),
            Err(e) => {
                eprintln!("warning: ignoring invalid {}: {e}", path.display());
                return Config::default();
            }
        };
        match serde_json::from_str::<RawConfig>(&text) {
            Ok(raw) => {
                let d = Config::default();
                Config {
                    toggles: raw.toggles.unwrap_or(d.toggles),
                    record_extra_args: raw.record.extra_args,
                    resizer_rules: raw.resizer.rules.unwrap_or(d.resizer_rules),
                    wallpaper_post_hook: raw.wallpaper.post_hook,
                }
            }
            Err(e) => {
                eprintln!("warning: ignoring invalid {}: {e}", path.display());
                Config::default()
            }
        }
    }
}

/// The match types a resizer rule may use, as written in config.json.
pub const MATCH_TYPES: [&str; 4] = ["titleContains", "titleExact", "titleRegex", "initialTitle"];
/// The actions a resizer rule may list.
pub const RULE_ACTIONS: [&str; 3] = ["float", "center", "pip"];

impl RuleConfig {
    /// Why this rule would be useless or rejected, if it would.
    pub fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("the pattern is empty".into());
        }
        if !MATCH_TYPES.contains(&self.match_type.as_str()) {
            return Some(format!("unknown match type '{}'", self.match_type));
        }
        if self.match_type == "titleRegex"
            && let Err(e) = regex::Regex::new(&self.name)
        {
            return Some(format!("the pattern is not a valid regex: {e}"));
        }
        if self.actions.is_empty() {
            return Some("pick at least one action".into());
        }
        if let Some(a) = self
            .actions
            .iter()
            .find(|a| !RULE_ACTIONS.contains(&a.as_str()))
        {
            return Some(format!("unknown action '{a}'"));
        }
        None
    }
}

/// Change config.json in place: `f` gets the top-level object, every key it
/// leaves alone is written back as it was (order kept). A missing file starts
/// empty; invalid JSON is refused rather than overwritten. The write is atomic.
pub fn edit(path: &Path, f: impl FnOnce(&mut Map<String, Value>)) -> Result<()> {
    let mut root = match std::fs::read_to_string(path) {
        Ok(t) if t.trim().is_empty() => Map::new(),
        Ok(t) => match serde_json::from_str::<Value>(&t).with_context(|| {
            format!("{} is not valid JSON; fix it by hand first", path.display())
        })? {
            Value::Object(m) => m,
            _ => bail!("{} must hold a JSON object", path.display()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    f(&mut root);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.ortiplex-tmp");
    let mut text = serde_json::to_string_pretty(&Value::Object(root))?;
    text.push('\n');
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

/// The object at `root[key]`, made an object if it is missing or not one.
fn object<'a>(root: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    let v = root
        .entry(key.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !v.is_object() {
        *v = Value::Object(Map::new());
    }
    v.as_object_mut().expect("just made an object")
}

/// Replace `resizer.rules`, refusing any rule with a problem.
pub fn save_resizer_rules(path: &Path, rules: &[RuleConfig]) -> Result<()> {
    if let Some((i, p)) = rules
        .iter()
        .enumerate()
        .find_map(|(i, r)| r.problem().map(|p| (i, p)))
    {
        bail!("rule {}: {p}", i + 1);
    }
    let rules = serde_json::to_value(rules)?;
    edit(path, |root| {
        object(root, "resizer").insert("rules".into(), rules);
    })
}

/// Set `toggles.<workspace>.<app>.enable`, keeping the rest of that app's entry.
pub fn set_toggle_enabled(path: &Path, workspace: &str, app: &str, on: bool) -> Result<()> {
    edit(path, |root| {
        let ws = object(object(root, "toggles"), workspace);
        object(ws, app).insert("enable".into(), Value::Bool(on));
    })
}

/// Set `record.extraArgs` and `wallpaper.postHook` (an empty hook removes it).
pub fn save_capture(path: &Path, extra_args: &[String], post_hook: &str) -> Result<()> {
    edit(path, |root| {
        object(root, "record").insert("extraArgs".into(), serde_json::json!(extra_args));
        let wp = object(root, "wallpaper");
        if post_hook.trim().is_empty() {
            wp.remove("postHook");
        } else {
            wp.insert("postHook".into(), Value::String(post_hook.to_string()));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn missing_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let c = Config::load(&dir.path().join("nope.json"));
        assert!(c.record_extra_args.is_empty());
        assert_eq!(c.wallpaper_post_hook, None);
        assert_eq!(c.resizer_rules.len(), 2);
    }

    #[test]
    fn invalid_json_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("config.json");
        fs::write(&f, "{ not json").unwrap();
        let c = Config::load(&f);
        assert!(c.record_extra_args.is_empty());
        assert_eq!(c.resizer_rules.len(), 2);
    }

    #[test]
    fn reads_record_and_hook() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("config.json");
        fs::write(
            &f,
            r#"{
              "toggles": {"sysmon": {"btop": {"enabled": true}}},
              "record": {"extraArgs": ["-q", "high"]},
              "wallpaper": {"postHook": "echo $WALLPAPER_PATH"},
              "resizer": {"rules": [
                {"name": "foo", "matchType": "titleExact", "width": "50%", "height": 300, "actions": ["float"]}
              ]}
            }"#,
        )
        .unwrap();
        let c = Config::load(&f);
        assert_eq!(c.record_extra_args, vec!["-q", "high"]);
        assert_eq!(
            c.wallpaper_post_hook.as_deref(),
            Some("echo $WALLPAPER_PATH")
        );
        assert_eq!(c.toggles["sysmon"]["btop"]["enabled"], true);
        assert_eq!(c.resizer_rules.len(), 1);
        let r = &c.resizer_rules[0];
        assert_eq!(r.name, "foo");
        assert_eq!(r.match_type, "titleExact");
        assert_eq!(r.width, "50%");
        assert_eq!(r.height, "300");
        assert_eq!(r.actions, vec!["float"]);
    }

    fn rule(name: &str, mt: &str, actions: &[&str]) -> RuleConfig {
        RuleConfig {
            name: name.into(),
            match_type: mt.into(),
            width: "50%".into(),
            height: "40%".into(),
            actions: actions.iter().map(|a| a.to_string()).collect(),
        }
    }

    #[test]
    fn rule_problems() {
        assert_eq!(rule("x", "titleExact", &["float"]).problem(), None);
        assert!(rule(" ", "titleExact", &["float"]).problem().is_some());
        assert!(rule("x", "nope", &["float"]).problem().is_some());
        assert!(
            rule("(", "titleRegex", &["float"])
                .problem()
                .unwrap()
                .contains("regex")
        );
        assert!(rule("(", "titleContains", &["float"]).problem().is_none());
        assert!(rule("x", "titleExact", &[]).problem().is_some());
        assert!(rule("x", "titleExact", &["explode"]).problem().is_some());
    }

    #[test]
    fn edit_keeps_other_keys_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("config.json");
        fs::write(&f, r#"{"zeta": 1, "toggles": {"music": {"spotify": {"enable": true, "move": true}}}, "alpha": [2]}"#).unwrap();
        set_toggle_enabled(&f, "music", "spotify", false).unwrap();
        set_toggle_enabled(&f, "todo", "todoist", false).unwrap();
        let v: Value = serde_json::from_str(&fs::read_to_string(&f).unwrap()).unwrap();
        let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["zeta", "toggles", "alpha"]);
        assert_eq!(v["toggles"]["music"]["spotify"]["enable"], false);
        assert_eq!(v["toggles"]["music"]["spotify"]["move"], true);
        assert_eq!(v["toggles"]["todo"]["todoist"]["enable"], false);
        let c = Config::load(&f);
        assert_eq!(c.toggles["music"]["spotify"]["enable"], false);
    }

    #[test]
    fn edit_refuses_invalid_json_and_leaves_it() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("config.json");
        fs::write(&f, "{ broken").unwrap();
        assert!(save_capture(&f, &[], "").is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "{ broken");
    }

    #[test]
    fn rules_and_capture_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("sub/config.json");
        let rules = vec![rule("Bitwarden", "titleContains", &["float", "center"])];
        save_resizer_rules(&f, &rules).unwrap();
        save_capture(&f, &["-q".into(), "high".into()], "notify-send hi").unwrap();
        let c = Config::load(&f);
        assert_eq!(c.resizer_rules, rules);
        assert_eq!(c.record_extra_args, ["-q", "high"]);
        assert_eq!(c.wallpaper_post_hook.as_deref(), Some("notify-send hi"));
        save_capture(&f, &[], " ").unwrap();
        assert_eq!(Config::load(&f).wallpaper_post_hook, None);
        let bad = vec![rule("(", "titleRegex", &["float"])];
        assert!(
            save_resizer_rules(&f, &bad)
                .unwrap_err()
                .to_string()
                .starts_with("rule 1:")
        );
        assert_eq!(
            Config::load(&f).resizer_rules,
            rules,
            "a refused save writes nothing"
        );
    }
}
