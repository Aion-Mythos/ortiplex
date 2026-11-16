mod cli;
mod cmd;
mod config;
mod hypr;
mod paths;
mod runner;

use clap::Parser;

fn real_main() -> anyhow::Result<i32> {
    let cli = cli::Cli::parse();
    let paths = paths::Paths::from_system()?;
    let config = config::Config::load(&paths.config_file);
    let ctx = cmd::Ctx {
        paths,
        config,
        runner: &runner::SystemRunner,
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
