use crate::api::{get_glm_config_from_claude_settings, ApiConfig};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollConfig {
    pub interval_secs: u64,
}

impl Default for PollConfig {
    fn default() -> Self {
        Self { interval_secs: 60 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarmupConfig {
    pub enabled: bool,
    pub cooldown_secs: u64,
}

impl Default for WarmupConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            cooldown_secs: 300,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    pub floating_ball_enabled: bool,
    #[serde(default)]
    pub floating_ball_x: Option<i32>,
    #[serde(default)]
    pub floating_ball_y: Option<i32>,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            floating_ball_enabled: true,
            floating_ball_x: None,
            floating_ball_y: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub poll: PollConfig,
    pub warmup: WarmupConfig,
    pub ui: UiConfig,
    pub api: ApiConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut api = ApiConfig::default();
        if let Some(auto_cfg) = get_glm_config_from_claude_settings() {
            api = auto_cfg;
        }

        Self {
            poll: PollConfig::default(),
            warmup: WarmupConfig::default(),
            ui: UiConfig::default(),
            api,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConfigManager {
    path: PathBuf,
}

impl ConfigManager {
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }

    pub fn load_or_create(&self) -> Result<AppConfig, String> {
        if !self.path.exists() {
            let config = AppConfig::default();
            self.save(&config)?;
            return Ok(config);
        }

        let raw = fs::read_to_string(&self.path)
            .map_err(|e| format!("读取配置失败({}): {e}", self.path.display()))?;

        toml::from_str::<AppConfig>(&raw)
            .map_err(|e| format!("解析配置失败({}): {e}", self.path.display()))
    }

    pub fn save(&self, config: &AppConfig) -> Result<(), String> {
        // 该配置文件用于持久化应用状态；API Key 需要随配置一起保存。
        let raw = toml::to_string_pretty(config).map_err(|e| format!("序列化配置失败: {e}"))?;
        fs::write(&self.path, raw)
            .map_err(|e| format!("写入配置失败({}): {e}", self.path.display()))
    }
}
