//! Hex 2 and its capture engine share one private Windows profile.

use std::path::PathBuf;

#[cfg(windows)]
pub const PROFILE: &str = r"D:\Hex2\profile";

pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(PROFILE.into());
    #[cfg(not(windows))]
    dirs::home_dir()
}

pub fn data_local_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return home_dir();
    #[cfg(not(windows))]
    dirs::data_local_dir()
}

pub fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return home_dir();
    #[cfg(not(windows))]
    dirs::data_dir()
}

/// `dirs::document_dir`, or `Documents` in a redirected Windows profile.
pub fn document_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(PathBuf::from(PROFILE).join("Documents"));
    #[cfg(not(windows))]
    dirs::document_dir()
}

/// `dirs::download_dir`, or `Downloads` in a redirected Windows profile.
pub fn download_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(PathBuf::from(PROFILE).join("Downloads"));
    #[cfg(not(windows))]
    dirs::download_dir()
}
