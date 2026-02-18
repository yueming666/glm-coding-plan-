use crate::api::client::ApiClient;
use crate::app_state::{AppState, MonitorCommand, WarmupStatus};
use crate::log::LogLevel;
#[cfg(windows)]
use crate::floating_ball::{self, FloatingBallDisplayData};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

pub fn run_monitor_loop(
    state: Arc<AppState>,
    app_handle: AppHandle,
    command_rx: Receiver<MonitorCommand>,
) {
    // Immediately refresh on startup
    log_to_state(
        &state,
        &app_handle,
        LogLevel::Info,
        "程序启动，正在获取配额...".to_string(),
    );
    if let Err(err) = poll_once(&state, &app_handle) {
        log_to_state(&state, &app_handle, LogLevel::Error, err);
    }
    let mut last_poll = Instant::now();

    loop {
        let interval = {
            let guard = state.config.lock().unwrap();
            guard.poll.interval_secs.max(10)
        };

        let wait_time = Duration::from_secs(interval);
        let command = command_rx.recv_timeout(wait_time);

        match command {
            Ok(MonitorCommand::RefreshNow) => {
                log_to_state(
                    &state,
                    &app_handle,
                    LogLevel::Info,
                    "手动刷新配额...".to_string(),
                );
                if let Err(err) = poll_once(&state, &app_handle) {
                    log_to_state(&state, &app_handle, LogLevel::Error, err);
                }
                last_poll = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {
                // Check if we should really poll (double check elapsed)
                if last_poll.elapsed() >= wait_time {
                    log_to_state(
                        &state,
                        &app_handle,
                        LogLevel::Info,
                        "定时刷新配额...".to_string(),
                );
                    if let Err(err) = poll_once(&state, &app_handle) {
                        log_to_state(&state, &app_handle, LogLevel::Error, err);
                    }
                    last_poll = Instant::now();
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn poll_once(state: &Arc<AppState>, app_handle: &AppHandle) -> Result<(), String> {
    let (
        config,
        warmup_enabled,
        cooldown_secs,
        last_warmup_at,
        current_warmup_status,
        last_warmup_cycle_reset_at_ms,
    ) = {
        let config_guard = state.config.lock().unwrap();
        let warmup_status_guard = state.warmup_status.lock().unwrap();
        let last_warmup_guard = state.last_warmup_at.lock().unwrap();
        let last_warmup_cycle_guard = state.last_warmup_cycle_reset_at_ms.lock().unwrap();
        (
            config_guard.api.clone(),
            config_guard.warmup.enabled,
            config_guard.warmup.cooldown_secs,
            *last_warmup_guard,
            *warmup_status_guard,
            *last_warmup_cycle_guard,
        )
    };

    // Check if API key is empty
    if config.api_key.trim().is_empty() {
        log_to_state(
            state,
            app_handle,
            LogLevel::Warn,
            "API Key 未配置，请先在设置中填入 API Key".to_string(),
        );
        return Err("API Key 为空".to_string());
    }

    let client = ApiClient::new(config)?;
    let usage = client.get_quota_limit()?;

    {
        let mut usage_guard = state.usage.lock().unwrap();
        *usage_guard = Some(usage.clone());

        // Log success
        log_to_state(
            state,
            app_handle,
            LogLevel::Info,
            format!(
                "配额拉取成功：Token {:.1}% / MCP {:.1}%",
                usage.tokens_percentage, usage.time_percentage
            ),
        );
    }

    // Emit update
    let _ = app_handle.emit("usage-update", &usage);

    // Update floating ball display data (Windows only)
    #[cfg(windows)]
    {
        let reset_time = usage.next_reset_time.map(|t| t / 1000); // Convert ms to seconds
        floating_ball::update_display_data(FloatingBallDisplayData {
            tokens_percent: usage.tokens_percentage,
            mcp_current: usage.mcp_current,
            mcp_total: usage.mcp_total,
            reset_time,
        });
    }

    // tokens_percentage/time_percentage 是使用率，当它们接近0%时表示可用量接近100%
    let usage_is_full = usage.tokens_percentage <= 1.0 || usage.time_percentage <= 1.0;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default();
    let same_warmup_cycle = match (last_warmup_cycle_reset_at_ms, usage.next_reset_time) {
        (Some(last_cycle_reset), Some(current_cycle_reset)) => last_cycle_reset == current_cycle_reset,
        // 若下一次重置时间缺失，但尚未到记录的重置时间点，也认为仍处于同一周期
        (Some(last_cycle_reset), None) => now_ms < last_cycle_reset,
        _ => false,
    };

    if warmup_enabled
        && usage_is_full
        && !same_warmup_cycle
        && current_warmup_status != WarmupStatus::Running
    {
        let can_warmup = match last_warmup_at {
            Some(last) => last.elapsed() >= Duration::from_secs(cooldown_secs.max(30)),
            None => true,
        };

        if can_warmup {
            {
                let mut status_guard = state.warmup_status.lock().unwrap();
                *status_guard = WarmupStatus::Running;
                log_to_state(
                    state,
                    app_handle,
                    LogLevel::Info,
                    "检测到额度已满，开始自动预热触发新一轮计费...".to_string(),
                );
            }

            match client.warmup_message() {
                Ok(msg) => {
                    let mut status_guard = state.warmup_status.lock().unwrap();
                    let mut last_warmup_guard = state.last_warmup_at.lock().unwrap();
                    *status_guard = WarmupStatus::Done;
                    *last_warmup_guard = Some(Instant::now());
                    // 记录本次预热对应的计费周期，避免同一周期重复预热
                    let next_reset_after_warmup = client
                        .get_quota_limit()
                        .ok()
                        .and_then(|quota| quota.next_reset_time)
                        .or(usage.next_reset_time);
                    if let Some(reset_at_ms) = next_reset_after_warmup {
                        let mut cycle_guard = state.last_warmup_cycle_reset_at_ms.lock().unwrap();
                        *cycle_guard = Some(reset_at_ms);
                    }
                    log_to_state(state, app_handle, LogLevel::Info, msg);
                }
                Err(err) => {
                    let mut status_guard = state.warmup_status.lock().unwrap();
                    *status_guard = WarmupStatus::Failed;
                    log_to_state(state, app_handle, LogLevel::Error, err);
                }
            }
        }
    }

    Ok(())
}

fn log_to_state(state: &Arc<AppState>, app_handle: &AppHandle, level: LogLevel, message: String) {
    let mut logs_guard = state.logs.lock().unwrap();
    logs_guard.push(level, message.clone());

    // Emit log event
    // We construct a temporary LogEntry just to emit it
    let entry = crate::log::LogEntry::new(level, message);
    let _ = app_handle.emit("log-new", entry);
}
