use crate::config::Config;
use crate::hypr::Hypr;
use crate::runner::Runner;
use anyhow::Result;
use serde_json::{Value, json};

/// The built-in toggle table (mirrors caelestia's `toggle.py`).
pub fn defaults() -> Value {
    json!({
        "communication": {
            "discord": {
                "enable": true,
                "match": [{"class": "discord"}],
                "command": ["discord"],
                "move": true,
            },
            "whatsapp": {
                "enable": true,
                "match": [{"class": "whatsapp"}],
                "move": true,
            },
        },
        "music": {
            "spotify": {
                "enable": true,
                "match": [
                    {"class": "Spotify"},
                    {"initialTitle": "Spotify"},
                    {"initialTitle": "Spotify Free"},
                ],
                "command": ["spicetify", "watch", "-s"],
                "move": true,
            },
            "feishin": {
                "enable": true,
                "match": [{"class": "feishin"}],
                "move": true,
            },
        },
        "sysmon": {
            "btop": {
                "enable": true,
                "match": [{
                    "class": "btop",
                    "title": "btop",
                    "workspace": {"name": "special:sysmon"},
                }],
                "command": ["foot", "-a", "btop", "-T", "btop", "fish", "-C", "exec btop"],
            },
        },
        "todo": {
            "todoist": {
                "enable": true,
                "match": [{"class": "Todoist"}],
                "command": ["todoist"],
                "move": true,
            },
        },
    })
}

/// Merge `user` over `defaults`: user values win, nested objects merge.
/// Default keys keep their order; user-only keys follow.
pub fn deep_merge(user: &Value, defaults: &Value) -> Value {
    match (user, defaults) {
        (Value::Object(u), Value::Object(d)) => {
            let mut out = d.clone();
            for (k, uv) in u {
                let merged = match d.get(k) {
                    Some(dv) => deep_merge(uv, dv),
                    None => uv.clone(),
                };
                out.insert(k.clone(), merged);
            }
            Value::Object(out)
        }
        _ => user.clone(),
    }
}

/// Python-flavoured subset: string = substring, list = all contained,
/// object = recursive, anything else = equality.
pub fn is_subset(sup: &Value, sub: &Value) -> bool {
    match sub {
        Value::Object(m) => m.iter().all(|(k, v)| match sup.get(k) {
            Some(s) => is_subset(s, v),
            None => false,
        }),
        Value::String(s) => match sup {
            Value::String(t) => t.contains(s.as_str()),
            Value::Array(a) => a.iter().any(|x| x == sub),
            _ => false,
        },
        Value::Array(items) => match sup {
            Value::Array(a) => items.iter().all(|i| a.contains(i)),
            _ => false,
        },
        _ => sup == sub,
    }
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

struct Toggler<'a> {
    h: &'a dyn Hypr,
    r: &'a dyn Runner,
    ws: &'a str,
    clients: Option<Vec<Value>>,
}

impl Toggler<'_> {
    fn clients(&mut self) -> Result<&[Value]> {
        if self.clients.is_none() {
            let v = self.h.json("clients")?;
            self.clients = Some(v.as_array().cloned().unwrap_or_default());
        }
        Ok(self.clients.as_deref().unwrap_or_default())
    }

    fn move_client(&mut self, matches: &[Value]) -> Result<()> {
        let target = format!("special:{}", self.ws);
        let moves: Vec<String> = self
            .clients()?
            .iter()
            .filter(|c| matches.iter().any(|m| is_subset(c, m)))
            .filter(|c| c["workspace"]["name"].as_str() != Some(target.as_str()))
            .map(|c| format!("{target},address:{}", c["address"].as_str().unwrap_or("")))
            .collect();
        for m in moves {
            self.h.dispatch("movetoworkspacesilent", &[&m])?;
        }
        Ok(())
    }

    fn spawn_client(&mut self, matches: &[Value], spawn: &[String]) -> Result<bool> {
        let Some(prog) = spawn.first() else {
            return Ok(false);
        };
        if !(prog.ends_with(".desktop") || self.r.which(prog)) {
            return Ok(false);
        }
        if self
            .clients()?
            .iter()
            .any(|c| matches.iter().any(|m| is_subset(c, m)))
        {
            return Ok(false);
        }
        let cmd = shlex::try_join(spawn.iter().map(String::as_str))?;
        self.h
            .dispatch("exec", &[&format!("[workspace special:{}] {cmd}", self.ws)])?;
        Ok(true)
    }

    fn handle_client_config(&mut self, client: &Value) -> Result<bool> {
        let matches: Vec<Value> = client["match"].as_array().cloned().unwrap_or_default();
        let mut spawned = false;
        if truthy(client.get("command")) {
            // A non-string entry would give a truncated command: skip the spawn.
            let spawn: Vec<String> = client["command"]
                .as_array()
                .and_then(|a| {
                    a.iter()
                        .map(|x| x.as_str().map(str::to_string))
                        .collect::<Option<Vec<_>>>()
                })
                .unwrap_or_default();
            spawned = self.spawn_client(&matches, &spawn)?;
        }
        if truthy(client.get("move")) {
            self.move_client(&matches)?;
        }
        Ok(spawned)
    }
}

fn specialws(h: &dyn Hypr) -> Result<()> {
    let monitors = h.json("monitors")?;
    let focused = monitors
        .as_array()
        .and_then(|a| a.iter().find(|m| truthy(m.get("focused"))));
    if let Some(m) = focused {
        let name = m["specialWorkspace"]["name"].as_str().unwrap_or("");
        let rest: String = name.chars().skip(8).collect();
        let special = if rest.is_empty() { "special" } else { &rest };
        h.dispatch("togglespecialworkspace", &[special])?;
    }
    Ok(())
}

pub fn run(h: &dyn Hypr, r: &dyn Runner, cfg: &Config, ws: &str) -> Result<()> {
    if ws == "specialws" {
        return specialws(h);
    }
    let table = if cfg.toggles.is_null() {
        defaults()
    } else {
        deep_merge(&cfg.toggles, &defaults())
    };
    let mut t = Toggler {
        h,
        r,
        ws,
        clients: None,
    };
    let mut spawned = false;
    if let Some(group) = table.get(ws).and_then(Value::as_object) {
        for client in group.values() {
            if truthy(client.get("enable")) && t.handle_client_config(client)? {
                spawned = true;
            }
        }
    }
    if !spawned {
        h.dispatch("togglespecialworkspace", &[ws])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::FakeHypr;
    use crate::runner::FakeRunner;
    use serde_json::json;

    fn d(h: &FakeHypr) -> Vec<(String, Vec<String>)> {
        h.dispatches.borrow().clone()
    }

    #[test]
    fn is_subset_string_is_substring() {
        assert!(is_subset(
            &json!({"class": "discord-canary"}),
            &json!({"class": "discord"})
        ));
        assert!(!is_subset(
            &json!({"class": "firefox"}),
            &json!({"class": "discord"})
        ));
        assert!(!is_subset(&json!({}), &json!({"class": "discord"})));
    }

    #[test]
    fn is_subset_nested_workspace() {
        let client = json!({"class": "btop", "title": "btop", "workspace": {"name": "special:sysmon", "id": -98}});
        let m = json!({"class": "btop", "title": "btop", "workspace": {"name": "special:sysmon"}});
        assert!(is_subset(&client, &m));
        let other = json!({"class": "btop", "title": "btop", "workspace": {"name": "1"}});
        assert!(!is_subset(&other, &m));
    }

    #[test]
    fn is_subset_list_and_scalar() {
        assert!(is_subset(&json!({"t": ["a", "b"]}), &json!({"t": ["a"]})));
        assert!(!is_subset(&json!({"t": ["a"]}), &json!({"t": ["a", "b"]})));
        assert!(is_subset(&json!({"n": 3}), &json!({"n": 3})));
        assert!(!is_subset(&json!({"n": 3}), &json!({"n": 4})));
    }

    #[test]
    fn deep_merge_user_overrides_enable() {
        let user = json!({"sysmon": {"btop": {"enable": false}}, "extra": {"x": 1}});
        let m = deep_merge(&user, &defaults());
        assert_eq!(m["sysmon"]["btop"]["enable"], false);
        // untouched defaults survive the nested merge
        assert_eq!(m["sysmon"]["btop"]["command"][0], "foot");
        assert_eq!(m["music"]["spotify"]["enable"], true);
        assert_eq!(m["extra"]["x"], 1);
    }

    #[test]
    fn deep_merge_null_user_value_wins() {
        let m = deep_merge(
            &json!({"music": {"spotify": {"command": null}}}),
            &defaults(),
        );
        assert!(m["music"]["spotify"]["command"].is_null());
        assert_eq!(m["music"]["spotify"]["enable"], true);
    }

    fn run_with(toggles: Value, ws: &str, clients: Value) -> Vec<(String, Vec<String>)> {
        let h = FakeHypr::default();
        h.set_json("clients", clients);
        let cfg = Config {
            toggles,
            ..Config::default()
        };
        run(&h, &FakeRunner::default(), &cfg, ws).unwrap();
        d(&h)
    }

    fn plain_toggle(ws: &str) -> Vec<(String, Vec<String>)> {
        vec![("togglespecialworkspace".to_string(), vec![ws.to_string()])]
    }

    #[test]
    fn null_toggles_config_uses_defaults() {
        let out = run_with(Value::Null, "music", json!([]));
        assert_eq!(out[0].0, "exec");
    }

    #[test]
    fn null_command_disables_spawn() {
        let out = run_with(
            json!({"music": {"spotify": {"command": null}}}),
            "music",
            json!([]),
        );
        assert_eq!(out, plain_toggle("music"));
    }

    #[test]
    fn enable_false_skips_client() {
        let out = run_with(
            json!({"music": {"spotify": {"enable": false}}}),
            "music",
            json!([]),
        );
        assert_eq!(out, plain_toggle("music"));
    }

    #[test]
    fn non_string_command_entry_skips_spawn() {
        let out = run_with(
            json!({"music": {"spotify": {"command": ["spicetify", 1]}}}),
            "music",
            json!([]),
        );
        assert_eq!(out, plain_toggle("music"));
    }

    #[test]
    fn specialws_toggles_focused_special() {
        let h = FakeHypr::default();
        h.set_json(
            "monitors",
            json!([
                {"focused": false, "specialWorkspace": {"name": "special:other"}},
                {"focused": true, "specialWorkspace": {"name": "special:music"}}
            ]),
        );
        run(&h, &FakeRunner::default(), &Config::default(), "specialws").unwrap();
        assert_eq!(
            d(&h),
            vec![(
                "togglespecialworkspace".to_string(),
                vec!["music".to_string()]
            )]
        );

        let h = FakeHypr::default();
        h.set_json(
            "monitors",
            json!([{"focused": true, "specialWorkspace": {"name": ""}}]),
        );
        run(&h, &FakeRunner::default(), &Config::default(), "specialws").unwrap();
        assert_eq!(
            d(&h),
            vec![(
                "togglespecialworkspace".to_string(),
                vec!["special".to_string()]
            )]
        );
    }

    #[test]
    fn music_spawns_when_absent() {
        let h = FakeHypr::default();
        h.set_json("clients", json!([]));
        let r = FakeRunner::default();
        r.set_available(&["spicetify"]);
        run(&h, &r, &Config::default(), "music").unwrap();
        assert_eq!(
            d(&h),
            vec![(
                "exec".to_string(),
                vec!["[workspace special:music] spicetify watch -s".to_string()]
            )]
        );
    }

    #[test]
    fn music_moves_existing_client_and_toggles() {
        let h = FakeHypr::default();
        h.set_json(
            "clients",
            json!([{"class": "Spotify", "address": "0x1", "workspace": {"name": "2"}}]),
        );
        let r = FakeRunner::default();
        run(&h, &r, &Config::default(), "music").unwrap();
        assert_eq!(
            d(&h),
            vec![
                (
                    "movetoworkspacesilent".to_string(),
                    vec!["special:music,address:0x1".to_string()]
                ),
                (
                    "togglespecialworkspace".to_string(),
                    vec!["music".to_string()]
                ),
            ]
        );
    }

    #[test]
    fn spawn_command_is_shell_quoted() {
        let h = FakeHypr::default();
        h.set_json("clients", json!([]));
        let r = FakeRunner::default();
        r.set_available(&["foot"]);
        run(&h, &r, &Config::default(), "sysmon").unwrap();
        assert_eq!(
            d(&h)[0].1[0],
            "[workspace special:sysmon] foot -a btop -T btop fish -C 'exec btop'"
        );
    }

    #[test]
    fn unknown_ws_just_toggles() {
        let h = FakeHypr::default();
        run(&h, &FakeRunner::default(), &Config::default(), "scratch").unwrap();
        assert_eq!(
            d(&h),
            vec![(
                "togglespecialworkspace".to_string(),
                vec!["scratch".to_string()]
            )]
        );
    }
}
