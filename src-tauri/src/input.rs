use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use enigo::{Axis, Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use serde::{Deserialize, Serialize};

use crate::coords::{interpolate_mouse_path, normalized_to_screen, screen_to_normalized, MonitorBounds, MouseSpeed};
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
}

pub trait InputDriver {
    fn move_mouse_abs(&mut self, x: i32, y: i32) -> Result<(), String>;
    fn cursor_location(&self) -> Result<(i32, i32), String>;
    fn mouse_button(&mut self, button: MouseBtn, dir: PressDir) -> Result<(), String>;
    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String>;
    fn type_text(&mut self, text: &str) -> Result<(), String>;
    fn press_hotkey(&mut self, keys: &[String]) -> Result<(), String>;
}

pub struct EnigoInputDriver {
    enigo: Enigo,
}

impl EnigoInputDriver {
    pub fn new() -> Result<Self, String> {
        let enigo = Enigo::new(&Settings::default())
            .map_err(|e| format!("Failed to initialize OS input driver: {e}"))?;
        Ok(Self { enigo })
    }
}

fn map_key_name(raw: &str) -> Result<Key, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty key name".to_string());
    }
    let lower = trimmed.to_lowercase();
    match lower.as_str() {
        "ctrl" | "control" | "lctrl" => Ok(Key::Control),
        "rctrl" => Ok(Key::RControl),
        "shift" | "lshift" => Ok(Key::Shift),
        "rshift" => Ok(Key::RShift),
        "alt" => Ok(Key::Alt),
        "option" | "opt" => Ok(Key::Option),
        "cmd" | "command" | "meta" | "super" | "win" | "windows" => Ok(Key::Meta),
        "mod" => {
            #[cfg(target_os = "macos")]
            {
                Ok(Key::Meta)
            }
            #[cfg(not(target_os = "macos"))]
            {
                Ok(Key::Control)
            }
        }
        "enter" | "return" => Ok(Key::Return),
        "esc" | "escape" => Ok(Key::Escape),
        "tab" => Ok(Key::Tab),
        "space" | " " => Ok(Key::Space),
        "backspace" | "bksp" => Ok(Key::Backspace),
        "delete" | "del" => Ok(Key::Delete),
        "capslock" => Ok(Key::CapsLock),
        "home" => Ok(Key::Home),
        "end" => Ok(Key::End),
        "pageup" | "pgup" => Ok(Key::PageUp),
        "pagedown" | "pgdn" => Ok(Key::PageDown),
        "up" | "uparrow" | "arrowup" => Ok(Key::UpArrow),
        "down" | "downarrow" | "arrowdown" => Ok(Key::DownArrow),
        "left" | "leftarrow" | "arrowleft" => Ok(Key::LeftArrow),
        "right" | "rightarrow" | "arrowright" => Ok(Key::RightArrow),
        "f1" => Ok(Key::F1),
        "f2" => Ok(Key::F2),
        "f3" => Ok(Key::F3),
        "f4" => Ok(Key::F4),
        "f5" => Ok(Key::F5),
        "f6" => Ok(Key::F6),
        "f7" => Ok(Key::F7),
        "f8" => Ok(Key::F8),
        "f9" => Ok(Key::F9),
        "f10" => Ok(Key::F10),
        "f11" => Ok(Key::F11),
        "f12" => Ok(Key::F12),
        "f13" => Ok(Key::F13),
        "f14" => Ok(Key::F14),
        "f15" => Ok(Key::F15),
        "f16" => Ok(Key::F16),
        "f17" => Ok(Key::F17),
        "f18" => Ok(Key::F18),
        "f19" => Ok(Key::F19),
        "f20" => Ok(Key::F20),
        _ => {
            let mut chars = trimmed.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                Ok(Key::Unicode(c.to_ascii_lowercase()))
            } else {
                Err(format!("Unsupported key: {trimmed}"))
            }
        }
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
        self.enigo
            .move_mouse(x, y, Coordinate::Abs)
            .map_err(|e| e.to_string())
    }

    fn cursor_location(&self) -> Result<(i32, i32), String> {
        self.enigo.location().map_err(|e| e.to_string())
    }

    fn mouse_button(&mut self, button: MouseBtn, dir: PressDir) -> Result<(), String> {
        self.enigo
            .button(to_enigo_btn(button), to_enigo_dir(dir))
            .map_err(|e| e.to_string())
    }

    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String> {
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
        self.enigo.text(text).map_err(|e| e.to_string())
    }

    fn press_hotkey(&mut self, keys: &[String]) -> Result<(), String> {
        let mapped: Vec<Key> = keys
            .iter()
            .map(|k| map_key_name(k))
            .collect::<Result<Vec<_>, _>>()?;
        if mapped.is_empty() {
            return Ok(());
        }

        let (modifiers, final_key) = mapped.split_at(mapped.len() - 1);
        for &m in modifiers {
            self.enigo
                .key(m, Direction::Press)
                .map_err(|e| e.to_string())?;
        }
        let res = self.enigo.key(final_key[0], Direction::Click);
        for &m in modifiers.iter().rev() {
            let _ = self.enigo.key(m, Direction::Release);
        }
        res.map_err(|e| e.to_string())
    }
}

fn smooth_move(
    driver: &mut dyn InputDriver,
    target_nx: u16,
    target_ny: u16,
    bounds: &MonitorBounds,
    speed: MouseSpeed,
    cancel: &AtomicBool,
    step_delay_override_ms: Option<u64>,
    on_event: &mut dyn FnMut(BatchEvent),
) -> Result<bool, String> {
    if cancel.load(Ordering::SeqCst) {
        return Ok(false);
    }

    let start = driver
        .cursor_location()
        .unwrap_or_else(|_| normalized_to_screen(500, 500, bounds));
    let end = normalized_to_screen(target_nx, target_ny, bounds);
    let path = interpolate_mouse_path(start, end, speed);
    let delay = step_delay_override_ms.unwrap_or_else(|| speed.step_delay_ms());

    for (px, py) in path {
        if cancel.load(Ordering::SeqCst) {
            return Ok(false);
        }
        driver.move_mouse_abs(px, py)?;
        let (nx, ny) = screen_to_normalized(px, py, bounds);
        on_event(BatchEvent::CursorMoved { x: nx, y: ny });
        if delay > 0 {
            thread::sleep(Duration::from_millis(delay));
        }
    }

    Ok(true)
}

fn sleep_cancellable(ms: u64, cancel: &AtomicBool, step_delay_override_ms: Option<u64>) -> bool {
    let actual_ms = step_delay_override_ms.unwrap_or(ms);
    if actual_ms == 0 {
        return !cancel.load(Ordering::SeqCst);
    }
    let mut remaining = actual_ms;
    while remaining > 0 {
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        let chunk = remaining.min(20);
        thread::sleep(Duration::from_millis(chunk));
        remaining -= chunk;
    }
    !cancel.load(Ordering::SeqCst)
}

pub fn execute_batch(
    actions: &[AgentAction],
    bounds: &MonitorBounds,
    speed: MouseSpeed,
    cancel: &AtomicBool,
    step_delay_override_ms: Option<u64>,
    driver: &mut dyn InputDriver,
    on_event: &mut dyn FnMut(BatchEvent),
) -> Result<BatchOutcome, String> {
    let mut executed = 0usize;

    for (index, action) in actions.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Ok(BatchOutcome::Cancelled { executed });
        }

        match action {
            AgentAction::Move { x, y } => {
                if !smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    step_delay_override_ms,
                    on_event,
                )? {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
            }
            AgentAction::Click { x, y, button, .. } => {
                if !smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    step_delay_override_ms,
                    on_event,
                )? {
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
                if !smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    step_delay_override_ms,
                    on_event,
                )? {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                driver.mouse_button(MouseBtn::Left, PressDir::Click)?;
                on_event(BatchEvent::Clicked {
                    x: *x,
                    y: *y,
                    button: "left".to_string(),
                });
                if !sleep_cancellable(45, cancel, step_delay_override_ms) {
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
                if !smooth_move(
                    driver,
                    *x,
                    *y,
                    bounds,
                    speed,
                    cancel,
                    step_delay_override_ms,
                    on_event,
                )? {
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
                if !smooth_move(
                    driver,
                    *from_x,
                    *from_y,
                    bounds,
                    speed,
                    cancel,
                    step_delay_override_ms,
                    on_event,
                )? {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                driver.mouse_button(MouseBtn::Left, PressDir::Press)?;
                let moved = smooth_move(
                    driver,
                    *to_x,
                    *to_y,
                    bounds,
                    speed,
                    cancel,
                    step_delay_override_ms,
                    on_event,
                )?;
                // Always release mouse button even if cancelled mid-drag!
                driver.mouse_button(MouseBtn::Left, PressDir::Release)?;
                if !moved {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
                on_event(BatchEvent::Clicked {
                    x: *to_x,
                    y: *to_y,
                    button: "drag_drop".to_string(),
                });
            }
            AgentAction::TypeText { text, submit } => {
                if !text.is_empty() {
                    driver.type_text(text)?;
                }
                if *submit {
                    driver.press_hotkey(&["return".to_string()])?;
                }
            }
            AgentAction::Hotkey { keys } => {
                driver.press_hotkey(keys)?;
            }
            AgentAction::Scroll { x, y, dx, dy } => {
                if let (Some(tx), Some(ty)) = (x, y) {
                    if !smooth_move(
                        driver,
                        *tx,
                        *ty,
                        bounds,
                        speed,
                        cancel,
                        step_delay_override_ms,
                        on_event,
                    )? {
                        return Ok(BatchOutcome::Cancelled { executed });
                    }
                }
                driver.scroll(*dx, *dy)?;
            }
            AgentAction::Wait { ms } => {
                if !sleep_cancellable(*ms, cancel, step_delay_override_ms) {
                    return Ok(BatchOutcome::Cancelled { executed });
                }
            }
            AgentAction::SetOverlayStyle { style } => {
                on_event(BatchEvent::OverlayStyleChanged {
                    style: style.clone(),
                });
            }
            AgentAction::AskConfirm { .. } => {}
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
    }

    struct MockInputDriver {
        pos: (i32, i32),
        calls: Vec<MockCall>,
    }

    impl MockInputDriver {
        fn new(pos: (i32, i32)) -> Self {
            Self {
                pos,
                calls: Vec::new(),
            }
        }
    }

    impl InputDriver for MockInputDriver {
        fn move_mouse_abs(&mut self, x: i32, y: i32) -> Result<(), String> {
            self.pos = (x, y);
            self.calls.push(MockCall::Move(x, y));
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
            self.calls.push(MockCall::Type(text.to_string()));
            Ok(())
        }
        fn press_hotkey(&mut self, keys: &[String]) -> Result<(), String> {
            self.calls.push(MockCall::Hotkey(keys.to_vec()));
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
        assert!(driver.calls.contains(&MockCall::Type("hello".to_string())));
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
    fn test_mid_batch_cancellation_stops_and_releases_drag() {
        let bounds = MonitorBounds::default();
        let cancel = AtomicBool::new(false);
        let mut driver = MockInputDriver::new((0, 0));

        let actions = vec![
            AgentAction::DragDrop {
                from_x: 100,
                from_y: 100,
                to_x: 900,
                to_y: 900,
                label: None,
            },
            AgentAction::TypeText {
                text: "must-not-run".to_string(),
                submit: false,
            },
        ];

        let mut move_count = 0usize;
        let outcome = execute_batch(
            &actions,
            &bounds,
            MouseSpeed::Slow,
            &cancel,
            Some(0),
            &mut driver,
            &mut |ev| {
                if matches!(ev, BatchEvent::CursorMoved { .. }) {
                    move_count += 1;
                    // Cancel after reaching `from` and starting drag toward `to`
                    if move_count > MouseSpeed::Slow.step_count() + 2 {
                        cancel.store(true, Ordering::SeqCst);
                    }
                }
            },
        )
        .expect("cancel cleanly");

        assert_eq!(outcome, BatchOutcome::Cancelled { executed: 0 });
        assert_eq!(
            driver.calls.last(),
            Some(&MockCall::Btn(MouseBtn::Left, PressDir::Release)),
            "drag_drop must always release mouse button on cancellation"
        );
        assert!(!driver
            .calls
            .iter()
            .any(|c| matches!(c, MockCall::Type(_))));
    }

    #[test]
    fn test_key_mapper_cross_platform_variants() {
        assert!(matches!(map_key_name("ctrl"), Ok(Key::Control)));
        assert!(matches!(map_key_name("shift"), Ok(Key::Shift)));
        assert!(matches!(map_key_name("alt"), Ok(Key::Alt)));
        assert!(matches!(map_key_name("cmd"), Ok(Key::Meta)));
        assert!(matches!(map_key_name("enter"), Ok(Key::Return)));
        assert!(matches!(map_key_name("Esc"), Ok(Key::Escape)));
        assert!(matches!(map_key_name("A"), Ok(Key::Unicode('a'))));
        assert!(matches!(map_key_name("f12"), Ok(Key::F12)));
        assert!(map_key_name("unknown_key_xyz").is_err());
    }
}
