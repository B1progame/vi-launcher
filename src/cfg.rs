use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::PathBuf};

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Best {
    pub single: f64,
    pub multi: f64,
    pub mem: f64,
    pub disk_w: f64,
    pub disk_r: f64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct HistEntry {
    pub multi: f64,
    pub mem: f64,
    pub disk_w: f64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ExtraRepo {
    pub owner: String,
    pub repo: String,
    pub title: String,
    #[serde(default)]
    pub tagline: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Config {
    #[serde(default)]
    pub extra_repos: Vec<ExtraRepo>,
    #[serde(default)]
    pub skip_intro: bool,
    /// The order of the project cards on the Builds page, as project ids. The user drags them.
    #[serde(default)]
    pub card_order: Vec<String>,
    /// The older, sunset start film. Off means the new cinematic one.
    #[serde(default)]
    pub intro_classic: bool,
    #[serde(default)]
    pub auto_update_builds: bool,
    /// Also rebuild builds made from source, without asking. Only counts with auto_update_builds on.
    #[serde(default)]
    pub auto_rebuild: bool,
    /// The commit last built automatically per project, so a failing one is not retried on every start.
    #[serde(default)]
    pub auto_tried: std::collections::HashMap<String, String>,
    #[serde(default)]
    pub tour_done: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub seen_tracker: Vec<String>,
    /// Built-in projects the user deleted.
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub launch_args: HashMap<String, String>,
    #[serde(default)]
    pub bench_history: Vec<HistEntry>,
    pub game_dir: String,
    pub active_repo: String,
    pub active_tag: HashMap<String, String>,
    pub best: Best,
}

pub fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("GTA6-Launcher")
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn default_game_dir() -> String {
    let candidates = [
        r"D:\Game\GTA6.v1.0.2.1",
        r"D:\Game\GTA6.Xbox.v1.0.2.1-CYBERLEEK",
    ];
    for c in candidates {
        if PathBuf::from(c).is_dir() {
            return c.to_string();
        }
    }
    candidates[0].to_string()
}

impl Config {
    pub fn load() -> Self {
        let mut cfg: Config = fs::read_to_string(config_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if cfg.game_dir.is_empty() {
            cfg.game_dir = default_game_dir();
        }
        cfg
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(data_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(config_path(), s);
        }
    }
}
