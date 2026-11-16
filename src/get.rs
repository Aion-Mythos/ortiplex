use crate::pkg::refuse_root;
use crate::runner::Runner;
use anyhow::{Result, bail};

pub const BUNDLES: &[(&str, &str, &[&str])] = &[
    ("plasma", "KDE Plasma desktop", &["plasma-meta", "sddm"]),
    (
        "wernixshell",
        "Wernix Shell (Hyprland)",
        &["hyprland", "quickshell", "wernixshell"],
    ),
];

pub fn run(r: &dyn Runner, euid: u32, name: Option<&str>) -> Result<i32> {
    let Some(name) = name else {
        for (n, desc, _) in BUNDLES {
            println!("{n}  {desc}");
        }
        return Ok(0);
    };
    refuse_root(euid)?;
    let Some((_, _, pkgs)) = BUNDLES.iter().find(|(n, _, _)| *n == name) else {
        bail!("unknown bundle '{name}'; run 'ortiplex get' to list");
    };
    let mut cmd = vec!["yay", "-S"];
    cmd.extend(pkgs.iter().copied());
    r.status(&cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::FakeRunner;

    #[test]
    fn get_runs_bundle_packages() {
        let f = FakeRunner::default();
        assert_eq!(run(&f, 1000, Some("plasma")).unwrap(), 0);
        assert_eq!(f.calls(), vec![vec!["yay", "-S", "plasma-meta", "sddm"]]);
    }

    #[test]
    fn get_unknown_errors() {
        let f = FakeRunner::default();
        let err = run(&f, 1000, Some("nope")).unwrap_err();
        assert_eq!(
            err.to_string(),
            "unknown bundle 'nope'; run 'ortiplex get' to list"
        );
        assert!(f.calls().is_empty());
    }

    #[test]
    fn get_list_needs_no_runner_or_root() {
        let f = FakeRunner::default();
        assert_eq!(run(&f, 0, None).unwrap(), 0);
        assert!(f.calls().is_empty());
        assert!(run(&f, 0, Some("plasma")).is_err());
    }
}
