use enigo::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CanonicalKey {
    Control,
    Shift,
    Alt,
    Meta,
    Return,
    Escape,
    Tab,
    Space,
    Backspace,
    Delete,
    CapsLock,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    F(u8),
    Char(char),
}

impl CanonicalKey {
    pub fn is_modifier(self) -> bool {
        matches!(
            self,
            CanonicalKey::Control | CanonicalKey::Shift | CanonicalKey::Alt | CanonicalKey::Meta
        )
    }

    pub fn display_name(self) -> String {
        match self {
            CanonicalKey::Control => "ctrl".to_string(),
            CanonicalKey::Shift => "shift".to_string(),
            CanonicalKey::Alt => "alt".to_string(),
            CanonicalKey::Meta => "meta".to_string(),
            CanonicalKey::Return => "return".to_string(),
            CanonicalKey::Escape => "escape".to_string(),
            CanonicalKey::Tab => "tab".to_string(),
            CanonicalKey::Space => "space".to_string(),
            CanonicalKey::Backspace => "backspace".to_string(),
            CanonicalKey::Delete => "delete".to_string(),
            CanonicalKey::CapsLock => "capslock".to_string(),
            CanonicalKey::Home => "home".to_string(),
            CanonicalKey::End => "end".to_string(),
            CanonicalKey::PageUp => "pageup".to_string(),
            CanonicalKey::PageDown => "pagedown".to_string(),
            CanonicalKey::Up => "up".to_string(),
            CanonicalKey::Down => "down".to_string(),
            CanonicalKey::Left => "left".to_string(),
            CanonicalKey::Right => "right".to_string(),
            CanonicalKey::F(n) => format!("f{n}"),
            CanonicalKey::Char(c) => c.to_string(),
        }
    }
}

/// Normalizes key names consistently across both `safety.rs` and `input.rs`
/// so alias variants like `lshift+del`, `win+r`, `lctrl+r` can never bypass security checks.
pub fn parse_canonical_key(raw: &str) -> Result<CanonicalKey, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Empty key name".to_string());
    }
    let lower = trimmed.to_lowercase();
    match lower.as_str() {
        "ctrl" | "control" | "lctrl" | "rctrl" | "leftcontrol" | "rightcontrol" => {
            Ok(CanonicalKey::Control)
        }
        "shift" | "lshift" | "rshift" | "leftshift" | "rightshift" => Ok(CanonicalKey::Shift),
        "alt" | "lalt" | "ralt" | "option" | "opt" | "loption" | "roption" => Ok(CanonicalKey::Alt),
        "cmd" | "command" | "lcmd" | "rcmd" | "meta" | "lmeta" | "rmeta" | "super" | "lsuper"
        | "rsuper" | "win" | "windows" | "lwin" | "rwin" => Ok(CanonicalKey::Meta),
        "mod" => {
            #[cfg(target_os = "macos")]
            {
                Ok(CanonicalKey::Meta)
            }
            #[cfg(not(target_os = "macos"))]
            {
                Ok(CanonicalKey::Control)
            }
        }
        "enter" | "return" | "kp_enter" => Ok(CanonicalKey::Return),
        "esc" | "escape" => Ok(CanonicalKey::Escape),
        "tab" => Ok(CanonicalKey::Tab),
        "space" | "spacebar" | " " => Ok(CanonicalKey::Space),
        "backspace" | "bksp" => Ok(CanonicalKey::Backspace),
        "delete" | "del" => Ok(CanonicalKey::Delete),
        "capslock" => Ok(CanonicalKey::CapsLock),
        "home" => Ok(CanonicalKey::Home),
        "end" => Ok(CanonicalKey::End),
        "pageup" | "pgup" => Ok(CanonicalKey::PageUp),
        "pagedown" | "pgdn" => Ok(CanonicalKey::PageDown),
        "up" | "uparrow" | "arrowup" => Ok(CanonicalKey::Up),
        "down" | "downarrow" | "arrowdown" => Ok(CanonicalKey::Down),
        "left" | "leftarrow" | "arrowleft" => Ok(CanonicalKey::Left),
        "right" | "rightarrow" | "arrowright" => Ok(CanonicalKey::Right),
        _ => {
            if let Some(num_str) = lower.strip_prefix('f') {
                if let Ok(n) = num_str.parse::<u8>() {
                    if (1..=20).contains(&n) {
                        return Ok(CanonicalKey::F(n));
                    }
                }
            }
            let mut chars = trimmed.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                Ok(CanonicalKey::Char(c.to_ascii_lowercase()))
            } else {
                Err(format!("Unsupported key: {trimmed}"))
            }
        }
    }
}

/// Key codes of letters, digits and punctuation in the current layout.
#[cfg(target_os = "macos")]
static LAYOUT: std::sync::OnceLock<std::collections::HashMap<char, u16>> =
    std::sync::OnceLock::new();

/// macOS terminates a process that asks for the keyboard layout off the main
/// thread, and input runs on worker threads. So the layout is read once, on the
/// main thread, at startup.
#[cfg(target_os = "macos")]
pub fn learn_layout() {
    LAYOUT.get_or_init(|| {
        "abcdefghijklmnopqrstuvwxyz0123456789-=[];',./`"
            .chars()
            .filter_map(|c| Some((c, u16::try_from(Key::Unicode(c)).ok()?)))
            .collect()
    });
}

/// A shortcut key that can be sent from a worker thread.
pub fn shortcut_key(key: CanonicalKey) -> Result<Key, String> {
    #[cfg(target_os = "macos")]
    if let CanonicalKey::Char(c) = key {
        return LAYOUT
            .get()
            .and_then(|map| map.get(&c))
            .map(|code| Key::Other(u32::from(*code)))
            .ok_or_else(|| format!("No key for \"{c}\" in this keyboard layout."));
    }
    Ok(canonical_to_enigo(key))
}

pub fn canonical_to_enigo(key: CanonicalKey) -> Key {
    match key {
        CanonicalKey::Control => Key::Control,
        CanonicalKey::Shift => Key::Shift,
        CanonicalKey::Alt => Key::Alt,
        CanonicalKey::Meta => Key::Meta,
        CanonicalKey::Return => Key::Return,
        CanonicalKey::Escape => Key::Escape,
        CanonicalKey::Tab => Key::Tab,
        CanonicalKey::Space => Key::Space,
        CanonicalKey::Backspace => Key::Backspace,
        CanonicalKey::Delete => Key::Delete,
        CanonicalKey::CapsLock => Key::CapsLock,
        CanonicalKey::Home => Key::Home,
        CanonicalKey::End => Key::End,
        CanonicalKey::PageUp => Key::PageUp,
        CanonicalKey::PageDown => Key::PageDown,
        CanonicalKey::Up => Key::UpArrow,
        CanonicalKey::Down => Key::DownArrow,
        CanonicalKey::Left => Key::LeftArrow,
        CanonicalKey::Right => Key::RightArrow,
        CanonicalKey::F(1) => Key::F1,
        CanonicalKey::F(2) => Key::F2,
        CanonicalKey::F(3) => Key::F3,
        CanonicalKey::F(4) => Key::F4,
        CanonicalKey::F(5) => Key::F5,
        CanonicalKey::F(6) => Key::F6,
        CanonicalKey::F(7) => Key::F7,
        CanonicalKey::F(8) => Key::F8,
        CanonicalKey::F(9) => Key::F9,
        CanonicalKey::F(10) => Key::F10,
        CanonicalKey::F(11) => Key::F11,
        CanonicalKey::F(12) => Key::F12,
        CanonicalKey::F(13) => Key::F13,
        CanonicalKey::F(14) => Key::F14,
        CanonicalKey::F(15) => Key::F15,
        CanonicalKey::F(16) => Key::F16,
        CanonicalKey::F(17) => Key::F17,
        CanonicalKey::F(18) => Key::F18,
        CanonicalKey::F(19) => Key::F19,
        CanonicalKey::F(20) => Key::F20,
        CanonicalKey::F(_) => Key::Escape,
        CanonicalKey::Char(c) => Key::Unicode(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_aliases_unified() {
        assert_eq!(parse_canonical_key("LShift"), Ok(CanonicalKey::Shift));
        assert_eq!(parse_canonical_key("rctrl"), Ok(CanonicalKey::Control));
        assert_eq!(parse_canonical_key("Win"), Ok(CanonicalKey::Meta));
        assert_eq!(parse_canonical_key("lwin"), Ok(CanonicalKey::Meta));
        assert_eq!(parse_canonical_key("Cmd"), Ok(CanonicalKey::Meta));
        assert_eq!(parse_canonical_key("del"), Ok(CanonicalKey::Delete));
        assert_eq!(parse_canonical_key("option"), Ok(CanonicalKey::Alt));
        assert_eq!(parse_canonical_key("R"), Ok(CanonicalKey::Char('r')));
        assert_eq!(parse_canonical_key("f4"), Ok(CanonicalKey::F(4)));
        assert!(parse_canonical_key("invalid_key_name").is_err());
    }
}
