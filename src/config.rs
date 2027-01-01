use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

const MAX_RECENT_FILES: usize = 8;

/// Visual workspace theme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    Sepia,
}

impl ThemeMode {
    pub const fn next(self) -> Self {
        match self {
            Self::Light => Self::Sepia,
            Self::Sepia => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Sepia => "Sepia",
            Self::Dark => "Dark",
        }
    }
}

/// Persisted recent document entry displayed on the Start Screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: PathBuf,
    pub title: String,
}

/// Minimal user preferences stored in OS config dir (`~/.config/openpdfeditor` / `%APPDATA%`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub recent_files: Vec<RecentFile>,
    pub night_page_mode: bool,
    pub sidebar_open: bool,
}

impl AppConfig {
    fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("org", "openpdfeditor", "OpenPDFEditor")
            .map(|dirs| dirs.config_dir().join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default_with_sidebar();
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default_with_sidebar();
        };
        serde_json::from_str(&raw).unwrap_or_else(|_| Self::default_with_sidebar())
    }

    pub fn default_with_sidebar() -> Self {
        Self {
            theme: ThemeMode::Light,
            recent_files: Vec::new(),
            night_page_mode: false,
            sidebar_open: true,
        }
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn push_recent(&mut self, path: &Path) {
        let title = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Document.pdf")
            .to_string();
        self.recent_files.retain(|r| r.path != path);
        self.recent_files.insert(
            0,
            RecentFile {
                path: path.to_path_buf(),
                title,
            },
        );
        self.recent_files.truncate(MAX_RECENT_FILES);
        self.save();
    }
}
