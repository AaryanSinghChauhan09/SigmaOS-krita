#![forbid(unsafe_code)]
#![allow(non_snake_case)]

//! SigmaOS Krita integration component
//!
//! Provides Krita graphics editor configuration and brush management for SigmaOS.

use std::path::PathBuf;

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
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
        Self {
            resource_path: PathBuf::from("/usr/share/krita"),
            brush_path: home_dir().join(".local/share/krita/brushes"),
            preset_path: home_dir().join(".local/share/krita/presets"),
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

/// Check if Krita is installed
pub fn is_krita_installed() -> bool {
    std::process::Command::new("krita")
        .arg("--version")
        .output()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_krita_config_default() {
        let config = KritaConfig::new();
        assert_eq!(config.resource_path, PathBuf::from("/usr/share/krita"));
    }
}
