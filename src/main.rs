mod cheat;
mod cli;
mod cmd;
mod config;
mod get;
mod hypr;
mod notify;
mod paths;
mod pkg;
mod runner;
mod timefmt;

use clap::Parser;

fn real_main() -> anyhow::Result<i32> {
    let cli = cli::Cli::parse();
    let paths = paths::Paths::from_system()?;
    let config = config::Config::load(&paths.config_file);
    let ctx = cmd::Ctx {
        paths,
        config,
        runner: &runner::SystemRunner,
        // SAFETY: geteuid has no preconditions and cannot fail.
        euid: unsafe { libc::geteuid() },
    };
    cmd::run(&ctx, cli.command)
}

fn main() {
    match real_main() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {e:#}");
            std::process::exit(1);
        }
    }
}
