use tauri::WebviewWindow;
use url::Url;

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
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
        IsWindow, IsWindowVisible, SetForegroundWindow, SetWindowDisplayAffinity,
        SetWindowLongPtrW, GWL_EXSTYLE, SW_SHOWNORMAL, WDA_EXCLUDEFROMCAPTURE, WS_EX_NOACTIVATE,
    };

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
            "explorer" | "dosya gezgini" | "explorer.exe" => "explorer.exe",
            "chrome" | "google chrome" | "chrome.exe" => "chrome",
            "edge" | "microsoft edge" | "msedge" | "msedge.exe" => "msedge",
            "firefox" => "firefox",
            "vscode" | "vs code" | "code" | "visual studio code" => "code",
            "word" | "winword" | "microsoft word" => "winword",
            "excel" | "microsoft excel" => "excel",
            "powerpoint" | "powerpnt" => "powerpnt",
            "spotify" => "spotify",
            "discord" => "discord",
            "settings" | "ayarlar" => "ms-settings:",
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
            Err(format!(
                "Uygulama açılamadı ({safe_app} -> code {code})"
            ))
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

    pub fn restore_external_foreground() -> bool {
        let Some(val) = last_external_hwnd() else {
            return false;
        };
        let hwnd = val as HWND;
        unsafe { SetForegroundWindow(hwnd) != 0 }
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
}

#[cfg(target_os = "macos")]
mod imp {
    use std::process::Command;
    use tauri::WebviewWindow;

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
            "chrome" | "google chrome" => "Google Chrome",
            "edge" | "microsoft edge" => "Microsoft Edge",
            "firefox" => "Firefox",
            "safari" => "Safari",
            "explorer" | "dosya gezgini" | "finder" => "Finder",
            "vscode" | "vs code" | "code" | "visual studio code" => "Visual Studio Code",
            "word" | "winword" | "microsoft word" => "Microsoft Word",
            "excel" | "microsoft excel" => "Microsoft Excel",
            "powerpoint" | "powerpnt" => "Microsoft PowerPoint",
            "spotify" => "Spotify",
            "discord" => "Discord",
            "settings" | "ayarlar" => "System Settings",
            _ => safe_app,
        };
        Command::new("open")
            .arg("-a")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("macOS launch_app failed: {e}"))
    }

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
    pub fn exclude_window_from_capture(win: &WebviewWindow) -> bool {
        win.set_content_protected(true).is_ok()
    }
    pub fn set_window_no_activate(_win: &WebviewWindow, _enable: bool) {}
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod imp {
    use std::process::Command;
    use tauri::WebviewWindow;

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
            "chrome" | "google chrome" => "google-chrome",
            "firefox" => "firefox",
            "vscode" | "vs code" | "code" | "visual studio code" => "code",
            "explorer" | "dosya gezgini" => "xdg-open",
            "spotify" => "spotify",
            _ => safe_app,
        };
        Command::new(target)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Linux launch_app failed: {e}"))
    }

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

pub fn capture_external_foreground() {
    imp::capture_external_foreground();
}

pub fn start_foreground_tracker() {
    imp::start_foreground_tracker();
}

pub fn last_external_hwnd() -> Option<isize> {
    imp::last_external_hwnd()
}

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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(validate_safe_app_name("Google Chrome").unwrap(), "Google Chrome");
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
}
