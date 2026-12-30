use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use super::*;

fn file(name: &str, contents: impl AsRef<[u8]>) -> Value {
    json!({ "name": name, "kind": "", "data": BASE64_STANDARD.encode(contents) })
}

impl Stage {
    /// Where a file lies that came along.
    fn attachment(&self, name: &str) -> String {
        self.path("attachments").join(name).display().to_string()
    }

    /// What is in the folder, in order.
    fn attachments(&self) -> Vec<String> {
        let files = std::fs::read_dir(self.path("attachments")).into_iter().flatten();
        let mut names: Vec<_> = files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    /// What Claude is told when these files come along.
    async fn send(&self, files: Value) -> Value {
        let task = json!({ "brain": claude(""), "files": files });
        self.play(agent("claude-code"), task, true).await.told()
    }
}

impl Chat {
    /// The task as the model reads it.
    fn question(&self) -> String {
        let asked = self.model.asked();
        let messages = asked["messages"].as_array().unwrap();
        messages.iter().rfind(|m| m["role"] == "user").unwrap()["content"].as_str().unwrap().into()
    }
}

#[tokio::test]
async fn an_agent_finds_the_files_of_a_task_in_the_work_folder() {
    let stage = Stage::new();
    let pdf = json!({ "name": "report.pdf", "kind": "application/pdf", "data": "JVBERg==" });
    let list = format!(
        "The user attached these files:\n- {} (application/pdf)\n- {}",
        stage.attachment("report.pdf"),
        stage.attachment("list.txt")
    );
    let files = json!([pdf, file("list.txt", "milk")]);
    assert_eq!(stage.send(files.clone()).await["prompt"], format!("Write a list\n\n{list}"));
    assert_eq!(std::fs::read(stage.attachment("report.pdf")).unwrap(), b"%PDF");

    let mut fake = fake(json!({}));
    fake.task["prompt"] = "".into();
    fake.task["files"] = files;
    assert_eq!(stage.act(fake, true).await.told()["asked"], json!([{ "type": "text", "text": list }]));
    assert_eq!(stage.attachments(), ["list.txt", "report.pdf"]);
}

#[tokio::test]
async fn a_task_without_a_file_makes_no_folder() {
    let stage = Stage::new();
    stage.send(json!([])).await;
    assert!(!stage.path("attachments").exists());
}

#[tokio::test]
async fn a_file_replaces_no_other_one_and_the_same_one_lies_there_once() {
    let stage = Stage::new();
    for contents in ["milk", "eggs", "milk", "eggs", "bread"] {
        stage.send(json!([file("list.txt", contents)])).await;
    }
    assert_eq!(stage.attachments(), ["list-2.txt", "list-3.txt", "list.txt"]);
    assert_eq!(std::fs::read_to_string(stage.attachment("list-2.txt")).unwrap(), "eggs");
}

#[tokio::test]
async fn no_name_leads_out_of_the_folder_or_troubles_a_system() {
    let long = "\u{e4}".repeat(300);
    for (name, wanted) in [
        ("../../list.txt", "list.txt"),
        (r"C:\Windows\win.ini", "win.ini"),
        ("..", "file"),
        ("", "file"),
        (" list.txt. ", "list.txt"),
        ("list.txt:hidden", "list.txt_hidden"),
        ("a\nb?.txt", "a_b_.txt"),
        ("bill\u{202e}fdp.exe", "bill_fdp.exe"),
        ("nul", "_nul"),
        ("Com1 .tar.gz", "_Com1 .tar.gz"),
        ("console.txt", "console.txt"),
        (".env", ".env"),
        ("grün 🦆.txt", "grün 🦆.txt"),
        (&format!("{long}.txt"), &format!("{}.txt", "\u{e4}".repeat(58))),
    ] {
        let stage = Stage::new();
        stage.send(json!([file(name, "milk")])).await;
        assert_eq!(stage.attachments(), [wanted], "{name}");
    }
}

#[tokio::test]
async fn a_file_that_cannot_be_kept_stops_the_task_and_is_named() {
    let stage = Stage::new();
    std::fs::write(stage.path("attachments"), "in the way").unwrap();
    let task = json!({ "brain": claude(""), "files": [file("list.txt", "milk")] });
    let played = stage.play(agent("claude-code"), task, true).await;
    let problem = played.how.unwrap_err();
    assert_eq!((problem.id, &problem.params["file"]), ("notKept", &json!("list.txt")));
    assert!(!problem.text().is_empty() && played.heard.is_empty());
}

#[tokio::test]
async fn a_folder_that_leads_elsewhere_gets_no_files() {
    let (stage, elsewhere) = (Stage::new(), tempfile::tempdir().unwrap());
    crate::paths::link(elsewhere.path(), &stage.path("attachments"));
    let task = json!({ "brain": claude(""), "files": [file("list.txt", "milk")] });
    assert_eq!(stage.play(agent("claude-code"), task, true).await.problem(), "notKept");
    assert_eq!(std::fs::read_dir(elsewhere.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn a_model_reads_what_a_text_file_says_and_where_every_file_lies() {
    let chat = Chat::new().await;
    chat.model.says([say("")]);
    chat.play(json!({ "files": [file("code.md", "```\nmilk\n```"), file("song.mp3", b"ID3\xff")] }), true).await;
    let (code, song) = (chat.stage.attachment("code.md"), chat.stage.attachment("song.mp3"));
    let list = format!("Write a list\n\nThe user attached these files:\n- {code}\n- {song}");
    assert_eq!(chat.question(), format!("{list}\n\ncode.md says:\n````\n```\nmilk\n```\n````"));
}

#[tokio::test]
async fn a_model_reads_the_beginning_of_a_long_text_and_does_not_write_it_back_like_that() {
    let chat = Chat::new().await;
    let long = "\u{e4}".repeat(20_000);
    let write = call("write_file", json!({ "path": "attachments/long.txt", "content": "short" }));
    chat.model.says([write, say("")]);
    chat.play(json!({ "files": [file("short.txt", "milk"), file("long.txt", &long)] }), true).await;
    assert!(chat.model.result().contains("Read the rest"), "{}", chat.model.result());
    let question = chat.question();
    assert!(question.contains("short.txt says:\n```\nmilk\n```"));
    let end = "[These are the characters 0 to 11996 of 20000. Read on from 11996.]\n```";
    assert!(question.ends_with(end), "{}", &question[question.len() - 200..]);
}

#[tokio::test]
async fn miniassistant_gets_the_text_of_a_file_but_no_path_on_this_machine() {
    let mut chat = Chat::new().await;
    chat.brain["client"] = "miniassistant".into();
    chat.model.says([say("")]);
    let before = json!([{ "prompt": "Look", "files": ["old.txt"], "answer": "Honk" }]);
    chat.play(json!({ "before": before, "files": [file("list.txt", "milk"), file("song.mp3", b"ID3\xff")] }), true).await;
    let list = "The user attached these files:\n- list.txt\n- song.mp3, which cannot be passed on to you";
    assert_eq!(chat.question(), format!("Write a list\n\n{list}\n\nlist.txt says:\n```\nmilk\n```"));
    assert_eq!(chat.model.asked()["messages"][1]["content"], "Look\n(Attached files: old.txt)");
    assert!(!chat.stage.path("attachments").exists());
}

#[tokio::test]
async fn a_later_message_knows_the_files_of_the_talk() {
    let stage = Stage::new();
    for contents in ["milk", "eggs"] {
        stage.send(json!([file("list.txt", contents), file("song.mp3", "la")])).await;
    }
    let before = json!([
        { "prompt": "Sing", "files": ["song.mp3"], "answer": "Honk" },
        { "prompt": "", "files": ["list.txt", "gone.txt"], "answer": "No" },
    ]);
    let told = stage.play(agent("claude-code"), json!({ "brain": claude(""), "before": before }), true).await.told();
    let [song, first, last] = ["song.mp3", "list.txt", "list-2.txt"].map(|name| stage.attachment(name));
    let talk = format!(
        "User: Sing\n(Attached files: {song})\nYou: Honk\n\nUser: (Attached files: {first} or a later one up to {last}, gone.txt)\nYou: No\n"
    );
    assert!(told["about"].as_str().unwrap().contains(&talk), "{told}");
}
