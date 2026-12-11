pub fn text() -> &'static str {
    include_str!("../cheat.txt")
}

/// One line of the cheat sheet: the command as typed, and what it does.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Entry {
    pub command: String,
    pub description: String,
}

/// A titled group of the cheat sheet (Packages, Desktop, Shell, System).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Section {
    pub title: String,
    pub entries: Vec<Entry>,
}

/// The cheat sheet as data, for front ends that lay it out themselves.
/// Titles start in column 0; entries are indented, with the command and its
/// description separated by two or more spaces.
pub fn sections() -> Vec<Section> {
    parse(text())
}

fn parse(t: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for line in t.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            out.push(Section {
                title: line.trim().to_string(),
                entries: Vec::new(),
            });
            continue;
        }
        let line = line.trim();
        let (command, description) = match line.find("  ") {
            Some(i) => (line[..i].trim_end(), line[i..].trim()),
            None => (line, ""),
        };
        if let Some(s) = out.last_mut() {
            s.entries.push(Entry {
                command: command.to_string(),
                description: description.to_string(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_follow_the_sheet() {
        let s = sections();
        let titles: Vec<_> = s.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Packages", "Desktop", "Shell", "System"]);
        assert_eq!(
            s[0].entries[0],
            Entry {
                command: "ortiplex install [-y] <pkg>...".into(),
                description: "install packages with yay".into(),
            }
        );
        let total: usize = s.iter().map(|s| s.entries.len()).sum();
        let lines = text().lines().filter(|l| l.starts_with(' ')).count();
        assert_eq!(total, lines, "every indented line is an entry");
        assert!(
            s.iter()
                .flat_map(|s| &s.entries)
                .all(|e| !e.description.is_empty())
        );
    }

    #[test]
    fn parse_tolerates_odd_lines() {
        let s = parse("  orphan  before any title\nA\n  x\n\n  y  does y\n");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].entries.len(), 2);
        assert_eq!(s[0].entries[0].description, "");
        assert_eq!(s[0].entries[1].description, "does y");
    }

    #[test]
    fn cheat_mentions_every_command() {
        let t = text();
        for c in [
            "install",
            "remove",
            "search",
            "update",
            "get",
            "cheat",
            "shell",
            "toggle",
            "screenshot",
            "record",
            "clipboard",
            "emoji",
            "wallpaper",
            "resizer",
        ] {
            assert!(t.contains(c), "cheat text missing {c}");
        }
    }
}
