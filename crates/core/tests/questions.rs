//! What the panel shows before somebody says yes.

use std::collections::HashMap;

use goose_core::kurbo::Size;
use goose_core::{
    Brain, Effect, Font, Goose, Input, MenuAct, Moment, PanelAct, PanelView, Parcel, Question, Shot, Start, StepEnd, Typesetter, Wish,
};
use serde_json::{Value, json};

struct Ruler;

impl Typesetter for Ruler {
    fn measure(&mut self, _: &str, _: Font, _: f64, _: bool) -> Size {
        Size::new(200., 20.)
    }
}

/// A goose with a task on its way.
fn at_work() -> Goose {
    let mut goose = Goose::new(Start {
        size: Size::new(1920., 1080.),
        settings: serde_json::from_value(json!({ "helper": "goose" })).unwrap(),
        words: include_str!("../../../src/words/en.json").into(),
        moment: Moment { unix: 1e12, midnight: 1e12 - 43_200_000., minute: 720, weekday: 3, month: 3, day: 14, idle: None },
        memory: HashMap::new(),
        letters: Box::new(Ruler),
        real_pointer: false,
        moves_windows: true,
        copies_screen: true,
        can_quit: false,
        demo: false,
        seed: 7,
    });
    let her = goose.reach()[0].center();
    goose.input(Input::Press(her));
    goose.input(Input::Release(her));
    goose.input(Input::Panel(PanelAct::Send(Wish { text: "Tidy up".into(), ..Wish::default() })));
    goose.step(16.);
    goose
}

fn shown(effects: Vec<Effect>) -> PanelView {
    let views = effects.into_iter().rev().find_map(|effect| if let Effect::Panel(view) = effect { view.map(|view| *view) } else { None });
    views.expect("a panel")
}

/// The panels of the next frames.
fn views(goose: &mut Goose, ms: f64) -> Vec<PanelView> {
    let effects = (0..(ms / 16.) as usize).flat_map(|_| goose.step(16.)).collect::<Vec<_>>();
    effects.into_iter().filter_map(|effect| if let Effect::Panel(view) = effect { view.map(|view| *view) } else { None }).collect()
}

fn write(goose: &mut Goose, text: &str) {
    goose.input(Input::Brain(1, Brain::Write(text.into())));
}

fn think(goose: &mut Goose, text: &str) {
    goose.input(Input::Brain(1, Brain::Think(text.into())));
}

#[test]
fn an_answer_grows_while_it_is_written_and_gives_way_to_the_whole_text() {
    let mut goose = at_work();
    write(&mut goose, " It");
    write(&mut goose, " rains.");
    assert_eq!(views(&mut goose, 200.).last().unwrap().draft, "It rains.");
    goose.input(Input::Brain(1, Brain::Say("It rains.".into())));
    let view = shown(goose.step(16.));
    assert_eq!((&view.draft[..], view.log.len()), ("", 1));
    write(&mut goose, "Take a hat.");
    goose.input(Input::Brain(1, Brain::Done(json!({ "text": "Take a hat." }))));
    let view = shown(goose.step(16.));
    assert_eq!((&view.draft[..], &view.result[..]), ("", "Take a hat."));
    assert!(views(&mut goose, 200.).is_empty());
}

#[test]
fn many_pieces_make_few_panels() {
    let mut goose = at_work();
    let mut panels = 0;
    for _ in 0..60 {
        write(&mut goose, "a");
        panels += views(&mut goose, 16.).len();
    }
    assert!((5..=12).contains(&panels), "{panels}");
}

#[test]
fn what_was_written_until_she_was_stopped_stays() {
    let mut goose = at_work();
    write(&mut goose, "First of all, ");
    goose.input(Input::Panel(PanelAct::Stop));
    let view = shown(goose.step(16.));
    assert_eq!(serde_json::to_value(&view.log).unwrap(), json!([{ "kind": "say", "text": "First of all," }]));
    assert!(view.failed && view.draft.is_empty());
}

#[test]
fn thoughts_stay_with_their_answer_in_paragraphs_and_out_of_the_history() {
    let mut goose = at_work();
    think(&mut goose, "Which ");
    think(&mut goose, "room? ");
    assert_eq!(views(&mut goose, 200.).last().unwrap().thoughts, "Which room?");
    goose.input(Input::Brain(1, Brain::Step("7".into(), json!({ "title": "Look" }))));
    think(&mut goose, "This one.");
    goose.input(Input::Brain(1, Brain::Done(json!({ "text": "Tidy." }))));
    let effects = goose.step(16.);
    assert!(!format!("{:?}", effects.iter().find(|e| matches!(e, Effect::Remember(_))).unwrap()).contains("room"));
    assert_eq!(shown(effects).thoughts, "Which room?\n\nThis one.");
    goose.input(Input::Panel(PanelAct::Send(Wish { text: "And now?".into(), ..Wish::default() })));
    assert_eq!(shown(goose.step(16.)).thoughts, "");
}

fn question(action: Value) -> Question {
    let mut goose = at_work();
    goose.input(Input::Brain(1, Brain::Confirm("7".into(), action)));
    shown(goose.step(16.)).confirm.expect("a question in the panel")
}

fn answers(effects: &[Effect]) -> Vec<(&str, bool)> {
    effects.iter().filter_map(|e| if let Effect::Answer { id, ok, .. } = e { Some((id.as_str(), *ok)) } else { None }).collect()
}

#[test]
fn two_questions_at_once_are_asked_one_after_the_other() {
    let ask_twice = |goose: &mut Goose| {
        ask(goose, "7", "Edit");
        ask(goose, "8", "Delete");
        assert_eq!(shown(goose.step(16.)).confirm.unwrap().label, "Edit");
    };
    let mut goose = at_work();
    ask_twice(&mut goose);
    goose.input(Input::Panel(PanelAct::Allow));
    let effects = goose.step(16.);
    assert_eq!(answers(&effects), [("7", true)]);
    assert_eq!(shown(effects).confirm.unwrap().label, "Delete");
    goose.input(Input::Panel(PanelAct::Deny));
    let effects = goose.step(16.);
    assert_eq!(answers(&effects), [("8", false)]);
    assert_eq!(shown(effects).confirm, None);

    let mut goose = at_work();
    ask_twice(&mut goose);
    goose.input(Input::Panel(PanelAct::Trust));
    assert_eq!(answers(&goose.step(16.)), [("7", true), ("8", true)]);
}

/// Takes a step and asks about it.
fn ask(goose: &mut Goose, id: &str, title: &str) {
    goose.input(Input::Brain(1, Brain::Step(id.into(), json!({ "title": title }))));
    goose.input(Input::Brain(1, Brain::Confirm(id.into(), json!({ "title": title }))));
}

fn send(goose: &mut Goose, text: &str) -> Vec<Effect> {
    goose.input(Input::Panel(PanelAct::Send(Wish { text: text.into(), ..Wish::default() })));
    goose.step(16.)
}

fn finish(goose: &mut Goose, text: &str) -> Vec<Effect> {
    goose.input(Input::Brain(1, Brain::Done(json!({ "text": text }))));
    goose.step(16.)
}

/// What was said instead of a yes, by the question it answers.
fn refusals(effects: &[Effect]) -> Vec<(&str, Option<&str>)> {
    effects
        .iter()
        .filter_map(|e| if let Effect::Answer { id, ok: false, instead } = e { Some((id.as_str(), instead.as_deref())) } else { None })
        .collect()
}

#[test]
fn a_text_during_a_question_turns_the_step_down_and_goes_to_the_brain_at_once() {
    let mut goose = at_work();
    ask(&mut goose, "7", "Delete");
    let effects = send(&mut goose, "Only the old ones");
    assert_eq!(refusals(&effects), [("7", Some("Only the old ones"))]);
    let view = shown(effects);
    assert_eq!((view.phase, view.confirm, view.next), ("work", None, None));
    let step = json!({ "kind": "step", "label": "Delete", "status": "skip", "unasked": false });
    assert_eq!(serde_json::to_value(&view.log).unwrap(), json!([step, { "kind": "told", "text": "Only the old ones" }]));
}

#[test]
fn a_text_turns_down_every_question_that_waits_but_not_the_next_one() {
    let mut goose = at_work();
    ask(&mut goose, "7", "Edit");
    ask(&mut goose, "8", "Delete");
    let effects = send(&mut goose, "Make a copy");
    assert_eq!(refusals(&effects), [("7", Some("Make a copy")), ("8", Some("Make a copy"))]);
    assert_eq!(shown(effects).confirm, None);
    ask(&mut goose, "9", "Copy");
    assert_eq!(shown(goose.step(16.)).confirm.unwrap().label, "Copy");
    goose.input(Input::Panel(PanelAct::Allow));
    assert_eq!(answers(&goose.step(16.)), [("9", true)]);
}

#[test]
fn what_was_said_to_a_question_belongs_to_the_task_in_the_history_and_for_the_brain() {
    let mut goose = at_work();
    ask(&mut goose, "7", "Delete");
    send(&mut goose, "Only the old ones");
    let effects = finish(&mut goose, "Tidy.");
    let remembered = effects.iter().find_map(|e| if let Effect::Remember(exchange) = e { Some(&exchange.prompt[..]) } else { None });
    assert_eq!(remembered, Some("Tidy up\nOnly the old ones"));
    let effects = send(&mut goose, "Thanks");
    let before = effects.iter().find_map(|e| if let Effect::Task { before, .. } = e { Some(&before[0].prompt[..]) } else { None });
    assert_eq!(before, Some("Tidy up\nOnly the old ones"));
}

#[test]
fn she_leaves_it_after_a_no_but_not_after_a_better_idea() {
    let last_word = |answer: fn(&mut Goose)| {
        let mut goose = at_work();
        ask(&mut goose, "7", "Delete");
        answer(&mut goose);
        shown(finish(&mut goose, "")).result
    };
    let words: Value = serde_json::from_str(include_str!("../../../src/words/en.json")).unwrap();
    assert_eq!(last_word(|goose| goose.input(Input::Panel(PanelAct::Deny))), words["leftIt"]);
    let suggest = |goose: &mut Goose| {
        send(goose, "Only the old ones");
    };
    assert_eq!(last_word(suggest), words["justDone"]);
}

#[test]
fn a_text_with_pictures_turns_the_step_down_and_follows_as_a_whole_after_the_task() {
    let mut goose = at_work();
    ask(&mut goose, "7", "Delete");
    let shot = Shot { url: "large".into(), small: "small".into() };
    goose.input(Input::Panel(PanelAct::Send(Wish { text: "Only these".into(), pictures: vec![shot], ..Wish::default() })));
    let effects = goose.step(16.);
    assert_eq!(refusals(&effects), [("7", None)]);
    let next = shown(effects).next.unwrap();
    assert_eq!((&next.prompt[..], &next.pictures[..]), ("Only these", &["small".to_string()][..]));
    let effects = finish(&mut goose, "Fine.");
    let follows = |e: &Effect| matches!(e, Effect::Task { prompt, pictures, .. } if prompt == "Only these" && pictures[..] == ["large"]);
    assert!(effects.iter().any(follows));
}

#[test]
fn files_sent_during_a_question_turn_the_step_down_and_wait_together_for_the_end_of_the_task() {
    let mut goose = at_work();
    ask(&mut goose, "7", "Delete");
    let hand = |goose: &mut Goose, text: &str, name: &str| {
        let file = Parcel { name: name.into(), kind: "text/plain".into(), data: "SG9uaw==".into() };
        goose.input(Input::Panel(PanelAct::Send(Wish { text: text.into(), files: vec![file], ..Wish::default() })));
        goose.step(16.)
    };
    assert_eq!(refusals(&hand(&mut goose, "Only these", "old.txt")), [("7", None)]);
    let next = shown(hand(&mut goose, "", "older.txt")).next.unwrap();
    assert_eq!((&next.prompt[..], &next.files[..]), ("Only these", &["old.txt".to_string(), "older.txt".to_string()][..]));
    let effects = finish(&mut goose, "Fine.");
    let follows =
        |e: &Effect| matches!(e, Effect::Task { files, .. } if files.iter().map(|file| &file.name[..]).eq(["old.txt", "older.txt"]));
    assert!(effects.iter().any(follows));
}

#[test]
fn a_question_goes_away_with_its_step() {
    let mut goose = at_work();
    ask(&mut goose, "7", "Edit");
    ask(&mut goose, "8", "Delete");
    goose.input(Input::Brain(1, Brain::StepDone("7".into(), StepEnd { failed: true, unasked: false })));
    assert_eq!(shown(goose.step(16.)).confirm.unwrap().label, "Delete");
    goose.input(Input::Brain(1, Brain::StepDone("8".into(), StepEnd { failed: true, unasked: false })));
    let effects = goose.step(16.);
    assert!(answers(&effects).is_empty());
    assert_eq!(shown(effects).confirm, None);
}

#[test]
fn the_tray_starts_a_new_task_when_the_last_one_is_done() {
    let mut goose = at_work();
    goose.input(Input::Menu(MenuAct::Ask));
    assert!(goose.panel().is_some() && !goose.step(16.).contains(&Effect::StopTask));
    goose.input(Input::Brain(1, Brain::Done(json!({ "text": "Tidy." }))));
    assert_eq!(shown(goose.step(16.)).phase, "done");
    goose.input(Input::Menu(MenuAct::Ask));
    assert_eq!(shown(goose.step(16.)).phase, "ask");
}

#[test]
fn it_names_the_whole_path_and_not_only_the_file() {
    let write = json!({ "tool": "Write", "input": { "file_path": "/etc/cron.d/list.txt", "content": "milk" } });
    assert_eq!(question(write).path.as_deref(), Some("/etc/cron.d/list.txt"));
    let titled = json!({ "title": "Edit", "path": "/etc/hosts", "detail": "x" });
    assert_eq!(question(titled).path.as_deref(), Some("/etc/hosts"));
}

#[test]
fn it_shows_what_goes_away_and_what_comes_for_it() {
    let edit = |old: &str, new: &str| {
        let input = json!({ "file_path": "/etc/hosts", "old_string": old, "new_string": new });
        question(json!({ "tool": "Edit", "input": input })).detail.unwrap()
    };
    assert_eq!(edit("milk\neggs", "bread"), "- milk\n- eggs\n+ bread");
    assert_eq!(edit("eggs", ""), "- eggs");
}

#[test]
fn it_shows_the_whole_address_of_a_page() {
    let url = "https://example.com/?q=secret";
    let fetch = json!({ "tool": "WebFetch", "input": { "url": url } });
    assert_eq!(question(fetch).detail.as_deref(), Some(url));
}

#[test]
fn it_shows_everything_an_unknown_tool_gets() {
    let send = json!({ "tool": "mcp__mail__send", "input": { "to": "someone@example.com" } });
    assert!(question(send).detail.unwrap().contains(r#""to": "someone@example.com""#));
}

#[test]
fn before_a_picture_it_shows_the_wish_and_that_it_can_cost_something() {
    let asked = question(json!({ "tool": "Picture", "input": { "prompt": "A goose in the rain" } }));
    assert_eq!((asked.label.as_str(), asked.detail.as_deref()), ("Painting a picture", Some("A goose in the rain")));
    assert_eq!(asked.note.as_deref(), Some("Most services charge for each picture."));
    assert_eq!(question(json!({ "tool": "Bash", "input": { "command": "ls" } })).note, None);
}

#[test]
fn a_picture_is_shown_and_only_its_name_goes_into_the_history_and_back_to_the_brain() {
    let mut goose = at_work();
    let url = "data:image/png;base64,AA==";
    let news = json!({ "event": "picture", "args": [{ "file": "goose.png", "url": url }] });
    goose.input(Input::Brain(1, serde_json::from_value(news).unwrap()));
    let log = shown(goose.step(16.)).log;
    assert_eq!(json!(log), json!([{ "kind": "picture", "file": "goose.png", "url": url }]));

    let effects = finish(&mut goose, "There.");
    let kept = effects.iter().find_map(|effect| if let Effect::Remember(exchange) = effect { Some(json!(exchange.made)) } else { None });
    assert_eq!(kept, Some(json!([{ "file": "goose.png" }])));

    let effects = send(&mut goose, "Another one");
    let before = effects.iter().find_map(|effect| if let Effect::Task { before, .. } = effect { Some(before) } else { None });
    assert_eq!(before.unwrap()[0].answer, "There.\n[You made the picture goose.png]");
    assert_eq!(json!(shown(effects).earlier[0].made), json!([{ "file": "goose.png", "url": url }]));
}

#[test]
fn a_talk_from_the_history_still_knows_which_pictures_were_made() {
    let mut goose = at_work();
    finish(&mut goose, "Done.");
    let rounds = json!([
        { "at": 1, "prompt": "A goose", "answer": "There.", "made": [{ "file": "goose.png" }] },
        { "at": 2, "talk": 1, "prompt": "A swan", "answer": "Fine.", "made": [{ "file": "swan.png" }] },
    ]);
    goose.input(Input::Panel(serde_json::from_value(json!({ "act": "resume", "talk": 1, "rounds": rounds })).unwrap()));
    let view = shown(goose.step(16.));
    assert_eq!(
        (json!(view.earlier[0].made), json!(view.log)),
        (json!([{ "file": "goose.png" }]), json!([{ "kind": "picture", "file": "swan.png" }]))
    );

    let effects = send(&mut goose, "Both in one");
    let before = effects.iter().find_map(|effect| if let Effect::Task { before, .. } = effect { Some(before) } else { None }).unwrap();
    assert!(before[0].answer.contains("goose.png") && before[1].answer.contains("swan.png"));
}

#[test]
fn what_she_does_in_a_window_is_said_in_words_whichever_way_the_brain_names_it() {
    let input = json!({ "text": "milk", "look": true });
    let typing = question(json!({ "tool": "mcp__knightsight__type", "input": input }));
    assert_eq!((typing.label.as_str(), typing.detail.as_deref()), ("Typing into a window", Some("milk")));
    for title in ["knightsight: type", "knightsight_type", "type (knightsight MCP Server)", "Tool: knightsight/type"] {
        let asked = question(json!({ "title": title, "detail": input.to_string() }));
        assert_eq!((asked.label.as_str(), asked.detail.as_deref()), ("Typing into a window", Some("milk")), "{title}");
    }
    let keys = question(json!({ "title": "knightsight: key", "detail": "keys: ctrl+s" }));
    assert_eq!((keys.label.as_str(), keys.detail.as_deref()), ("Pressing keys in a window", Some("keys: ctrl+s")));
    let click = question(json!({ "tool": "mcp__knightsight__click", "input": { "ref": "e12" } }));
    assert_eq!((click.label.as_str(), click.detail), ("Clicking in a window", None));
}

#[test]
fn before_a_program_starts_the_question_shows_all_of_it() {
    let start = |input: Value| {
        let asked = question(json!({ "tool": "mcp__knightsight__start", "input": input }));
        (asked.label, asked.detail.unwrap())
    };
    let label = "Starting a program".to_owned();
    assert_eq!(start(json!({ "program": "sh", "args": ["-c", "rm notes.txt"] })), (label.clone(), "sh -c rm notes.txt".into()));
    assert_eq!(start(json!({ "program": "gedit" })), (label.clone(), "gedit".into()));
    assert_eq!(start(json!({ "url": "https://example.org/a" })), (label, "https://example.org/a".into()));
}

#[test]
fn a_tool_that_only_mentions_the_windows_keeps_its_own_title() {
    for title in ["Type notes about knightsight", "knightsight: steps", "other: click"] {
        assert_eq!(question(json!({ "title": title, "detail": "x" })).label, title);
    }
}
