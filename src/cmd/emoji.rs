use crate::paths::Paths;
use crate::runner::Runner;
use anyhow::{Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};

const SYSTEM_LIST: &str = "/usr/share/ortiplex/emojis.txt";
const EMOJIBASE_URL: &str = "https://raw.githubusercontent.com/milesj/emojibase/refs/heads/master/packages/data/en/compact.raw.json";
const GLYPHS_URL: &str =
    "https://raw.githubusercontent.com/ryanoasis/nerd-fonts/refs/heads/master/glyphnames.json";

const EXTRA: [&str; 23] = [
    "¿? question upside down reversed spanish",
    "← left arrow",
    "↑ up arrow",
    "→ right arrow",
    "↓ down arrow",
    "←↑→↓ all directions up down left right arrows",
    "⇇ leftwards paired arrows",
    "⇉ rightwards paired arrows",
    "⇈ upwards paired arrows",
    "⇊ downwards paired arrows",
    "⬱ three leftwards arrows",
    "⇶ three rightwards arrows",
    "• dot circle separator",
    "「」 japanese quote square bracket",
    "¯\\_(ツ)_/¯ shrug idk i dont know",
    "(ง🔥ﾛ🔥)ง person with fire eyes eyes on fire",
    "↵ enter key return",
    "° degrees",
    "™ tm trademark",
    "® registered trademark",
    "© copyright",
    "— em dash",
    "󰖳 windows super key",
];

/// The list file to read: the cache copy if present, else the packaged one.
fn list_path(cache_dir: &Path) -> PathBuf {
    let cached = cache_dir.join("emojis.txt");
    if cached.exists() {
        cached
    } else {
        PathBuf::from(SYSTEM_LIST)
    }
}

fn read_list(paths: &Paths) -> Result<String> {
    let p = list_path(&paths.cache_dir);
    std::fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))
}

pub fn run(r: &dyn Runner, paths: &Paths, picker: bool, fetch: bool) -> Result<()> {
    if picker {
        let list = read_list(paths)?;
        let chosen = r.output(
            &["fuzzel", "--dmenu", "--placeholder=Type to search emojis"],
            Some(list.as_bytes()),
        )?;
        let chosen = String::from_utf8_lossy(&chosen);
        if let Some(first) = chosen.split_whitespace().next() {
            r.output(&["wl-copy"], Some(first.as_bytes()))?;
        }
    } else if fetch {
        fetch_emojis(paths)?;
    } else {
        print!("{}", read_list(paths)?);
    }
    Ok(())
}

fn get_json(url: &str) -> Result<Value> {
    let text = ureq::get(url)
        .call()
        .with_context(|| format!("fetching {url}"))?
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
        .with_context(|| format!("reading {url}"))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {url}"))
}

fn fetch_emojis(paths: &Paths) -> Result<()> {
    let list = build_list(&get_json(EMOJIBASE_URL)?, &get_json(GLYPHS_URL)?);
    std::fs::create_dir_all(&paths.cache_dir)
        .with_context(|| format!("creating {}", paths.cache_dir.display()))?;
    let out = paths.cache_dir.join("emojis.txt");
    std::fs::write(&out, list).with_context(|| format!("writing {}", out.display()))
}

/// Build the picker list: fixed extras, emojibase entries, then nerd font
/// glyphs grouped by character (in first-seen order).
pub fn build_list(emojibase: &Value, glyphs: &Value) -> String {
    let mut data: Vec<String> = EXTRA.iter().map(|s| s.to_string()).collect();
    let str_of = |v: &Value| v.as_str().unwrap_or_default().to_string();

    for emoji in emojibase.as_array().into_iter().flatten() {
        let mut line = vec![str_of(&emoji["unicode"])];
        match &emoji["emoticon"] {
            Value::String(s) => line.push(s.clone()),
            Value::Array(a) => line.extend(a.iter().map(str_of)),
            _ => {}
        }
        line.push(str_of(&emoji["label"]));
        if let Some(tags) = emoji["tags"].as_array() {
            line.extend(tags.iter().map(str_of));
        }
        data.push(line.join(" "));
    }

    let mut buckets: Vec<(String, Vec<String>)> = Vec::new();
    for (name, glyph) in glyphs.as_object().into_iter().flatten() {
        if name == "METADATA" {
            continue;
        }
        let ch = str_of(&glyph["char"]);
        let nf = format!("nf-{name}");
        match buckets.iter_mut().find(|(c, _)| *c == ch) {
            Some((_, names)) => names.push(nf),
            None => buckets.push((ch, vec![nf])),
        }
    }
    for (glyph, names) in buckets {
        data.push(format!("{glyph}  {}", names.join(" ")));
    }
    data.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::FakeRunner;
    use serde_json::json;

    #[test]
    fn emoji_build_list() {
        let emojis = json!([
            {"unicode":"😀","label":"grinning face","tags":["face"]},
            {"unicode":"😉","emoticon":";)","label":"wink"},
            {"unicode":"🙂","emoticon":[":)",":-)"],"label":"smile"}
        ]);
        let glyphs = json!({"METADATA":{},"cod-add":{"char":"X"},"md-plus":{"char":"X"}});
        let out = build_list(&emojis, &glyphs);
        let lines: Vec<&str> = out.split('\n').collect();
        assert_eq!(lines.len(), 23 + 3 + 1);
        assert_eq!(lines[0], "¿? question upside down reversed spanish");
        assert_eq!(lines[22], "󰖳 windows super key");
        assert_eq!(lines[23], "😀 grinning face face");
        assert_eq!(lines[24], "😉 ;) wink");
        assert_eq!(lines[25], "🙂 :) :-) smile");
        assert_eq!(lines[26], "X  nf-cod-add nf-md-plus");
        assert!(!out.contains("METADATA"));
        assert!(!out.ends_with('\n'));
    }

    fn paths(dir: &std::path::Path) -> crate::paths::Paths {
        crate::paths::Paths::from_env(
            &|k| (k == "XDG_CACHE_HOME").then(|| dir.display().to_string()),
            dir,
        )
    }

    #[test]
    fn picker_copies_first_token() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        std::fs::create_dir_all(&p.cache_dir).unwrap();
        std::fs::write(p.cache_dir.join("emojis.txt"), "😀 grinning\n").unwrap();
        let f = FakeRunner::default();
        f.push_output("😀 grinning\n".as_bytes().to_vec());
        run(&f, &p, true, false).unwrap();
        assert_eq!(
            f.calls(),
            vec![
                vec!["fuzzel", "--dmenu", "--placeholder=Type to search emojis"],
                vec!["wl-copy"]
            ]
        );
        assert_eq!(f.stdins()[0].as_deref(), Some("😀 grinning\n".as_bytes()));
        assert_eq!(f.stdins()[1].as_deref(), Some("😀".as_bytes()));
    }

    #[test]
    fn list_path_prefers_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("emojis.txt");
        assert_eq!(list_path(dir.path()), std::path::PathBuf::from(SYSTEM_LIST));
        std::fs::write(&cache, "x").unwrap();
        assert_eq!(list_path(dir.path()), cache);
    }
}
