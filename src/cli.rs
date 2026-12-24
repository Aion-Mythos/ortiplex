use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "ortiplex",
    version,
    disable_version_flag = true,
    about = "System manager for Wernix OS",
    arg_required_else_help = true
)]
pub struct Cli {
    /// print the current version
    #[arg(short = 'v', long = "version", action = clap::ArgAction::Version)]
    version: Option<bool>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// install packages
    Install {
        #[arg(required = true)]
        pkgs: Vec<String>,
        /// do not ask for confirmation
        #[arg(short, long)]
        yes: bool,
    },
    /// remove packages
    Remove {
        #[arg(required = true)]
        pkgs: Vec<String>,
        /// do not ask for confirmation
        #[arg(short, long)]
        yes: bool,
    },
    /// search for packages
    Search { term: String },
    /// update the system
    Update {
        /// do not ask for confirmation
        #[arg(short, long)]
        yes: bool,
    },
    /// show system information
    Get { thing: Option<String> },
    /// show the keybind cheat sheet
    Cheat,
    /// start or message the shell
    Shell(ShellArgs),
    /// toggle a special workspace
    Toggle { workspace: String },
    /// take a screenshot
    Screenshot(ScreenshotArgs),
    /// start a screen recording
    Record(RecordArgs),
    /// open clipboard history
    Clipboard {
        /// delete from clipboard history
        #[arg(short, long)]
        delete: bool,
    },
    /// emoji/glyph utilities
    Emoji {
        /// open the emoji/glyph picker
        #[arg(short, long)]
        picker: bool,
        /// fetch emoji/glyph data from remote
        #[arg(short, long)]
        fetch: bool,
    },
    /// manage the wallpaper
    Wallpaper(WallpaperArgs),
    /// window resizer daemon
    Resizer(ResizerArgs),
    /// take a named snapshot of the system (ortiplex snap x3)
    Snap { name: String },
    /// list the named snapshots
    Snaps,
    /// boot into a named snapshot at the next reboot (ortiplex fallback x3)
    Fallback { name: String },
    /// gaming setup: probe the hardware, snapshot, install only what fits
    Letmeripp {
        /// also install NVIDIA drivers (sadly nvidia); write it as -sn
        #[arg(long = "sn")]
        nvidia: bool,
        /// do not ask for confirmation
        #[arg(short, long)]
        yes: bool,
    },
    /// run the root daemon (started by systemd)
    #[command(hide = true)]
    Daemon,
}

#[derive(Debug, Args)]
pub struct ShellArgs {
    /// a message to send to the shell
    pub message: Vec<String>,
    /// start the shell detached
    #[arg(short, long)]
    pub daemon: bool,
    /// kill and restart the shell
    #[arg(short, long)]
    pub restart: bool,
    /// print all shell IPC commands
    #[arg(short, long)]
    pub show: bool,
    /// print the shell log
    #[arg(short, long)]
    pub log: bool,
    /// kill the shell
    #[arg(short, long)]
    pub kill: bool,
    /// log rules to apply
    #[arg(long, value_name = "RULES")]
    pub log_rules: Option<String>,
}

#[derive(Debug, Args)]
pub struct ScreenshotArgs {
    /// take a screenshot of a region
    #[arg(short, long, num_args = 0..=1, default_missing_value = "slurp", value_name = "GEOM")]
    pub region: Option<String>,
    /// freeze the screen while selecting a region
    #[arg(short, long)]
    pub freeze: bool,
}

#[derive(Debug, Args)]
pub struct RecordArgs {
    /// record a region
    #[arg(short, long, num_args = 0..=1, default_missing_value = "slurp", value_name = "GEOM")]
    pub region: Option<String>,
    /// record audio
    #[arg(short, long)]
    pub sound: bool,
    /// pause/resume the recording
    #[arg(short, long)]
    pub pause: bool,
    /// copy recording path to clipboard
    #[arg(short, long)]
    pub clipboard: bool,
}

#[derive(Debug, Args)]
pub struct WallpaperArgs {
    /// switch to a random wallpaper (empty means the default directory)
    #[arg(short, long, num_args = 0..=1, default_missing_value = "", value_name = "DIR")]
    pub random: Option<String>,
    /// the path to the wallpaper to switch to
    #[arg(short, long)]
    pub file: Option<String>,
    /// do not filter by size
    #[arg(short, long)]
    pub no_filter: bool,
    /// the minimum fraction of the largest monitor size the image must exceed
    #[arg(short, long, default_value_t = 0.8)]
    pub threshold: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "camelCase")]
pub enum MatchType {
    TitleContains,
    TitleExact,
    TitleRegex,
    InitialTitle,
}

#[derive(Debug, Args)]
pub struct ResizerArgs {
    /// start the resizer daemon
    #[arg(short, long)]
    pub daemon: bool,
    /// pattern to match against windows ('active' for current window only, 'pip' for quick pip mode)
    pub pattern: Option<String>,
    /// type of pattern matching
    #[arg(value_enum)]
    pub match_type: Option<MatchType>,
    /// width to resize to
    pub width: Option<String>,
    /// height to resize to
    pub height: Option<String>,
    /// comma-separated actions to apply (float,center,pip)
    pub actions: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{CommandFactory, Parser};

    #[test]
    fn version_string() {
        let v = Cli::command().render_version();
        assert_eq!(v.trim(), concat!("ortiplex ", env!("CARGO_PKG_VERSION")));
        let e = Cli::try_parse_from(["ortiplex", "-v"]).unwrap_err();
        assert_eq!(e.kind(), clap::error::ErrorKind::DisplayVersion);
        assert_eq!(e.to_string().trim(), concat!("ortiplex ", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn region_flag_without_value_is_slurp() {
        let cli = Cli::try_parse_from(["ortiplex", "screenshot", "-r"]).unwrap();
        let Commands::Screenshot(a) = cli.command else {
            panic!()
        };
        assert_eq!(a.region.as_deref(), Some("slurp"));
        let cli = Cli::try_parse_from(["ortiplex", "record", "-r", "1,2 3x4", "-s"]).unwrap();
        let Commands::Record(a) = cli.command else {
            panic!()
        };
        assert_eq!(a.region.as_deref(), Some("1,2 3x4"));
        assert!(a.sound);
    }

    #[test]
    fn wallpaper_random_optional_dir() {
        let cli = Cli::try_parse_from(["ortiplex", "wallpaper", "-r"]).unwrap();
        let Commands::Wallpaper(a) = cli.command else {
            panic!()
        };
        assert_eq!(a.random.as_deref(), Some(""));
        assert_eq!(a.threshold, 0.8);
        let cli =
            Cli::try_parse_from(["ortiplex", "wallpaper", "-r", "/d", "-n", "-t", "0.5"]).unwrap();
        let Commands::Wallpaper(a) = cli.command else {
            panic!()
        };
        assert_eq!(a.random.as_deref(), Some("/d"));
        assert!(a.no_filter);
        assert_eq!(a.threshold, 0.5);
    }

    #[test]
    fn package_commands() {
        let cli = Cli::try_parse_from(["ortiplex", "install", "-y", "a", "b"]).unwrap();
        let Commands::Install { pkgs, yes } = cli.command else {
            panic!()
        };
        assert_eq!(pkgs, vec!["a", "b"]);
        assert!(yes);
        let cli = Cli::try_parse_from(["ortiplex", "search", "foo"]).unwrap();
        assert!(matches!(cli.command, Commands::Search { term } if term == "foo"));
        assert!(Cli::try_parse_from(["ortiplex", "install"]).is_err());
    }

    #[test]
    fn resizer_positionals() {
        let cli = Cli::try_parse_from([
            "ortiplex",
            "resizer",
            "x",
            "titleRegex",
            "10%",
            "20%",
            "float,center",
        ])
        .unwrap();
        let Commands::Resizer(a) = cli.command else {
            panic!()
        };
        assert_eq!(a.match_type, Some(MatchType::TitleRegex));
        assert_eq!(a.actions.as_deref(), Some("float,center"));
        assert!(Cli::try_parse_from(["ortiplex", "resizer", "x", "bogus"]).is_err());
    }

    #[test]
    fn no_scheme_command() {
        assert!(Cli::try_parse_from(["ortiplex", "scheme"]).is_err());
    }
}
