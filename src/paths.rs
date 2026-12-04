use directories::ProjectDirs;
use std::path::{Path, PathBuf};

pub struct Paths {
    dirs: ProjectDirs,
}

impl Paths {
    pub fn new() -> Option<Self> {
        ProjectDirs::from("", "", "prancer").map(|dirs| Self { dirs })
    }

    pub fn config_dir(&self) -> &Path {
        self.dirs.config_dir()
    }

    pub fn data_dir(&self) -> &Path {
        self.dirs.data_dir()
    }

    pub fn cache_dir(&self) -> &Path {
        self.dirs.cache_dir()
    }

    pub fn state_dir(&self) -> Option<&Path> {
        self.dirs.state_dir()
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir().join("config.toml")
    }

    pub fn sessions_dir(&self) -> PathBuf {
        self.config_dir().join("sessions")
    }

    pub fn puzzles_dir(&self) -> PathBuf {
        self.data_dir().join("puzzles")
    }

    pub fn throttle_file(&self) -> PathBuf {
        self.data_dir().join("aoc").join("last-request")
    }
}
