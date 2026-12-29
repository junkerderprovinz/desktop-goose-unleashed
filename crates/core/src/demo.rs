//! Three tasks played the way a real agent reports them, questions included, for pages without one.

use serde_json::{Value, json};

use crate::script::next_frame;
use crate::shell::{Brain, StepEnd};
use crate::stage::Id;
use crate::world::Play;

struct Demo {
    play: Play,
    round: Option<Id>,
    steps: u32,
}

impl Demo {
    fn over(&self) -> bool {
        self.play.with(|w| w.round() != self.round)
    }

    fn news(&self, news: Brain) {
        if !self.over() {
            self.play.with(|w| w.news(news));
            self.play.carry_on();
        }
    }

    async fn step(&mut self, tool: &str, input: Value, asks: bool) -> bool {
        self.steps += 1;
        let id = format!("demo-{}", self.steps);
        let action = json!({ "tool": tool, "input": input });
        self.play.wait(600.).await;
        self.news(Brain::Step(id.clone(), action.clone()));
        let mut ok = true;
        if asks {
            self.play.wait(400.).await;
            self.play.with(|w| w.said());
            self.news(Brain::Confirm(id.clone(), action));
            ok = self.answer().await;
        }
        self.play.wait(if ok { 900. } else { 200. }).await;
        self.news(Brain::StepDone(id, StepEnd { failed: !ok, unasked: false }));
        ok
    }

    async fn answer(&self) -> bool {
        while !self.over() {
            if let Some(ok) = self.play.with(|w| w.said()) {
                return ok;
            }
            next_frame().await;
        }
        false
    }

    fn text(&self, key: &str) -> String {
        self.play.with(|w| w.text(&format!("demoText.{key}")))
    }

    async fn shopping(&mut self) -> String {
        let list = json!({ "file_path": "goose-work/shopping-list.txt", "content": "milk\nbread\napples\ncoffee\n" });
        let ok = self.step("Write", list, true).await;
        self.text(if ok { "shoppingDone" } else { "shoppingNo" })
    }

    async fn tidy(&mut self) -> String {
        self.step("Glob", json!({ "pattern": "*" }), false).await;
        self.play.wait(700.).await;
        self.news(Brain::Say(self.text("tidyLook")));
        let archive = "New-Item -ItemType Directory archive; Move-Item screenshot-*.png archive";
        let moved = self.step("PowerShell", json!({ "command": archive }), true).await;
        let deleted = self.step("PowerShell", json!({ "command": "Remove-Item empty.txt" }), true).await;
        let moved = self.text(if moved { "moved" } else { "notMoved" });
        let deleted = self.text(if deleted { "deleted" } else { "notDeleted" });
        self.play.with(|w| w.words.text("demoText.tidyDone", &[("moved", &moved), ("deleted", &deleted)]))
    }
}

pub(crate) async fn play(play: Play, prompt: String) {
    let round = play.with(|w| w.round());
    let mut demo = Demo { play, round, steps: 0 };
    let examples: Vec<_> = demo.play.with(|w| w.words.lines("examples")).into_iter().flatten().collect();
    let about = |example: usize, words: &[&str]| {
        examples.get(example).is_some_and(|e| e.to_lowercase() == prompt) || words.iter().any(|word| prompt.contains(word))
    };
    let text = if about(1, &["einkauf", "shopping", "liste", "list to"]) {
        demo.shopping().await
    } else if about(2, &["räum", "tidy", "clean"]) {
        demo.tidy().await
    } else if about(0, &["liegt", "ordner", "folder", "what is in"]) {
        demo.step("Glob", json!({ "pattern": "*" }), false).await;
        demo.text("list")
    } else {
        demo.text("other")
    };
    demo.play.wait(500.).await;
    demo.news(Brain::Done(json!({ "text": text })));
}
