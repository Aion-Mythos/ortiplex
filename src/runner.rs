use anyhow::{Context, Result, anyhow, bail};
use std::io::{ErrorKind, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};

#[allow(dead_code)] // spawn_detached/which are first used by later tasks
pub trait Runner {
    /// Run with inherited stdio, returning the exit code.
    fn status(&self, cmd: &[&str]) -> Result<i32>;
    /// Run capturing stdout; error on nonzero exit.
    fn output(&self, cmd: &[&str], stdin: Option<&[u8]>) -> Result<Vec<u8>>;
    /// Start in a new session (setsid) with null stdio and do not wait.
    /// Returns the child's pid; reap/inspect it with `try_wait`.
    fn spawn_detached(&self, cmd: &[&str]) -> Result<u32>;
    /// Non-blocking check of a child started by `spawn_detached`: its exit
    /// code (128+signal if signalled) if it has exited, None while running.
    fn try_wait(&self, pid: u32) -> Option<i32>;
    /// Whether `prog` is an executable on PATH.
    fn which(&self, prog: &str) -> bool;
    /// Run feeding `stdin` with stdout/stderr discarded; waits only for the
    /// direct child (so daemonising tools like wl-copy cannot hang us).
    fn run_stdin(&self, cmd: &[&str], stdin: &[u8]) -> Result<()>;
    /// Run capturing stdout, calling `on_line` for each line (without its
    /// newline) as it arrives; returns the exit code.
    fn spawn_lines(&self, cmd: &[&str], on_line: &mut dyn FnMut(&str)) -> Result<i32>;
    /// Run with extra environment variables, stdout/stderr discarded; returns
    /// the exit code (callers that ignore failures, like hooks, may drop it).
    fn run_quiet_env(&self, cmd: &[&str], env: &[(&str, &str)]) -> Result<i32>;
}

pub struct SystemRunner;

fn build(cmd: &[&str]) -> Result<Command> {
    let (prog, args) = cmd.split_first().ok_or_else(|| anyhow!("empty command"))?;
    let mut c = Command::new(prog);
    c.args(args);
    Ok(c)
}

fn spawn_err(prog: &str, e: std::io::Error) -> anyhow::Error {
    if e.kind() == ErrorKind::NotFound {
        anyhow!("{prog} not found; install {prog}")
    } else {
        anyhow::Error::new(e).context(format!("failed to run {prog}"))
    }
}

impl Runner for SystemRunner {
    fn status(&self, cmd: &[&str]) -> Result<i32> {
        let st = build(cmd)?.status().map_err(|e| spawn_err(cmd[0], e))?;
        Ok(st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0)))
    }

    fn output(&self, cmd: &[&str], stdin: Option<&[u8]>) -> Result<Vec<u8>> {
        let mut c = build(cmd)?;
        c.stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
        let mut child = c.spawn().map_err(|e| spawn_err(cmd[0], e))?;
        let writer = stdin.map(|data| {
            let mut pipe = child.stdin.take().expect("piped stdin");
            let data = data.to_vec();
            std::thread::spawn(move || {
                // A child that exits without reading closes the pipe; ignore that.
                let _ = pipe.write_all(&data);
            })
        });
        let out = child.wait_with_output().context("waiting for command")?;
        if let Some(w) = writer {
            let _ = w.join();
        }
        if !out.status.success() {
            bail!("{} failed ({})", cmd[0], out.status);
        }
        Ok(out.stdout)
    }

    fn spawn_detached(&self, cmd: &[&str]) -> Result<u32> {
        let mut c = build(cmd)?;
        c.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: setsid is async-signal-safe and touches no shared state.
        unsafe {
            c.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = c.spawn().map_err(|e| spawn_err(cmd[0], e))?;
        Ok(child.id())
    }

    fn try_wait(&self, pid: u32) -> Option<i32> {
        let mut status = 0;
        // SAFETY: waitpid with a valid out-pointer and WNOHANG never blocks.
        let r = unsafe { libc::waitpid(pid as libc::pid_t, &mut status, libc::WNOHANG) };
        if r != pid as libc::pid_t {
            return None;
        }
        Some(if libc::WIFSIGNALED(status) {
            128 + libc::WTERMSIG(status)
        } else {
            libc::WEXITSTATUS(status)
        })
    }

    fn run_stdin(&self, cmd: &[&str], stdin: &[u8]) -> Result<()> {
        let mut child = build(cmd)?
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| spawn_err(cmd[0], e))?;
        {
            let mut pipe = child.stdin.take().expect("piped stdin");
            // A child that exits without reading closes the pipe; ignore that.
            let _ = pipe.write_all(stdin);
        }
        let st = child.wait().context("waiting for command")?;
        if !st.success() {
            bail!("{} failed ({st})", cmd[0]);
        }
        Ok(())
    }

    fn spawn_lines(&self, cmd: &[&str], on_line: &mut dyn FnMut(&str)) -> Result<i32> {
        use std::io::{BufRead, BufReader};
        let mut child = build(cmd)?
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| spawn_err(cmd[0], e))?;
        let stdout = child.stdout.take().expect("piped stdout");
        for line in BufReader::new(stdout).split(b'\n') {
            let line = line.context("reading command output")?;
            on_line(&String::from_utf8_lossy(&line));
        }
        let st = child.wait().context("waiting for command")?;
        Ok(st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0)))
    }

    fn run_quiet_env(&self, cmd: &[&str], env: &[(&str, &str)]) -> Result<i32> {
        let st = build(cmd)?
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| spawn_err(cmd[0], e))?;
        Ok(st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0)))
    }

    fn which(&self, prog: &str) -> bool {
        use std::os::unix::fs::PermissionsExt;
        if prog.contains('/') {
            return is_exec(std::path::Path::new(prog));
        }
        fn is_exec(p: &std::path::Path) -> bool {
            p.metadata()
                .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        }
        std::env::var_os("PATH")
            .map(|paths| std::env::split_paths(&paths).any(|d| is_exec(&d.join(prog))))
            .unwrap_or(false)
    }
}

#[cfg(test)]
#[derive(Default)]
pub struct FakeRunner {
    calls: std::cell::RefCell<Vec<Vec<String>>>,
    outputs: std::cell::RefCell<std::collections::VecDeque<Vec<u8>>>,
    statuses: std::cell::RefCell<std::collections::VecDeque<i32>>,
    available: std::cell::RefCell<Option<std::collections::HashSet<String>>>,
    line_batches: std::cell::RefCell<std::collections::VecDeque<Vec<String>>>,
    stdins: std::cell::RefCell<Vec<Option<Vec<u8>>>>,
    try_wait_result: std::cell::Cell<Option<i32>>,
    envs: std::cell::RefCell<Vec<Vec<(String, String)>>>,
}

#[cfg(test)]
#[allow(dead_code)] // helpers are used by later tasks' tests
impl FakeRunner {
    /// What `try_wait` reports (default None = still running).
    pub fn set_try_wait(&self, code: Option<i32>) {
        self.try_wait_result.set(code);
    }
    pub fn push_output(&self, out: Vec<u8>) {
        self.outputs.borrow_mut().push_back(out);
    }
    pub fn push_status(&self, code: i32) {
        self.statuses.borrow_mut().push_back(code);
    }
    /// Restrict `which` to these programs (default: everything is available).
    pub fn set_available(&self, progs: &[&str]) {
        *self.available.borrow_mut() = Some(progs.iter().map(|s| s.to_string()).collect());
    }
    /// Lines the next `spawn_lines` call will deliver.
    pub fn push_lines(&self, lines: &[&str]) {
        self.line_batches
            .borrow_mut()
            .push_back(lines.iter().map(|s| s.to_string()).collect());
    }
    /// Stdin given to each `output` call, in order.
    pub fn stdins(&self) -> Vec<Option<Vec<u8>>> {
        self.stdins.borrow().clone()
    }
    /// Env passed to each `run_quiet_env` call, in order.
    pub fn envs(&self) -> Vec<Vec<(String, String)>> {
        self.envs.borrow().clone()
    }
    pub fn calls(&self) -> Vec<Vec<String>> {
        self.calls.borrow().clone()
    }
    fn record(&self, cmd: &[&str]) {
        self.calls
            .borrow_mut()
            .push(cmd.iter().map(|s| s.to_string()).collect());
    }
}

#[cfg(test)]
impl Runner for FakeRunner {
    fn status(&self, cmd: &[&str]) -> Result<i32> {
        self.record(cmd);
        Ok(self.statuses.borrow_mut().pop_front().unwrap_or(0))
    }
    fn output(&self, cmd: &[&str], stdin: Option<&[u8]>) -> Result<Vec<u8>> {
        self.record(cmd);
        self.stdins.borrow_mut().push(stdin.map(<[u8]>::to_vec));
        Ok(self.outputs.borrow_mut().pop_front().unwrap_or_default())
    }
    fn spawn_detached(&self, cmd: &[&str]) -> Result<u32> {
        self.record(cmd);
        Ok(4242)
    }
    fn try_wait(&self, _pid: u32) -> Option<i32> {
        self.try_wait_result.get()
    }
    fn run_stdin(&self, cmd: &[&str], stdin: &[u8]) -> Result<()> {
        self.record(cmd);
        self.stdins.borrow_mut().push(Some(stdin.to_vec()));
        Ok(())
    }
    fn spawn_lines(&self, cmd: &[&str], on_line: &mut dyn FnMut(&str)) -> Result<i32> {
        self.record(cmd);
        for l in self
            .line_batches
            .borrow_mut()
            .pop_front()
            .unwrap_or_default()
        {
            on_line(&l);
        }
        Ok(self.statuses.borrow_mut().pop_front().unwrap_or(0))
    }
    fn run_quiet_env(&self, cmd: &[&str], env: &[(&str, &str)]) -> Result<i32> {
        self.record(cmd);
        self.envs.borrow_mut().push(
            env.iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        );
        Ok(self.statuses.borrow_mut().pop_front().unwrap_or(0))
    }
    fn which(&self, prog: &str) -> bool {
        self.available
            .borrow()
            .as_ref()
            .is_none_or(|s| s.contains(prog))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_program_error() {
        let err = SystemRunner
            .status(&["definitely-not-a-prog-xyz"])
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("definitely-not-a-prog-xyz not found"),
            "{err}"
        );
    }

    #[test]
    fn output_captures_and_errors_on_nonzero() {
        assert_eq!(SystemRunner.output(&["echo", "hi"], None).unwrap(), b"hi\n");
        assert_eq!(SystemRunner.output(&["cat"], Some(b"abc")).unwrap(), b"abc");
        assert!(SystemRunner.output(&["false"], None).is_err());
        assert_eq!(SystemRunner.status(&["sh", "-c", "exit 3"]).unwrap(), 3);
    }

    #[test]
    fn which_and_detached() {
        assert!(SystemRunner.which("sh"));
        assert!(!SystemRunner.which("definitely-not-a-prog-xyz"));
        SystemRunner.spawn_detached(&["true"]).unwrap();
        assert!(
            SystemRunner
                .spawn_detached(&["definitely-not-a-prog-xyz"])
                .is_err()
        );
    }

    #[test]
    fn spawn_detached_starts_new_session() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sid");
        let script = format!("echo $$ $(ps -o sid= -p $$) > {}", file.display());
        SystemRunner.spawn_detached(&["sh", "-c", &script]).unwrap();
        let mut text = String::new();
        for _ in 0..100 {
            text = std::fs::read_to_string(&file).unwrap_or_default();
            if text.split_whitespace().count() == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut it = text.split_whitespace();
        let pid: i32 = it.next().expect("pid recorded").parse().unwrap();
        let sid: i32 = it.next().expect("sid recorded").parse().unwrap();
        assert_eq!(sid, pid, "child must be its own session leader");
        assert_ne!(sid, unsafe { libc::getsid(0) });
    }

    #[test]
    fn try_wait_reports_exit_code() {
        let pid = SystemRunner
            .spawn_detached(&["sh", "-c", "exit 3"])
            .unwrap();
        let mut got = None;
        for _ in 0..100 {
            got = SystemRunner.try_wait(pid);
            if got.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(got, Some(3));
    }

    #[test]
    fn spawn_lines_streams_each_line() {
        let mut got = Vec::new();
        let code = SystemRunner
            .spawn_lines(&["sh", "-c", "printf 'a\\nb\\n'; exit 4"], &mut |l| {
                got.push(l.to_string())
            })
            .unwrap();
        assert_eq!(got, vec!["a", "b"]);
        assert_eq!(code, 4);
    }

    #[test]
    fn run_stdin_does_not_wait_for_background_holder_of_stdout() {
        let t = std::time::Instant::now();
        SystemRunner
            .run_stdin(&["sh", "-c", "cat >/dev/null; (sleep 30 &)"], b"x")
            .unwrap();
        assert!(t.elapsed() < std::time::Duration::from_secs(5));
        assert!(SystemRunner.run_stdin(&["false"], b"").is_err());
    }

    #[test]
    fn run_quiet_env_passes_env_and_returns_code() {
        let code = SystemRunner
            .run_quiet_env(&["sh", "-c", "exit $N"], &[("N", "5")])
            .unwrap();
        assert_eq!(code, 5);
    }

    #[test]
    fn fake_runner_records_calls() {
        let f = FakeRunner::default();
        f.push_output(b"out".to_vec());
        assert_eq!(f.output(&["a", "b"], Some(b"in")).unwrap(), b"out");
        assert_eq!(f.status(&["c"]).unwrap(), 0);
        assert_eq!(f.calls(), vec![vec!["a", "b"], vec!["c"]]);
    }
}
