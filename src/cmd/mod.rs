pub mod clipboard;
pub mod emoji;
pub mod letmeripp;
pub mod record;
pub mod resizer;
pub mod screenshot;
pub mod shell;
pub mod toggle;
pub mod wallpaper;

use crate::cli::Commands;
use crate::config::Config;
use crate::daemon::{self, Request};
use crate::hypr::SocketHypr;
use crate::paths::Paths;
use crate::pkg::{self, PkgOp};
use crate::runner::Runner;
use crate::{cheat, get};
use anyhow::Result;

/// Everything a command needs; built once in `main`.
pub struct Ctx<'a> {
    pub paths: Paths,
    pub config: Config,
    pub runner: &'a dyn Runner,
    pub euid: u32,
    /// The root daemon is running (its socket exists).
    pub daemon: bool,
}

/// Dispatch a parsed command; returns the process exit code.
pub fn run(ctx: &Ctx, cmd: Commands) -> Result<i32> {
    // yay talks to the AUR; its IPv6 path resets connections on this network.
    if ctx.daemon
        && matches!(
            cmd,
            Commands::Install { .. }
                | Commands::Search { .. }
                | Commands::Update { .. }
                | Commands::Get { thing: Some(_) }
                | Commands::Letmeripp { .. }
        )
    {
        let _ = daemon::call_quiet(&Request::AurIpv4);
    }
    let pkg =
        |op, items: &[String], yes| pkg::run(ctx.runner, ctx.euid, ctx.daemon, op, items, yes);
    match cmd {
        Commands::Install { pkgs, yes } => pkg(PkgOp::Install, &pkgs, yes),
        Commands::Remove { pkgs, yes } => pkg(PkgOp::Remove, &pkgs, yes),
        Commands::Search { term } => pkg(PkgOp::Search, &[term], false),
        Commands::Update { yes } => pkg(PkgOp::Update, &[], yes),
        Commands::Get { thing } => get::run(ctx.runner, ctx.euid, ctx.daemon, thing.as_deref()),
        Commands::Cheat => {
            print!("{}", cheat::text());
            Ok(0)
        }
        Commands::Shell(args) => {
            shell::run(ctx.runner, &ctx.paths.shell_cache_dir, &args).map(|()| 0)
        }
        Commands::Clipboard { delete } => clipboard::run(ctx.runner, delete).map(|()| 0),
        Commands::Emoji { picker, fetch } => {
            emoji::run(ctx.runner, &ctx.paths, picker, fetch).map(|()| 0)
        }
        Commands::Screenshot(args) => {
            let h = SocketHypr::from_env()?;
            screenshot::run(ctx.runner, &h, &ctx.paths, &args).map(|()| 0)
        }
        Commands::Record(args) => {
            let h = SocketHypr::from_env()?;
            record::run(ctx.runner, &h, &ctx.paths, &ctx.config, &args).map(|()| 0)
        }
        Commands::Toggle { workspace } => {
            let h = SocketHypr::from_env()?;
            toggle::run(&h, ctx.runner, &ctx.config, &workspace).map(|()| 0)
        }
        Commands::Wallpaper(args) => {
            // Hyprland is only needed to size-filter a random pick.
            let h = if args.file.is_none() && args.random.is_some() && !args.no_filter {
                Some(SocketHypr::from_env()?)
            } else {
                None
            };
            let h = h.as_ref().map(|h| h as &dyn crate::hypr::Hypr);
            wallpaper::run(ctx.runner, h, &ctx.paths, &ctx.config, &args).map(|()| 0)
        }
        Commands::Resizer(args) => {
            let h = SocketHypr::from_env()?;
            resizer::run(&h, &ctx.config, &args).map(|()| 0)
        }
        Commands::Snap { name } => daemon::call(&Request::Snap { name }),
        Commands::Snaps => daemon::call(&Request::Snaps),
        Commands::Fallback { name } => daemon::call(&Request::Fallback { name }),
        Commands::Letmeripp { nvidia, yes } => {
            letmeripp::run(ctx.runner, ctx.euid, ctx.daemon, nvidia, yes)
        }
        Commands::Daemon => daemon::run_daemon().map(|()| 0),
    }
}
