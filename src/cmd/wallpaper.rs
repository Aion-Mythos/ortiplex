use crate::cli::WallpaperArgs;
use crate::config::Config;
use crate::hypr::Hypr;
use crate::paths::Paths;
use crate::runner::Runner;
use anyhow::{Context, Result, anyhow, bail};
use rand::seq::IndexedRandom;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "tif", "tiff", "gif"];
const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mkv", "webm", "mov", "avi"];

fn ext_in(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn is_video(path: &Path) -> bool {
    ext_in(path, VIDEO_EXTENSIONS)
}

fn is_animated(path: &Path) -> bool {
    is_video(path) || ext_in(path, &["gif"])
}

pub fn is_valid(path: &Path) -> bool {
    path.is_file() && (ext_in(path, IMAGE_EXTENSIONS) || is_video(path))
}

pub fn passes_filter(size: (u32, u32), filter: (u32, u32), threshold: f64) -> bool {
    f64::from(size.0) >= f64::from(filter.0) * threshold
        && f64::from(size.1) >= f64::from(filter.1) * threshold
}

/// Pixel size of an image (header only) or video (ffprobe, rotation-aware).
fn get_size(r: &dyn Runner, path: &Path) -> Result<(u32, u32)> {
    if !is_video(path) {
        return Ok(image::image_dimensions(path)?);
    }
    let p = path.to_string_lossy();
    let out = r.output(
        &[
            "ffprobe",
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height:stream_side_data=rotation",
            "-of",
            "default=nw=1:nk=1",
            &p,
        ],
        None,
    )?;
    let nums = String::from_utf8_lossy(&out)
        .split_whitespace()
        .map(str::parse::<i64>)
        .collect::<Result<Vec<_>, _>>()?;
    let [w, h, rest @ ..] = nums.as_slice() else {
        bail!("unexpected ffprobe output for {p}");
    };
    let (w, h) = (u32::try_from(*w)?, u32::try_from(*h)?);
    Ok(match rest.first() {
        Some(rot) if rot % 180 != 0 => (h, w),
        _ => (w, h),
    })
}

fn sha256_hex(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn wallpapers_cache(paths: &Paths) -> PathBuf {
    paths.cache_dir.join("wallpapers")
}

/// A still image to thumbnail: the wallpaper itself, or the first frame of an
/// animated one (cached).
fn still_for(r: &dyn Runner, paths: &Paths, wall: &Path) -> Result<PathBuf> {
    if !is_animated(wall) {
        return Ok(wall.to_path_buf());
    }
    let out = wallpapers_cache(paths)
        .join(sha256_hex(wall)?)
        .join("first_frame.png");
    if out.exists() {
        return Ok(out);
    }
    fs::create_dir_all(out.parent().expect("has parent"))?;
    if is_video(wall) {
        r.output(
            &[
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-i",
                &wall.to_string_lossy(),
                "-frames:v",
                "1",
                &out.to_string_lossy(),
            ],
            None,
        )?;
    } else {
        // Decoding a gif yields its first frame.
        image::open(wall)?.to_rgb8().save(&out)?;
    }
    Ok(out)
}

fn get_thumb(still: &Path, paths: &Paths) -> Result<PathBuf> {
    let thumb = wallpapers_cache(paths)
        .join(sha256_hex(still)?)
        .join("thumbnail.jpg");
    if !thumb.exists() {
        let img = image::open(still).with_context(|| format!("reading {}", still.display()))?;
        let img = if img.width() > 128 || img.height() > 128 {
            img.resize(128, 128, image::imageops::FilterType::Nearest)
        } else {
            img
        };
        fs::create_dir_all(thumb.parent().expect("has parent"))?;
        img.to_rgb8()
            .save_with_format(&thumb, image::ImageFormat::Jpeg)?;
    }
    Ok(thumb)
}

fn replace_symlink(link: &Path, target: &Path) -> Result<()> {
    match fs::remove_file(link) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e).with_context(|| format!("removing {}", link.display())),
    }
    symlink(target, link).with_context(|| format!("linking {}", link.display()))
}

pub fn set(r: &dyn Runner, paths: &Paths, cfg: &Config, path: &Path) -> Result<()> {
    let wall = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if !is_valid(&wall) {
        bail!("\"{}\" is not a valid image or video", wall.display());
    }
    // Build everything fallible before touching the state files.
    let thumb = get_thumb(&still_for(r, paths, &wall)?, paths)?;

    let dir = paths.state_dir.join("wallpaper");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("path.txt"), wall.as_os_str().as_encoded_bytes())?;
    replace_symlink(&dir.join("current"), &wall)?;
    replace_symlink(&dir.join("thumbnail.jpg"), &thumb)?;

    if let Some(hook) = &cfg.wallpaper_post_hook {
        r.run_quiet_env(
            &["sh", "-c", hook],
            &[
                ("WALLPAPER_PATH", &wall.to_string_lossy()),
                ("THUMBNAIL_PATH", &thumb.to_string_lossy()),
            ],
        )?;
    }
    Ok(())
}

/// Pick a random candidate, avoiding `current` unless it is the only one.
pub fn pick_random<R: rand::Rng + ?Sized>(
    mut candidates: Vec<PathBuf>,
    current: Option<&Path>,
    rng: &mut R,
) -> Result<PathBuf> {
    if candidates.is_empty() {
        bail!("no valid wallpapers found");
    }
    if let Some(cur) = current
        && candidates.len() > 1
    {
        candidates.retain(|c| c != cur);
    }
    candidates
        .choose(rng)
        .cloned()
        .ok_or_else(|| anyhow!("no valid wallpapers found"))
}

fn scan(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            scan(&p, out);
        } else if is_valid(&p) {
            out.push(p);
        }
    }
}

fn get_wallpapers(
    r: &dyn Runner,
    h: Option<&dyn Hypr>,
    dir: &Path,
    no_filter: bool,
    threshold: f64,
) -> Result<Vec<PathBuf>> {
    let mut walls = Vec::new();
    scan(dir, &mut walls);
    walls.sort();
    if no_filter {
        return Ok(walls);
    }
    let h = h.ok_or_else(|| anyhow!("Hyprland is required to filter by monitor size"))?;
    let monitors = h.json("monitors")?;
    let dim = |key: &str| {
        monitors
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m[key].as_u64())
            .min()
            .map(|v| v as u32)
    };
    let (Some(w), Some(hh)) = (dim("width"), dim("height")) else {
        bail!("no monitors found");
    };
    Ok(walls
        .into_iter()
        .filter(|f| get_size(r, f).is_ok_and(|s| passes_filter(s, (w, hh), threshold)))
        .collect())
}

fn current_wallpaper(paths: &Paths) -> Option<String> {
    fs::read_to_string(paths.state_dir.join("wallpaper/path.txt")).ok()
}

pub fn run(
    r: &dyn Runner,
    h: Option<&dyn Hypr>,
    paths: &Paths,
    cfg: &Config,
    a: &WallpaperArgs,
) -> Result<()> {
    if let Some(file) = &a.file {
        return set(r, paths, cfg, Path::new(file));
    }
    if let Some(dir) = &a.random {
        let dir = if dir.is_empty() {
            paths.wallpapers_dir.clone()
        } else {
            PathBuf::from(dir)
        };
        let walls = get_wallpapers(r, h, &dir, a.no_filter, a.threshold)?;
        let cur = current_wallpaper(paths);
        let pick = pick_random(walls, cur.as_deref().map(Path::new), &mut rand::rng())?;
        return set(r, paths, cfg, &pick);
    }
    println!(
        "{}",
        current_wallpaper(paths).unwrap_or_else(|| "No wallpaper set".into())
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::FakeHypr;
    use crate::runner::FakeRunner;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use serde_json::json;
    use std::fs;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(7)
    }

    fn png(path: &Path, w: u32, h: u32) {
        image::RgbImage::from_pixel(w, h, image::Rgb([10, 200, 30]))
            .save(path)
            .unwrap();
    }

    fn test_paths(root: &Path) -> Paths {
        Paths::from_env(
            &|k| match k {
                "XDG_STATE_HOME" => Some(root.join("state").display().to_string()),
                "XDG_CACHE_HOME" => Some(root.join("cache").display().to_string()),
                _ => None,
            },
            root,
        )
    }

    fn args(random: Option<&str>, file: Option<&str>, no_filter: bool) -> WallpaperArgs {
        WallpaperArgs {
            random: random.map(String::from),
            file: file.map(String::from),
            no_filter,
            threshold: 0.8,
        }
    }

    #[test]
    fn is_valid_extensions() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.PNG");
        let t = d.path().join("a.txt");
        fs::write(&a, b"x").unwrap();
        fs::write(&t, b"x").unwrap();
        assert!(is_valid(&a));
        assert!(!is_valid(&t));
        assert!(!is_valid(d.path()));
        assert!(!is_valid(&d.path().join("missing.png")));
    }

    #[test]
    fn filter_threshold() {
        assert!(passes_filter((1536, 864), (1920, 1080), 0.8));
        assert!(!passes_filter((1535, 864), (1920, 1080), 0.8));
        assert!(!passes_filter((1536, 863), (1920, 1080), 0.8));
    }

    #[test]
    fn pick_random_excludes_current() {
        let c = vec![PathBuf::from("/a.png"), PathBuf::from("/b.png")];
        for _ in 0..20 {
            let got = pick_random(c.clone(), Some(Path::new("/a.png")), &mut rng()).unwrap();
            assert_eq!(got, PathBuf::from("/b.png"));
        }
    }

    #[test]
    fn pick_random_only_current_still_picks_it() {
        let c = vec![PathBuf::from("/a.png")];
        let got = pick_random(c, Some(Path::new("/a.png")), &mut rng()).unwrap();
        assert_eq!(got, PathBuf::from("/a.png"));
    }

    #[test]
    fn pick_random_empty_errors() {
        let err = pick_random(vec![], None, &mut rng()).unwrap_err();
        assert_eq!(err.to_string(), "no valid wallpapers found");
    }

    #[test]
    fn set_writes_state_files() {
        let d = tempfile::tempdir().unwrap();
        let paths = test_paths(d.path());
        let src = d.path().join("w.png");
        png(&src, 300, 200);
        let r = FakeRunner::default();
        set(&r, &paths, &Config::default(), &src).unwrap();
        let wp = paths.state_dir.join("wallpaper");
        let abs = src.canonicalize().unwrap();
        assert_eq!(
            fs::read_to_string(wp.join("path.txt")).unwrap(),
            abs.display().to_string()
        );
        assert_eq!(fs::read_link(wp.join("current")).unwrap(), abs);
        let thumb = wp.join("thumbnail.jpg");
        assert!(fs::symlink_metadata(&thumb).unwrap().is_symlink());
        let (w, h) = image::image_dimensions(&thumb).unwrap();
        assert!(w <= 128 && h <= 128 && w == 128, "{w}x{h}");
        assert!(r.envs().is_empty(), "no hook configured");
        // Setting again replaces the links without error.
        set(&r, &paths, &Config::default(), &src).unwrap();
    }

    #[test]
    fn set_rejects_invalid() {
        let d = tempfile::tempdir().unwrap();
        let paths = test_paths(d.path());
        let src = d.path().join("notes.txt");
        fs::write(&src, b"x").unwrap();
        let err = set(&FakeRunner::default(), &paths, &Config::default(), &src).unwrap_err();
        assert!(
            err.to_string().contains("is not a valid image or video"),
            "{err}"
        );
        assert!(!paths.state_dir.join("wallpaper").exists());
    }

    #[test]
    fn set_runs_post_hook_with_env() {
        let d = tempfile::tempdir().unwrap();
        let paths = test_paths(d.path());
        let src = d.path().join("w.png");
        png(&src, 40, 40);
        let cfg = Config {
            wallpaper_post_hook: Some("echo hi".into()),
            ..Config::default()
        };
        let r = FakeRunner::default();
        set(&r, &paths, &cfg, &src).unwrap();
        assert_eq!(r.calls(), vec![vec!["sh", "-c", "echo hi"]]);
        let env = &r.envs()[0];
        let abs = src.canonicalize().unwrap().display().to_string();
        assert_eq!(env[0], ("WALLPAPER_PATH".to_string(), abs));
        assert_eq!(env[1].0, "THUMBNAIL_PATH");
        assert!(Path::new(&env[1].1).is_file());
    }

    #[test]
    fn video_size_swaps_on_rotation() {
        let r = FakeRunner::default();
        r.push_output(b"1920\n1080\n90\n".to_vec());
        assert_eq!(get_size(&r, Path::new("/v.mp4")).unwrap(), (1080, 1920));
        r.push_output(b"1920\n1080\n".to_vec());
        assert_eq!(get_size(&r, Path::new("/v.mp4")).unwrap(), (1920, 1080));
        r.push_output(b"1920\n1080\n-90\n".to_vec());
        assert_eq!(get_size(&r, Path::new("/v.mp4")).unwrap(), (1080, 1920));
    }

    #[test]
    fn random_empty_dir_leaves_state() {
        let d = tempfile::tempdir().unwrap();
        let paths = test_paths(d.path());
        let wp = paths.state_dir.join("wallpaper");
        fs::create_dir_all(&wp).unwrap();
        fs::write(wp.join("path.txt"), "/old.png").unwrap();
        let empty = d.path().join("empty");
        fs::create_dir(&empty).unwrap();
        let err = run(
            &FakeRunner::default(),
            None,
            &paths,
            &Config::default(),
            &args(Some(empty.to_str().unwrap()), None, true),
        )
        .unwrap_err();
        assert_eq!(err.to_string(), "no valid wallpapers found");
        assert_eq!(fs::read_to_string(wp.join("path.txt")).unwrap(), "/old.png");
        assert!(!wp.join("current").exists());
    }

    #[test]
    fn random_filters_by_min_monitor_and_recurses() {
        let d = tempfile::tempdir().unwrap();
        let paths = test_paths(d.path());
        let dir = d.path().join("walls");
        fs::create_dir_all(dir.join("sub")).unwrap();
        png(&dir.join("small.png"), 100, 100);
        png(&dir.join("sub/big.png"), 1600, 900);
        let h = FakeHypr::default();
        h.set_json(
            "monitors",
            json!([{"width": 1920, "height": 1080}, {"width": 2560, "height": 1080}]),
        );
        run(
            &FakeRunner::default(),
            Some(&h),
            &paths,
            &Config::default(),
            &args(Some(dir.to_str().unwrap()), None, false),
        )
        .unwrap();
        let got = fs::read_to_string(paths.state_dir.join("wallpaper/path.txt")).unwrap();
        assert!(got.ends_with("sub/big.png"), "{got}");
    }

    #[test]
    fn random_without_filter_needs_no_hypr() {
        let d = tempfile::tempdir().unwrap();
        let paths = test_paths(d.path());
        let dir = d.path().join("walls");
        fs::create_dir(&dir).unwrap();
        png(&dir.join("small.png"), 10, 10);
        run(
            &FakeRunner::default(),
            None,
            &paths,
            &Config::default(),
            &args(Some(dir.to_str().unwrap()), None, true),
        )
        .unwrap();
        assert!(paths.state_dir.join("wallpaper/path.txt").exists());
    }

    #[test]
    fn file_flag_sets_and_beats_random() {
        let d = tempfile::tempdir().unwrap();
        let paths = test_paths(d.path());
        let src = d.path().join("w.png");
        png(&src, 50, 50);
        run(
            &FakeRunner::default(),
            None,
            &paths,
            &Config::default(),
            &args(Some("/nonexistent"), Some(src.to_str().unwrap()), false),
        )
        .unwrap();
        assert!(paths.state_dir.join("wallpaper/path.txt").exists());
    }
}
