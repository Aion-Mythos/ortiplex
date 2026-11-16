use crate::runner::Runner;
use anyhow::Result;

pub fn run(r: &dyn Runner, delete: bool) -> Result<()> {
    let clip = r.output(&["cliphist", "list"], None)?;
    let mut fuzzel = vec!["fuzzel", "--dmenu"];
    if delete {
        fuzzel.extend(["--prompt=del > ", "--placeholder=Delete from clipboard"]);
    } else {
        fuzzel.push("--placeholder=Type to search clipboard");
    }
    let chosen = r.output(&fuzzel, Some(&clip))?;
    if delete {
        r.output(&["cliphist", "delete"], Some(&chosen))?;
    } else {
        let decoded = r.output(&["cliphist", "decode"], Some(&chosen))?;
        r.output(&["wl-copy"], Some(&decoded))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::FakeRunner;

    #[test]
    fn clipboard_delete_pipeline() {
        let f = FakeRunner::default();
        f.push_output(b"1\tfoo\n".to_vec());
        f.push_output(b"1\tfoo\n".to_vec());
        run(&f, true).unwrap();
        assert_eq!(
            f.calls(),
            vec![
                vec!["cliphist", "list"],
                vec![
                    "fuzzel",
                    "--dmenu",
                    "--prompt=del > ",
                    "--placeholder=Delete from clipboard"
                ],
                vec!["cliphist", "delete"],
            ]
        );
        assert_eq!(f.stdins()[1].as_deref(), Some(&b"1\tfoo\n"[..]));
        assert_eq!(f.stdins()[2].as_deref(), Some(&b"1\tfoo\n"[..]));
    }

    #[test]
    fn clipboard_copy_pipeline() {
        let f = FakeRunner::default();
        f.push_output(b"1\tfoo\n".to_vec());
        f.push_output(b"1\tfoo\n".to_vec());
        f.push_output(b"foo".to_vec());
        run(&f, false).unwrap();
        assert_eq!(
            f.calls(),
            vec![
                vec!["cliphist", "list"],
                vec![
                    "fuzzel",
                    "--dmenu",
                    "--placeholder=Type to search clipboard"
                ],
                vec!["cliphist", "decode"],
                vec!["wl-copy"],
            ]
        );
        assert_eq!(f.stdins()[3].as_deref(), Some(&b"foo"[..]));
    }
}
