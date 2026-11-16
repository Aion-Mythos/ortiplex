use crate::runner::Runner;
use anyhow::{Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PkgOp {
    Install,
    Remove,
    Search,
    Update,
}

pub fn yay_args(op: PkgOp, items: &[String], yes: bool) -> Vec<String> {
    let flag = match op {
        PkgOp::Install => "-S",
        PkgOp::Remove => "-Rns",
        PkgOp::Search => "-Ss",
        PkgOp::Update => "-Syu",
    };
    let mut args = vec![flag.to_string()];
    if yes {
        args.push("--noconfirm".to_string());
    }
    args.extend(items.iter().cloned());
    args
}

pub fn refuse_root(euid: u32) -> Result<()> {
    if euid == 0 {
        bail!("don't run ortiplex as root; it asks for sudo itself");
    }
    Ok(())
}

pub fn run(r: &dyn Runner, euid: u32, op: PkgOp, items: &[String], yes: bool) -> Result<i32> {
    refuse_root(euid)?;
    let args = yay_args(op, items, yes);
    let mut cmd: Vec<&str> = vec!["yay"];
    cmd.extend(args.iter().map(String::as_str));
    r.status(&cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::FakeRunner;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn yay_args_install_yes() {
        assert_eq!(
            yay_args(PkgOp::Install, &s(&["firefox"]), true),
            ["-S", "--noconfirm", "firefox"]
        );
    }

    #[test]
    fn yay_args_remove() {
        assert_eq!(
            yay_args(PkgOp::Remove, &s(&["a", "b"]), false),
            ["-Rns", "a", "b"]
        );
        assert_eq!(yay_args(PkgOp::Search, &s(&["x"]), false), ["-Ss", "x"]);
    }

    #[test]
    fn yay_args_update() {
        assert_eq!(yay_args(PkgOp::Update, &[], true), ["-Syu", "--noconfirm"]);
        assert_eq!(yay_args(PkgOp::Update, &[], false), ["-Syu"]);
    }

    #[test]
    fn root_is_refused() {
        let f = FakeRunner::default();
        for op in [PkgOp::Install, PkgOp::Remove, PkgOp::Search, PkgOp::Update] {
            let err = run(&f, 0, op, &s(&["x"]), false).unwrap_err();
            assert_eq!(
                err.to_string(),
                "don't run ortiplex as root; it asks for sudo itself"
            );
        }
        assert!(f.calls().is_empty());
    }

    #[test]
    fn run_invokes_yay_and_returns_code() {
        let f = FakeRunner::default();
        f.push_status(3);
        assert_eq!(run(&f, 1000, PkgOp::Install, &s(&["a"]), true).unwrap(), 3);
        assert_eq!(f.calls(), vec![vec!["yay", "-S", "--noconfirm", "a"]]);
    }
}
