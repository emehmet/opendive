use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[cfg(not(target_os = "windows"))]
use enigo::Coordinate;
use enigo::{Axis, Button, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use serde::{Deserialize, Serialize};

use crate::coords::{
    interpolate_mouse_path, normalized_to_screen, screen_to_normalized, MonitorBounds, MouseSpeed,
};
use crate::keys::{parse_canonical_key, shortcut_key};
use crate::schema::{AgentAction, OverlayStyle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressDir {
    Press,
    Release,
    Click,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BatchEvent {
    CursorMoved { x: u16, y: u16 },
    Clicked { x: u16, y: u16, button: String },
    OverlayStyleChanged { style: OverlayStyle },
    ActionCompleted { index: usize, action_type: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOutcome {
    Completed { executed: usize },
    Cancelled { executed: usize },
    UserTakeover { executed: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MoveStatus {
    Reached,
    Cancelled,
    UserTakeover,
}

#[inline]
fn chebyshev_dist(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

fn check_human_takeover(
    driver: &dyn InputDriver,
    last_injected: Option<(i32, i32)>,
    start: (i32, i32),
    prev_injected: Option<(i32, i32)>,
) -> bool {
    let Some(expected) = last_injected else {
        return false;
    };
    let Ok(actual) = driver.cursor_location() else {
        return false;
    };
    chebyshev_dist(actual, expected) > 55
        && chebyshev_dist(actual, start) > 35
        && prev_injected.is_none_or(|prev| chebyshev_dist(actual, prev) > 35)
}

pub trait InputDriver {
    fn move_mouse_abs(&mut self, x: i32, y: i32) -> Result<(), String>;
    fn cursor_location(&self) -> Result<(i32, i32), String>;
    fn mouse_button(&mut self, button: MouseBtn, dir: PressDir) -> Result<(), String>;
    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String>;
    fn type_text(&mut self, text: &str) -> Result<(), String>;
    fn press_hotkey(&mut self, keys: &[String]) -> Result<(), String>;
    fn open_url(&mut self, url: &str) -> Result<(), String>;
    fn launch_app(&mut self, app: &str) -> Result<(), String>;
}

pub struct EnigoInputDriver {
    enigo: Enigo,
    #[cfg(target_os = "windows")]
    target: isize,
}

impl EnigoInputDriver {
    pub fn new(_hwnd: Option<isize>) -> Result<Self, String> {
        let enigo = Enigo::new(&Settings::default())
            .map_err(|e| format!("Failed to initialize OS input driver: {e}"))?;
        Ok(Self {
            enigo,
            #[cfg(target_os = "windows")]
            target: _hwnd.ok_or("Missing foreground window")?,
        })
    }
    fn verify_focus(&self) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        if !crate::platform_win::has_foreground(self.target) {
            return Err("Lost input focus".into());
        }
        Ok(())
    }
}

fn to_enigo_btn(btn: MouseBtn) -> Button {
    match btn {
        MouseBtn::Left => Button::Left,
        MouseBtn::Right => Button::Right,
        MouseBtn::Middle => Button::Middle,
    }
}

fn to_enigo_dir(dir: PressDir) -> Direction {
    match dir {
        PressDir::Press => Direction::Press,
        PressDir::Release => Direction::Release,
        PressDir::Click => Direction::Click,
    }
}

impl InputDriver for EnigoInputDriver {
    fn move_mouse_abs(&mut self, x: i32, y: i32) -> Result<(), String> {
        self.verify_focus()?;
        #[cfg(target_os = "windows")]
        {
            return crate::platform_win::set_cursor_pos_virtual(x, y);
        }
        #[cfg(not(target_os = "windows"))]
        self.enigo
            .move_mouse(x, y, Coordinate::Abs)
            .map_err(|e| e.to_string())
    }

    fn cursor_location(&self) -> Result<(i32, i32), String> {
        #[cfg(target_os = "windows")]
        {
            return crate::platform_win::get_cursor_pos_virtual();
        }
        #[cfg(not(target_os = "windows"))]
        self.enigo.location().map_err(|e| e.to_string())
    }

    fn mouse_button(&mut self, button: MouseBtn, dir: PressDir) -> Result<(), String> {
        if dir != PressDir::Release {
            self.verify_focus()?;
        }
        self.enigo
            .button(to_enigo_btn(button), to_enigo_dir(dir))
            .map_err(|e| e.to_string())
    }

    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String> {
        self.verify_focus()?;
        if dy != 0 {
            self.enigo
                .scroll(dy, Axis::Vertical)
                .map_err(|e| e.to_string())?;
        }
        if dx != 0 {
            self.enigo
                .scroll(dx, Axis::Horizontal)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn type_text(&mut self, text: &str) -> Result<(), String> {
        self.verify_focus()?;
        self.enigo.text(text).map_err(|e| e.to_string())
    }

    fn press_hotkey(&mut self, keys: &[String]) -> Result<(), String> {
        self.verify_focus()?;
        let canonical: Vec<_> = keys
            .iter()
            .map(|k| parse_canonical_key(k))
            .collect::<Result<Vec<_>, _>>()?;
        if canonical.is_empty() {
            return Ok(());
        }

        let mapped = canonical
            .into_iter()
            .map(shortcut_key)
            .collect::<Result<Vec<Key>, _>>()?;
        let (modifiers, final_key) = mapped.split_at(mapped.len() - 1);
        let mut pressed: Vec<Key> = Vec::with_capacity(modifiers.len());

        for &m in modifiers {
            if let Err(err) = self.enigo.key(m, Direction::Press) {
                for &held in pressed.iter().rev() {
                    let _ = self.enigo.key(held, Direction::Release);
                }
                return Err(err.to_string());
            }
            pressed.push(m);
        }

        let res = self.enigo.key(final_key[0], Direction::Click);
        for &held in pressed.iter().rev() {
            let _ = self.enigo.key(held, Direction::Release);
        }
        res.map_err(|e| e.to_string())
    }

    fn open_url(&mut self, url: &str) -> Result<(), String> {
        crate::platform_win::open_url_native(url).map(|_| ())
    }

    fn launch_app(&mut self, app: &str) -> Result<(), String> {
        crate::platform_win::launch_app_native(app).map(|_| ())
    }
}

#[inline]
fn should_abort(cancel: &AtomicBool, is_autonomous: &AtomicBool) -> bool {
    cancel.load(Ordering::SeqCst) || !is_autonomous.load(Ordering::SeqCst)
}

#[allow(clippy::too_many_arguments)]
fn smooth_move(
    driver: &mut dyn InputDriver,
    target_nx: u16,
    target_ny: u16,
    bounds: &MonitorBounds,
    speed: MouseSpeed,
    cancel: &AtomicBool,
    is_autonomous: &AtomicBool,
    step_delay_override_ms: Option<u64>,
    on_event: &mut dyn FnMut(BatchEvent),
) -> Result<MoveStatus, String> {
    if should_abort(cancel, is_autonomous) {
        return Ok(MoveStatus::Cancelled);
    }

    let start = driver
        .cursor_location()
        .unwrap_or_else(|_| normalized_to_screen(500, 500, bounds));
    let end = normalized_to_screen(target_nx, target_ny, bounds);
    let path = interpolate_mouse_path(start, end, speed);
    let delay = step_delay_override_ms.unwrap_or_else(|| speed.step_delay_ms());

    let mut prev_injected: Option<(i32, i32)> = None;
    let mut last_injected: Option<(i32, i32)> = None;

    for (px, py) in path {
        if should_abort(cancel, is_autonomous) {
            return Ok(MoveStatus::Cancelled);
        }
        if check_human_takeover(driver, last_injected, start, prev_injected) {
            return Ok(MoveStatus::UserTakeover);
        }
        driver.move_mouse_abs(px, py)?;
        prev_injected = last_injected;
        last_injected = Some((px, py));
        let (nx, ny) = screen_to_normalized(px, py, bounds);
        on_event(BatchEvent::CursorMoved { x: nx, y: ny });
        if delay > 0 {
            thread::sleep(Duration::from_millis(delay));
        }
    }

    // Re-check after the final movement/sleep so cancellation or takeover blocks clicks!
    if should_abort(cancel, is_autonomous) {
        return Ok(MoveStatus::Cancelled);
    }
    if check_human_takeover(driver, last_injected, start, prev_injected) {
        return Ok(MoveStatus::UserTakeover);
    }
    Ok(MoveStatus::Reached)
}

fn sleep_cancellable(
    ms: u64,
    cancel: &AtomicBool,
    is_autonomous: &AtomicBool,
    step_delay_override_ms: Option<u64>,
) -> bool {
    let actual_ms = step_delay_override_ms.unwrap_or(ms);
    if actual_ms == 0 {
        return !should_abort(cancel, is_autonomous);
    }
    let mut remaining = actual_ms;
    while remaining > 0 {
        if should_abort(cancel, is_autonomous) {
            return false;
        }
        let chunk = remaining.min(15);
        thread::sleep(Duration::from_millis(chunk));
        remaining -= chunk;
    }
    !should_abort(cancel, is_autonomous)
}

#[allow(clippy::too_many_arguments)]
pub fn execute_batch(
    actions: &[AgentAction],
    bounds: &MonitorBounds,
    speed: MouseSpeed,
    cancel: &AtomicBool,
    is_autonomous: &AtomicBool,
    step_delay_override_ms: Option<u64>,
    driver: &mut dyn InputDriver,
    on_event: &mut dyn FnMut(BatchEvent),
) -> Result<BatchOutcome, String> {
    let mut executed = 0usize;

    for (index, action) in actions.iter().enumerate() {
        if should_abort(cancel, is_autonomous) {
            return Ok(BatchOutcome::Cancelled { executed });
        }

        match action {
            AgentAction::Move { x, y } => {
                match smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    is_autonomous,
                    step_delay_override_ms,
                    on_event,
                )? {
                    MoveStatus::Reached => {}
                    MoveStatus::Cancelled => return Ok(BatchOutcome::Cancelled { executed }),
                    MoveStatus::UserTakeover => return Ok(BatchOutcome::UserTakeover { executed }),
                }
            }
            AgentAction::Click { x, y, button, .. } => {
                match smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    is_autonomous,
                    step_delay_override_ms,
                    on_event,
                )? {
                    MoveStatus::Reached => {}
                    MoveStatus::Cancelled => return Ok(BatchOutcome::Cancelled { executed }),
                    MoveStatus::UserTakeover => return Ok(BatchOutcome::UserTakeover { executed }),
                }
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                let (btn, btn_name) = match button.as_deref().map(str::to_lowercase).as_deref() {
                    Some("right") => (MouseBtn::Right, "right"),
                    Some("middle") => (MouseBtn::Middle, "middle"),
                    _ => (MouseBtn::Left, "left"),
                };
                driver.mouse_button(btn, PressDir::Click)?;
                on_event(BatchEvent::Clicked {
                    x: *x,
                    y: *y,
                    button: btn_name.to_string(),
                });
            }
            AgentAction::DoubleClick { x, y, .. } => {
                match smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    is_autonomous,
                    step_delay_override_ms,
                    on_event,
                )? {
                    MoveStatus::Reached => {}
                    MoveStatus::Cancelled => return Ok(BatchOutcome::Cancelled { executed }),
                    MoveStatus::UserTakeover => return Ok(BatchOutcome::UserTakeover { executed }),
                }
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                driver.mouse_button(MouseBtn::Left, PressDir::Click)?;
                on_event(BatchEvent::Clicked {
                    x: *x,
                    y: *y,
                    button: "left".to_string(),
                });
                if !sleep_cancellable(45, cancel, is_autonomous, step_delay_override_ms) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                driver.mouse_button(MouseBtn::Left, PressDir::Click)?;
                on_event(BatchEvent::Clicked {
                    x: *x,
                    y: *y,
                    button: "double".to_string(),
                });
            }
            AgentAction::RightClick { x, y, .. } => {
                match smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    is_autonomous,
                    step_delay_override_ms,
                    on_event,
                )? {
                    MoveStatus::Reached => {}
                    MoveStatus::Cancelled => return Ok(BatchOutcome::Cancelled { executed }),
                    MoveStatus::UserTakeover => return Ok(BatchOutcome::UserTakeover { executed }),
                }
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                driver.mouse_button(MouseBtn::Right, PressDir::Click)?;
                on_event(BatchEvent::Clicked {
                    x: *x,
                    y: *y,
                    button: "right".to_string(),
                });
            }
            AgentAction::DragDrop {
                from_x,
                from_y,
                to_x,
                to_y,
                ..
            } => {
                match smooth_move(
                    driver,
                    *from_x,
                    *from_y,
                    bounds,
                    speed,
                    cancel,
                    is_autonomous,
                    step_delay_override_ms,
                    on_event,
                )? {
                    MoveStatus::Reached => {}
                    MoveStatus::Cancelled => return Ok(BatchOutcome::Cancelled { executed }),
                    MoveStatus::UserTakeover => return Ok(BatchOutcome::UserTakeover { executed }),
                }
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }

                driver.mouse_button(MouseBtn::Left, PressDir::Press)?;
                let move_res = smooth_move(
                    driver,
                    *to_x,
                    *to_y,
                    bounds,
                    speed,
                    cancel,
                    is_autonomous,
                    step_delay_override_ms,
                    on_event,
                );
                // GUARANTEED release cleanup across Reached, Cancelled, UserTakeover, AND Err paths!
                let release_res = driver.mouse_button(MouseBtn::Left, PressDir::Release);
                match (move_res, release_res) {
                    (Err(e), _) => return Err(e),
                    (Ok(_), Err(e)) => return Err(e),
                    (Ok(MoveStatus::Cancelled), Ok(())) => {
                        return Ok(BatchOutcome::Cancelled { executed })
                    }
                    (Ok(MoveStatus::UserTakeover), Ok(())) => {
                        return Ok(BatchOutcome::UserTakeover { executed })
                    }
                    (Ok(MoveStatus::Reached), Ok(())) => {}
                }
                on_event(BatchEvent::Clicked {
                    x: *to_x,
                    y: *to_y,
                    button: "drag_drop".to_string(),
                });
            }
            AgentAction::DragPath { points, .. } => {
                if points.len() >= 2 {
                    match smooth_move(
                        driver,
                        points[0].x,
                        points[0].y,
                        bounds,
                        speed,
                        cancel,
                        is_autonomous,
                        step_delay_override_ms,
                        on_event,
                    )? {
                        MoveStatus::Reached => {}
                        MoveStatus::Cancelled => return Ok(BatchOutcome::Cancelled { executed }),
                        MoveStatus::UserTakeover => {
                            return Ok(BatchOutcome::UserTakeover { executed })
                        }
                    }
                    if should_abort(cancel, is_autonomous) {
                        return Ok(BatchOutcome::Cancelled { executed });
                    }

                    driver.mouse_button(MouseBtn::Left, PressDir::Press)?;
                    let mut seg_err: Option<String> = None;
                    let mut early_outcome: Option<BatchOutcome> = None;

                    if points.len() > 4 {
                        let drag_start = driver.cursor_location().unwrap_or_else(|_| {
                            normalized_to_screen(points[0].x, points[0].y, bounds)
                        });
                        let mut prev_pt = drag_start;
                        let mut prev_injected: Option<(i32, i32)> = None;
                        let mut last_injected: Option<(i32, i32)> = None;
                        let seg_delay = step_delay_override_ms.unwrap_or(3);

                        'curve: for pt in &points[1..] {
                            let target = normalized_to_screen(pt.x, pt.y, bounds);
                            let mid = ((prev_pt.0 + target.0) / 2, (prev_pt.1 + target.1) / 2);
                            let substeps: Vec<(i32, i32)> = if mid == prev_pt || mid == target {
                                vec![target]
                            } else {
                                vec![mid, target]
                            };

                            for (px, py) in substeps {
                                if should_abort(cancel, is_autonomous) {
                                    early_outcome = Some(BatchOutcome::Cancelled { executed });
                                    break 'curve;
                                }
                                if check_human_takeover(
                                    driver,
                                    last_injected,
                                    drag_start,
                                    prev_injected,
                                ) {
                                    early_outcome = Some(BatchOutcome::UserTakeover { executed });
                                    break 'curve;
                                }
                                match driver.move_mouse_abs(px, py) {
                                    Ok(()) => {
                                        prev_injected = last_injected;
                                        last_injected = Some((px, py));
                                        let (nx, ny) = screen_to_normalized(px, py, bounds);
                                        on_event(BatchEvent::CursorMoved { x: nx, y: ny });
                                        // A drawing app can coalesce several mouse moves in one
                                        // frame. Keep each vertex of a short polyline visible for
                                        // one frame so corners of digits are not cut off.
                                        let delay = if (px, py) == target && points.len() <= 12 {
                                            step_delay_override_ms.unwrap_or(20)
                                        } else {
                                            seg_delay
                                        };
                                        if delay > 0 {
                                            thread::sleep(Duration::from_millis(delay));
                                        }
                                    }
                                    Err(e) => {
                                        seg_err = Some(e);
                                        break 'curve;
                                    }
                                }
                            }
                            prev_pt = target;
                        }
                    } else {
                        for pt in &points[1..] {
                            match smooth_move(
                                driver,
                                pt.x,
                                pt.y,
                                bounds,
                                speed,
                                cancel,
                                is_autonomous,
                                step_delay_override_ms,
                                on_event,
                            ) {
                                Ok(MoveStatus::Reached) => {}
                                Ok(MoveStatus::Cancelled) => {
                                    early_outcome = Some(BatchOutcome::Cancelled { executed });
                                    break;
                                }
                                Ok(MoveStatus::UserTakeover) => {
                                    early_outcome = Some(BatchOutcome::UserTakeover { executed });
                                    break;
                                }
                                Err(e) => {
                                    seg_err = Some(e);
                                    break;
                                }
                            }
                        }
                    }

                    let release_res = driver.mouse_button(MouseBtn::Left, PressDir::Release);
                    if let Some(e) = seg_err {
                        return Err(e);
                    }
                    release_res?;
                    if let Some(early) = early_outcome {
                        return Ok(early);
                    }
                    if let Some(last) = points.last() {
                        on_event(BatchEvent::Clicked {
                            x: last.x,
                            y: last.y,
                            button: "drag_path".to_string(),
                        });
                    }
                }
            }
            AgentAction::TypeText { text, submit } => {
                if !text.is_empty() {
                    if should_abort(cancel, is_autonomous) {
                        return Ok(BatchOutcome::Cancelled { executed });
                    }
                    // Typing must never overwrite the user's clipboard.
                    {
                        let chars: Vec<char> = text.chars().collect();
                        for chunk in chars.chunks(16) {
                            if should_abort(cancel, is_autonomous) {
                                return Ok(BatchOutcome::Cancelled { executed });
                            }
                            let piece: String = chunk.iter().collect();
                            driver.type_text(&piece)?;
                        }
                    }
                }
                if *submit {
                    if should_abort(cancel, is_autonomous) {
                        return Ok(BatchOutcome::Cancelled { executed });
                    }
                    driver.press_hotkey(&["return".to_string()])?;
                }
            }
            AgentAction::Hotkey { keys } => {
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                driver.press_hotkey(keys)?;
            }
            AgentAction::Scroll { x, y, dx, dy } => {
                if let (Some(tx), Some(ty)) = (x, y) {
                    match smooth_move(
                        driver,
                        *tx,
                        *ty,
                        bounds,
                        speed,
                        cancel,
                        is_autonomous,
                        step_delay_override_ms,
                        on_event,
                    )? {
                        MoveStatus::Reached => {}
                        MoveStatus::Cancelled => return Ok(BatchOutcome::Cancelled { executed }),
                        MoveStatus::UserTakeover => {
                            return Ok(BatchOutcome::UserTakeover { executed })
                        }
                    }
                }
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                driver.scroll(*dx, *dy)?;
            }
            AgentAction::Wait { ms } => {
                if !sleep_cancellable(*ms, cancel, is_autonomous, step_delay_override_ms) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
            }
            AgentAction::OpenUrl { url } => {
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                let safe = crate::platform_win::validate_safe_open_url(url)?;
                driver.open_url(&safe)?;
            }
            AgentAction::LaunchApp { app } => {
                if should_abort(cancel, is_autonomous) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                let safe = crate::platform_win::validate_safe_app_name(app)?;
                driver.launch_app(&safe)?;
            }
            AgentAction::SetOverlayStyle { style } => {
                on_event(BatchEvent::OverlayStyleChanged {
                    style: style.clone(),
                });
            }
            AgentAction::DrawClock { .. } => {
                return Err("Clock must be validated before drawing".into())
            }
            AgentAction::ClickElement { .. }
            | AgentAction::SwitchMonitor { .. }
            | AgentAction::FocusWindow { .. }
            | AgentAction::ManageWindow { .. }
            | AgentAction::RunShell { .. }
            | AgentAction::SystemQuery { .. }
            | AgentAction::SystemControl { .. }
            | AgentAction::ClipboardRead
            | AgentAction::ClipboardWrite { .. }
            | AgentAction::AskConfirm { .. } => {}
        }

        executed += 1;
        on_event(BatchEvent::ActionCompleted {
            index,
            action_type: action.action_type_name().to_string(),
        });
    }

    Ok(BatchOutcome::Completed { executed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum MockCall {
        Move(i32, i32),
        Btn(MouseBtn, PressDir),
        Scroll(i32, i32),
        Type(String),
        Hotkey(Vec<String>),
        OpenUrl(String),
        LaunchApp(String),
    }

    struct MockInputDriver {
        pos: (i32, i32),
        calls: Vec<MockCall>,
        fail_on_move_step: Option<usize>,
        cancel_on_move_step: Option<(usize, std::sync::Arc<AtomicBool>)>,
        cancel_on_type_call: Option<(usize, std::sync::Arc<AtomicBool>)>,
        simulate_user_move_on_step: Option<(usize, (i32, i32))>,
        freeze_cursor_at_start: bool,
        move_counter: usize,
        type_counter: usize,
    }

    impl MockInputDriver {
        fn new(pos: (i32, i32)) -> Self {
            Self {
                pos,
                calls: Vec::new(),
                fail_on_move_step: None,
                cancel_on_move_step: None,
                cancel_on_type_call: None,
                simulate_user_move_on_step: None,
                freeze_cursor_at_start: false,
                move_counter: 0,
                type_counter: 0,
            }
        }
    }

    impl InputDriver for MockInputDriver {
        fn move_mouse_abs(&mut self, x: i32, y: i32) -> Result<(), String> {
            self.move_counter += 1;
            if Some(self.move_counter) == self.fail_on_move_step {
                return Err("Simulated move driver error".to_string());
            }
            if !self.freeze_cursor_at_start {
                self.pos = (x, y);
            }
            self.calls.push(MockCall::Move(x, y));
            if let Some((step, new_pos)) = self.simulate_user_move_on_step {
                if self.move_counter == step {
                    self.pos = new_pos;
                }
            }
            if let Some((step, flag)) = &self.cancel_on_move_step {
                if self.move_counter == *step {
                    flag.store(true, Ordering::SeqCst);
                }
            }
            Ok(())
        }
        fn cursor_location(&self) -> Result<(i32, i32), String> {
            Ok(self.pos)
        }
        fn mouse_button(&mut self, button: MouseBtn, dir: PressDir) -> Result<(), String> {
            self.calls.push(MockCall::Btn(button, dir));
            Ok(())
        }
        fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String> {
            self.calls.push(MockCall::Scroll(dx, dy));
            Ok(())
        }
        fn type_text(&mut self, text: &str) -> Result<(), String> {
            self.type_counter += 1;
            self.calls.push(MockCall::Type(text.to_string()));
            if let Some((call_n, flag)) = &self.cancel_on_type_call {
                if self.type_counter == *call_n {
                    flag.store(true, Ordering::SeqCst);
                }
            }
            Ok(())
        }
        fn press_hotkey(&mut self, keys: &[String]) -> Result<(), String> {
            self.calls.push(MockCall::Hotkey(keys.to_vec()));
            Ok(())
        }
        fn open_url(&mut self, url: &str) -> Result<(), String> {
            self.calls.push(MockCall::OpenUrl(url.to_string()));
            Ok(())
        }
        fn launch_app(&mut self, app: &str) -> Result<(), String> {
            self.calls.push(MockCall::LaunchApp(app.to_string()));
            Ok(())
        }
    }

    #[test]
    fn test_execute_batch_all_actions_sequentially() {
        let bounds = MonitorBounds {
            origin_x: 0,
            origin_y: 0,
            width: 1001,
            height: 1001,
            scale_factor: 1.0,
        };
        let cancel = AtomicBool::new(false);
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((0, 0));
        let mut events = Vec::new();

        let actions = vec![
            AgentAction::Move { x: 100, y: 100 },
            AgentAction::Click {
                x: 200,
                y: 200,
                button: None,
                label: None,
            },
            AgentAction::DoubleClick {
                x: 220,
                y: 220,
                label: None,
            },
            AgentAction::RightClick {
                x: 250,
                y: 250,
                label: None,
            },
            AgentAction::DragDrop {
                from_x: 300,
                from_y: 300,
                to_x: 600,
                to_y: 600,
                label: None,
            },
            AgentAction::TypeText {
                text: "hello".to_string(),
                submit: true,
            },
            AgentAction::Hotkey {
                keys: vec!["ctrl".to_string(), "c".to_string()],
            },
            AgentAction::Scroll {
                x: Some(500),
                y: Some(500),
                dx: 0,
                dy: -4,
            },
            AgentAction::Wait { ms: 50 },
            AgentAction::SetOverlayStyle {
                style: OverlayStyle {
                    font_size: Some("xl".to_string()),
                    ..Default::default()
                },
            },
        ];

        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |ev| events.push(ev),
        )
        .expect("batch ok");

        assert_eq!(
            outcome,
            BatchOutcome::Completed {
                executed: actions.len()
            }
        );
        let typed_combined: String = driver
            .calls
            .iter()
            .filter_map(|c| match c {
                MockCall::Type(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(typed_combined, "hello");
        assert!(driver
            .calls
            .contains(&MockCall::Hotkey(vec!["return".to_string()])));
        assert!(driver
            .calls
            .contains(&MockCall::Hotkey(vec!["ctrl".to_string(), "c".to_string()])));
        assert!(driver.calls.contains(&MockCall::Scroll(0, -4)));
        assert!(driver
            .calls
            .contains(&MockCall::Btn(MouseBtn::Left, PressDir::Press)));
        assert!(driver
            .calls
            .contains(&MockCall::Btn(MouseBtn::Left, PressDir::Release)));
        assert!(driver
            .calls
            .contains(&MockCall::Btn(MouseBtn::Right, PressDir::Click)));
        assert!(events
            .iter()
            .any(|e| matches!(e, BatchEvent::OverlayStyleChanged { .. })));
    }

    #[test]
    fn test_type_text_cancel_mid_typing_blocks_submit_enter() {
        // Permanent regression test for Codex fail #1 & Copilot #4
        let bounds = MonitorBounds::default();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((0, 0));
        driver.cancel_on_type_call = Some((1, std::sync::Arc::clone(&cancel)));

        let actions = vec![AgentAction::TypeText {
            text: "secret message".to_string(),
            submit: true,
        }];
        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();

        assert_eq!(outcome, BatchOutcome::Cancelled { executed: 0 });
        assert!(
            !driver
                .calls
                .iter()
                .any(|c| matches!(c, MockCall::Hotkey(_))),
            "Enter must NEVER be sent after cancellation during typing"
        );
    }

    #[test]
    fn test_click_cancel_after_move_blocks_mouse_button() {
        // Permanent regression test for Codex fail #2
        let bounds = MonitorBounds::default();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((0, 0));
        // Trigger cancel on the very last move step of Ultra (step 5)
        driver.cancel_on_move_step = Some((
            MouseSpeed::Ultra.step_count(),
            std::sync::Arc::clone(&cancel),
        ));

        let actions = vec![AgentAction::Click {
            x: 500,
            y: 500,
            button: None,
            label: None,
        }];
        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();

        assert_eq!(outcome, BatchOutcome::Cancelled { executed: 0 });
        assert!(
            !driver
                .calls
                .iter()
                .any(|c| matches!(c, MockCall::Btn(_, _))),
            "click must NEVER fire when cancelled on final move step"
        );
    }

    #[test]
    fn test_drag_drop_driver_error_still_releases_mouse_button() {
        // Permanent regression test for Codex fail #3 & Copilot #8
        let bounds = MonitorBounds::default();
        let cancel = AtomicBool::new(false);
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((0, 0));
        // Ultra has 5 steps to `from`, then error on step 7 during drag toward `to`
        driver.fail_on_move_step = Some(MouseSpeed::Ultra.step_count() + 2);

        let actions = vec![AgentAction::DragDrop {
            from_x: 100,
            from_y: 100,
            to_x: 800,
            to_y: 800,
            label: None,
        }];
        let res = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        );
        assert!(res.is_err());
        assert_eq!(
            driver.calls.last(),
            Some(&MockCall::Btn(MouseBtn::Left, PressDir::Release)),
            "drag_drop must ALWAYS release mouse button even on driver error"
        );
    }

    #[test]
    fn test_switching_to_guide_mode_aborts_batch_before_next_input() {
        // Permanent regression test for P0-02
        let bounds = MonitorBounds::default();
        let cancel = AtomicBool::new(false);
        let autonomous = AtomicBool::new(false); // Switched to Guide Mode!
        let mut driver = MockInputDriver::new((0, 0));

        let actions = vec![AgentAction::Click {
            x: 300,
            y: 300,
            button: None,
            label: None,
        }];
        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(outcome, BatchOutcome::Cancelled { executed: 0 });
        assert!(driver.calls.is_empty());
    }

    #[test]
    fn numbered_clock_executes_as_balanced_strokes_without_other_tools() {
        let actions = crate::clock::paths(500, 500, 155, 10, 10, 16. / 9.).unwrap();
        let mut driver = MockInputDriver::new((0, 0));
        let outcome = execute_batch(
            &actions,
            &MonitorBounds::default(),
            MouseSpeed::Ultra,
            &AtomicBool::new(false),
            &AtomicBool::new(true),
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(
            outcome,
            BatchOutcome::Completed {
                executed: actions.len()
            }
        );
        let mut pressed = false;
        let mut count = 0;
        for call in driver.calls {
            match call {
                MockCall::Btn(MouseBtn::Left, PressDir::Press) => {
                    assert!(!pressed);
                    pressed = true;
                    count += 1;
                }
                MockCall::Btn(MouseBtn::Left, PressDir::Release) => {
                    assert!(pressed);
                    pressed = false;
                }
                MockCall::Move(..) => {}
                other => panic!("Unexpected input {other:?}"),
            }
        }
        assert!(!pressed);
        assert_eq!(count, actions.len());
    }

    #[test]
    fn test_drag_path_continuous_hold_and_guaranteed_release_on_error() {
        use crate::schema::AnnotationPoint;

        let bounds = MonitorBounds::default();
        let cancel = AtomicBool::new(false);
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((0, 0));

        let actions = vec![AgentAction::DragPath {
            points: vec![
                AnnotationPoint { x: 300, y: 300 },
                AnnotationPoint { x: 400, y: 250 },
                AnnotationPoint { x: 500, y: 300 },
                AnnotationPoint { x: 400, y: 350 },
            ],
            label: Some("Circle".to_string()),
        }];

        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(outcome, BatchOutcome::Completed { executed: 1 });
        let presses = driver
            .calls
            .iter()
            .filter(|c| **c == MockCall::Btn(MouseBtn::Left, PressDir::Press))
            .count();
        let releases = driver
            .calls
            .iter()
            .filter(|c| **c == MockCall::Btn(MouseBtn::Left, PressDir::Release))
            .count();
        assert_eq!(
            presses, 1,
            "drag_path must hold left mouse once continuously"
        );
        assert_eq!(releases, 1, "drag_path must release left mouse once at end");

        // Error during 2nd segment must still release left button
        let mut err_driver = MockInputDriver::new((0, 0));
        err_driver.fail_on_move_step = Some(MouseSpeed::Ultra.step_count() + 2);
        let err_res = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut err_driver,
            &mut |_| {},
        );
        assert!(err_res.is_err());
        assert_eq!(
            err_driver.calls.last(),
            Some(&MockCall::Btn(MouseBtn::Left, PressDir::Release)),
            "drag_path must ALWAYS release mouse button on driver error"
        );
    }

    #[test]
    fn test_user_mouse_takeover_yields_batch_without_clicking() {
        let bounds = MonitorBounds::default();
        let cancel = AtomicBool::new(false);
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((0, 0));
        // User physically jerks cursor far away after step 2 of Ultra (4 steps total)
        driver.simulate_user_move_on_step = Some((2, (1750, 950)));

        let actions = vec![AgentAction::Click {
            x: 500,
            y: 500,
            button: None,
            label: Some("Target".to_string()),
        }];
        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();

        assert_eq!(outcome, BatchOutcome::UserTakeover { executed: 0 });
        assert!(
            !driver
                .calls
                .iter()
                .any(|c| matches!(c, MockCall::Btn(_, _))),
            "Click must NEVER fire after user mouse takeover"
        );
    }

    #[test]
    fn test_user_mouse_takeover_during_drag_releases_button() {
        let bounds = MonitorBounds::default();
        let cancel = AtomicBool::new(false);
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((0, 0));
        // Reach `from` (4 Ultra steps), press button, then user takes over on step 6 during drag
        driver.simulate_user_move_on_step = Some((MouseSpeed::Ultra.step_count() + 2, (100, 950)));

        let actions = vec![AgentAction::DragDrop {
            from_x: 100,
            from_y: 100,
            to_x: 800,
            to_y: 800,
            label: None,
        }];
        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Ultra,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();

        assert_eq!(outcome, BatchOutcome::UserTakeover { executed: 0 });
        assert_eq!(
            driver.calls.last(),
            Some(&MockCall::Btn(MouseBtn::Left, PressDir::Release)),
            "DragDrop MUST release left mouse button on UserTakeover"
        );
    }

    #[test]
    fn test_uipi_frozen_cursor_does_not_false_trigger_takeover() {
        let bounds = MonitorBounds::default();
        let cancel = AtomicBool::new(false);
        let autonomous = AtomicBool::new(true);
        let mut driver = MockInputDriver::new((100, 100));
        driver.freeze_cursor_at_start = true;

        let actions = vec![AgentAction::Click {
            x: 800,
            y: 800,
            button: None,
            label: None,
        }];
        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Fast,
            &cancel,
            &autonomous,
            Some(0),
            &mut driver,
            &mut |_| {},
        )
        .unwrap();

        assert_eq!(outcome, BatchOutcome::Completed { executed: 1 });
        assert!(
            driver
                .calls
                .contains(&MockCall::Btn(MouseBtn::Left, PressDir::Click)),
            "UIPI-frozen cursor must NOT false-trigger UserTakeover"
        );
    }
}
