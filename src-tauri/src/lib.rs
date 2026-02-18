pub mod api;
pub mod app_state;
pub mod config;
#[cfg(windows)]
pub mod floating_ball;
pub mod log;
pub mod monitor;

use crate::api::GlmUsageData;
use crate::app_state::{AppState, MonitorCommand};
use crate::config::{AppConfig, ConfigManager};
use std::sync::{Arc, Mutex};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(windows)]
use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_COLOR, ICoreWebView2Controller2};
#[cfg(windows)]
use windows::core::Interface;

const MENU_ID_QUIT: &str = "quit";
const MENU_ID_SHOW: &str = "show";
const MENU_ID_FLOATING_BALL: &str = "toggle_floating_ball";

struct FloatingBallMenuState {
    item: CheckMenuItem<tauri::Wry>,
}

#[tauri::command]
fn get_usage(state: State<Arc<AppState>>) -> Result<Option<GlmUsageData>, String> {
    let usage = state.usage.lock().map_err(|e| e.to_string())?;
    Ok(usage.clone())
}

#[tauri::command]
fn get_config(state: State<Arc<AppState>>) -> Result<AppConfig, String> {
    let config = state.config.lock().map_err(|e| e.to_string())?;
    Ok(config.clone())
}

#[tauri::command]
fn get_logs(state: State<Arc<AppState>>) -> Result<Vec<log::LogEntry>, String> {
    let logs = state.logs.lock().map_err(|e| e.to_string())?;
    Ok(logs.snapshot())
}

#[tauri::command]
fn save_config(state: State<Arc<AppState>>, mut config: AppConfig) -> Result<(), String> {
    if config.api.base_url.trim().is_empty() {
        config.api.base_url = "https://open.bigmodel.cn".to_string();
    }
    if config.api.quota_url.trim().is_empty() {
        if let Some(quota_url) = api::derive_quota_url(&config.api.base_url) {
            config.api.quota_url = quota_url;
        }
    }

    {
        let mut config_guard = state.config.lock().map_err(|e| e.to_string())?;
        *config_guard = config.clone();
    }
    state
        .config_manager
        .save(&config)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn refresh_now(state: State<Arc<AppState>>) -> Result<(), String> {
    let tx = state.monitor_tx.lock().map_err(|e| e.to_string())?;
    tx.send(MonitorCommand::RefreshNow)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn sync_floating_ball_menu_item(app: &AppHandle, show: bool) {
    if let Some(menu_state) = app.try_state::<FloatingBallMenuState>() {
        let _ = menu_state.item.set_checked(show);
    }
}

#[cfg(windows)]
fn set_floating_ball_enabled(
    app: &AppHandle,
    state: &Arc<AppState>,
    show: bool,
    persist: bool,
) -> Result<(), String> {
    // Use native floating ball (360-style Layered Window)
    floating_ball::set_floating_ball_visible(show);

    let mut config = state.config.lock().map_err(|e| e.to_string())?;
    config.ui.floating_ball_enabled = show;
    if persist {
        let latest = config.clone();
        drop(config);
        state
            .config_manager
            .save(&latest)
            .map_err(|e| e.to_string())?;
    }

    sync_floating_ball_menu_item(app, show);
    Ok(())
}

fn disable_context_menu_for_window(app: &AppHandle, label: &str) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(label) {
        #[cfg(windows)]
        {
            let is_floating_ball = label == "floating_ball";
            window
                .with_webview(move |webview| unsafe {
                    let controller = webview.controller();
                    if let Ok(core) = controller.CoreWebView2() {
                        if let Ok(settings) = core.Settings() {
                            let _ = settings.SetAreDefaultContextMenusEnabled(false);
                        }
                    }

                    if is_floating_ball {
                        if let Ok(controller2) = controller.cast::<ICoreWebView2Controller2>() {
                            let _ = controller2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                                R: 0,
                                G: 0,
                                B: 0,
                                A: 0,
                            });
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
fn toggle_floating_ball(
    app: AppHandle,
    state: State<Arc<AppState>>,
    show: bool,
) -> Result<(), String> {
    set_floating_ball_enabled(&app, state.inner(), show, false)
}

#[tauri::command]
fn manual_warmup(app: AppHandle, state: State<Arc<AppState>>) -> Result<String, String> {
    let config = {
        let guard = state.config.lock().map_err(|e| e.to_string())?;
        guard.clone()
    };

    if config.api.api_key.trim().is_empty() {
        log_to_state(
            &state,
            &app,
            log::LogLevel::Warn,
            "手动预热失败: API Key 为空".to_string(),
        );
        return Err("API Key 为空".to_string());
    }

    // Log start
    log_to_state(
        &state,
        &app,
        log::LogLevel::Info,
        "手动预热开始...".to_string(),
    );

    {
        let mut status = state.warmup_status.lock().map_err(|e| e.to_string())?;
        *status = app_state::WarmupStatus::Running;
    }

    let client = reqwest::blocking::Client::new();
    let result = api::warmup::send_warmup_request(&client, &config.api);

    {
        let mut status = state.warmup_status.lock().map_err(|e| e.to_string())?;
        let mut last_warmup = state.last_warmup_at.lock().map_err(|e| e.to_string())?;

        match &result {
            Ok(msg) => {
                *status = app_state::WarmupStatus::Done;
                *last_warmup = Some(std::time::Instant::now());
                let next_reset_after_warmup = api::client::ApiClient::new(config.api.clone())
                    .ok()
                    .and_then(|api_client| api_client.get_quota_limit().ok())
                    .and_then(|quota| quota.next_reset_time);
                if let Some(reset_at_ms) = next_reset_after_warmup {
                    if let Ok(mut cycle_guard) = state.last_warmup_cycle_reset_at_ms.lock() {
                        *cycle_guard = Some(reset_at_ms);
                    }
                }
                log_to_state(&state, &app, log::LogLevel::Info, msg.clone());
            }
            Err(e) => {
                *status = app_state::WarmupStatus::Failed;
                log_to_state(&state, &app, log::LogLevel::Error, e.clone());
            }
        }
    }

    match result {
        Ok(msg) => Ok(msg),
        Err(e) => Err(e),
    }
}

fn log_to_state(
    state: &Arc<AppState>,
    app_handle: &AppHandle,
    level: log::LogLevel,
    message: String,
) {
    if let Ok(mut logs_guard) = state.logs.lock() {
        logs_guard.push(level, message.clone());
    }

    // Emit log event
    let entry = log::LogEntry::new(level, message);
    let _ = app_handle.emit("log-new", entry);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 配置固定放在程序运行目录（优先可执行文件目录）
    let run_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|p| p.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let config_manager = ConfigManager::new(run_dir.join("config.toml"));

    let config = config_manager.load_or_create().unwrap_or_default();

    // Create channel
    let (tx, rx) = std::sync::mpsc::channel();

    let app_state = Arc::new(AppState {
        config: Mutex::new(config),
        usage: Mutex::new(None),
        logs: Mutex::new(log::GuiLogBuffer::default()),
        config_manager,
        monitor_tx: Mutex::new(tx),
        warmup_status: Mutex::new(app_state::WarmupStatus::Idle),
        last_warmup_at: Mutex::new(None),
        last_warmup_cycle_reset_at_ms: Mutex::new(None),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(app_state.clone())
        .setup(move |app| {
            let handle = app.handle().clone();
            let state_clone = app_state.clone();
            let state_for_ui = app_state.clone();

            // 写入启动日志并 emit
            {
                if let Ok(mut logs) = state_for_ui.logs.lock() {
                    logs.push(log::LogLevel::Info, "程序已启动".to_string());
                }
                // Emit 启动日志事件
                let entry = log::LogEntry::new(log::LogLevel::Info, "程序已启动".to_string());
                let _ = app.emit("log-new", entry);
            }
            // Tray Setup
            let floating_ball_enabled = {
                let guard = state_for_ui.config.lock().map_err(|e| e.to_string())?;
                guard.ui.floating_ball_enabled
            };
            let quit_i = MenuItem::with_id(app, MENU_ID_QUIT, "退出", true, None::<&str>)?;
            let show_i = MenuItem::with_id(app, MENU_ID_SHOW, "显示主界面", true, None::<&str>)?;
            let floating_ball_i = CheckMenuItem::with_id(
                app,
                MENU_ID_FLOATING_BALL,
                "显示悬浮球",
                true,
                floating_ball_enabled,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&show_i, &floating_ball_i, &quit_i])?;
            app.manage(FloatingBallMenuState {
                item: floating_ball_i.clone(),
            });

            let _tray = TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    MENU_ID_QUIT => {
                        app.exit(0);
                    }
                    MENU_ID_SHOW => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    MENU_ID_FLOATING_BALL => {
                        let state = app.state::<Arc<AppState>>();
                        let next_show = state
                            .config
                            .lock()
                            .map(|cfg| !cfg.ui.floating_ball_enabled)
                            .unwrap_or(false);
                        if let Err(err) =
                            set_floating_ball_enabled(app, state.inner(), next_show, true)
                        {
                            eprintln!("切换悬浮球失败: {err}");
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            // Startup UI sync: respect persisted config for floating ball.
            // Start native floating ball thread (Windows only)
            #[cfg(windows)]
            {
                // Set up double-click callback for refresh
                let tx_for_dblclick = state_for_ui.monitor_tx.lock().unwrap().clone();
                floating_ball::set_double_click_callback(move || {
                    let _ = tx_for_dblclick.send(app_state::MonitorCommand::RefreshNow);
                });

                // Set initial position from config
                {
                    let config_guard = state_for_ui.config.lock().unwrap();
                    if let (Some(x), Some(y)) = (config_guard.ui.floating_ball_x, config_guard.ui.floating_ball_y) {
                        floating_ball::set_initial_position(x, y);
                    }
                }

                // Set up position change callback to save config
                let state_for_pos = state_for_ui.clone();
                floating_ball::set_position_change_callback(move |x, y| {
                    if let Ok(mut config) = state_for_pos.config.lock() {
                        config.ui.floating_ball_x = Some(x);
                        config.ui.floating_ball_y = Some(y);
                        let config_to_save = config.clone();
                        drop(config);
                        let _ = state_for_pos.config_manager.save(&config_to_save);
                    }
                });

                floating_ball::start_floating_ball_thread();
                // Set initial visibility based on config
                if floating_ball_enabled {
                    floating_ball::set_floating_ball_visible(true);
                }
            }
            sync_floating_ball_menu_item(app.handle(), floating_ball_enabled);

            disable_context_menu_for_window(app.handle(), "main")?;

            std::thread::spawn(move || {
                monitor::run_monitor_loop(state_clone, handle, rx);
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                // Only hide main window, floating ball should also be hidden or handled?
                // Usually we just hide the window that requested close.
                // But if it's the main window, we hide it.
                if window.label() == "main" {
                    window.hide().unwrap();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_usage,
            get_config,
            get_logs,
            save_config,
            refresh_now,
            toggle_floating_ball,
            manual_warmup
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
