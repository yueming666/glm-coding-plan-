//! Native Windows floating ball with dynamic fill effect
//! 360-style animated circular progress indicator

use std::result::Result::Ok;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::thread;

use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
    UI::WindowsAndMessaging::*,
};

const BALL_SIZE: i32 = 120;
const BALL_RADIUS: f32 = (BALL_SIZE / 2 - 4) as f32;  // More padding for smoother edge

// Colors (ARGB) - Vibrant orange gradient
const COLOR_FILL_TOP: u32 = 0xFFFFA500;     // Bright orange (top)
const COLOR_FILL_BOTTOM: u32 = 0xFFFF4500;  // Red-orange (bottom) - more contrast

/// Global state
static FLOATING_BALL_HWND: AtomicI64 = AtomicI64::new(0);
static FLOATING_BALL_VISIBLE: AtomicBool = AtomicBool::new(false);

// Position state
static FLOATING_BALL_X: AtomicI64 = AtomicI64::new(-1);  // -1 means use default
static FLOATING_BALL_Y: AtomicI64 = AtomicI64::new(-1);

// Double-click callback
static DOUBLE_CLICK_CALLBACK: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

// Position change callback
static POSITION_CHANGE_CALLBACK: std::sync::OnceLock<Box<dyn Fn(i32, i32) + Send + Sync>> = std::sync::OnceLock::new();

// Data state (atomics for thread-safe updates)
static DATA_TOKENS_PERCENT: AtomicI64 = AtomicI64::new(0);
static DATA_MCP_CURRENT: AtomicI64 = AtomicI64::new(0);
static DATA_MCP_TOTAL: AtomicI64 = AtomicI64::new(0);
static DATA_RESET_TIME: AtomicI64 = AtomicI64::new(0);

/// Set double-click callback for refresh
pub fn set_double_click_callback<F: Fn() + Send + Sync + 'static>(callback: F) {
    let _ = DOUBLE_CLICK_CALLBACK.set(Box::new(callback));
}

/// Set position change callback
pub fn set_position_change_callback<F: Fn(i32, i32) + Send + Sync + 'static>(callback: F) {
    let _ = POSITION_CHANGE_CALLBACK.set(Box::new(callback));
}

/// Set initial position (call before starting thread)
pub fn set_initial_position(x: i32, y: i32) {
    FLOATING_BALL_X.store(x as i64, Ordering::SeqCst);
    FLOATING_BALL_Y.store(y as i64, Ordering::SeqCst);
}

/// Get current position
pub fn get_current_position() -> Option<(i32, i32)> {
    let x = FLOATING_BALL_X.load(Ordering::SeqCst);
    let y = FLOATING_BALL_Y.load(Ordering::SeqCst);
    if x >= 0 && y >= 0 {
        Some((x as i32, y as i32))
    } else {
        None
    }
}

/// Display data for the floating ball
#[derive(Debug, Clone, Copy, Default)]
pub struct FloatingBallDisplayData {
    pub tokens_percent: f64,
    pub mcp_current: f64,
    pub mcp_total: f64,
    pub reset_time: Option<i64>,
}

/// Update display data (thread-safe)
pub fn update_display_data(data: FloatingBallDisplayData) {
    DATA_TOKENS_PERCENT.store((data.tokens_percent * 100.0).round() as i64, Ordering::SeqCst);
    DATA_MCP_CURRENT.store((data.mcp_current * 100.0).round() as i64, Ordering::SeqCst);
    DATA_MCP_TOTAL.store((data.mcp_total * 100.0).round() as i64, Ordering::SeqCst);
    DATA_RESET_TIME.store(data.reset_time.unwrap_or(0), Ordering::SeqCst);
}

/// Get current display data
fn get_current_data() -> (f64, f64, f64, Option<i64>) {
    let tokens = DATA_TOKENS_PERCENT.load(Ordering::SeqCst) as f64 / 100.0;
    let mcp_current = DATA_MCP_CURRENT.load(Ordering::SeqCst) as f64 / 100.0;
    let mcp_total = DATA_MCP_TOTAL.load(Ordering::SeqCst) as f64 / 100.0;
    let reset_time = DATA_RESET_TIME.load(Ordering::SeqCst);
    (tokens, mcp_current, mcp_total, if reset_time > 0 { Some(reset_time) } else { None })
}

/// Format remaining time
fn format_remaining_time(reset_time: Option<i64>) -> String {
    let reset = match reset_time {
        Some(t) if t > 0 => t,
        _ => return "--".to_string(),
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    let remaining_secs = (reset - now).max(0);
    let hours = remaining_secs / 3600;
    let minutes = (remaining_secs % 3600) / 60;

    if hours > 0 {
        format!("{}h{}m", hours, minutes)
    } else if minutes > 0 {
        format!("{}m", minutes)
    } else {
        format!("{}s", remaining_secs % 60)
    }
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    ((a as f32) * (1.0 - t) + (b as f32) * t) as u8
}

fn make_argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Create ARGB bitmap with dynamic fill effect and text
unsafe fn create_ball_bitmap(hdc: HDC, fill_percent: f32) -> Option<HBITMAP> {
    let hdc_mem = CreateCompatibleDC(Some(hdc));

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: BALL_SIZE,
            biHeight: -BALL_SIZE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [RGBQUAD::default(); 1],
    };

    let mut p_bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbitmap = CreateDIBSection(Some(hdc_mem), &bmi, DIB_RGB_COLORS, &mut p_bits, None, 0).ok()?;

    if hbitmap.is_invalid() || p_bits.is_null() {
        let _ = DeleteDC(hdc_mem);
        return None;
    }

    let bits = p_bits as *mut u32;
    let center_x = BALL_SIZE as f32 / 2.0;
    let center_y = BALL_SIZE as f32 / 2.0;
    let radius = BALL_RADIUS;

    // Calculate fill level (from bottom)
    let fill_level = (fill_percent / 100.0).clamp(0.0, 1.0);
    let fill_y = center_y + radius * (1.0 - 2.0 * fill_level);

    // Extract fill colors
    let fill_top_r = ((COLOR_FILL_TOP >> 16) & 0xFF) as u8;
    let fill_top_g = ((COLOR_FILL_TOP >> 8) & 0xFF) as u8;
    let fill_top_b = (COLOR_FILL_TOP & 0xFF) as u8;
    let fill_bottom_r = ((COLOR_FILL_BOTTOM >> 16) & 0xFF) as u8;
    let fill_bottom_g = ((COLOR_FILL_BOTTOM >> 8) & 0xFF) as u8;
    let fill_bottom_b = (COLOR_FILL_BOTTOM & 0xFF) as u8;

    // Draw filled circle with gradient and dark background
    for y in 0..BALL_SIZE {
        for x in 0..BALL_SIZE {
            let dx = x as f32 - center_x;
            let dy = y as f32 - center_y;
            let dist = (dx * dx + dy * dy).sqrt();

            let idx = (y * BALL_SIZE + x) as usize;

            let color = if dist <= radius {
                // Anti-aliasing at edge - smoother 4px transition
                let edge_dist = radius - dist;
                let is_edge = edge_dist < 4.0;

                let is_filled = (y as f32) >= fill_y;

                if is_filled {
                    // Orange gradient fill
                    let t = ((y as f32 - fill_y) / (2.0 * radius)).clamp(0.0, 1.0);
                    let r = lerp(fill_top_r, fill_bottom_r, t);
                    let g = lerp(fill_top_g, fill_bottom_g, t);
                    let b = lerp(fill_top_b, fill_bottom_b, t);

                    let alpha = if is_edge {
                        let t = edge_dist / 4.0;
                        let smooth_t = t * t * (3.0 - 2.0 * t);
                        (255.0 * smooth_t) as u8
                    } else {
                        255u8
                    };
                    make_argb(alpha, r, g, b)
                } else {
                    // Unfilled area - transparent, but edge needs anti-aliasing
                    if is_edge {
                        // Edge: semi-transparent for smooth circle boundary
                        let t = edge_dist / 4.0;
                        let smooth_t = t * t * (3.0 - 2.0 * t);
                        let alpha = (180.0 * smooth_t) as u8;  // Subtle edge
                        make_argb(alpha, 50, 50, 50)  // Very dark gray edge
                    } else {
                        // Inner unfilled area: fully transparent
                        0x00000000
                    }
                }
            } else {
                0 // Fully transparent outside circle
            };

            *bits.add(idx) = color;
        }
    }

    // Draw text using GDI
    let (_tokens, mcp_current, mcp_total, reset_time) = get_current_data();

    let old_bitmap = SelectObject(hdc_mem, HGDIOBJ(hbitmap.0));

    // Create font for percentage - larger bold
    let font_percent = CreateFontW(
        32, 0, 0, 0, 700,  // height, width, escapement, orientation, weight (bold)
        0, 0, 0,            // italic, underline, strikeout
        DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY, 0u32,
        windows::core::w!("Segoe UI Bold"),
    );

    // Create font for info text - bold, larger
    let font_info = CreateFontW(
        22, 0, 0, 0, 700,   // height, width, escapement, orientation, weight (bold)
        0, 0, 0,            // italic, underline, strikeout
        DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY, 0u32,
        windows::core::w!("Segoe UI Bold"),
    );

    let old_font = SelectObject(hdc_mem, HGDIOBJ(font_percent.0));
    let _ = SetBkMode(hdc_mem, TRANSPARENT);
    let _ = SetTextColor(hdc_mem, COLORREF(0x00FFFFFF)); // White text (BGR)

    fn encode_text(s: &str) -> Vec<u16> {
        s.encode_utf16().collect::<Vec<_>>()
    }

    unsafe fn get_text_width(hdc: HDC, text: &Vec<u16>) -> i32 {
        let mut size = SIZE { cx: 0, cy: 0 };
        let _ = GetTextExtentPoint32W(hdc, text, &mut size);
        size.cx
    }

    // Helper to draw text with shadow for better readability
    unsafe fn draw_text_with_shadow(hdc: HDC, text: &Vec<u16>, x: i32, y: i32) {
        // Draw shadow (black, offset by 1px bottom-right)
        let _ = SetTextColor(hdc, COLORREF(0x00000000));
        let _ = TextOutW(hdc, x + 1, y + 1, text);
        // Draw main text (white)
        let _ = SetTextColor(hdc, COLORREF(0x00FFFFFF));
        let _ = TextOutW(hdc, x, y, text);
    }

    // Draw percentage (top center)
    let percent_text = format!("{:.1}%", fill_percent.clamp(0.0, 100.0));
    let text_utf16 = encode_text(&percent_text);
    let text_width = get_text_width(hdc_mem, &text_utf16);
    let text_x = (BALL_SIZE - text_width) / 2;
    draw_text_with_shadow(hdc_mem, &text_utf16, text_x, 16);

    // Switch to info font
    let _ = SelectObject(hdc_mem, HGDIOBJ(font_info.0));

    // Draw MCP remaining percentage (same style as TOKEN)
    let mcp_remaining_percent = if mcp_total > 0.0 {
        ((mcp_total - mcp_current) / mcp_total * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let mcp_text = format!("{:.1}%", mcp_remaining_percent);
    let mcp_utf16 = encode_text(&mcp_text);
    let mcp_width = get_text_width(hdc_mem, &mcp_utf16);
    let mcp_x = (BALL_SIZE - mcp_width) / 2;
    draw_text_with_shadow(hdc_mem, &mcp_utf16, mcp_x, 54);

    // Draw remaining time
    let time_text = format_remaining_time(reset_time);
    let time_utf16 = encode_text(&time_text);
    let time_width = get_text_width(hdc_mem, &time_utf16);
    let time_x = (BALL_SIZE - time_width) / 2;
    draw_text_with_shadow(hdc_mem, &time_utf16, time_x, 78);

    // Cleanup fonts
    let _ = SelectObject(hdc_mem, old_font);
    let _ = SelectObject(hdc_mem, old_bitmap);
    let _ = DeleteObject(HGDIOBJ(font_percent.0));
    let _ = DeleteObject(HGDIOBJ(font_info.0));
    let _ = DeleteDC(hdc_mem);

    // Fix alpha channel for pixels inside the circle
    // GDI TextOutW messes up alpha, so we need to restore it properly
    for y in 0..BALL_SIZE {
        for x in 0..BALL_SIZE {
            let dx = x as f32 - center_x;
            let dy = y as f32 - center_y;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist <= radius {
                let idx = (y * BALL_SIZE + x) as usize;
                let pixel = *bits.add(idx);

                // Extract current color
                let r = (pixel >> 16) & 0xFF;
                let g = (pixel >> 8) & 0xFF;
                let b = pixel & 0xFF;

                // Calculate proper alpha based on distance from edge
                let edge_dist = radius - dist;
                let is_edge = edge_dist < 4.0;

                // Check if this pixel should be filled (same logic as drawing)
                let is_filled = (y as f32) >= fill_y;

                let final_alpha = if is_filled {
                    // Filled area: restore proper alpha
                    if is_edge {
                        let t = edge_dist / 4.0;
                        let smooth_t = t * t * (3.0 - 2.0 * t);
                        (255.0 * smooth_t) as u32
                    } else {
                        255u32
                    }
                } else {
                    // Unfilled area: keep transparent (only edge has alpha)
                    if is_edge {
                        let t = edge_dist / 4.0;
                        let smooth_t = t * t * (3.0 - 2.0 * t);
                        (180.0 * smooth_t) as u32
                    } else {
                        // Keep fully transparent
                        0u32
                    }
                };

                // Rebuild pixel with correct alpha
                *bits.add(idx) = (final_alpha << 24) | (r << 16) | (g << 8) | b;
            }
        }
    }

    Some(hbitmap)
}

/// Update the layered window
unsafe fn update_layered_window(hwnd: HWND, hbitmap: HBITMAP) {
    let hdc_screen = GetDC(None);
    let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
    let old_bitmap = SelectObject(hdc_mem, HGDIOBJ(hbitmap.0));

    let pt_src = POINT { x: 0, y: 0 };
    let size = SIZE { cx: BALL_SIZE, cy: BALL_SIZE };

    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };

    let _ = UpdateLayeredWindow(
        hwnd,
        Some(hdc_screen),
        None,
        Some(&size),
        Some(hdc_mem),
        Some(&pt_src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );

    let _ = SelectObject(hdc_mem, old_bitmap);
    let _ = DeleteDC(hdc_mem);
    let _ = ReleaseDC(None, hdc_screen);
}

/// Window state for drag handling
struct DragState {
    active: bool,
    start_x: i32,
    start_y: i32,
    win_x: i32,
    win_y: i32,
}

impl Default for DragState {
    fn default() -> Self {
        Self { active: false, start_x: 0, start_y: 0, win_x: 0, win_y: 0 }
    }
}

/// Window procedure
unsafe extern "system" fn floating_ball_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    static DRAG_STATE: std::sync::OnceLock<std::sync::Mutex<DragState>> = std::sync::OnceLock::new();
    static CURRENT_HBITMAP: AtomicI64 = AtomicI64::new(0);

    let drag_state = DRAG_STATE.get_or_init(|| std::sync::Mutex::new(DragState::default()));

    match msg {
        WM_CREATE => {
            let hdc = GetDC(Some(hwnd));
            let (tokens, _, _, _) = get_current_data();
            if let Some(hbitmap) = create_ball_bitmap(hdc, 100.0 - tokens as f32) {
                update_layered_window(hwnd, hbitmap);
                CURRENT_HBITMAP.store(hbitmap.0 as i64, Ordering::SeqCst);
            }
            let _ = ReleaseDC(Some(hwnd), hdc);
            let _ = SetTimer(Some(hwnd), 1, 1000, None);
            LRESULT(0)
        }

        WM_TIMER => {
            let (tokens, _, _, _) = get_current_data();

            let old_hbitmap = CURRENT_HBITMAP.load(Ordering::SeqCst);
            if old_hbitmap != 0 {
                let _ = DeleteObject(HGDIOBJ(old_hbitmap as *mut std::ffi::c_void));
            }

            let hdc = GetDC(Some(hwnd));
            if let Some(hbitmap) = create_ball_bitmap(hdc, 100.0 - tokens as f32) {
                update_layered_window(hwnd, hbitmap);
                CURRENT_HBITMAP.store(hbitmap.0 as i64, Ordering::SeqCst);
            }
            let _ = ReleaseDC(Some(hwnd), hdc);
            LRESULT(0)
        }

        WM_LBUTTONDOWN => {
            if let Ok(mut state) = drag_state.lock() {
                state.active = true;
                state.start_x = (lparam.0 & 0xFFFF) as i16 as i32;
                state.start_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut rect = RECT::default();
                let _ = GetWindowRect(hwnd, &mut rect);
                state.win_x = rect.left;
                state.win_y = rect.top;
                let _ = SetCapture(hwnd);
            }
            LRESULT(0)
        }

        WM_MOUSEMOVE => {
            if let Ok(mut state) = drag_state.lock() {
                if state.active {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let new_x = state.win_x + (x - state.start_x);
                    let new_y = state.win_y + (y - state.start_y);
                    let _ = SetWindowPos(hwnd, None, new_x, new_y, 0, 0, SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE);
                    state.win_x = new_x;
                    state.win_y = new_y;
                }
            }
            LRESULT(0)
        }

        WM_LBUTTONUP => {
            if let Ok(mut state) = drag_state.lock() {
                if state.active {
                    // Save position when drag ends
                    FLOATING_BALL_X.store(state.win_x as i64, Ordering::SeqCst);
                    FLOATING_BALL_Y.store(state.win_y as i64, Ordering::SeqCst);

                    // Notify position change
                    if let Some(callback) = POSITION_CHANGE_CALLBACK.get() {
                        callback(state.win_x, state.win_y);
                    }
                }
                state.active = false;
            }
            let _ = ReleaseCapture();
            LRESULT(0)
        }

        WM_LBUTTONDBLCLK => {
            // Double-click to refresh
            if let Some(callback) = DOUBLE_CLICK_CALLBACK.get() {
                callback();
            }
            LRESULT(0)
        }

        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), 1);
            let old_hbitmap = CURRENT_HBITMAP.load(Ordering::SeqCst);
            if old_hbitmap != 0 {
                let _ = DeleteObject(HGDIOBJ(old_hbitmap as *mut std::ffi::c_void));
            }
            FLOATING_BALL_HWND.store(0, Ordering::SeqCst);
            PostQuitMessage(0);
            LRESULT(0)
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Register window class
unsafe fn register_window_class(hinstance: HMODULE) -> bool {
    let class_name = windows::core::w!("GLMFloatingBall");

    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,  // Enable double-click
        lpfnWndProc: Some(floating_ball_wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: HINSTANCE(hinstance.0),
        hIcon: HICON::default(),
        hCursor: LoadCursorW(None, IDC_ARROW).ok().unwrap_or_default(),
        hbrBackground: HBRUSH::default(),
        lpszMenuName: windows::core::w!(""),
        lpszClassName: class_name,
    };

    RegisterClassW(&wc) != 0
}

/// Start floating ball thread
pub fn start_floating_ball_thread() {
    thread::spawn(|| unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();

        if !register_window_class(hinstance) {
            eprintln!("Failed to register floating ball window class");
            return;
        }

        let class_name = windows::core::w!("GLMFloatingBall");

        // Get screen dimensions for default position
        let screen_width = GetSystemMetrics(SM_CXSCREEN);
        let screen_height = GetSystemMetrics(SM_CYSCREEN);
        let default_x = screen_width - BALL_SIZE - 20;
        let default_y = screen_height - BALL_SIZE - 60;  // Near bottom, accounting for taskbar

        // Use saved position or default
        let saved_x = FLOATING_BALL_X.load(Ordering::SeqCst);
        let saved_y = FLOATING_BALL_Y.load(Ordering::SeqCst);
        let (x, y) = if saved_x >= 0 && saved_y >= 0 {
            // Clamp to screen bounds
            let x = (saved_x as i32).min(screen_width - BALL_SIZE).max(0);
            let y = (saved_y as i32).min(screen_height - BALL_SIZE).max(0);
            (x, y)
        } else {
            (default_x, default_y)
        };

        let hwnd = match CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class_name,
            windows::core::w!(""),
            WS_POPUP,
            x, y,
            BALL_SIZE, BALL_SIZE,
            None,
            None,
            Some(HINSTANCE(hinstance.0)),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("Failed to create floating ball window: {}", e);
                return;
            }
        };

        if hwnd.is_invalid() {
            eprintln!("Floating ball window is invalid");
            return;
        }

        FLOATING_BALL_HWND.store(hwnd.0 as i64, Ordering::SeqCst);

        if FLOATING_BALL_VISIBLE.load(Ordering::SeqCst) {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }
    });
}

/// Show or hide floating ball
pub fn set_floating_ball_visible(visible: bool) {
    FLOATING_BALL_VISIBLE.store(visible, Ordering::SeqCst);

    let hwnd_val = FLOATING_BALL_HWND.load(Ordering::SeqCst);
    if hwnd_val != 0 {
        unsafe {
            let hwnd = HWND(hwnd_val as *mut std::ffi::c_void);
            let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

/// Check if visible
pub fn is_floating_ball_visible() -> bool {
    FLOATING_BALL_VISIBLE.load(Ordering::SeqCst)
}
