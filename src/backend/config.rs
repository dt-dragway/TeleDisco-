use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Config {
    pub bot_token: String,
    pub chat_id: String,
    pub chat_title: String,
    pub mount_dir: String,
    pub autostart: bool,
    pub display_limit_gb: u64,
    pub chunk_mb: u64,
    #[serde(default)]
    pub bot_name: String,
    #[serde(default)]
    pub last_check: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bot_token: String::new(),
            chat_id: String::new(),
            chat_title: String::new(),
            mount_dir: default_mount_dir(),
            autostart: false,
            display_limit_gb: 1024,
            chunk_mb: 16,
            bot_name: String::new(),
            last_check: String::new(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("telenube")
            .join("config.json")
    }

    pub fn data_dir() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("telenube")
    }

    pub fn cache_dir() -> PathBuf {
        dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("telenube")
    }

    pub fn mount_dir_path(&self) -> PathBuf {
        expand_home(&self.mount_dir)
    }

    pub fn load() -> Self {
        match std::fs::read_to_string(Self::path()) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(mut cfg) => {
                    if cfg.mount_dir.is_empty() {
                        cfg.mount_dir = default_mount_dir();
                    }
                    if cfg.chunk_mb == 0 {
                        cfg.chunk_mb = 16;
                    }
                    cfg
                }
                Err(_) => Config::default(),
            },
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("No pude crear la carpeta de configuración: {e}"))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("No pude guardar la configuración: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn is_connected(&self) -> bool {
        !self.bot_token.is_empty() && !self.chat_id.is_empty()
    }

    pub fn completion(&self) -> usize {
        let mut done = 0;
        if !self.bot_token.is_empty() {
            done += 1;
        }
        if !self.chat_id.is_empty() {
            done += 1;
        }
        if self.is_connected() {
            done += 1;
        }
        done
    }
}

pub fn default_mount_dir() -> String {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join("TelegramDisk").to_string_lossy().to_string()
}

pub fn expand_home(path: &str) -> PathBuf {
    if path == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    }
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    // Si no empieza con / ni con ~/, asumir que es relativo al home
    if !path.starts_with('/') && !path.starts_with("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(path);
        }
    }
    PathBuf::from(path)
}

pub fn shorten_home(path: &Path) -> String {
    if let Some(home) = dirs::home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            let rest = rest.to_string_lossy();
            if rest.is_empty() {
                return "~".to_string();
            }
            return format!("~/{rest}");
        }
    }
    path.to_string_lossy().to_string()
}
