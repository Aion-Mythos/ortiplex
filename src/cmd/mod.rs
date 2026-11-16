use crate::cli::Commands;
use crate::config::Config;
use crate::paths::Paths;
use crate::pkg::{self, PkgOp};
use crate::runner::Runner;
use crate::{cheat, get};
use anyhow::{Result, bail};

/// Everything a command needs; built once in `main`.
#[allow(dead_code)] // fields are consumed by later tasks
pub struct Ctx<'a> {
    pub paths: Paths,
    pub config: Config,
    pub runner: &'a dyn Runner,
    pub euid: u32,
}

/// Dispatch a parsed command; returns the process exit code.
pub fn run(ctx: &Ctx, cmd: Commands) -> Result<i32> {
    let pkg = |op, items: &[String], yes| pkg::run(ctx.runner, ctx.euid, op, items, yes);
    match cmd {
        Commands::Install { pkgs, yes } => pkg(PkgOp::Install, &pkgs, yes),
        Commands::Remove { pkgs, yes } => pkg(PkgOp::Remove, &pkgs, yes),
        Commands::Search { term } => pkg(PkgOp::Search, &[term], false),
        Commands::Update { yes } => pkg(PkgOp::Update, &[], yes),
        Commands::Get { thing } => get::run(ctx.runner, ctx.euid, thing.as_deref()),
        Commands::Cheat => {
            print!("{}", cheat::text());
            Ok(0)
        }
        Commands::Shell(_)
        | Commands::Toggle { .. }
        | Commands::Screenshot(_)
        | Commands::Record(_)
        | Commands::Clipboard { .. }
        | Commands::Emoji { .. }
        | Commands::Wallpaper(_)
        | Commands::Resizer(_) => bail!("not implemented yet"),
    }
}
