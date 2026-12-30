//! Pictures from a service of their own.

use std::io::Cursor;

use axum::http::Method;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

use super::*;

/// A picture service that gives the prepared answers, one after the other.
#[derive(Clone, Default)]
struct Studio {
    script: Arc<Mutex<Vec<(u16, Value)>>>,
    asked: Arc<Mutex<Vec<Value>>>,
}

impl Studio {
    async fn answer(State(studio): State<Studio>, method: Method, uri: Uri, headers: HeaderMap, body: String) -> Response {
        if headers.get("authorization").is_some_and(|key| key == "Bearer wrong") {
            return (StatusCode::UNAUTHORIZED, r#"{"error":{"message":"Incorrect key: wrong"}}"#).into_response();
        }
        match (method, uri.path()) {
            (Method::GET, "/v1/models") => json!({ "data": [{ "id": "flux" }, { "id": "chatty" }] }).to_string().into_response(),
            (Method::GET, "/made/1.png") => drawn(ImageFormat::Png, 40, 20).into_response(),
            (Method::POST, "/v1/images/generations") => {
                studio.asked.lock().unwrap().push(from(body.parse().unwrap()));
                let (status, answer) = studio.script.lock().unwrap().remove(0);
                (StatusCode::from_u16(status).unwrap(), answer.to_string()).into_response()
            }
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    }

    async fn start(&self) -> Value {
        let app = Router::new().fallback(Studio::answer).with_state(self.clone());
        json!({ "id": 9, "client": "other", "address": format!("{}/v1", serve(app).await), "model": "flux" })
    }

    fn gives(&self, script: impl IntoIterator<Item = (u16, Value)>) {
        *self.script.lock().unwrap() = script.into_iter().collect();
    }

    fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }
}

fn encoded(picture: DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn drawn(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    encoded(RgbImage::from_pixel(width, height, Rgb([250, 200, 25])).into(), format)
}

fn painted(bytes: &[u8]) -> (u16, Value) {
    (200, json!({ "created": 1, "data": [{ "b64_json": BASE64_STANDARD.encode(bytes) }] }))
}

fn refused(status: u16, message: &str) -> (u16, Value) {
    (status, json!({ "error": { "message": message } }))
}

fn make(prompt: &str) -> Value {
    call("make_picture", json!({ "prompt": prompt }))
}

/// A model that talks, and a service that paints for it.
struct Painting {
    chat: Chat,
    studio: Studio,
    painter: Value,
}

impl Painting {
    async fn new() -> Self {
        let studio = Studio::default();
        Painting { chat: Chat::new().await, painter: studio.start().await, studio }
    }

    async fn play(&self, call: Value, answer: bool) -> Played {
        self.chat.model.says([call, say("There.")]);
        self.chat.play(json!({ "painter": self.painter }), answer).await
    }

    fn files(&self) -> Vec<String> {
        files(&self.chat.stage)
    }
}

fn files(stage: &Stage) -> Vec<String> {
    let mut names: Vec<_> =
        std::fs::read_dir(stage.dir()).unwrap().map(|file| file.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// The pictures that were shown, each with its file and the picture itself.
fn shown(played: &Played) -> Vec<(String, DynamicImage)> {
    let made = played.heard.iter().map(|event| json!(event)).filter(|event| event["event"] == "picture");
    made.map(|event| {
        let made = &event["args"][0];
        let (_, data) = made["url"].as_str().unwrap().split_once(";base64,").unwrap();
        let picture = image::load_from_memory(&BASE64_STANDARD.decode(data).unwrap()).unwrap();
        (made["file"].as_str().unwrap().into(), picture)
    })
    .collect()
}

#[tokio::test]
async fn a_picture_is_painted_after_a_yes_saved_and_shown() {
    let painting = Painting::new().await;
    let picture = drawn(ImageFormat::Png, 1600, 800);
    painting.studio.gives([painted(&picture)]);
    let played = painting.play(make("A goose with a bowler hat, in oil"), true).await;
    assert_eq!((played.asked(), &played.how), (1, &Ok("There.".into())));
    let question = played.heard.iter().map(|event| json!(event)).find(|event| event["event"] == "confirm").unwrap();
    assert_eq!(question["args"][1], json!({ "tool": "Picture", "input": { "prompt": "A goose with a bowler hat, in oil" } }));

    let file = "a-goose-with-a-bowler-hat.png";
    assert_eq!(std::fs::read(painting.chat.stage.path(file)).unwrap(), picture);
    let shown = shown(&played);
    assert_eq!((shown.len(), &shown[0].0[..]), (1, file));
    assert_eq!((shown[0].1.width(), shown[0].1.height()), (800, 400), "the bubble gets a smaller one");
    let result = painting.chat.model.result();
    assert!(result.contains(file) && !result.contains("base64"), "{result}");
    assert_eq!(painting.studio.asked()[0]["model"], "flux");
}

#[tokio::test]
async fn nothing_is_painted_after_a_no_and_no_question_comes_off_the_leash() {
    let painting = Painting::new().await;
    let played = painting.play(make("A goose"), false).await;
    assert_eq!((played.asked(), painting.studio.asked().len(), painting.files().len()), (1, 0, 0));

    painting.studio.gives([painted(&drawn(ImageFormat::Png, 8, 8))]);
    painting.chat.model.says([make("A goose"), say("There.")]);
    let free = json!({ "painter": painting.painter, "ask": "never" });
    assert_eq!(painting.chat.play(free, false).await.asked(), 0);
    assert_eq!(painting.files(), ["a-goose.png"]);
}

#[tokio::test]
async fn a_brain_is_offered_the_brush_only_when_a_service_paints() {
    let painting = Painting::new().await;
    let offered = async |task: Value| {
        painting.chat.model.says([say("")]);
        painting.chat.play(task, true).await;
        let tools = painting.chat.model.asked()["tools"].to_string();
        (tools.contains("make_picture"), painting.chat.model.instructions().contains("make_picture"))
    };
    assert_eq!(offered(json!({})).await, (false, false));
    assert_eq!(offered(json!({ "painter": null })).await, (false, false));
    assert_eq!(offered(json!({ "painter": painting.painter })).await, (true, true));
}

#[tokio::test]
async fn a_file_that_is_there_already_stays_and_the_ending_follows_the_picture() {
    let painting = Painting::new().await;
    std::fs::write(painting.chat.stage.path("goose.jpg"), "mine").unwrap();
    for format in [ImageFormat::Jpeg, ImageFormat::Jpeg, ImageFormat::WebP] {
        painting.studio.gives([painted(&drawn(format, 8, 8))]);
        painting.play(make("../Goose!"), true).await;
    }
    assert_eq!(painting.files(), ["goose-2.jpg", "goose-3.jpg", "goose.jpg", "goose.webp"]);
    assert_eq!(std::fs::read_to_string(painting.chat.stage.path("goose.jpg")).unwrap(), "mine");
}

#[tokio::test]
async fn a_picture_one_can_see_through_stays_that_way_in_the_bubble() {
    let painting = Painting::new().await;
    let clear = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0]));
    painting.studio.gives([painted(&encoded(clear.into(), ImageFormat::Png))]);
    let played = painting.play(make("Nothing"), true).await;
    assert!(shown(&played)[0].1.color().has_alpha());
}

#[tokio::test]
async fn what_a_service_does_not_know_is_left_out_the_next_time() {
    let painting = Painting::new().await;
    painting.studio.gives([
        refused(400, "Unknown parameter: 'response_format'."),
        refused(422, "size must be one of 512x512"),
        painted(&drawn(ImageFormat::Png, 8, 8)),
    ]);
    painting.play(call("make_picture", json!({ "prompt": "Goose", "shape": "landscape" })), true).await;
    let asked = painting.studio.asked();
    assert_eq!(asked[0], json!({ "model": "flux", "prompt": "Goose", "response_format": "b64_json", "size": "1536x1024" }));
    assert_eq!(asked[2], json!({ "model": "flux", "prompt": "Goose" }));
    assert_eq!(painting.files(), ["goose.png"]);
}

#[tokio::test]
async fn a_link_is_followed_to_the_service_itself_and_nowhere_else() {
    let painting = Painting::new().await;
    let link = |url: String| (200, json!({ "data": [{ "url": url }] }));
    let own = painting.painter["address"].as_str().unwrap().replace("/v1", "/made/1.png");
    painting.studio.gives([link(own)]);
    painting.play(make("Goose"), true).await;
    assert_eq!(painting.files(), ["goose.png"]);

    let stranger = Studio::default().start().await["address"].as_str().unwrap().replace("/v1", "/made/1.png");
    painting.studio.gives([link(stranger)]);
    painting.play(make("Goose"), true).await;
    assert_eq!(painting.files(), ["goose.png"]);
    assert!(painting.chat.model.result().contains("another server"), "{}", painting.chat.model.result());
}

#[tokio::test]
async fn a_model_hears_in_a_sentence_why_there_is_no_picture() {
    let painting = Painting::new().await;
    for (answer, reason) in [
        (refused(400, "Your request was rejected by the safety system."), "rejected by the safety system"),
        (refused(404, "The model flux does not exist"), "The model flux does not exist"),
        ((500, json!("")), "error 500"),
        ((200, json!({ "error": { "message": "no credit" } })), "no credit"),
        ((200, json!({ "data": [] })), "without a picture"),
        (painted(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), "PNG, JPEG or WebP"),
        (painted(&drawn(ImageFormat::Png, 8, 8)[..40]), "cannot be opened"),
    ] {
        painting.studio.gives([answer]);
        let played = painting.play(make("Goose"), true).await;
        let result = painting.chat.model.result();
        assert!(result.contains(reason), "{result}");
        assert_eq!(played.last()["args"][1]["failed"], true);
        assert!(shown(&played).is_empty() && painting.files().is_empty());
    }
}

#[tokio::test]
async fn a_wrong_key_is_named_but_not_told_to_the_model() {
    let mut painting = Painting::new().await;
    painting.painter["key"] = "wrong".into();
    painting.play(make("Goose"), true).await;
    let result = painting.chat.model.result();
    assert!(result.contains("does not accept the key") && !result.contains("wrong"), "{result}");
    painting.painter["address"] = "http://127.0.0.1:1/?key=sesame".into();
    painting.play(make("Goose"), true).await;
    let result = painting.chat.model.result();
    assert!(result.contains("does not answer") && !result.contains("sesame"), "{result}");
}

#[tokio::test]
async fn the_key_of_the_service_comes_from_the_safe_and_only_when_it_paints() {
    let mut painting = Painting::new().await;
    painting.chat.stage.host = Host::server(Keys::with([("9", "wrong")]));
    painting.play(make("Goose"), true).await;
    assert!(painting.chat.model.result().contains("does not accept the key"));

    painting.chat.stage.host = Host::server(Locked);
    painting.chat.brain["key"] = "sesame".into();
    painting.chat.model.says([say("Honk.")]);
    assert_eq!(painting.chat.play(json!({ "painter": painting.painter }), true).await.how, Ok("Honk.".into()));
}

#[tokio::test]
async fn a_picture_that_never_ends_is_too_large() {
    let endless = Router::new().fallback(async || {
        let piece = vec![b'a'; 1 << 20];
        Body::from_stream(futures_util::stream::repeat_with(move || Ok::<_, io::Error>(piece.clone())))
    });
    let mut painting = Painting::new().await;
    painting.painter["address"] = serve(endless).await.into();
    painting.play(make("Goose"), true).await;
    assert!(painting.chat.model.result().contains("larger than"), "{}", painting.chat.model.result());
}

/// A service that has begun to paint and never gets done, and whether somebody still waits for it.
async fn slow_studio() -> (Value, Arc<Mutex<&'static str>>) {
    struct Gone(Arc<Mutex<&'static str>>);
    impl Drop for Gone {
        fn drop(&mut self) {
            *self.0.lock().unwrap() = "gone";
        }
    }
    let state = Arc::new(Mutex::new("idle"));
    let seen = state.clone();
    let app = Router::new().fallback(async move || {
        *seen.lock().unwrap() = "waits";
        let _gone = Gone(seen);
        std::future::pending::<()>().await;
    });
    (json!({ "client": "other", "address": serve(app).await, "model": "flux" }), state)
}

async fn becomes(state: &Mutex<&'static str>, wanted: &str) {
    for _ in 0..200 {
        if *state.lock().unwrap() == wanted {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never {wanted}");
}

/// Says yes to everything until the service paints, and then stops the task.
async fn stops_in_the_middle(stage: &Stage, agent: Agent, mut task: Value) {
    let (painter, state) = slow_studio().await;
    task["painter"] = painter;
    let task = Task { folder: stage.dir().into(), prompt: "Paint".into(), ..from(task) };
    let mut job = work_with(agent, task, &stage.host);
    let begun = async {
        while let Some(event) = job.next().await {
            if let Event::Confirm(id, _) = event {
                job.answer(&id, Verdict::Yes);
            }
        }
    };
    tokio::select! {
        () = begun => panic!("the task ended by itself"),
        () = becomes(&state, "waits") => {}
    }
    drop(job);
    becomes(&state, "gone").await;
}

#[tokio::test]
async fn a_stopped_task_no_longer_waits_for_its_picture() {
    let chat = Chat::new().await;
    chat.model.says([make("Goose")]);
    stops_in_the_middle(&chat.stage, agent("ollama"), json!({ "brain": chat.brain })).await;
    stops_in_the_middle(&workshop(), agent("claude-code"), json!({ "brain": claude(" --paints") })).await;
}

/// A computer where an agent reaches the brush of the goose through a small program.
fn workshop() -> Stage {
    let relay = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/relay.mjs");
    let host = Host::server(Keys::default()).with_relay("node".into(), vec![relay.display().to_string()]);
    Stage { host, ..Stage::new() }
}

/// What an agent got back from the tool.
fn given(played: &Played) -> (String, bool) {
    let given = &played.told()["painted"];
    (given["content"][0]["text"].as_str().unwrap_or_default().into(), given["isError"] == true)
}

#[tokio::test]
async fn agents_paint_with_the_same_brush_and_one_question() {
    let studio = Studio::default();
    let painter = studio.start().await;
    let stage = workshop();
    for (agent, mut task) in [(agent("claude-code"), json!({ "brain": claude(" --paints") })), {
        let Fake { agent, task } = fake(json!({ "paints": "goose: make_picture" }));
        (agent, task)
    }] {
        task["painter"] = painter.clone();
        studio.gives([painted(&drawn(ImageFormat::Png, 8, 8))]);
        let played = stage.play(agent, task, true).await;
        let questions: Vec<_> = played.heard.iter().map(|event| json!(event)).filter(|event| event["event"] == "confirm").collect();
        assert_eq!(questions.len(), 1, "{questions:?}");
        assert_eq!(questions[0]["args"][1], json!({ "tool": "Picture", "input": { "prompt": "Goose" } }));
        assert_eq!(shown(&played).len(), 1);
        let (text, failed) = given(&played);
        assert!(text.contains(".png") && !failed, "{text}");
        assert_eq!(played.last()["args"][1], json!({ "failed": false, "unasked": false }));
    }
    assert_eq!(files(&stage).iter().filter(|file| file.ends_with(".png")).count(), 2);
}

#[tokio::test]
async fn an_agent_hears_of_a_no_and_of_what_the_user_wants_instead() {
    let painter = Studio::default().start().await;
    let stage = workshop();
    let task = json!({ "brain": claude(" --paints"), "painter": painter });
    let (text, failed) = given(&stage.play(agent("claude-code"), task.clone(), false).await);
    assert!(text.contains("declined") && failed, "{text}");
    let played = stage.play_with(agent("claude-code"), task, |job, id| job.answer(id, instead("A swan"))).await;
    assert!(given(&played).0.ends_with("A swan"));
}

#[tokio::test]
async fn an_agent_finds_the_brush_among_its_tools_only_when_a_service_paints() {
    let stage = workshop();
    let servers = async |painter: Value| {
        let mut fake = fake(json!({})).tools(json!([{ "client": "server", "name": "goose", "address": "http://notes/mcp" }]));
        fake.task["painter"] = painter;
        let told = stage.act(fake, true).await.told();
        told["servers"].as_array().unwrap().iter().map(|server| server["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(servers(json!(null)).await, ["goose"]);
    assert_eq!(servers(json!({ "client": "other", "address": "http://127.0.0.1:1" })).await, ["goose", "goose-2"]);
}

#[tokio::test]
async fn a_command_that_only_sounds_like_a_picture_is_asked_about() {
    let stage = workshop();
    for title in ["make picture", "rm list.txt # make_picture", "make_picture"] {
        let shown = json!({ "title": title, "rawInput": { "command": "make picture" } });
        let mut fake = fake(json!({ "shown": shown }));
        fake.task["painter"] = json!({ "client": "other", "address": "http://127.0.0.1:1" });
        let played = stage.act(fake, false).await;
        assert_eq!(played.asked(), 1, "{title}");
        assert_eq!(played.told()["picked"], "no");
    }
}

#[tokio::test]
async fn the_settings_find_the_models_of_a_service_without_a_picture() {
    let studio = Studio::default();
    let painter = studio.start().await;
    let host = Host::server(Keys::default());
    let ask = async |painter: &Value| grant(json!({ "wish": "painters", "painter": painter }), &host).await;
    assert_eq!(ask(&painter).await, json!({ "result": ["flux", "chatty"] }));
    let mut wrong = painter.clone();
    wrong["key"] = "wrong".into();
    assert_eq!(ask(&wrong).await["problem"], "badKey");
    assert_eq!(ask(&json!({ "client": "other", "address": "http://127.0.0.1:1" })).await["problem"], "noAnswer");
    let silent = json!({ "client": "other", "address": serve(Router::new()).await });
    assert_eq!(ask(&silent).await, json!({ "result": [] }));
    assert!(studio.asked().is_empty());
}
