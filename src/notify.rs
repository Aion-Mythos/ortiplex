use crate::runner::Runner;
use anyhow::Result;

/// Send a notification as app `ortiplex`; returns trimmed stdout (id or action).
#[allow(dead_code)] // first used by later tasks
pub fn notify(r: &dyn Runner, args: &[&str]) -> Result<String> {
    let mut cmd = vec!["notify-send", "-a", "ortiplex"];
    cmd.extend_from_slice(args);
    Ok(String::from_utf8_lossy(&r.output(&cmd, None)?)
        .trim()
        .to_string())
}

/// Close a notification by id over D-Bus.
#[allow(dead_code)] // first used by later tasks
pub fn close(r: &dyn Runner, id: &str) -> Result<()> {
    r.output(
        &[
            "gdbus",
            "call",
            "--session",
            "--dest=org.freedesktop.Notifications",
            "--object-path=/org/freedesktop/Notifications",
            "--method=org.freedesktop.Notifications.CloseNotification",
            id,
        ],
        None,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::FakeRunner;

    #[test]
    fn notify_uses_app_name() {
        let f = FakeRunner::default();
        f.push_output(b"42\n".to_vec());
        assert_eq!(notify(&f, &["hi", "there"]).unwrap(), "42");
        assert_eq!(
            f.calls(),
            vec![vec!["notify-send", "-a", "ortiplex", "hi", "there"]]
        );
    }

    #[test]
    fn close_calls_gdbus() {
        let f = FakeRunner::default();
        close(&f, "42").unwrap();
        let c = &f.calls()[0];
        assert_eq!(&c[..3], ["gdbus", "call", "--session"]);
        assert_eq!(c.last().unwrap(), "42");
        assert!(
            c.contains(&"--method=org.freedesktop.Notifications.CloseNotification".to_string())
        );
    }
}
