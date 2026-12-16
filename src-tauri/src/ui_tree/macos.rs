use std::collections::VecDeque;
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;
use std::time::{Duration, Instant};

use crate::coords::{rect_to_normalized, MonitorBounds};
use crate::ui_tree::{point_in_bounds, redact_sensitive_text, UiElementSummary, UiTreeSnapshot};

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFArrayRef = *const c_void;
type AXUIElementRef = *const c_void;
type AXError = i32;

const K_AX_ERROR_SUCCESS: AXError = 0;
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_AX_VALUE_CGPOINT_TYPE: u32 = 1;
const K_AX_VALUE_CGSIZE_TYPE: u32 = 2;

const MAX_NODES_VISITED: usize = 220;
const MAX_COLLECTED: usize = 60;
const MAX_DEPTH: usize = 9;
const LOOP_DEADLINE_MS: u64 = 380;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: CFTypeRef) -> u8;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementPerformAction(element: AXUIElementRef, action: CFStringRef) -> AXError;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, seconds: f32) -> AXError;
    fn AXUIElementCopyElementAtPosition(
        application: AXUIElementRef,
        x: f32,
        y: f32,
        element: *mut AXUIElementRef,
    ) -> AXError;
    fn AXUIElementGetPid(element: AXUIElementRef, pid: *mut i32) -> AXError;
    fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> AXError;
    fn AXValueGetValue(value: CFTypeRef, value_type: u32, value_ptr: *mut c_void) -> u8;
    fn AXUIElementGetTypeID() -> usize;
    fn AXValueGetTypeID() -> usize;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(
        alloc: CFTypeRef,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: isize,
        encoding: u32,
    ) -> u8;
    fn CFStringGetTypeID() -> usize;
    fn CFArrayGetCount(the_array: CFArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: isize) -> CFTypeRef;
    fn CFArrayGetTypeID() -> usize;
    fn CFBooleanGetValue(boolean: CFTypeRef) -> u8;
    fn CFBooleanGetTypeID() -> usize;
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
    static kCFBooleanTrue: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFDictionaryCreate(
        alloc: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFTypeRef;
}

struct CfOwned(CFTypeRef);

impl CfOwned {
    fn retain(ptr_val: CFTypeRef) -> Option<Self> {
        if ptr_val.is_null() {
            None
        } else {
            unsafe { Some(Self(CFRetain(ptr_val))) }
        }
    }

    fn as_ptr(&self) -> CFTypeRef {
        self.0
    }
}

impl Drop for CfOwned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CFRelease(self.0);
            }
        }
    }
}

fn cf_string(s: &str) -> Option<CfOwned> {
    let cstr = CString::new(s).ok()?;
    let ptr_val =
        unsafe { CFStringCreateWithCString(ptr::null(), cstr.as_ptr(), K_CF_STRING_ENCODING_UTF8) };
    if ptr_val.is_null() {
        None
    } else {
        Some(CfOwned(ptr_val))
    }
}

fn copy_ax_attr(el: AXUIElementRef, attr: &str) -> Option<CfOwned> {
    let key = cf_string(attr)?;
    let mut out: CFTypeRef = ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(el, key.as_ptr(), &mut out) };
    if err == K_AX_ERROR_SUCCESS && !out.is_null() {
        Some(CfOwned(out))
    } else {
        None
    }
}

fn cf_to_string(val: &CfOwned) -> Option<String> {
    unsafe {
        if CFGetTypeID(val.as_ptr()) != CFStringGetTypeID() {
            return None;
        }
        let mut buf = vec![0u8; 512];
        if CFStringGetCString(
            val.as_ptr(),
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
        ) != 0
        {
            let c = CStr::from_ptr(buf.as_ptr() as *const c_char);
            Some(c.to_string_lossy().into_owned())
        } else {
            None
        }
    }
}

fn get_ax_string(el: AXUIElementRef, attr: &str) -> Option<String> {
    let val = copy_ax_attr(el, attr)?;
    cf_to_string(&val)
}

fn get_ax_bool(el: AXUIElementRef, attr: &str) -> Option<bool> {
    let val = copy_ax_attr(el, attr)?;
    unsafe {
        if CFGetTypeID(val.as_ptr()) == CFBooleanGetTypeID() {
            Some(CFBooleanGetValue(val.as_ptr()) != 0)
        } else {
            None
        }
    }
}

fn get_ax_rect(el: AXUIElementRef) -> Option<(i32, i32, i32, i32)> {
    let pos_val = copy_ax_attr(el, "AXPosition")?;
    let size_val = copy_ax_attr(el, "AXSize")?;

    unsafe {
        if CFGetTypeID(pos_val.as_ptr()) != AXValueGetTypeID()
            || CFGetTypeID(size_val.as_ptr()) != AXValueGetTypeID()
        {
            return None;
        }
        let mut pt = CGPoint::default();
        let mut sz = CGSize::default();
        let ok1 = AXValueGetValue(
            pos_val.as_ptr(),
            K_AX_VALUE_CGPOINT_TYPE,
            (&mut pt as *mut CGPoint).cast::<c_void>(),
        );
        let ok2 = AXValueGetValue(
            size_val.as_ptr(),
            K_AX_VALUE_CGSIZE_TYPE,
            (&mut sz as *mut CGSize).cast::<c_void>(),
        );
        if ok1 != 0 && ok2 != 0 && sz.width > 1.0 && sz.height > 1.0 {
            let l = pt.x.round() as i32;
            let t = pt.y.round() as i32;
            let r = (pt.x + sz.width).round() as i32;
            let b = (pt.y + sz.height).round() as i32;
            Some((l, t, r, b))
        } else {
            None
        }
    }
}

fn is_interactive_role(role: &str) -> Option<&'static str> {
    match role {
        "AXImage" => Some("Image"),
        "AXButton" => Some("Button"),
        "AXTextField" => Some("TextField"),
        "AXTextArea" => Some("TextArea"),
        "AXSearchField" => Some("SearchField"),
        "AXComboBox" => Some("ComboBox"),
        "AXCheckBox" => Some("CheckBox"),
        "AXRadioButton" => Some("RadioButton"),
        "AXMenuItem" => Some("MenuItem"),
        "AXMenuButton" => Some("MenuButton"),
        "AXPopUpButton" => Some("PopUpButton"),
        "AXLink" => Some("Link"),
        "AXTab" => Some("Tab"),
        "AXSlider" => Some("Slider"),
        "AXRow" => Some("Row"),
        _ => None,
    }
}

fn focused_application() -> Option<CfOwned> {
    let sys = unsafe { AXUIElementCreateSystemWide() };
    if sys.is_null() {
        return None;
    }
    copy_ax_attr(CfOwned(sys).as_ptr(), "AXFocusedApplication")
}

fn application(pid: i32) -> Option<CfOwned> {
    let app = unsafe { AXUIElementCreateApplication(pid) };
    (!app.is_null()).then_some(CfOwned(app))
}

fn element_pid(el: &CfOwned) -> Option<i32> {
    let mut pid = 0;
    let err = unsafe { AXUIElementGetPid(el.as_ptr(), &mut pid) };
    (err == K_AX_ERROR_SUCCESS && pid > 0).then_some(pid)
}

fn is_own_process(pid: i32) -> bool {
    u32::try_from(pid) == Ok(std::process::id())
}

/// Asks for both permissions a task needs. macOS lists an application under
/// Accessibility and Screen Recording only after it has asked, and shows the
/// dialog only while the permission is missing.
pub fn request_permissions() {
    unsafe {
        let options = CfOwned(CFDictionaryCreate(
            ptr::null(),
            &kAXTrustedCheckOptionPrompt,
            &kCFBooleanTrue,
            1,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        ));
        let accessibility = AXIsProcessTrustedWithOptions(options.as_ptr()) != 0;
        let screen = CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess();
        tracing::info!("macOS permissions: accessibility={accessibility} screen={screen}");
    }
}

pub fn is_trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// The focused application, unless that is OpenDive itself.
pub fn external_focused_pid() -> Option<i32> {
    if unsafe { AXIsProcessTrusted() == 0 } {
        return None;
    }
    element_pid(&focused_application()?).filter(|pid| !is_own_process(*pid))
}

pub fn has_focus(pid: i32) -> bool {
    external_focused_pid() == Some(pid)
}

pub fn request_focus(pid: i32) -> bool {
    let (Some(app), Some(key)) = (application(pid), cf_string("AXFrontmost")) else {
        return false;
    };
    unsafe {
        AXUIElementSetAttributeValue(app.as_ptr(), key.as_ptr(), kCFBooleanTrue)
            == K_AX_ERROR_SUCCESS
    }
}

/// One control of an application window. The element stays live, so its
/// position is read again right before it is used.
pub struct Control {
    element: CfOwned,
    pub role: &'static str,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, PartialEq)]
pub enum Press {
    Done,
    /// The control has no press action, so it needs a real click.
    Unsupported,
    /// The application did not answer. It may or may not have reacted.
    Unclear,
}

impl Control {
    pub fn press(&self) -> Press {
        let Some(action) = cf_string("AXPress") else {
            return Press::Unsupported;
        };
        match unsafe { AXUIElementPerformAction(self.element.as_ptr(), action.as_ptr()) } {
            K_AX_ERROR_SUCCESS => Press::Done,
            // Unsupported attribute, unsupported action, not implemented.
            -25205 | -25206 | -25208 => Press::Unsupported,
            _ => Press::Unclear,
        }
    }

    pub fn center(&self) -> Option<(i32, i32)> {
        let (l, t, r, b) = get_ax_rect(self.element.as_ptr())?;
        Some((l + (r - l) / 2, t + (b - t) / 2))
    }
}

pub struct AppWindow {
    pub title: String,
    /// Left, top, right, bottom in screen points.
    pub rect: (i32, i32, i32, i32),
    pub controls: Vec<Control>,
    pub texts: Vec<String>,
}

/// Reads the front window of one application without bringing it forward.
/// Web pages nest deeply, so this walks further than the planner's snapshot.
pub fn read_window(pid: i32, limit: Duration) -> Result<AppWindow, String> {
    if !is_trusted() {
        return Err("OpenDive has no Accessibility permission.".into());
    }
    if is_own_process(pid) {
        return Err("OpenDive does not control its own window.".into());
    }
    let app = application(pid).ok_or("The application is not running.")?;
    unsafe { AXUIElementSetMessagingTimeout(app.as_ptr(), 1.5) };
    let window = copy_ax_attr(app.as_ptr(), "AXFocusedWindow")
        .or_else(|| copy_ax_attr(app.as_ptr(), "AXMainWindow"))
        .ok_or("The application has no open window.")?;
    let rect = get_ax_rect(window.as_ptr()).ok_or("The window has no position.")?;
    let title =
        redact_sensitive_text(&get_ax_string(window.as_ptr(), "AXTitle").unwrap_or_default());
    let started = Instant::now();
    let (mut controls, mut texts) = (Vec::new(), Vec::new());
    let mut queue = VecDeque::from([(window, 0usize)]);
    let mut visited = 0;
    while let Some((node, depth)) = queue.pop_front() {
        visited += 1;
        if visited > 2500 || controls.len() >= 250 || started.elapsed() > limit {
            break;
        }
        let role = get_ax_string(node.as_ptr(), "AXRole").unwrap_or_default();
        if role == "AXSecureTextField" {
            continue;
        }
        if role == "AXStaticText" && texts.len() < 60 {
            let text: String = get_ax_string(node.as_ptr(), "AXValue")
                .filter(|s| !s.trim().is_empty())
                .or_else(|| get_ax_string(node.as_ptr(), "AXTitle"))
                .unwrap_or_default()
                .chars()
                .filter(|c| !matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}'))
                .collect();
            if !text.trim().is_empty() {
                texts.push(redact_sensitive_text(text.trim()));
            }
        }
        let interactive = is_interactive_role(&role);
        if depth < 45 {
            if let Some(children) = copy_ax_attr(node.as_ptr(), "AXChildren") {
                unsafe {
                    if CFGetTypeID(children.as_ptr()) == CFArrayGetTypeID() {
                        for i in 0..CFArrayGetCount(children.as_ptr()).min(400) {
                            let child = CFArrayGetValueAtIndex(children.as_ptr(), i);
                            if !child.is_null() && CFGetTypeID(child) == AXUIElementGetTypeID() {
                                queue.extend(CfOwned::retain(child).map(|c| (c, depth + 1)));
                            }
                        }
                    }
                }
            }
        }
        if let Some(role) = interactive {
            let name = ["AXTitle", "AXDescription", "AXPlaceholderValue"]
                .iter()
                .find_map(|a| get_ax_string(node.as_ptr(), a).filter(|s| !s.trim().is_empty()))
                .unwrap_or_default();
            controls.push(Control {
                role,
                name: name.trim().to_string(),
                enabled: get_ax_bool(node.as_ptr(), "AXEnabled").unwrap_or(true),
                element: node,
            });
        }
    }
    Ok(AppWindow {
        title,
        rect,
        controls,
        texts,
    })
}

/// Which process owns what is visible at a screen point. Another window, such
/// as a dialog or OpenDive's own orb, may cover the application there.
pub fn pid_at(x: i32, y: i32) -> Option<i32> {
    let sys = CfOwned(unsafe { AXUIElementCreateSystemWide() });
    let mut out: AXUIElementRef = ptr::null();
    let err =
        unsafe { AXUIElementCopyElementAtPosition(sys.as_ptr(), x as f32, y as f32, &mut out) };
    if err != K_AX_ERROR_SUCCESS || out.is_null() {
        return None;
    }
    element_pid(&CfOwned(out))
}

/// The application the task is about. While OpenDive is in front, for example
/// after the user clicks Approve, that is the application used before it.
/// OpenDive must never read its own windows here: WebKit terminates the process
/// when its accessibility tree is queried off the main thread.
fn target_application() -> Option<CfOwned> {
    let focused = focused_application()?;
    match element_pid(&focused) {
        Some(pid) if !is_own_process(pid) => Some(focused),
        Some(_) => {
            let previous = crate::platform_win::last_external_hwnd()?;
            application(i32::try_from(previous).ok()?)
        }
        None => None,
    }
}

pub fn read_ui_tree(bounds: &MonitorBounds) -> UiTreeSnapshot {
    let started = Instant::now();
    let deadline = Duration::from_millis(LOOP_DEADLINE_MS);
    let trusted = unsafe { AXIsProcessTrusted() != 0 };
    if !trusted {
        return UiTreeSnapshot {
            app_id: None,
            window_title: String::new(),
            platform: "macos-ax".to_string(),
            texts: Vec::new(),
            elements: Vec::new(),
            capture_ms: started.elapsed().as_millis() as u64,
            permission_warning: Some(
                "Grant Accessibility permission to OpenDive in System Settings > Privacy & Security > Accessibility."
                    .to_string(),
            ),
        };
    }

    let focused_app = match target_application() {
        Some(app) => app,
        None => {
            return UiTreeSnapshot {
                app_id: None,
                window_title: String::new(),
                platform: "macos-ax".to_string(),
                texts: Vec::new(),
                elements: Vec::new(),
                capture_ms: started.elapsed().as_millis() as u64,
                permission_warning: None,
            };
        }
    };

    let app_id =
        get_ax_string(focused_app.as_ptr(), "AXTitle").filter(|name| !name.trim().is_empty());
    let focused_win = copy_ax_attr(focused_app.as_ptr(), "AXFocusedWindow").unwrap_or(focused_app);
    let window_title =
        redact_sensitive_text(&get_ax_string(focused_win.as_ptr(), "AXTitle").unwrap_or_default());

    let mut elements = Vec::new();
    let mut texts = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back((focused_win, 0usize));
    let mut visited = 0usize;

    while let Some((node, depth)) = queue.pop_front() {
        if visited >= MAX_NODES_VISITED
            || elements.len() >= MAX_COLLECTED
            || started.elapsed() >= deadline
        {
            break;
        }
        visited += 1;

        if depth > 0 {
            if let Some(role_raw) = get_ax_string(node.as_ptr(), "AXRole") {
                if role_raw == "AXSecureTextField" {
                    continue;
                }
                if role_raw == "AXStaticText" && texts.len() < super::MAX_TEXTS {
                    let visible = get_ax_rect(node.as_ptr()).is_some_and(|(l, t, r, b)| {
                        point_in_bounds(l + (r - l) / 2, t + (b - t) / 2, bounds)
                    });
                    let text = get_ax_string(node.as_ptr(), "AXValue")
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| get_ax_string(node.as_ptr(), "AXTitle"))
                        .unwrap_or_default();
                    // Calculator wraps its display in invisible direction marks.
                    let text: String = text
                        .chars()
                        .filter(|c| !matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}'))
                        .collect();
                    if visible && !text.trim().is_empty() {
                        texts.push(redact_sensitive_text(text.trim()));
                    }
                }
                if let Some(role) = is_interactive_role(&role_raw) {
                    if let Some((l, t, r, b)) = get_ax_rect(node.as_ptr()) {
                        let cx = l + (r - l) / 2;
                        let cy = t + (b - t) / 2;
                        if point_in_bounds(cx, cy, bounds) {
                            let raw_name = get_ax_string(node.as_ptr(), "AXTitle")
                                .filter(|s| !s.trim().is_empty())
                                .or_else(|| get_ax_string(node.as_ptr(), "AXDescription"))
                                .or_else(|| get_ax_string(node.as_ptr(), "AXPlaceholderValue"))
                                .unwrap_or_default()
                                .trim()
                                .to_string();
                            let name = redact_sensitive_text(&raw_name);

                            if !name.is_empty()
                                || matches!(
                                    role_raw.as_str(),
                                    "AXTextField" | "AXTextArea" | "AXSearchField"
                                )
                            {
                                let (x, y, w, h) = rect_to_normalized(l, t, r, b, bounds);
                                let enabled =
                                    get_ax_bool(node.as_ptr(), "AXEnabled").unwrap_or(true);
                                let focused =
                                    get_ax_bool(node.as_ptr(), "AXFocused").unwrap_or(false);
                                elements.push(UiElementSummary {
                                    id: elements.len(),
                                    role: role.to_string(),
                                    name,
                                    x,
                                    y,
                                    w,
                                    h,
                                    enabled,
                                    focused,
                                });
                            }
                        }
                    }
                }
            }
        }

        if depth < MAX_DEPTH && started.elapsed() < deadline {
            if let Some(children) = copy_ax_attr(node.as_ptr(), "AXChildren") {
                unsafe {
                    if CFGetTypeID(children.as_ptr()) == CFArrayGetTypeID() {
                        let count = CFArrayGetCount(children.as_ptr()).min(45);
                        for idx in 0..count {
                            let child_ptr = CFArrayGetValueAtIndex(children.as_ptr(), idx);
                            if !child_ptr.is_null()
                                && CFGetTypeID(child_ptr) == AXUIElementGetTypeID()
                            {
                                if let Some(owned) = CfOwned::retain(child_ptr) {
                                    queue.push_back((owned, depth + 1));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    UiTreeSnapshot {
        app_id,
        window_title,
        platform: "macos-ax".to_string(),
        texts,
        elements,
        capture_ms: started.elapsed().as_millis() as u64,
        permission_warning: None,
    }
}

pub fn focused_window_center() -> Option<(i32, i32)> {
    if unsafe { AXIsProcessTrusted() == 0 } {
        return None;
    }
    let app = target_application()?;
    let win = copy_ax_attr(app.as_ptr(), "AXFocusedWindow").unwrap_or(app);
    let (l, t, r, b) = get_ax_rect(win.as_ptr())?;
    Some((l + (r - l) / 2, t + (b - t) / 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_process_is_never_a_target() {
        assert!(is_own_process(std::process::id() as i32));
        assert!(!is_own_process(1));
        assert!(!is_own_process(-1));
        let own = application(std::process::id() as i32).unwrap();
        assert!(element_pid(&own).is_some_and(is_own_process));
        assert!(external_focused_pid().is_none_or(|pid| !is_own_process(pid)));
    }
}
