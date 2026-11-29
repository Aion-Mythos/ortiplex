use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config_file: PathBuf,
    pub state_dir: PathBuf,
    pub cache_dir: PathBuf,
    /// The shell's own cache (`$XDG_CACHE_HOME/wernixshell`).
    pub shell_cache_dir: PathBuf,
    /// The shell's wallpaper state; it watches `path.txt` in here.
    pub shell_wallpaper_dir: PathBuf,
    pub wallpapers_dir: PathBuf,
    pub screenshots_dir: PathBuf,
    pub recordings_dir: PathBuf,
}

impl Paths {
    /// Resolve all paths from an environment lookup and the home directory.
    /// Empty variables are treated as unset.
    pub fn from_env(env: &dyn Fn(&str) -> Option<String>, home: &Path) -> Paths {
        let get = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        // First variable that is set wins; ORTIPLEX_* beats the shell's WERNIXSHELL_*.
        let dir = |vars: &[&str], default: &str| {
            vars.iter()
                .find_map(|v| get(v))
                .unwrap_or_else(|| home.join(default))
        };
        let xdg = |var: &str, default: &str| dir(&[var], default);
        Paths {
            config_file: xdg("XDG_CONFIG_HOME", ".config").join("ortiplex/config.json"),
            state_dir: xdg("XDG_STATE_HOME", ".local/state").join("ortiplex"),
            cache_dir: xdg("XDG_CACHE_HOME", ".cache").join("ortiplex"),
            shell_cache_dir: xdg("XDG_CACHE_HOME", ".cache").join("wernixshell"),
            shell_wallpaper_dir: xdg("XDG_STATE_HOME", ".local/state")
                .join("wernixshell/wallpaper"),
            wallpapers_dir: dir(
                &["ORTIPLEX_WALLPAPERS_DIR", "WERNIXSHELL_WALLPAPERS_DIR"],
                "Pictures/Wallpapers",
            ),
            screenshots_dir: dir(&["ORTIPLEX_SCREENSHOTS_DIR"], "Pictures/Screenshots"),
            recordings_dir: dir(
                &["ORTIPLEX_RECORDINGS_DIR", "WERNIXSHELL_RECORDINGS_DIR"],
                "Videos/Recordings",
            ),
        }
    }

    /// Resolve from the real process environment and `$HOME`.
    pub fn from_system() -> anyhow::Result<Paths> {
        let home = std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("HOME is not set"))?;
        Ok(Paths::from_env(&|k| std::env::var(k).ok(), &home))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn env_of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn xdg_overrides() {
        let env = env_of(&[
            ("XDG_CONFIG_HOME", "/c"),
            ("XDG_STATE_HOME", "/s"),
            ("XDG_CACHE_HOME", "/k"),
        ]);
        let p = Paths::from_env(&env, Path::new("/h"));
        assert_eq!(p.config_file, PathBuf::from("/c/ortiplex/config.json"));
        assert_eq!(p.state_dir, PathBuf::from("/s/ortiplex"));
        assert_eq!(p.cache_dir, PathBuf::from("/k/ortiplex"));
        assert_eq!(p.shell_cache_dir, PathBuf::from("/k/wernixshell"));
    }

    #[test]
    fn defaults_under_home() {
        let env = env_of(&[]);
        let p = Paths::from_env(&env, Path::new("/h"));
        assert_eq!(
            p.config_file,
            PathBuf::from("/h/.config/ortiplex/config.json")
        );
        assert_eq!(p.state_dir, PathBuf::from("/h/.local/state/ortiplex"));
        assert_eq!(p.cache_dir, PathBuf::from("/h/.cache/ortiplex"));
        assert_eq!(p.shell_cache_dir, PathBuf::from("/h/.cache/wernixshell"));
        assert_eq!(p.wallpapers_dir, PathBuf::from("/h/Pictures/Wallpapers"));
        assert_eq!(p.screenshots_dir, PathBuf::from("/h/Pictures/Screenshots"));
        assert_eq!(p.recordings_dir, PathBuf::from("/h/Videos/Recordings"));
    }

    #[test]
    fn shell_env_is_the_fallback() {
        let env = env_of(&[
            ("WERNIXSHELL_WALLPAPERS_DIR", "/sw"),
            ("WERNIXSHELL_RECORDINGS_DIR", "/sr"),
            ("ORTIPLEX_RECORDINGS_DIR", "/rr"),
        ]);
        let p = Paths::from_env(&env, Path::new("/h"));
        assert_eq!(p.wallpapers_dir, PathBuf::from("/sw"));
        assert_eq!(p.recordings_dir, PathBuf::from("/rr")); // ORTIPLEX_* wins
    }

    #[test]
    fn wallpaper_env_override() {
        let env = env_of(&[
            ("ORTIPLEX_WALLPAPERS_DIR", "/w"),
            ("ORTIPLEX_SCREENSHOTS_DIR", "/ss"),
            ("ORTIPLEX_RECORDINGS_DIR", "/rr"),
        ]);
        let p = Paths::from_env(&env, Path::new("/h"));
        assert_eq!(p.wallpapers_dir, PathBuf::from("/w"));
        assert_eq!(p.screenshots_dir, PathBuf::from("/ss"));
        assert_eq!(p.recordings_dir, PathBuf::from("/rr"));
    }
}
