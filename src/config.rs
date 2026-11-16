use serde::{Deserialize, Deserializer};
use std::path::Path;

/// One window-resizer rule. JSON keys match the Python CLI's `resizer.rules`:
/// `name`, `matchType`, `width`, `height`, `actions`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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

fn default_rules() -> Vec<RuleConfig> {
    let rule = |name: &str, mt: &str, w: &str, h: &str, a: &[&str]| RuleConfig {
        name: name.into(),
        match_type: mt.into(),
        width: w.into(),
        height: h.into(),
        actions: a.iter().map(|s| s.to_string()).collect(),
    };
    vec![
        rule(
            "(Bitwarden",
            "titleContains",
            "20%",
            "54%",
            &["float", "center"],
        ),
        rule(
            "^[Pp]icture(-| )in(-| )[Pp]icture$",
            "titleRegex",
            "",
            "",
            &["pip"],
        ),
    ]
}

impl Default for Config {
    fn default() -> Self {
        Config {
            toggles: serde_json::Value::Object(Default::default()),
            record_extra_args: Vec::new(),
            resizer_rules: default_rules(),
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
}
