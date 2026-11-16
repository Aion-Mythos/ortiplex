pub fn text() -> &'static str {
    include_str!("../cheat.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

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
