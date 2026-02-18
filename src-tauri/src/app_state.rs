use crate::api::GlmUsageData;
use crate::config::{AppConfig, ConfigManager};
use crate::log::GuiLogBuffer;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarmupStatus {
    Idle,
    Running,
    Done,
    Failed,
}

#[derive(Debug)]
pub enum MonitorCommand {
    RefreshNow,
}

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub usage: Mutex<Option<GlmUsageData>>,
    pub logs: Mutex<GuiLogBuffer>,
    pub config_manager: ConfigManager,
    pub monitor_tx: Mutex<Sender<MonitorCommand>>,
    pub warmup_status: Mutex<WarmupStatus>,
    pub last_warmup_at: Mutex<Option<Instant>>,
    pub last_warmup_cycle_reset_at_ms: Mutex<Option<i64>>,
}
