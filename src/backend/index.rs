use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

use super::config::Config;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Chunk {
    pub file_id: String,
    #[serde(default)]
    pub message_id: i64,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    /// Always starts with "/" and never ends with "/" (except the root, stored as "/").
    pub path: String,
    pub is_dir: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mtime: i64,
    #[serde(default)]
    pub chunks: Vec<Chunk>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Index {
    #[serde(default)]
    pub entries: BTreeMap<String, Entry>,
}

impl Index {
    pub fn path() -> PathBuf {
        Config::data_dir().join("index.json")
    }

    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path()) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn ensure_root(&mut self) {
        self.entries.entry("/".to_string()).or_insert(Entry {
            path: "/".to_string(),
            is_dir: true,
            size: 0,
            mtime: now_secs(),
            chunks: vec![],
        });
    }

    pub fn file_count(&self) -> usize {
        self.entries.values().filter(|e| !e.is_dir).count()
    }

    pub fn dir_count(&self) -> usize {
        self.entries.values().filter(|e| e.is_dir && e.path != "/").count()
    }

    pub fn total_size(&self) -> u64 {
        self.entries.values().filter(|e| !e.is_dir).map(|e| e.size).sum()
    }

    pub fn children(&self, parent: &str) -> Vec<&Entry> {
        let parent = if parent == "/" { "/" } else { parent.trim_end_matches('/') };
        let mut out: Vec<&Entry> = self
            .entries
            .values()
            .filter(|e| e.path != "/" && e.path != parent && parent_of(&e.path) == parent)
            .collect();
        out.sort_by(|a, b| match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.path.to_lowercase().cmp(&b.path.to_lowercase()),
        });
        out
    }

    pub fn exists(&self, path: &str) -> bool {
        self.entries.contains_key(path)
    }

    #[allow(dead_code)]
    pub fn touch_mtime(&mut self, path: &str) {
        let now = now_secs();
        if let Some(e) = self.entries.get_mut(path) {
            e.mtime = now;
        }
    }

    #[allow(dead_code)]
    pub fn remove_tree(&mut self, path: &str) {
        let prefix = if path == "/" {
            "/".to_string()
        } else {
            format!("{path}/")
        };
        self.entries
            .retain(|k, _| k != path && !k.starts_with(&prefix));
    }
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn parent_of(path: &str) -> &str {
    if path == "/" || path.is_empty() {
        return "/";
    }
    match path.rfind('/') {
        Some(0) => "/",
        Some(i) => &path[..i],
        None => "/",
    }
}

pub fn join(parent: &str, name: &str) -> String {
    if parent == "/" {
        format!("/{name}")
    } else {
        format!("{parent}/{name}")
    }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

pub fn human_count(n: usize) -> String {
    if n >= 1_000_000 {
        format!("{:.1} M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1} K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
