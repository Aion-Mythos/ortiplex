use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::cell::OnceCell;
use std::io::{BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

pub trait Hypr {
    /// Send `j/<msg>` and parse the reply as JSON.
    fn json(&self, msg: &str) -> Result<Value>;
    /// Run a dispatcher; true when Hyprland replies `ok`.
    fn dispatch(&self, d: &str, args: &[&str]) -> Result<bool>;
    /// Send `[[BATCH]]` + msgs joined with `;`.
    fn batch(&self, msgs: &[String]) -> Result<String>;
    /// Whether the running config provider is lua (cached).
    fn is_lua(&self) -> bool;
}

/// Build the `dispatch ...` message, mapping a few dispatchers to lua when `lua` is set.
pub fn dispatch_string(lua: bool, d: &str, args: &[&str]) -> String {
    if lua {
        match d {
            "togglespecialworkspace" => {
                return match args.first() {
                    Some(a) => format!("dispatch hl.dsp.workspace.toggle_special(\"{a}\")"),
                    None => "dispatch hl.dsp.workspace.toggle_special()".to_string(),
                };
            }
            "movetoworkspacesilent" => {
                if let Some(a) = args.first() {
                    let mut parts = a.split(',');
                    let ws = parts.next().unwrap_or("");
                    let addr = parts.next().unwrap_or("").replace("address:", "");
                    return format!(
                        "dispatch hl.dsp.window.move({{window = \"address:{addr}\", workspace = \"{ws}\", follow = false}})"
                    );
                }
            }
            "exec" => {
                let cmd = args.join(" ").replace('\\', "\\\\").replace('"', "\\\"");
                return format!("dispatch hl.dsp.exec_cmd(\"{cmd}\")");
            }
            _ => {}
        }
    }
    format!("dispatch {d} {}", args.join(" "))
        .trim()
        .to_string()
}

#[derive(Debug)]
pub struct SocketHypr {
    socket: PathBuf,
    socket2: PathBuf,
    lua: OnceCell<bool>,
}

impl SocketHypr {
    pub fn from_env() -> Result<Self> {
        Self::from_vars(
            std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok(),
            std::env::var("XDG_RUNTIME_DIR").ok(),
        )
    }

    fn from_vars(sig: Option<String>, runtime: Option<String>) -> Result<Self> {
        match (sig, runtime) {
            (Some(sig), Some(rt)) if !sig.is_empty() && !rt.is_empty() => {
                let base = PathBuf::from(rt).join("hypr").join(sig);
                Ok(Self::with_paths(
                    base.join(".socket.sock"),
                    base.join(".socket2.sock"),
                ))
            }
            _ => bail!("not running inside Hyprland"),
        }
    }

    fn with_paths(socket: PathBuf, socket2: PathBuf) -> Self {
        Self {
            socket,
            socket2,
            lua: OnceCell::new(),
        }
    }

    fn send(&self, msg: &str) -> Result<String> {
        let mut s = UnixStream::connect(&self.socket)
            .with_context(|| format!("cannot connect to {}", self.socket.display()))?;
        s.write_all(msg.as_bytes())?;
        let mut buf = Vec::new();
        s.read_to_end(&mut buf)?;
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    /// Connect to socket2 (the event socket) for line-based events.
    pub fn event_stream(&self) -> Result<impl std::io::BufRead> {
        let s = UnixStream::connect(&self.socket2)
            .with_context(|| format!("cannot connect to {}", self.socket2.display()))?;
        Ok(BufReader::new(s))
    }
}

impl Hypr for SocketHypr {
    fn json(&self, msg: &str) -> Result<Value> {
        let reply = self.send(&format!("j/{msg}"))?;
        serde_json::from_str(&reply).with_context(|| format!("invalid json reply to {msg}"))
    }

    fn dispatch(&self, d: &str, args: &[&str]) -> Result<bool> {
        let msg = dispatch_string(self.is_lua(), d, args);
        let reply = self.send(&msg)?;
        if reply != "ok" {
            bail!("hyprland rejected `{msg}`: {reply}");
        }
        Ok(true)
    }

    fn batch(&self, msgs: &[String]) -> Result<String> {
        let reply = self.send(&format!("[[BATCH]]{}", msgs.join(";")))?;
        // One `ok` per command; anything else is an error message.
        if reply.replace("ok", "").is_empty() {
            Ok(reply)
        } else {
            bail!("hyprland rejected batch: {reply}")
        }
    }

    fn is_lua(&self) -> bool {
        *self.lua.get_or_init(|| {
            self.json("status")
                .map(|v| v["configProvider"] == "lua")
                .unwrap_or(false)
        })
    }
}

#[cfg(test)]
#[derive(Default)]
pub struct FakeHypr {
    pub replies: std::cell::RefCell<std::collections::HashMap<String, Value>>,
    pub lua: std::cell::Cell<bool>,
    pub dispatches: std::cell::RefCell<Vec<(String, Vec<String>)>>,
    pub batches: std::cell::RefCell<Vec<Vec<String>>>,
}

#[cfg(test)]
impl FakeHypr {
    pub fn set_json(&self, msg: &str, v: Value) {
        self.replies.borrow_mut().insert(msg.to_string(), v);
    }
    pub fn set_lua(&self, lua: bool) {
        self.lua.set(lua)
    }
}

#[cfg(test)]
impl Hypr for FakeHypr {
    fn json(&self, msg: &str) -> Result<Value> {
        self.replies
            .borrow()
            .get(msg)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no canned reply for {msg}"))
    }
    fn dispatch(&self, d: &str, args: &[&str]) -> Result<bool> {
        self.dispatches
            .borrow_mut()
            .push((d.to_string(), args.iter().map(|s| s.to_string()).collect()));
        Ok(true)
    }
    fn batch(&self, msgs: &[String]) -> Result<String> {
        self.batches.borrow_mut().push(msgs.to_vec());
        Ok("ok".into())
    }
    fn is_lua(&self) -> bool {
        self.lua.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;

    #[test]
    fn dispatch_string_classic() {
        assert_eq!(
            dispatch_string(false, "workspace", &["3"]),
            "dispatch workspace 3"
        );
        assert_eq!(
            dispatch_string(false, "killactive", &[]),
            "dispatch killactive"
        );
        assert_eq!(
            dispatch_string(false, "exec", &["foo", "bar"]),
            "dispatch exec foo bar"
        );
        // Non-lua never maps, even for mapped dispatchers.
        assert_eq!(
            dispatch_string(false, "togglespecialworkspace", &["x"]),
            "dispatch togglespecialworkspace x"
        );
    }

    #[test]
    fn dispatch_string_lua_toggle_special() {
        assert_eq!(
            dispatch_string(true, "togglespecialworkspace", &["music"]),
            "dispatch hl.dsp.workspace.toggle_special(\"music\")"
        );
        assert_eq!(
            dispatch_string(true, "togglespecialworkspace", &[]),
            "dispatch hl.dsp.workspace.toggle_special()"
        );
    }

    #[test]
    fn dispatch_string_lua_move() {
        assert_eq!(
            dispatch_string(true, "movetoworkspacesilent", &["special:sp,address:0xabc"]),
            "dispatch hl.dsp.window.move({window = \"address:0xabc\", workspace = \"special:sp\", follow = false})"
        );
    }

    #[test]
    fn dispatch_string_lua_exec_escapes() {
        assert_eq!(
            dispatch_string(true, "exec", &[r#"echo "a\b""#]),
            r#"dispatch hl.dsp.exec_cmd("echo \"a\\b\"")"#
        );
    }

    #[test]
    fn dispatch_string_lua_unmapped_falls_back() {
        assert_eq!(
            dispatch_string(true, "workspace", &["2"]),
            "dispatch workspace 2"
        );
    }

    #[test]
    fn from_env_without_signature_errors() {
        // Pure helper avoids mutating process env in parallel tests.
        let e = SocketHypr::from_vars(None, Some("/run/user/1".into())).unwrap_err();
        assert_eq!(e.to_string(), "not running inside Hyprland");
        let e = SocketHypr::from_vars(Some("sig".into()), None).unwrap_err();
        assert_eq!(e.to_string(), "not running inside Hyprland");
        let h = SocketHypr::from_vars(Some("sig".into()), Some("/run/user/1".into())).unwrap();
        assert_eq!(h.socket, PathBuf::from("/run/user/1/hypr/sig/.socket.sock"));
        assert_eq!(
            h.socket2,
            PathBuf::from("/run/user/1/hypr/sig/.socket2.sock")
        );
    }

    fn serve(path: &std::path::Path, reply: &'static str) -> std::thread::JoinHandle<String> {
        let l = UnixListener::bind(path).unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = vec![0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            s.write_all(reply.as_bytes()).unwrap();
            String::from_utf8(buf[..n].to_vec()).unwrap()
        })
    }

    #[test]
    fn socket_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join(".socket.sock");
        let srv = serve(&sock, "ok");
        let h = SocketHypr::with_paths(sock, dir.path().join(".socket2.sock"));
        h.lua.set(false).unwrap();
        assert!(h.dispatch("exec", &["foo"]).unwrap());
        assert_eq!(srv.join().unwrap(), "dispatch exec foo");
    }

    #[test]
    fn socket_json_and_batch() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join(".socket.sock");
        let srv = serve(&sock, r#"{"a":1}"#);
        let h = SocketHypr::with_paths(sock.clone(), dir.path().join("x"));
        assert_eq!(h.json("monitors").unwrap()["a"], 1);
        assert_eq!(srv.join().unwrap(), "j/monitors");

        std::fs::remove_file(&sock).unwrap();
        let srv = serve(&sock, "okok");
        let out = h.batch(&["a 1".to_string(), "b 2".to_string()]).unwrap();
        assert_eq!(out, "okok");
        assert_eq!(srv.join().unwrap(), "[[BATCH]]a 1;b 2");
    }

    #[test]
    fn rejected_commands_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join(".socket.sock");
        let srv = serve(&sock, "invalid dispatcher");
        let h = SocketHypr::with_paths(sock.clone(), dir.path().join("x"));
        h.lua.set(false).unwrap();
        let e = h.dispatch("nope", &[]).unwrap_err().to_string();
        srv.join().unwrap();
        assert!(e.contains("invalid dispatcher"), "{e}");

        std::fs::remove_file(&sock).unwrap();
        let srv = serve(&sock, "okinvalid window");
        let e = h.batch(&["a".into(), "b".into()]).unwrap_err().to_string();
        srv.join().unwrap();
        assert!(e.contains("invalid window"), "{e}");
    }

    #[test]
    fn is_lua_reads_status_and_caches() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join(".socket.sock");
        let srv = serve(&sock, r#"{"configProvider":"lua"}"#);
        let h = SocketHypr::with_paths(sock, dir.path().join("x"));
        assert!(h.is_lua());
        assert_eq!(srv.join().unwrap(), "j/status");
        // Server is gone; cached value is returned without IPC.
        assert!(h.is_lua());
    }

    #[test]
    fn is_lua_false_on_ipc_error() {
        let dir = tempfile::tempdir().unwrap();
        let h = SocketHypr::with_paths(dir.path().join("none"), dir.path().join("x"));
        assert!(!h.is_lua());
    }

    #[test]
    fn fake_records_and_replies() {
        let f = FakeHypr::default();
        f.set_json("monitors", serde_json::json!([{"name": "eDP-1"}]));
        f.set_lua(true);
        let h: &dyn Hypr = &f;
        assert_eq!(h.json("monitors").unwrap()[0]["name"], "eDP-1");
        assert!(h.json("clients").is_err());
        assert!(h.is_lua());
        assert!(h.dispatch("exec", &["x"]).unwrap());
        h.batch(&["a".into(), "b".into()]).unwrap();
        assert_eq!(
            f.dispatches.borrow()[0],
            ("exec".to_string(), vec!["x".to_string()])
        );
        assert_eq!(
            f.batches.borrow()[0],
            vec!["a".to_string(), "b".to_string()]
        );
    }
}
