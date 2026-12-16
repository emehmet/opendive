//! Route only explicit, single-purpose photo clicks. Accessible images can
//! have captions instead of button labels. Never infer a target from size alone.
use crate::{
    schema::AgentAction,
    ui_tree::{UiElementSummary, UiTreeSnapshot},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Request {
    instagram: bool,
    index: Option<usize>,
}

pub fn request(goal: &str) -> Option<Request> {
    let lower = goal
        .trim()
        .trim_end_matches(['.', '!'])
        .replace('İ', "i")
        .to_lowercase()
        .replace('’', "'");
    let mut raw = lower.as_str();
    let mut instagram = false;
    for prefix in [
        "instagram'daki ",
        "instagramdaki ",
        "instagram'da ",
        "instagramda ",
        "instagram ",
    ] {
        if let Some(rest) = raw.strip_prefix(prefix) {
            raw = rest;
            instagram = true;
            break;
        }
    }
    if let Some(rest) = raw.strip_suffix(" on instagram") {
        raw = rest;
        instagram = true;
    }
    let noun = if let Some(tr) = raw
        .strip_suffix(" tıkla")
        .or_else(|| raw.strip_suffix(" tikla"))
    {
        tr
    } else {
        let en = raw
            .strip_prefix("click on ")
            .or_else(|| raw.strip_prefix("click "))?;
        en.strip_prefix("the ").unwrap_or(en)
    };
    let mut words = noun.split_whitespace().rev();
    if !matches!(
        words.next()?,
        "fotoğrafa"
            | "fotografa"
            | "fotoğrafı"
            | "fotoğraf"
            | "resme"
            | "görsele"
            | "photo"
            | "picture"
            | "image"
    ) {
        return None;
    }
    let index = match words.next() {
        None => None,
        Some("ilk" | "birinci" | "first" | "1.") => Some(0),
        Some("ikinci" | "second" | "2.") => Some(1),
        Some("üçüncü" | "third" | "3.") => Some(2),
        _ => return None,
    };
    words
        .next()
        .is_none()
        .then_some(Request { instagram, index })
}

fn candidate(el: &UiElementSummary) -> bool {
    if !el.enabled
        || el.w < 70
        || el.h < 90
        || el.x < el.w / 2
        || el.y < el.h / 2
        || u32::from(el.x) + u32::from(el.w) / 2 > 1000
        || u32::from(el.y) + u32::from(el.h) / 2 > 1000
    {
        return false;
    }
    let name = el.name.replace('İ', "i").to_lowercase();
    if name.is_empty()
        || [
            "profile",
            "profil",
            "avatar",
            "story",
            "stories",
            "hikaye",
            "logo",
            "sponsored",
            "sponsorlu",
            "advertisement",
            "reklam",
            "[redacted]",
        ]
        .iter()
        .any(|s| name.contains(s))
    {
        return false;
    }
    let role = el.role.trim_start_matches("AX").to_ascii_lowercase();
    let photo_name = [
        "photo by ",
        "photo of ",
        "may be an image of",
        "fotoğraf",
        "fotoğrafı",
        "resim",
        "image of ",
    ]
    .iter()
    .any(|s| name.contains(s))
        || matches!(name.as_str(), "image" | "picture" | "photo");
    role == "image" || (matches!(role.as_str(), "link" | "hyperlink" | "button") && photo_name)
}

#[derive(Debug, PartialEq)]
pub enum Selection {
    One(usize),
    Ambiguous,
    PageUnavailable,
    Unavailable,
}
impl Request {
    pub fn select(&self, ui: &UiTreeSnapshot) -> Selection {
        let title = ui.window_title.trim().to_ascii_lowercase();
        if [
            "503 service unavailable",
            "http error 503",
            "503 server error",
            "503 temporarily unavailable",
            "503 service temporarily unavailable",
        ]
        .iter()
        .any(|prefix| title.starts_with(prefix))
        {
            return Selection::PageUnavailable;
        }
        if ui.permission_warning.is_some()
            || ui.window_title.is_empty()
            || self.instagram
                && !ui
                    .window_title
                    .replace('İ', "i")
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|s| s == "instagram")
        {
            return Selection::Unavailable;
        }
        let mut photos: Vec<_> = ui.elements.iter().filter(|e| candidate(e)).collect();
        photos.sort_by_key(|e| (e.y, e.x));
        if photos.is_empty() {
            return Selection::Unavailable;
        }
        if photos.len() > 1 && self.index.is_none() {
            return Selection::Ambiguous;
        }
        // Explicit ordinals only make sense for non-overlapping visible items.
        for (i, a) in photos.iter().enumerate() {
            for b in &photos[i + 1..] {
                if a.x.abs_diff(b.x) < (a.w + b.w) / 2 && a.y.abs_diff(b.y) < (a.h + b.h) / 2 {
                    return Selection::Unavailable;
                }
            }
        }
        let mut start = 0;
        while start < photos.len() {
            let top = photos[start].y;
            let len = photos[start..]
                .iter()
                .take_while(|e| e.y.abs_diff(top) < 25)
                .count();
            photos[start..start + len].sort_by_key(|e| e.x);
            start += len;
        }
        photos
            .get(self.index.unwrap_or(0))
            .map(|p| Selection::One(p.id))
            .unwrap_or(Selection::Unavailable)
    }
    pub fn allows(&self, actions: &[AgentAction], ui: &UiTreeSnapshot) -> bool {
        if let [AgentAction::ClickElement { id, .. }] = actions {
            if !ui.elements.iter().any(|e| e.id == *id && candidate(e)) {
                return false;
            }
        }
        matches!(
            actions,
            [] | [AgentAction::Click { button: None, .. }]
                | [AgentAction::ClickElement {
                    button: None,
                    double: false,
                    ..
                }]
        ) || matches!(actions,[AgentAction::Click{button:Some(btn),..}]|[AgentAction::ClickElement{button:Some(btn),double:false,..}] if btn.eq_ignore_ascii_case("left"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page() -> UiTreeSnapshot {
        let photo = |id, x, y| UiElementSummary {
            id,
            x,
            y,
            w: 140,
            h: 200,
            enabled: true,
            focused: false,
            name: "Photo by Ada".into(),
            role: "Image".into(),
        };
        UiTreeSnapshot {
            app_id: None,
            window_title: "Instagram - Google Chrome".into(),
            platform: "test".into(),
            texts: Vec::new(),
            elements: vec![photo(1, 600, 201), photo(2, 300, 205), photo(3, 300, 480)],
            permission_warning: None,
            capture_ms: 0,
        }
    }
    #[test]
    fn chooses_in_visual_order_or_asks_instead_of_guessing() {
        let mut ui = page();
        let req = request("Instagram’da fotoğrafa tıkla!").unwrap();
        assert_eq!(req.select(&ui), Selection::Ambiguous);
        for (cmd, id) in [
            ("ilk fotoğrafa tıkla", 2),
            ("click the second photo on Instagram", 1),
            ("Instagram üçüncü fotoğrafa tıkla", 3),
        ] {
            assert_eq!(request(cmd).unwrap().select(&ui), Selection::One(id));
        }
        ui.elements[0].name = "Profile photo".into();
        ui.elements[2].w = 35;
        assert_eq!(req.select(&ui), Selection::One(2));
        ui.window_title = "Other site".into();
        assert_eq!(req.select(&ui), Selection::Unavailable);
        for cmd in [
            "fotoğrafa tıklama",
            "fotoğrafa tıkla ve beğen",
            "click the photo?",
            "click the profile photo",
            "click photo then post",
        ] {
            assert!(request(cmd).is_none());
        }
        assert!(!req.allows(
            &[AgentAction::DoubleClick {
                x: 100,
                y: 300,
                label: None
            }],
            &ui
        ));
    }

    #[test]
    fn photo_plans_are_single_clicks_or_terminal_messages() {
        use crate::settings::{AgentMode, AppSettings};
        let settings = AppSettings {
            mode: AgentMode::Autonomous,
            language: "tr".into(),
            ..Default::default()
        };
        let plan = |ui: &UiTreeSnapshot, goal| {
            let (route, raw) = crate::decide::local_plan(&settings, goal, ui).unwrap();
            (route, crate::schema::parse_agent_response(&raw).unwrap())
        };
        let mut ui = page();
        let goal = "Instagram fotoğrafa tıkla";
        let (route, ask) = plan(&ui, goal);
        assert_eq!(route, "clarify");
        assert!(ask.done && ask.actions.is_empty());
        let (route, one) = plan(&ui, "ikinci fotoğrafa tıkla");
        assert_eq!(route, "photo");
        assert!(matches!(
            one.actions.as_slice(),
            [AgentAction::ClickElement { id: 1, .. }]
        ));
        let req = request(goal).unwrap();
        assert!(req.allows(&one.actions, &ui));
        ui.elements[0].name = "Beğen".into();
        ui.elements[0].role = "Button".into();
        assert!(!req.allows(&one.actions, &ui));
        ui.window_title = "503 Service Unavailable - Chrome".into();
        let (_, outage) = plan(&ui, goal);
        assert!(outage.done && outage.actions.is_empty() && outage.overlay_text.contains("503"));
    }
}
