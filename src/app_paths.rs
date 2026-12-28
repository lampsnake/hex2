use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use color_eyre::eyre::{Result, eyre};
use tracing_subscriber::fmt::writer::MakeWriterExt;

/// Whether this is a local build (`HEX_LOCAL_BUILD=1`): made from a checkout
/// for its owner's own machine, so it never checks for or offers updates.
pub fn is_local_build() -> bool {
    cfg!(windows) || option_env!("HEX_LOCAL_BUILD") == Some("1")
}

/// Whether this is a macOS `Hex Test.app` build (`HEX_TEST_BUILD=1`), which
/// keeps its data, settings, and user config apart from the installed Hex.
pub fn is_macos_test_build() -> bool {
    cfg!(target_os = "macos") && option_env!("HEX_TEST_BUILD") == Some("1")
}

/// The name menus show, so a test build running beside Hex reads as itself.
#[cfg(target_os = "macos")]
pub fn app_name() -> &'static str {
    if is_macos_test_build() {
        "Hex Test"
    } else {
        "Hex"
    }
}

#[cfg(windows)]
use scrawl_capture::user_dirs::PROFILE;

#[cfg(windows)]
pub fn support_dir() -> Result<PathBuf> {
    checked_profile(Path::new(PROFILE))
}

#[cfg(windows)]
fn checked_profile(path: &Path) -> Result<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let meta = fs::symlink_metadata(path)
        .map_err(|error| eyre!("cannot access Hex 2 profile {}: {error}", path.display()))?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(eyre!("invalid Hex 2 profile directory: {}", path.display()));
    }
    Ok(path.to_owned())
}

#[cfg(not(windows))]
pub fn support_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("HEX_APPLICATION_SUPPORT_DIR") {
        return Ok(path.into());
    }
    let data =
        dirs::data_dir().ok_or_else(|| eyre!("application data directory is unavailable"))?;
    let folder = if is_macos_test_build() {
        "hex-test"
    } else {
        "hex"
    };
    Ok(data.join(folder))
}

pub fn logs_dir() -> Result<PathBuf> {
    static LOGS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    machine_local(&LOGS, "logs")
}

/// Where the speech models live (`transcription::models::models_dir`).
pub fn models_dir() -> Result<PathBuf> {
    static MODELS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    machine_local(&MODELS, "models")
}

/// Keep all data in this profile, without importing a roaming installation.
pub fn annotations_dir() -> Result<PathBuf> {
    Ok(support_dir()?.join("annotations"))
}

fn machine_local(cell: &std::sync::OnceLock<PathBuf>, name: &str) -> Result<PathBuf> {
    if let Some(path) = cell.get() {
        return Ok(path.clone());
    }
    let path = support_dir()?.join(name);
    Ok(cell.get_or_init(|| path).clone())
}

/// Creates `directory` readable only by this user, and tightens it if an
/// older Hex left it open. Tightening is best-effort: a folder Hex can't
/// chmod (another owner, a mount that refuses it) is logged, never fatal.
/// Windows folders inherit the private Hex 2 profile's permissions.
pub fn create_private_dir(directory: &Path) -> std::io::Result<()> {
    fs::create_dir_all(directory)?;
    #[cfg(unix)]
    tighten(directory, 0o700);
    Ok(())
}

/// Opens `path` to append, readable only by this user, tightening a file an
/// older Hex created open (best-effort, as `create_private_dir`).
pub fn open_private_append(path: &Path) -> std::io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(path)?;
    #[cfg(unix)]
    tighten(path, 0o600);
    Ok(file)
}

#[cfg(unix)]
fn tighten(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Err(error) = fs::set_permissions(path, fs::Permissions::from_mode(mode)) {
        tracing::warn!(path = %path.display(), %error, "could not make this private");
    }
}

/// Creates the logs directory, appends process diagnostics to `process.log`
/// alongside stderr, installs the global tracing subscriber, keeps the logs
/// bounded (`desktop::log_trim`), and routes Ctrl-C to `shutdown`. Returns the
/// logs directory.
pub fn init_process_logging(shutdown: &'static AtomicBool) -> Result<PathBuf> {
    let log_dir = logs_dir()?;
    create_private_dir(&log_dir)?;
    let process_log = open_private_append(&log_dir.join("process.log"))?;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("hex=info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr.and(Mutex::new(process_log)))
        .init();
    log_panics();
    crate::desktop::log_trim::start(&log_dir);
    ctrlc::set_handler(|| shutdown.store(true, Ordering::Relaxed))?;
    Ok(log_dir)
}

/// Records every panic in `process.log` before the installed report runs.
/// Desktop apps have no console, so the default stderr report is otherwise
/// lost and a crashed worker thread leaves no trace.
fn log_panics() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(
            thread = std::thread::current().name().unwrap_or("unnamed"),
            backtrace = %std::backtrace::Backtrace::force_capture(),
            "panic: {info}"
        );
        report(info);
    }));
}

pub fn opencode_workspace() -> Result<PathBuf> {
    Ok(support_dir()?.join("opencode"))
}

pub fn local_api_discovery_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("local-api.json"))
}

pub fn personal_commands_status_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("personal-commands.json"))
}

/// The config hash the person allowed to use `fetch` and run programs. It
/// lives here, not in the config folder, so a config cannot allow itself.
pub fn transform_trust_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("transform-trust.json"))
}

/// Bounded local confusion-pair counts for Labs › Learn from corrections,
/// stored owner-only beside settings rather than inside `settings.json`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn correction_pairs_file() -> Result<PathBuf> {
    Ok(support_dir()?.join("correction-pairs.json"))
}

pub fn personal_commands_workspace() -> Result<PathBuf> {
    user_config_dir()
}

/// The per-user config folder holding `hex.config.ts` on every OS: `~/.config/hex`, or `~/.config/hex-test` for `Hex Test.app`.
fn user_config_dir() -> Result<PathBuf> {
    let home = home_dir().ok_or_else(|| eyre!("home directory is unavailable"))?;
    Ok(user_config_dir_in(&home, is_macos_test_build()))
}

/// Keep personal commands and capture routing under the same home.
pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(PROFILE.into());
    #[cfg(not(windows))]
    dirs::home_dir()
}

pub fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(PROFILE.into());
    #[cfg(not(windows))]
    dirs::data_dir()
}

/// The Pictures folder: `dirs::picture_dir`, else `Pictures` in the home
/// folder, and in a redirected Windows profile `Pictures` in that profile.
pub fn pictures_dir() -> PathBuf {
    #[cfg(windows)]
    return PathBuf::from(PROFILE).join("Pictures");
    #[cfg(not(windows))]
    dirs::picture_dir()
        .or_else(|| home_dir().map(|home| home.join("Pictures")))
        .unwrap_or_else(|| PathBuf::from("Pictures"))
}

/// Where Labs › Screenshots saves by default: `<Pictures>/Hex`
/// (`~/Pictures/Hex` on macOS).
pub fn screenshots_dir() -> PathBuf {
    pictures_dir().join("Hex")
}

/// Documents under the application profile on Windows.
pub fn document_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return scrawl_capture::user_dirs::document_dir();
    #[cfg(not(windows))]
    dirs::document_dir()
}

/// The Downloads folder (Labs › Transcribe dropped audio saves there when a
/// dropped file's own folder can't take its transcript): `dirs::download_dir`,
/// else `Downloads` in the home folder, and in a redirected Windows profile
/// `Downloads` in that profile.
pub fn downloads_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return scrawl_capture::user_dirs::download_dir();
    #[cfg(not(windows))]
    dirs::download_dir().or_else(|| home_dir().map(|home| home.join("Downloads")))
}

/// The Audio folder (the file dialog for Labs › Transcribe dropped audio
/// starts there): `dirs::audio_dir`, or `Music` in a redirected Windows
/// profile.
pub fn audio_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(PathBuf::from(PROFILE).join("Music"));
    #[cfg(not(windows))]
    dirs::audio_dir()
}

fn user_config_dir_in(home: &std::path::Path, test_build: bool) -> PathBuf {
    home.join(".config")
        .join(if test_build { "hex-test" } else { "hex" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn hex2_missing_profile_is_an_error() {
        let absent = std::env::temp_dir().join(format!("hex2-absent-{}", std::process::id()));
        assert!(checked_profile(&absent).is_err());
        assert!(checked_profile(&std::env::current_exe().unwrap()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn hex2_profile_is_local_and_isolated() {
        let root = Path::new(r"D:\Hex2\profile");
        assert_eq!(support_dir().unwrap(), root);
        assert_eq!(models_dir().unwrap(), root.join("models"));
        assert_eq!(logs_dir().unwrap(), root.join("logs"));
        assert_eq!(
            local_api_discovery_file().unwrap(),
            root.join("local-api.json")
        );
        assert_eq!(
            crate::app_settings::path().unwrap(),
            root.join("settings.json")
        );
        assert_eq!(annotations_dir().unwrap(), root.join("annotations"));
        assert!(personal_commands_workspace().unwrap().starts_with(root));
        assert!(is_local_build());
    }

    #[cfg(unix)]
    #[test]
    fn the_logs_folder_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("hex-private-dir-{}", std::process::id()));
        let logs = root.join("logs");
        fs::create_dir_all(&logs).unwrap();
        fs::set_permissions(&logs, fs::Permissions::from_mode(0o755)).unwrap();

        create_private_dir(&logs).unwrap();
        create_private_dir(&root.join("fresh")).unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&logs), 0o700);
        assert_eq!(mode(&root.join("fresh")), 0o700);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn each_build_has_its_own_config_folder() {
        let home = std::path::Path::new("/Users/alex");
        assert_eq!(
            user_config_dir_in(home, false),
            home.join(".config").join("hex")
        );
        assert_eq!(
            user_config_dir_in(home, true),
            home.join(".config").join("hex-test")
        );
    }

    #[test]
    fn default_screenshots_folder_lives_under_pictures_hex() {
        let dir = screenshots_dir();
        assert_eq!(dir, pictures_dir().join("Hex"));
        assert_eq!(dir.file_name().and_then(|n| n.to_str()), Some("Hex"));
        assert_ne!(
            dir.file_name().and_then(|n| n.to_str()),
            Some("Desktop"),
            "{}",
            dir.display()
        );
    }
}
