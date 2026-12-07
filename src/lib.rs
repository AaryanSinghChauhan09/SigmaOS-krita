#![forbid(unsafe_code)]
#![allow(non_snake_case)]

//! SigmaOS Krita integration component
//!
//! Locates the Krita graphics editor (native package or Flatpak), reports
//! its version, launches it with documents, and manages the per-user
//! brush/preset/resource directories Krita reads at runtime.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Errors returned by Krita integration operations.
#[derive(Debug)]
pub enum KritaError {
    /// Krita could not be found on this system.
    NotInstalled,
    /// A filesystem or process operation failed.
    Io(std::io::Error),
}

impl std::fmt::Display for KritaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInstalled => write!(
                f,
                "krita not installed (looked for 'krita' on PATH and org.kde.krita flatpak)"
            ),
            Self::Io(e) => write!(f, "io error: {e}"),
        }
    }
}

impl std::error::Error for KritaError {}

impl From<std::io::Error> for KritaError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Result alias for Krita integration operations.
pub type KritaResult<T> = Result<T, KritaError>;

/// XDG base directory resolution: `$XDG_*` override, else `~/.local/share`
/// (data) or `~/.config` (config), else `/tmp` as last resort.
fn xdg_dir(env_var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(env_var)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback)))
        .unwrap_or_else(|| PathBuf::from("/tmp").join(fallback))
}

/// How Krita is installed on this system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KritaBackend {
    /// `krita` resolved on `PATH` (distro package or AppImage on PATH).
    Native(PathBuf),
    /// `org.kde.krita` installed as a Flatpak, launched via `flatpak run`.
    Flatpak,
}

/// Krita configuration
#[derive(Debug, Clone)]
pub struct KritaConfig {
    pub resource_path: PathBuf,
    pub brush_path: PathBuf,
    pub preset_path: PathBuf,
}

impl Default for KritaConfig {
    fn default() -> Self {
        let data_home = xdg_dir("XDG_DATA_HOME", ".local/share");
        Self {
            resource_path: PathBuf::from("/usr/share/krita"),
            brush_path: data_home.join("krita/brushes"),
            preset_path: data_home.join("krita/presets"),
        }
    }
}

impl KritaConfig {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_resource_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.resource_path = path.into();
        self
    }
}

/// A located Krita installation.
#[derive(Debug, Clone)]
pub struct Krita {
    backend: KritaBackend,
}

impl Krita {
    /// Detect the Krita installation: native binary on PATH first, then the
    /// `org.kde.krita` Flatpak. Returns `KritaError::NotInstalled` when
    /// neither is present.
    pub fn detect() -> KritaResult<Self> {
        if let Ok(path) = Self::find_on_path("krita") {
            return Ok(Self {
                backend: KritaBackend::Native(path),
            });
        }
        if Self::flatpak_installed("org.kde.krita") {
            return Ok(Self {
                backend: KritaBackend::Flatpak,
            });
        }
        Err(KritaError::NotInstalled)
    }

    /// Whether any Krita installation is present (native or Flatpak).
    pub fn is_installed() -> bool {
        Self::detect().is_ok()
    }

    /// The resolved backend for this installation.
    pub fn backend(&self) -> &KritaBackend {
        &self.backend
    }

    /// Query `krita --version` (or the Flatpak equivalent) and return the
    /// first non-empty output line, e.g. `Krita 5.2.9`.
    pub fn version(&self) -> KritaResult<String> {
        let output = self.command().arg("--version").output()?;
        let text = String::from_utf8_lossy(&output.stdout);
        text.lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_owned)
            .ok_or(KritaError::NotInstalled)
    }

    /// Launch Krita, optionally opening the given files. Returns the child
    /// process handle so callers can wait or detach.
    pub fn launch(&self, files: &[impl AsRef<Path>]) -> KritaResult<std::process::Child> {
        let mut cmd = self.command();
        for file in files {
            cmd.arg(file.as_ref());
        }
        Ok(cmd.spawn()?)
    }

    fn command(&self) -> Command {
        match &self.backend {
            KritaBackend::Native(path) => Command::new(path),
            KritaBackend::Flatpak => {
                let mut cmd = Command::new("flatpak");
                cmd.args(["run", "org.kde.krita"]);
                cmd
            }
        }
    }

    fn find_on_path(name: &str) -> std::io::Result<PathBuf> {
        let path_var = std::env::var_os("PATH").unwrap_or_default();
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{name} not found on PATH"),
        ))
    }

    fn flatpak_installed(app_id: &str) -> bool {
        Command::new("flatpak")
            .args(["info", "--user", app_id])
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
            || Command::new("flatpak")
                .args(["info", app_id])
                .output()
                .map(|out| out.status.success())
                .unwrap_or(false)
    }
}

impl KritaConfig {
    /// Create the per-user brush and preset directories Krita scans.
    /// Returns the paths that were created (or already existed).
    pub fn ensure_dirs(&self) -> KritaResult<Vec<PathBuf>> {
        let mut created = Vec::new();
        for dir in [&self.brush_path, &self.preset_path] {
            if !dir.exists() {
                std::fs::create_dir_all(dir)?;
            }
            created.push(dir.clone());
        }
        Ok(created)
    }

    /// List brush files (`.abr`, `.kit`, `.svg`) in the configured brush
    /// directory. Missing directory yields an empty list.
    pub fn list_brushes(&self) -> KritaResult<Vec<PathBuf>> {
        list_resources(&self.brush_path)
    }

    /// List preset files (`.kpp`, `.abr`) in the configured preset directory.
    pub fn list_presets(&self) -> KritaResult<Vec<PathBuf>> {
        list_resources(&self.preset_path)
    }
}

fn list_resources(dir: &Path) -> KritaResult<Vec<PathBuf>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e, "abr" | "kit" | "svg" | "kpp" | "bundle"))
        {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_krita_config_default() {
        let config = KritaConfig::new();
        assert_eq!(config.resource_path, PathBuf::from("/usr/share/krita"));
        assert!(config.brush_path.ends_with("krita/brushes"));
        assert!(config.preset_path.ends_with("krita/presets"));
    }

    #[test]
    fn test_ensure_dirs_creates_brush_and_preset() {
        let tmp = std::env::temp_dir().join(format!("krita-test-{}", std::process::id()));
        let config = KritaConfig {
            resource_path: tmp.join("res"),
            brush_path: tmp.join("brushes"),
            preset_path: tmp.join("presets"),
        };
        let dirs = config.ensure_dirs().unwrap();
        assert_eq!(dirs.len(), 2);
        assert!(config.brush_path.is_dir());
        assert!(config.preset_path.is_dir());
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn test_list_brushes_filters_extensions() {
        let tmp = std::env::temp_dir().join(format!("krita-brush-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("soft.abr"), b"x").unwrap();
        std::fs::write(tmp.join("sketch.svg"), b"x").unwrap();
        std::fs::write(tmp.join("notes.txt"), b"x").unwrap();
        let brushes = list_resources(&tmp).unwrap();
        assert_eq!(brushes.len(), 2);
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn test_list_resources_missing_dir_is_empty() {
        let missing = std::env::temp_dir().join("krita-no-such-dir-xyz");
        assert!(list_resources(&missing).unwrap().is_empty());
    }

    #[test]
    fn test_with_resource_path_builder() {
        let config = KritaConfig::new().with_resource_path("/opt/krita");
        assert_eq!(config.resource_path, PathBuf::from("/opt/krita"));
    }
}
