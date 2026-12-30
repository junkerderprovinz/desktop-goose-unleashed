use goose_core::{Cue, Effect};
use serde_json::{Value, json};

/// What the page has to do, as the name of a deed and what belongs to it. None if a page cannot do it.
pub fn deed(effect: Effect) -> Option<Value> {
    Some(match effect {
        Effect::Sound(cue) => sound(cue),
        Effect::Change(values) => json!(["change", values]),
        Effect::Menu { at, name, acts } => json!(["menu", { "x": at.x, "y": at.y, "name": name, "acts": acts }]),
        Effect::NoMenu => json!(["noMenu"]),
        Effect::Panel(view) => json!(["panel", view]),
        Effect::OpenSettings => json!(["openSettings"]),
        Effect::AskFront => json!(["askFront"]),
        Effect::MoveWindow { x, .. } => json!(["moveWindow", x]),
        Effect::Haunt => json!(["haunt"]),
        Effect::Agenda { from, to } => json!(["agenda", from, to]),
        Effect::Feeds(feeds) => json!(["feeds", feeds]),
        Effect::Reply { id, feed, to, note } => json!(["reply", id, feed, to, note]),
        Effect::Ideas(like) => json!(["ideas", like]),
        Effect::OpenLink(url) => json!(["openLink", url]),
        Effect::Keep { key, value } => json!(["keep", key, value]),
        Effect::Password(text) => json!(["password", text]),
        Effect::Task { id, prompt, pictures, before, files } => json!(["task", id, prompt, pictures, before, files]),
        Effect::Remember(exchange) => json!(["remember", exchange]),
        Effect::Answer { id, ok, instead } => json!(["answer", id, ok, instead]),
        Effect::StopTask => json!(["stopTask"]),
        Effect::Quit | Effect::Restart | Effect::SetPointer(_) | Effect::StepAside(_) | Effect::AskScreenshot => return None,
    })
}

fn sound(cue: Cue) -> Value {
    match cue {
        Cue::Volume(level) => json!(["volume", level]),
        Cue::Clip { name, level } => json!(["clip", name, level]),
        Cue::Loop { name, level, ease } => json!(["loop", name, level, ease]),
        Cue::Honk { pitch } => json!(["honk", pitch]),
        Cue::Bellow => json!(["bellow"]),
        Cue::Peep => json!(["peep"]),
        Cue::Thump { level } => json!(["thump", level]),
        Cue::Splash => json!(["splash"]),
        Cue::Band { tune, from } => json!(["band", tune, from]),
        Cue::Silence { ease } => json!(["silence", ease]),
    }
}

#[cfg(test)]
mod tests {
    use goose_core::kurbo::Point;
    use goose_core::{MenuAct, PanelView};

    use super::*;

    #[test]
    fn a_deed_carries_what_the_page_needs_for_it() {
        let menu = Effect::Menu { at: Point::new(3., 4.), name: "Lady Honk".into(), acts: vec![MenuAct::Crumbs, MenuAct::Settings] };
        assert_eq!(deed(menu), Some(json!(["menu", { "x": 3., "y": 4., "name": "Lady Honk", "acts": ["crumbs", "settings"] }])));
        let clip = Cue::Clip { name: "paper".into(), level: 0.5 };
        assert_eq!(deed(Effect::Sound(clip)), Some(json!(["clip", "paper", 0.5])));
        let no = Effect::Answer { id: "7".into(), ok: false, instead: Some("Guess it".into()) };
        assert_eq!(deed(no), Some(json!(["answer", "7", false, "Guess it"])));
        assert_eq!(deed(Effect::Panel(None)), Some(json!(["panel", null])));
        let view = PanelView { phase: "ask", wrong_password: true, ..PanelView::default() };
        let told = deed(Effect::Panel(Some(Box::new(view)))).unwrap();
        assert_eq!((&told[1]["phase"], &told[1]["wrongPassword"]), (&json!("ask"), &json!(true)));
    }

    #[test]
    fn nobody_quits_a_web_page() {
        assert_eq!(deed(Effect::Quit), None);
    }
}
