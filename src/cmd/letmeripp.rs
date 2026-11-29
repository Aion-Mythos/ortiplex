use crate::daemon::{self, Request};
use crate::gpu::{self, Vendor};
use crate::pkg::{self, PkgOp};
use crate::runner::Runner;
use crate::timefmt;
use anyhow::{Result, bail};
use std::path::Path;

/// Gaming setup: look at the hardware, snapshot the root, install only what fits.
pub fn run(r: &dyn Runner, euid: u32, daemon_up: bool, nvidia: bool, yes: bool) -> Result<i32> {
    pkg::refuse_root(euid)?;
    if !daemon_up {
        bail!(
            "letmeripp needs the ortiplex daemon (snapshot and root work); run: sudo systemctl enable --now ortiplexd"
        );
    }
    let gpus = gpu::detect(Path::new("/sys/bus/pci/devices"));
    let names: Vec<_> = gpus.iter().map(|g| g.name()).collect();
    println!(
        "GPU: {}",
        if names.is_empty() {
            "none found".into()
        } else {
            names.join(", ")
        }
    );
    if gpus.contains(&Vendor::Nvidia) && !nvidia {
        println!("NVIDIA GPU found; add -sn to also install its drivers (sadly nvidia).");
    }

    // Steam lives in multilib, which Arch ships disabled and unsynced.
    if r.output(&["pacman", "-Si", "steam"], None).is_err() {
        let conf = std::fs::read_to_string("/etc/pacman.conf").unwrap_or_default();
        if !daemon::multilib_enabled(&conf) {
            daemon::call(&Request::Multilib)?;
        }
        println!(
            "steam is not in the synced repos yet: run `ortiplex update`, then letmeripp again."
        );
        return Ok(1);
    }

    let name = format!("letmeripp-{}", timefmt::now("%Y%m%d-%H%M%S"));
    if daemon::call(&Request::Snap { name: name.clone() })? != 0 {
        bail!("snapshot failed; nothing was installed");
    }
    let mut items = vec!["--needed".to_string()];
    items.extend(gpu::packages(&gpus, nvidia).iter().map(|p| p.to_string()));
    println!("Installing: {}", items[1..].join(" "));
    let code = pkg::run(r, euid, true, PkgOp::Install, &items, yes)?;
    if code == 0 {
        println!("Done. To undo everything: ortiplex fallback {name}, then reboot.");
    } else {
        println!("Install failed. To go back to before it: ortiplex fallback {name}, then reboot.");
    }
    Ok(code)
}
