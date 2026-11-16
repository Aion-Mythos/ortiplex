use crate::cli::Commands;
use crate::config::Config;
use crate::paths::Paths;
use crate::runner::Runner;
use anyhow::{Result, bail};

/// Everything a command needs; built once in `main`.
#[allow(dead_code)] // fields are consumed by later tasks
pub struct Ctx<'a> {
    pub paths: Paths,
    pub config: Config,
    pub runner: &'a dyn Runner,
}

/// Dispatch a parsed command; returns the process exit code.
pub fn run(_ctx: &Ctx, cmd: Commands) -> Result<i32> {
    match cmd {
        Commands::Install { .. }
        | Commands::Remove { .. }
        | Commands::Search { .. }
        | Commands::Update { .. }
        | Commands::Get { .. }
        | Commands::Cheat
        | Commands::Shell(_)
        | Commands::Toggle { .. }
        | Commands::Screenshot(_)
        | Commands::Record(_)
        | Commands::Clipboard { .. }
        | Commands::Emoji { .. }
        | Commands::Wallpaper(_)
        | Commands::Resizer(_) => bail!("not implemented yet"),
    }
}
