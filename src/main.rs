mod cheat;
mod cli;
mod cmd;
mod config;
mod daemon;
mod get;
mod gpu;
mod hypr;
mod notify;
mod paths;
mod pkg;
mod runner;
mod snap;
mod timefmt;

use clap::Parser;

fn real_main() -> anyhow::Result<i32> {
    let mut args: Vec<String> = std::env::args().collect();
    // yay's `--sudo ortiplex-root`: forward the privileged pacman call to the daemon.
    if args.first().is_some_and(|a| a.ends_with("ortiplex-root")) {
        return match args.get(1).map(String::as_str) {
            Some("pacman") => daemon::call(&daemon::Request::Pacman {
                args: args.split_off(2),
            }),
            _ => anyhow::bail!("ortiplex-root only forwards pacman calls"),
        };
    }
    // `letmeripp -sn` reads nicer than `--sn`, and clap has no multi-letter short flags.
    args.iter_mut()
        .filter(|a| *a == "-sn")
        .for_each(|a| *a = "--sn".into());
    let cli = cli::Cli::parse_from(args);
    // The daemon runs under systemd as root with no HOME, so it needs no user paths.
    if matches!(cli.command, cli::Commands::Daemon) {
        return daemon::run_daemon().map(|()| 0);
    }
    let paths = paths::Paths::from_system()?;
    let config = config::Config::load(&paths.config_file);
    let ctx = cmd::Ctx {
        paths,
        config,
        runner: &runner::SystemRunner,
        // SAFETY: geteuid has no preconditions and cannot fail.
        euid: unsafe { libc::geteuid() },
        daemon: daemon::available(),
    };
    cmd::run(&ctx, cli.command)
}

fn main() {
    // Rust ignores SIGPIPE, so `ortiplex emoji | head` would panic; die quietly like other CLIs.
    // SAFETY: called before any other threads exist; SIG_DFL is always valid.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    match real_main() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {e:#}");
            std::process::exit(1);
        }
    }
}
