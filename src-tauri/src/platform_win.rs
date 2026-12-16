use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;
use url::Url;

use crate::capture::MonitorInfo;
#[cfg(target_os = "windows")]
use crate::ui_tree::point_in_bounds;
use crate::ui_tree::redact_sensitive_text;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub process_id: u32,
    pub monitor_index: Option<usize>,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub minimized: bool,
    pub is_foreground: bool,
}

#[cfg(target_os = "windows")]
pub(crate) fn process_image(pid: u32) -> Option<String> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    };
    if pid == 0 {
        return None;
    }
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
    }
    Some(String::from_utf16_lossy(&path[..len as usize]).to_lowercase())
}

/// Resolve the live Paint window instead of trusting display text.
pub fn is_paint_window(window: &WindowInfo) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::{
            Foundation::HWND, UI::WindowsAndMessaging::GetWindowThreadProcessId,
        };
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(window.hwnd as HWND, &mut pid);
        }
        pid == window.process_id && process_image(pid).is_some_and(|path| is_paint_image(&path))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        false
    }
}

#[cfg(any(target_os = "windows", test))]
fn is_paint_image(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    matches!(name, "mspaint.exe" | "paint.exe") && path.contains(r"\windowsapps\microsoft.paint_")
        || path.ends_with(r"\windows\system32\mspaint.exe")
        || path.ends_with(r"\windows\syswow64\mspaint.exe")
}

#[test]
fn paint_identity_uses_executable_not_caption() {
    assert!(is_paint_image(r"C:\Windows\System32\MSPaint.exe"));
    assert!(is_paint_image(
        r"C:\Program Files\WindowsApps\Microsoft.Paint_11.0\PaintApp\Paint.exe"
    ));
    assert!(is_paint_image(
        r"C:\Program Files\WindowsApps\Microsoft.Paint_11.0\PaintApp\mspaint.exe"
    ));
    assert!(!is_paint_image(r"C:\Temp\mspaint.exe"));
    assert!(!is_paint_image("Adsız - Paint"));
    assert!(!is_paint_image(r"C:\Tools\notmspaint.exe"));
    assert!(!is_paint_image(r"C:\Tools\paint.exe"));
}

pub fn format_windows_for_llm(windows: &[WindowInfo]) -> String {
    if windows.is_empty() {
        return "Open Windows: (none detected)".to_string();
    }
    let mut out = format!("Open Windows ({} visible):", windows.len());
    for w in windows.iter().take(24) {
        let mon_tag = match w.monitor_index {
            Some(idx) => format!("[M{idx}]"),
            None => "[M?]".to_string(),
        };
        let active_tag = if w.is_foreground { "[ACTIVE]" } else { "" };
        let min_tag = if w.minimized { "[MIN]" } else { "" };
        out.push_str(&format!(
            "\n- {}{}{} \"{}\" {}x{}",
            mon_tag,
            active_tag,
            min_tag,
            redact_sensitive_text(&w.title),
            w.width,
            w.height
        ));
    }
    out
}

#[cfg_attr(
    not(any(target_os = "windows", target_os = "macos", test)),
    allow(dead_code)
)]
const APP_ALIASES: &[(&str, &str)] = &[
    ("calculator", "hesap makinesi"),
    ("system settings", "sistem ayarları"),
    ("google chrome", "chrome"),
    ("microsoft word", "word"),
    ("microsoft excel", "excel"),
    ("microsoft outlook", "outlook"),
    ("microsoft teams", "teams"),
    ("notes", "notlar"),
    ("mail", "e-posta"),
];

/// The only open application a task mentions. Two or more matches return
/// nothing, because the task then does not say which one comes first.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn app_named_in<'a>(windows: &'a [WindowInfo], goal: &str) -> Option<&'a WindowInfo> {
    let goal = normalize_match_text(goal);
    let mentions = |name: &str| {
        goal.match_indices(name).any(|(at, _)| {
            let before = goal[..at].chars().next_back();
            let after = goal[at + name.len()..].chars().next();
            // Turkish suffixes may follow a longer name without an apostrophe.
            !before.is_some_and(char::is_alphanumeric)
                && (name.chars().count() >= 8 || !after.is_some_and(char::is_alphanumeric))
        })
    };
    let mut found = windows.iter().filter(|w| {
        let title = normalize_match_text(&w.title);
        let title = title.trim();
        !title.is_empty()
            && (mentions(title)
                || APP_ALIASES
                    .iter()
                    .any(|(app, alias)| *app == title && mentions(alias)))
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn normalize_match_text(raw: &str) -> String {
    raw.replace('İ', "i").to_lowercase().replace('\u{307}', "")
}

#[cfg_attr(
    not(any(target_os = "windows", target_os = "macos", test)),
    allow(dead_code)
)]
fn find_matching_window_index(windows: &[WindowInfo], query: &str) -> Option<usize> {
    let norm_q = normalize_match_text(query).trim().to_string();
    if norm_q.is_empty() {
        return None;
    }

    let mut candidates = vec![norm_q.clone()];
    for (a, b) in [
        ("denetim masası", "control panel"),
        ("denetim masasi", "control panel"),
        ("ayarlar", "settings"),
        ("not defteri", "notepad"),
        ("hesap makinesi", "calculator"),
        ("görev yöneticisi", "task manager"),
        ("dosya gezgini", "file explorer"),
        ("google chrome", "chrome"),
        ("chrom", "chrome"),
        ("krom", "chrome"),
    ] {
        if norm_q.contains(a) {
            candidates.push(b.to_string());
        }
        if norm_q.contains(b) {
            candidates.push(a.to_string());
        }
    }

    for cand in &candidates {
        if let Some(pos) = windows
            .iter()
            .position(|w| normalize_match_text(&w.title).trim() == cand)
        {
            return Some(pos);
        }
    }
    for cand in &candidates {
        if let Some(pos) = windows
            .iter()
            .position(|w| normalize_match_text(&w.title).trim().starts_with(cand))
        {
            return Some(pos);
        }
    }
    for cand in &candidates {
        if let Some(pos) = windows
            .iter()
            .position(|w| normalize_match_text(&w.title).contains(cand))
        {
            return Some(pos);
        }
    }
    None
}

/// Validates that a URL passed to `open_url` strictly uses `http://` or `https://`
/// with a valid host and contains no control characters or shell-injection payloads.
pub fn validate_safe_open_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("URL cannot be empty".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("URL contains invalid control characters".to_string());
    }
    let parsed = Url::parse(trimmed).map_err(|e| format!("Invalid URL: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(format!(
                "Blocked unsafe URL scheme `{other}` (only http/https allowed)"
            ));
        }
    }
    if parsed.host_str().map(str::trim).unwrap_or("").is_empty() {
        return Err("URL must include a valid host".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Embedded credentials are not allowed".into());
    }
    Ok(parsed.to_string())
}

/// Validates a native desktop application name/alias passed to `launch_app`,
/// rejecting empty strings, path traversal (`..`), control characters, and shell metacharacters.
pub fn validate_safe_app_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("App name cannot be empty".to_string());
    }
    if trimmed.chars().count() > 80 {
        return Err("App name is too long".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("App name contains invalid control characters".to_string());
    }
    if trimmed.contains(['/', '\\', ':']) || trimmed.starts_with('-') {
        return Err("Expected an application name".into());
    }
    if trimmed.contains("..") {
        return Err("App name cannot contain path traversal".to_string());
    }
    const FORBIDDEN_CHARS: &[char] = &['&', '|', ';', '`', '$', '>', '<', '"', '\'', '\n', '\r'];
    if trimmed.chars().any(|c| FORBIDDEN_CHARS.contains(&c)) {
        return Err("App name contains unsafe shell characters".to_string());
    }
    Ok(trimmed.to_string())
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::time::Duration;

    use tauri::WebviewWindow;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetCursorPos, GetForegroundWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, MoveWindow, PostMessageW,
        SetCursorPos, SetForegroundWindow, SetWindowDisplayAffinity, SetWindowLongPtrW,
        SetWindowPos, ShowWindow, GWL_EXSTYLE, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE,
        SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, WDA_EXCLUDEFROMCAPTURE, WM_CLOSE, WS_EX_NOACTIVATE,
    };

    use super::{find_matching_window_index, point_in_bounds, MonitorInfo, WindowInfo};

    static LAST_EXTERNAL_HWND: AtomicIsize = AtomicIsize::new(0);

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn open_url_native(safe_url: &str) -> Result<(), String> {
        let op = to_wide_null("open");
        let target = to_wide_null(safe_url);
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            ) as isize
        };
        if code > 32 {
            Ok(())
        } else {
            Err(format!("Windows ShellExecuteW failed with code {code}"))
        }
    }

    fn map_windows_app_target(safe_app: &str) -> &str {
        match safe_app {
            "paint" | "painti" | "mspaint" | "mspaint.exe" | "boya" => "mspaint.exe",
            "notepad" | "not defteri" | "notepad.exe" => "notepad.exe",
            "calc" | "calculator" | "hesap makinesi" | "calc.exe" => "calc.exe",
            "explorer" | "dosya gezgini" | "file explorer" | "explorer.exe" => "explorer.exe",
            "chrome" | "chrom" | "krom" | "google chrome" | "chrome.exe" => "chrome",
            "edge" | "microsoft edge" | "msedge" | "msedge.exe" => "msedge",
            "firefox" => "firefox",
            "vscode" | "vs code" | "code" | "visual studio code" => "code",
            "word" | "winword" | "microsoft word" => "winword",
            "excel" | "microsoft excel" => "excel",
            "powerpoint" | "powerpnt" => "powerpnt",
            "spotify" => "spotify",
            "discord" => "discord",
            "whatsapp" => "whatsapp:",
            "telegram" => "telegram",
            "slack" => "slack",
            "teams" | "microsoft teams" => "ms-teams:",
            "outlook" => "outlook",
            "steam" => "steam",
            "vlc" => "vlc",
            "obs" | "obs studio" => "obs64",
            "blender" => "blender",
            "photoshop" => "photoshop",
            "settings" | "ayarlar" => "ms-settings:",
            "control" | "control panel" | "denetim masası" | "denetim masasi" | "control.exe" => {
                "control.exe"
            }
            "appwiz" | "programlar" | "programs and features" | "program ekle" => "appwiz.cpl",
            "device manager" | "aygıt yöneticisi" | "aygit yoneticisi" => "devmgmt.msc",
            "services" | "hizmetler" => "services.msc",
            "regedit" => "regedit.exe",
            "terminal" | "windows terminal" | "wt" | "wt.exe" => "wt.exe",
            "powershell" | "pwsh" => "powershell.exe",
            "cmd" | "komut istemi" | "command prompt" => "cmd.exe",
            "snipping tool" | "ekran alıntısı" | "snippingtool.exe" => "snippingtool.exe",
            "task manager" | "görev yöneticisi" | "taskmgr.exe" => "taskmgr.exe",
            other => other,
        }
    }

    pub fn launch_app_native(safe_app: &str) -> Result<(), String> {
        let norm = safe_app
            .replace('İ', "i")
            .to_lowercase()
            .replace('\u{307}', "");
        let target_raw = map_windows_app_target(norm.trim());
        let target = if target_raw == norm.trim() {
            safe_app
        } else {
            target_raw
        };
        let op = to_wide_null("open");
        let file = to_wide_null(target);
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            ) as isize
        };
        if code > 32 {
            Ok(())
        } else {
            Err(format!("Uygulama açılamadı ({safe_app} -> code {code})"))
        }
    }

    struct EnumWindowsCtx<'a> {
        own_pid: u32,
        fg_hwnd: isize,
        monitors: &'a [MonitorInfo],
        out: Vec<WindowInfo>,
    }

    unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut EnumWindowsCtx<'_>);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == ctx.own_pid {
            return 1;
        }

        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return 1;
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if copied <= 0 {
            return 1;
        }
        let title = String::from_utf16_lossy(&buf[..copied as usize])
            .trim()
            .to_string();
        if title.is_empty()
            || matches!(
                title.as_str(),
                "Program Manager" | "Windows Input Experience" | "Default IME" | "MSCTFIME UI"
            )
        {
            return 1;
        }

        let minimized = IsIconic(hwnd) != 0;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if !minimized && (width < 40 || height < 40) {
            return 1;
        }

        let monitor_index = if minimized {
            None
        } else {
            let cx = rect.left + width / 2;
            let cy = rect.top + height / 2;
            ctx.monitors
                .iter()
                .position(|m| point_in_bounds(cx, cy, &m.bounds))
                .or_else(|| {
                    ctx.monitors.iter().position(|m| {
                        let mx2 = m.bounds.origin_x.saturating_add(m.bounds.width as i32);
                        let my2 = m.bounds.origin_y.saturating_add(m.bounds.height as i32);
                        rect.left < mx2
                            && rect.right > m.bounds.origin_x
                            && rect.top < my2
                            && rect.bottom > m.bounds.origin_y
                    })
                })
        };

        let raw_hwnd = hwnd as isize;
        ctx.out.push(WindowInfo {
            hwnd: raw_hwnd,
            title,
            process_id: pid,
            monitor_index,
            left: rect.left,
            top: rect.top,
            width,
            height,
            minimized,
            is_foreground: raw_hwnd == ctx.fg_hwnd,
        });
        1
    }

    pub fn list_visible_windows(monitors: &[MonitorInfo]) -> Vec<WindowInfo> {
        let fg_hwnd = unsafe { GetForegroundWindow() as isize };
        let mut ctx = EnumWindowsCtx {
            own_pid: std::process::id(),
            fg_hwnd,
            monitors,
            out: Vec::new(),
        };
        unsafe {
            EnumWindows(
                Some(enum_window_cb),
                (&mut ctx as *mut EnumWindowsCtx<'_>) as LPARAM,
            );
        }
        ctx.out
    }

    pub fn focus_window_by_title(
        query: &str,
        monitors: &[MonitorInfo],
    ) -> Result<WindowInfo, String> {
        let windows = list_visible_windows(monitors);
        let idx = find_matching_window_index(&windows, query)
            .ok_or_else(|| format!("Pencere bulunamadı: \"{query}\""))?;
        let mut win = windows[idx].clone();
        let hwnd = win.hwnd as HWND;
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
                win.minimized = false;
            }
            AllowSetForegroundWindow(win.process_id);
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
            if GetForegroundWindow() != hwnd {
                return Err("Window focus was denied".into());
            }
            LAST_EXTERNAL_HWND.store(win.hwnd, Ordering::SeqCst);
        }
        // Recompute monitor if it was previously minimized
        if win.monitor_index.is_none() {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if unsafe { GetWindowRect(hwnd, &mut rect) != 0 } {
                let cx = rect.left + (rect.right - rect.left) / 2;
                let cy = rect.top + (rect.bottom - rect.top) / 2;
                win.monitor_index = monitors
                    .iter()
                    .position(|m| point_in_bounds(cx, cy, &m.bounds));
                win.left = rect.left;
                win.top = rect.top;
                win.width = rect.right - rect.left;
                win.height = rect.bottom - rect.top;
            }
        }
        win.is_foreground = true;
        Ok(win)
    }

    pub fn manage_window(
        title_query: Option<&str>,
        op: &str,
        target_monitor: Option<usize>,
        monitors: &[MonitorInfo],
    ) -> Result<(String, Option<usize>), String> {
        let windows = list_visible_windows(monitors);
        let matched = if let Some(q) = title_query.map(str::trim).filter(|s| !s.is_empty()) {
            let idx = find_matching_window_index(&windows, q)
                .ok_or_else(|| format!("Pencere bulunamadı: \"{q}\""))?;
            windows[idx].clone()
        } else if let Some(fg_hwnd) = last_external_hwnd() {
            windows
                .into_iter()
                .find(|w| w.hwnd == fg_hwnd)
                .ok_or_else(|| "Aktif pencere bulunamadı".to_string())?
        } else {
            windows
                .into_iter()
                .find(|w| w.is_foreground)
                .ok_or_else(|| "Aktif pencere bulunamadı".to_string())?
        };

        let hwnd = matched.hwnd as HWND;
        let op_norm = op.trim().to_ascii_lowercase();
        let mut resulting_mon = matched.monitor_index;

        match op_norm.as_str() {
            "maximize" => unsafe {
                ShowWindow(hwnd, SW_MAXIMIZE);
                AllowSetForegroundWindow(matched.process_id);
                SetForegroundWindow(hwnd);
                LAST_EXTERNAL_HWND.store(matched.hwnd, Ordering::SeqCst);
            },
            "minimize" => unsafe {
                ShowWindow(hwnd, SW_MINIMIZE);
            },
            "restore" => unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                AllowSetForegroundWindow(matched.process_id);
                SetForegroundWindow(hwnd);
                LAST_EXTERNAL_HWND.store(matched.hwnd, Ordering::SeqCst);
            },
            "close" => unsafe {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            },
            "snap_left" | "snap_right" | "move_to_monitor" => {
                if monitors.is_empty() {
                    return Err("Hiç monitör bulunamadı".to_string());
                }
                let mon_idx = if let Some(idx) = target_monitor.filter(|&i| i < monitors.len()) {
                    idx
                } else if op_norm == "move_to_monitor" {
                    matched
                        .monitor_index
                        .map(|cur| (cur + 1) % monitors.len())
                        .unwrap_or(0)
                } else {
                    matched
                        .monitor_index
                        .or_else(|| monitors.iter().position(|m| m.is_primary))
                        .unwrap_or(0)
                };
                let b = monitors[mon_idx].bounds;
                let usable_h = (b.height as i32).saturating_sub(40).max(200);
                let (nx, ny, nw, nh) = match op_norm.as_str() {
                    "snap_left" => (b.origin_x, b.origin_y, (b.width as i32) / 2, usable_h),
                    "snap_right" => (
                        b.origin_x + (b.width as i32) / 2,
                        b.origin_y,
                        (b.width as i32) / 2,
                        usable_h,
                    ),
                    _ => {
                        let w = matched
                            .width
                            .clamp(600, (b.width as i32).saturating_sub(80).max(600));
                        let h = matched
                            .height
                            .clamp(400, (b.height as i32).saturating_sub(90).max(400));
                        (b.origin_x + 40, b.origin_y + 40, w, h)
                    }
                };
                unsafe {
                    ShowWindow(hwnd, SW_RESTORE);
                    MoveWindow(hwnd, nx, ny, nw, nh, 1);
                    AllowSetForegroundWindow(matched.process_id);
                    BringWindowToTop(hwnd);
                    SetForegroundWindow(hwnd);
                    LAST_EXTERNAL_HWND.store(matched.hwnd, Ordering::SeqCst);
                }
                resulting_mon = Some(mon_idx);
            }
            other => {
                return Err(format!("Desteklenmeyen pencere işlemi: {other}"));
            }
        }

        Ok((
            format!("Window `{}` -> {op_norm}", matched.title),
            resulting_mon,
        ))
    }

    pub fn set_cursor_pos_virtual(x: i32, y: i32) -> Result<(), String> {
        let ok = unsafe { SetCursorPos(x, y) };
        if ok != 0 {
            Ok(())
        } else {
            Err("Windows SetCursorPos failed".to_string())
        }
    }

    pub fn get_cursor_pos_virtual() -> Result<(i32, i32), String> {
        let mut pt = POINT { x: 0, y: 0 };
        let ok = unsafe { GetCursorPos(&mut pt) };
        if ok != 0 {
            Ok((pt.x, pt.y))
        } else {
            Err("Windows GetCursorPos failed".to_string())
        }
    }

    pub fn set_last_external_hwnd(hwnd: isize) {
        if hwnd != 0 {
            LAST_EXTERNAL_HWND.store(hwnd, Ordering::SeqCst);
        }
    }

    pub fn capture_external_foreground() {
        unsafe {
            let fg: HWND = GetForegroundWindow();
            if fg.is_null() || IsWindowVisible(fg) == 0 {
                return;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(fg, &mut pid);
            if pid != 0 && pid != std::process::id() {
                LAST_EXTERNAL_HWND.store(fg as isize, Ordering::SeqCst);
            }
        }
    }

    pub fn start_foreground_tracker() {
        std::thread::spawn(|| loop {
            capture_external_foreground();
            std::thread::sleep(Duration::from_millis(200));
        });
    }

    pub fn last_external_hwnd() -> Option<isize> {
        let val = LAST_EXTERNAL_HWND.load(Ordering::SeqCst);
        if val == 0 {
            return None;
        }
        let hwnd = val as HWND;
        if unsafe { IsWindow(hwnd) != 0 && IsWindowVisible(hwnd) != 0 } {
            Some(val)
        } else {
            None
        }
    }

    pub fn has_foreground(hwnd: isize) -> bool {
        unsafe { GetForegroundWindow() as isize == hwnd }
    }

    pub fn restore_external_foreground() -> bool {
        let Some(val) = last_external_hwnd() else {
            return false;
        };
        let hwnd = val as HWND;
        unsafe {
            SetForegroundWindow(hwnd);
            GetForegroundWindow() == hwnd
        }
    }

    pub fn external_window_center() -> Option<(i32, i32)> {
        let val = last_external_hwnd()?;
        let hwnd = val as HWND;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(hwnd, &mut rect) != 0 } {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w > 10 && h > 10 {
                return Some((rect.left + w / 2, rect.top + h / 2));
            }
        }
        None
    }

    pub fn exclude_window_from_capture(win: &WebviewWindow) -> bool {
        let Ok(raw_hwnd) = win.hwnd() else {
            return false;
        };
        let hwnd = raw_hwnd.0 as *mut c_void as HWND;
        unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0 }
    }

    pub fn set_window_no_activate(win: &WebviewWindow, enable: bool) {
        let Ok(raw_hwnd) = win.hwnd() else {
            return;
        };
        let hwnd = raw_hwnd.0 as *mut c_void as HWND;
        unsafe {
            let current = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let flag = WS_EX_NOACTIVATE as isize;
            let next = if enable {
                current | flag
            } else {
                current & !flag
            };
            if next != current {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
            }
        }
    }

    pub fn set_window_bounds_atomic(
        win: &WebviewWindow,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> bool {
        let Ok(raw_hwnd) = win.hwnd() else {
            return false;
        };
        let hwnd = raw_hwnd.0 as *mut c_void as HWND;
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width.max(1),
                height.max(1),
                SWP_NOZORDER | SWP_NOACTIVATE,
            ) != 0
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
    use std::process::Command;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::time::{Duration, Instant};
    use tauri::WebviewWindow;

    use super::{find_matching_window_index, MonitorInfo, WindowInfo};
    use crate::ui_tree::macos as ax;

    /// Process id of the application in use before OpenDive came to the front.
    static LAST_EXTERNAL_PID: AtomicIsize = AtomicIsize::new(0);

    pub fn open_url_native(safe_url: &str) -> Result<(), String> {
        Command::new("open")
            .arg(safe_url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("macOS open failed: {e}"))
    }

    pub fn launch_app_native(safe_app: &str) -> Result<(), String> {
        let norm = safe_app
            .replace('İ', "i")
            .to_lowercase()
            .replace('\u{307}', "");
        let target = match norm.trim() {
            "paint" | "painti" | "mspaint" | "boya" => "Preview",
            "notepad" | "not defteri" => "TextEdit",
            "calc" | "calculator" | "hesap makinesi" => "Calculator",
            "chrome" | "chrom" | "krom" | "google chrome" => "Google Chrome",
            "edge" | "microsoft edge" => "Microsoft Edge",
            "firefox" => "Firefox",
            "safari" => "Safari",
            "explorer" | "dosya gezgini" | "file explorer" | "finder" => "Finder",
            "vscode" | "vs code" | "code" | "visual studio code" => "Visual Studio Code",
            "word" | "winword" | "microsoft word" => "Microsoft Word",
            "excel" | "microsoft excel" => "Microsoft Excel",
            "powerpoint" | "powerpnt" => "Microsoft PowerPoint",
            "spotify" => "Spotify",
            "discord" => "Discord",
            "whatsapp" => "WhatsApp",
            "telegram" => "Telegram",
            "slack" => "Slack",
            "teams" | "microsoft teams" => "Microsoft Teams",
            "outlook" => "Microsoft Outlook",
            "vlc" => "VLC",
            "obs" | "obs studio" => "OBS",
            "terminal" | "iterm" => "Terminal",
            "task manager" | "görev yöneticisi" | "activity monitor" => "Activity Monitor",
            "settings" | "ayarlar" | "control" | "control panel" | "denetim masası" => {
                "System Settings"
            }
            _ => safe_app,
        };
        Command::new("open")
            .arg("-a")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("macOS launch_app failed: {e}"))
    }

    /// Visible applications, the active one first. `hwnd` holds the process id.
    /// Asking System Events through osascript took about 400 ms per step.
    pub fn list_visible_windows(_monitors: &[MonitorInfo]) -> Vec<WindowInfo> {
        let own = std::process::id() as i32;
        let active = ax::external_focused_pid();
        let mut apps: Vec<WindowInfo> = NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| {
                app.activationPolicy() == NSApplicationActivationPolicy::Regular
                    && !app.isHidden()
                    && app.processIdentifier() > 0
                    && app.processIdentifier() != own
            })
            .filter_map(|app| {
                Some(WindowInfo {
                    hwnd: app.processIdentifier() as isize,
                    title: app.localizedName()?.to_string(),
                    process_id: 0,
                    monitor_index: None,
                    left: 0,
                    top: 0,
                    width: 0,
                    height: 0,
                    minimized: false,
                    is_foreground: false,
                })
            })
            .collect();
        apps.sort_by_key(|w| active.map(|pid| pid as isize) != Some(w.hwnd));
        apps
    }

    fn focus_pid(pid: isize) -> bool {
        set_last_external_hwnd(pid);
        restore_external_foreground()
    }

    pub fn focus_window_by_title(
        query: &str,
        monitors: &[MonitorInfo],
    ) -> Result<WindowInfo, String> {
        let windows = list_visible_windows(monitors);
        let matched = find_matching_window_index(&windows, query).map(|i| windows[i].clone());
        let mut win = matched.ok_or_else(|| "No matching visible application".to_string())?;
        if !focus_pid(win.hwnd) {
            return Err(format!("Uygulama odaklanamadı: \"{}\"", win.title));
        }
        win.is_foreground = true;
        Ok(win)
    }

    /// Brings the one open application the task names to the front, so the
    /// first screenshot already shows it and no model turn is spent on that.
    pub fn focus_app_named_in(goal: &str) {
        let windows = list_visible_windows(&[]);
        if let Some(win) = super::app_named_in(&windows, goal) {
            if ax::external_focused_pid().map(|pid| pid as isize) != Some(win.hwnd) {
                let ok = focus_pid(win.hwnd);
                tracing::info!("Task names \"{}\", brought to front: {ok}", win.title);
            }
        }
    }

    pub fn manage_window(
        title_query: Option<&str>,
        op: &str,
        _target_monitor: Option<usize>,
        _monitors: &[MonitorInfo],
    ) -> Result<(String, Option<usize>), String> {
        let _ = title_query;
        Err(format!("macOS window operation not supported: {op}"))
    }

    pub fn set_cursor_pos_virtual(_x: i32, _y: i32) -> Result<(), String> {
        Err("not windows".to_string())
    }
    pub fn get_cursor_pos_virtual() -> Result<(i32, i32), String> {
        Err("not windows".to_string())
    }
    // Windows tracks window handles. On macOS the same slot holds a process id.
    pub fn set_last_external_hwnd(pid: isize) {
        if pid > 0 {
            LAST_EXTERNAL_PID.store(pid, Ordering::SeqCst);
        }
    }
    pub fn capture_external_foreground() {
        if let Some(pid) = ax::external_focused_pid() {
            set_last_external_hwnd(pid as isize);
        }
    }
    pub fn start_foreground_tracker() {
        std::thread::spawn(|| loop {
            capture_external_foreground();
            std::thread::sleep(Duration::from_millis(200));
        });
    }
    pub fn last_external_hwnd() -> Option<isize> {
        let pid = LAST_EXTERNAL_PID.load(Ordering::SeqCst);
        (pid > 0).then_some(pid)
    }
    /// Activation is asynchronous, so wait briefly until the application has focus.
    pub fn restore_external_foreground() -> bool {
        // Focus cannot be read without this permission. Let the input driver
        // report the missing permission instead of a misleading focus error.
        if !ax::is_trusted() {
            return true;
        }
        let Some(pid) = last_external_hwnd().and_then(|v| i32::try_from(v).ok()) else {
            return false;
        };
        if ax::has_focus(pid) {
            return true;
        }
        if !ax::request_focus(pid) {
            return false;
        }
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            if ax::has_focus(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        false
    }
    pub fn external_window_center() -> Option<(i32, i32)> {
        None
    }
    pub fn exclude_window_from_capture(win: &WebviewWindow) -> bool {
        win.set_content_protected(true).is_ok()
    }
    pub fn set_window_no_activate(_win: &WebviewWindow, _enable: bool) {}
    pub fn set_window_bounds_atomic(
        _win: &WebviewWindow,
        _x: i32,
        _y: i32,
        _width: i32,
        _height: i32,
    ) -> bool {
        false
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod imp {
    use std::process::Command;
    use tauri::WebviewWindow;

    use super::{MonitorInfo, WindowInfo};

    pub fn open_url_native(safe_url: &str) -> Result<(), String> {
        Command::new("xdg-open")
            .arg(safe_url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("xdg-open failed: {e}"))
    }

    pub fn launch_app_native(safe_app: &str) -> Result<(), String> {
        let norm = safe_app
            .replace('İ', "i")
            .to_lowercase()
            .replace('\u{307}', "");
        let target = match norm.trim() {
            "notepad" | "not defteri" => "gedit",
            "calc" | "calculator" | "hesap makinesi" => "gnome-calculator",
            "chrome" | "chrom" | "krom" | "google chrome" => "google-chrome",
            "firefox" => "firefox",
            "vscode" | "vs code" | "code" | "visual studio code" => "code",
            "explorer" | "dosya gezgini" | "file explorer" => "xdg-open",
            "spotify" => "spotify",
            _ => safe_app,
        };
        Command::new(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Linux launch_app failed: {e}"))
    }

    pub fn list_visible_windows(_monitors: &[MonitorInfo]) -> Vec<WindowInfo> {
        Vec::new()
    }
    pub fn focus_window_by_title(
        query: &str,
        _monitors: &[MonitorInfo],
    ) -> Result<WindowInfo, String> {
        Err(format!("Window focus not supported on this OS: {query}"))
    }
    pub fn manage_window(
        _title_query: Option<&str>,
        op: &str,
        _target_monitor: Option<usize>,
        _monitors: &[MonitorInfo],
    ) -> Result<(String, Option<usize>), String> {
        Err(format!("Window management not supported on this OS: {op}"))
    }
    pub fn set_cursor_pos_virtual(_x: i32, _y: i32) -> Result<(), String> {
        Err("not windows".to_string())
    }
    pub fn get_cursor_pos_virtual() -> Result<(i32, i32), String> {
        Err("not windows".to_string())
    }
    pub fn set_last_external_hwnd(_hwnd: isize) {}
    pub fn capture_external_foreground() {}
    pub fn start_foreground_tracker() {}
    pub fn last_external_hwnd() -> Option<isize> {
        None
    }
    pub fn restore_external_foreground() -> bool {
        false
    }
    pub fn external_window_center() -> Option<(i32, i32)> {
        None
    }
    pub fn exclude_window_from_capture(_win: &WebviewWindow) -> bool {
        false
    }
    pub fn set_window_no_activate(_win: &WebviewWindow, _enable: bool) {}
    pub fn set_window_bounds_atomic(
        _win: &WebviewWindow,
        _x: i32,
        _y: i32,
        _width: i32,
        _height: i32,
    ) -> bool {
        false
    }
}

pub fn open_url_native(raw_url: &str) -> Result<String, String> {
    let safe_url = validate_safe_open_url(raw_url)?;
    imp::open_url_native(&safe_url)?;
    Ok(safe_url)
}

pub fn launch_app_native(raw_app: &str) -> Result<String, String> {
    let safe_app = validate_safe_app_name(raw_app)?;
    imp::launch_app_native(&safe_app)?;
    Ok(safe_app)
}

#[cfg(target_os = "macos")]
pub fn focus_app_named_in(goal: &str) {
    imp::focus_app_named_in(goal)
}

pub fn list_visible_windows(monitors: &[MonitorInfo]) -> Vec<WindowInfo> {
    imp::list_visible_windows(monitors)
}

pub fn focus_window_by_title(query: &str, monitors: &[MonitorInfo]) -> Result<WindowInfo, String> {
    imp::focus_window_by_title(query, monitors)
}

pub fn manage_window(
    title_query: Option<&str>,
    op: &str,
    target_monitor: Option<usize>,
    monitors: &[MonitorInfo],
) -> Result<(String, Option<usize>), String> {
    imp::manage_window(title_query, op, target_monitor, monitors)
}

pub fn set_cursor_pos_virtual(x: i32, y: i32) -> Result<(), String> {
    imp::set_cursor_pos_virtual(x, y)
}

pub fn get_cursor_pos_virtual() -> Result<(i32, i32), String> {
    imp::get_cursor_pos_virtual()
}

pub fn set_last_external_hwnd(hwnd: isize) {
    imp::set_last_external_hwnd(hwnd);
}

pub fn capture_external_foreground() {
    imp::capture_external_foreground();
}

pub fn start_foreground_tracker() {
    imp::start_foreground_tracker();
}

pub fn last_external_hwnd() -> Option<isize> {
    imp::last_external_hwnd()
}

#[cfg(target_os = "windows")]
pub use imp::has_foreground;

pub fn restore_external_foreground() -> bool {
    imp::restore_external_foreground()
}

pub fn external_window_center() -> Option<(i32, i32)> {
    imp::external_window_center()
}

pub fn exclude_window_from_capture(win: &WebviewWindow) -> bool {
    imp::exclude_window_from_capture(win)
}

pub fn set_window_no_activate(win: &WebviewWindow, enable: bool) {
    imp::set_window_no_activate(win, enable);
}

pub fn set_window_bounds_atomic(
    win: &WebviewWindow,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> bool {
    imp::set_window_bounds_atomic(win, x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_single_open_app_a_task_names() {
        let win = |title: &str| WindowInfo {
            hwnd: 1,
            title: title.into(),
            process_id: 0,
            monitor_index: None,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            minimized: false,
            is_foreground: false,
        };
        let open = [
            win("Claude"),
            win("Calculator"),
            win("Google Chrome"),
            win("Notes"),
        ];
        let name = |goal: &str| app_named_in(&open, goal).map(|w| w.title.as_str());
        assert_eq!(
            name("Açık olan Hesap Makinesi'nde 45 + 18 yap"),
            Some("Calculator")
        );
        assert_eq!(name("hesap makinesinde topla"), Some("Calculator"));
        assert_eq!(name("Chrome'da yeni sekme aç"), Some("Google Chrome"));
        assert_eq!(name("Chrome'daki fiyatı Notes'a yaz"), None);
        assert_eq!(name("chromebook fiyatı bul"), None);
        assert_eq!(name("ekranda ne var"), None);
    }
    #[test]
    fn test_validate_safe_open_url_allows_only_http_and_https() {
        assert_eq!(
            validate_safe_open_url("https://www.youtube.com/watch?v=1").unwrap(),
            "https://www.youtube.com/watch?v=1"
        );
        assert_eq!(
            validate_safe_open_url("http://localhost:3000").unwrap(),
            "http://localhost:3000/"
        );

        for bad in [
            "",
            "file:///C:/Windows/System32/cmd.exe",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "cmd:whoami",
            "powershell:calc",
            "ms-msdt:/id",
            "https://example.com\ncalc.exe",
            "https://",
        ] {
            assert!(
                validate_safe_open_url(bad).is_err(),
                "unsafe URL `{bad}` must be rejected"
            );
        }
    }

    #[test]
    fn test_validate_safe_app_name_blocks_shell_metachars() {
        assert_eq!(validate_safe_app_name("  paint ").unwrap(), "paint");
        assert_eq!(
            validate_safe_app_name("Google Chrome").unwrap(),
            "Google Chrome"
        );
        for bad in [
            "",
            "   ",
            "paint && calc.exe",
            "notepad | whoami",
            "paint;rm -rf /",
            "calc`id`",
            "$(whoami)",
            "../cmd.exe",
            "app\necho",
        ] {
            assert!(
                validate_safe_app_name(bad).is_err(),
                "unsafe app name `{bad}` must be rejected"
            );
        }
    }

    #[test]
    fn test_window_matching_and_formatting() {
        let windows = vec![
            WindowInfo {
                hwnd: 101,
                title: "Adsız - Paint".to_string(),
                process_id: 1000,
                monitor_index: Some(0),
                left: 0,
                top: 0,
                width: 1280,
                height: 720,
                minimized: false,
                is_foreground: true,
            },
            WindowInfo {
                hwnd: 102,
                title: "Control Panel\\All Control Panel Items".to_string(),
                process_id: 2000,
                monitor_index: Some(2),
                left: 3840,
                top: 0,
                width: 1100,
                height: 800,
                minimized: false,
                is_foreground: false,
            },
        ];

        assert_eq!(find_matching_window_index(&windows, "paint"), Some(0));
        assert_eq!(
            find_matching_window_index(&windows, "Denetim Masası"),
            Some(1)
        );
        assert_eq!(find_matching_window_index(&windows, "nonexistent"), None);

        let text = format_windows_for_llm(&windows);
        assert!(text.contains("[M0][ACTIVE] \"Adsız - Paint\""));
        assert!(text.contains("[M2] \"Control Panel"));
    }
}
