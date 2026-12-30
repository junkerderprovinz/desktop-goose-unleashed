//! The paper she brings along: notes, plans and memes.

use kurbo::{Affine, Point, Rect, Shape, Size, Vec2};
use peniko::{Color, Gradient};

use super::wild::leftward;
use crate::art::{CHART, Drawing, SHADES, STICK, WHITE, card, rgb};
use crate::canvas::{Align, Block, Canvas, Face, Font, Group, Ink, Picture, Tint};
use crate::figure::{PINCH, WHOLE, draw_sprite, pose};
use crate::mind::held;
use crate::raccoon;
use crate::stage::{Cross, Depth, Id, Kind, Node};
use crate::words::letters;
use crate::world::{Play, World};

/// More of it does not fit on a screen.
const MOST: usize = 5;
const INK: Color = rgb(0x35322a);
const PAPER: Color = rgb(0xfbf6e6);
const HAND: Font = Font::new(Face::Hand, 22., 400, 1.3);

pub(crate) fn cluttered(w: &World) -> bool {
    w.stage.count(Kind::Scrap) + w.stage.count(Kind::Dialog) >= MOST
}

pub(crate) fn clear_one(w: &mut World) {
    let papers = w.stage.iter().filter(|n| matches!(n.kind, Kind::Scrap | Kind::Dialog));
    if let Some(oldest) = papers.min_by(|a, b| a.born.total_cmp(&b.born)).map(|n| n.id) {
        w.stage.remove(oldest);
    }
}

/// She walks off the screen and comes back with whatever `make` finds there. Paper is too big to carry,
/// so she walks backwards and pulls it in by its edge.
pub(crate) fn fetch(play: &Play, urgent: bool, make: impl FnOnce(&mut World) -> Node + 'static) {
    if !urgent && play.with(|w| cluttered(w)) {
        return;
    }
    play.perform(move |play| async move {
        let side = play.with(|w| w.near_side());
        let out = play.with(|w| w.beyond(side));
        play.walk_to(out).await;
        let id = play.with(|w| {
            let node = make(w);
            let kind = node.kind;
            let id = w.stage.put(node, Depth::Before, w.now);
            w.take(id);
            match kind {
                _ if w.is_booh() => w.sound_at("whoosh", 0.5),
                Kind::Stick => w.sound("peck"),
                _ => w.sound("paper"),
            }
            id
        });
        let put_down = play.at_the_end(move |play| play.with(|w| w.put_down(id)));
        let back = play.with(|w| way_in(w, id, side));
        play.walk_to(back).await;
        drop(put_down);
        let_go(&play, id);
    });
}

fn way_in(w: &mut World, id: Id, side: f64) -> Point {
    let back = w.way_back_in(side);
    let Some(size) = w.stage.get(id).filter(|n| n.kind == Kind::Scrap).map(|n| n.size) else { return back };
    let above = size.height * PINCH - 75.;
    let low = w.size.height - 60. - size.height + above;
    let level = |y: f64| held(y, above + 12., low);
    let further = w.between(0., w.size.width / 4.);
    let sway = w.between(-40., 40.);
    let errand = w.errand.as_mut().unwrap();
    (errand.backwards, errand.drags) = (true, Some("drag-paper"));
    w.g.at.y = level(w.g.at.y);
    let x = if side < 0. {
        (size.width + 20. + further).min(w.size.width - w.width())
    } else {
        (w.size.width - size.width - w.width() - further).max(0.)
    };
    Point::new(x, level(w.g.at.y + sway))
}

/// What she says about the thing she has just put down.
pub(crate) fn let_go(play: &Play, id: Id) {
    play.with(|w| match w.stage.get(id).map(|n| n.kind) {
        Some(Kind::Stick) => {
            let line = w.text("stickHere");
            w.shout(line, 2200.);
        }
        Some(Kind::Duck) => {
            let line = w.deal_text("ducks");
            w.shout(line, 2400.);
        }
        Some(_) if w.settings.allows("shout") => w.honk(),
        _ => {}
    });
}

fn paper(width: f64, height: f64, look: impl Fn(&World, &mut dyn Canvas) + 'static) -> Node {
    let draw = move |node: &Node, w: &World, c: &mut dyn Canvas| {
        card(node.size.to_rect(), 0., PAPER, c);
        look(w, c);
    };
    Node::new(Kind::Scrap, Size::new(width, height.max(150.)), draw).litter()
}

pub(crate) fn note(w: &mut World) -> Node {
    let text = w.deal_text("notes");
    let text = w.block(text, HAND, 214., Align::Start);
    paper(250., text.size.height + 44., move |_, c| c.text(&text, Point::new(18., 26.), &Ink::plain(INK)))
}

/// The appointments of the day, each with its time.
pub(crate) fn plan(w: &mut World, lines: Vec<(String, String)>) -> Node {
    let mut blocks: Vec<(Block, Point)> = vec![];
    let mut y = 26.;
    if lines.is_empty() {
        let text = w.block(w.text("noPlan"), HAND, 214., Align::Start);
        y += text.size.height;
        blocks.push((text, Point::new(18., 26.)));
    } else {
        let title = w.block(w.text("plan"), Font::new(Face::Hand, 26., 700, 1.15), 214., Align::Start);
        y += title.size.height + 8.;
        blocks.push((title, Point::new(18., 26.)));
        for (time, what) in lines {
            let time = w.block(time, Font { weight: 700, ..HAND }, 214., Align::Start);
            let indent = if time.text.is_empty() { 0. } else { time.size.width + 7. };
            let what = w.block(what, HAND, 214. - indent, Align::Start);
            let height = what.size.height;
            blocks.push((time, Point::new(18., y)));
            blocks.push((what, Point::new(18. + indent, y)));
            y += height + 6.;
        }
        y -= 6.;
    }
    paper(250., y + 18., move |_, c| blocks.iter().for_each(|(block, at)| c.text(block, *at, &Ink::plain(INK))))
}

/// A card of the pile she draws her memes from.
pub(crate) enum Card {
    Drawn(Vec<String>),
    /// One the user brought along.
    Own(usize),
}

pub(crate) fn meme(w: &mut World) -> Node {
    if w.pile.is_empty() {
        let mut pile: Vec<Card> = w.all_memes().into_iter().map(Card::Drawn).collect();
        pile.extend((0..w.memes.len()).map(Card::Own));
        w.rng.shuffle(&mut pile);
        w.pile = pile;
    }
    let mut node = match w.pile.pop() {
        Some(Card::Own(i)) => own(w, i),
        Some(Card::Drawn(parts)) => drawn(w, &parts),
        None => drawn(w, &[]),
    };
    node.cross = Some(Cross::Disc);
    node
}

fn own(w: &World, i: usize) -> Node {
    let Size { width, height } = w.memes[i];
    let k = (420. / width).min(w.size.height * 0.55 / height);
    let size = Size::new(width * k, (width * k - 12.) * height / width + 12.);
    let look = move |node: &Node, _: &World, c: &mut dyn Canvas| {
        card(node.size.to_rect(), 0., WHITE, c);
        c.picture(&Picture::Own(i), WHOLE, node.size.to_rect().inset(-6.), Tint::None);
    };
    let mut meme = Node::new(Kind::Scrap, size, look).litter();
    meme.brought = true;
    meme
}

/// One picture of the sheet, or a file with the size it is drawn at, 130 high.
#[derive(Clone, Copy)]
enum Scene {
    Sheet(u32, u32),
    File(&'static str, f64),
    Raccoon(&'static str),
}

const SPRITE: Size = Size::new(138., 150.);

fn scene(name: &str) -> Scene {
    match name {
        "blink" | "inhale" => Scene::Sheet(pose::BLINK, 2),
        "honk" | "chart" => Scene::Sheet(pose::HONK, 2),
        "peck" => Scene::Sheet(pose::PECK_GROUND, 2),
        "knife" => Scene::Sheet(0, 3),
        "stick" => Scene::Sheet(0, 1),
        "brain" => Scene::File("scenes/goose-brain", 210. / 360.),
        "tools" => Scene::File("scenes/goose-tools", 488. / 360.),
        "calendar" => Scene::File("scenes/goose-calendar", 478. / 360.),
        "ghost" => Scene::File("booh/wave", 302. / 420.),
        "ghostIdle" => Scene::File("booh/idle", 302. / 420.),
        "ghostBrain" => Scene::File("scenes/booh-brain", 157. / 360.),
        "ghostTools" => Scene::File("scenes/booh-tools", 324. / 360.),
        "ghostCalendar" => Scene::File("scenes/booh-calendar", 298. / 360.),
        "raccoon" => Scene::Raccoon("calm"),
        "raccoonWash" => Scene::Raccoon("wash"),
        "raccoonCaught" => Scene::Raccoon("caught"),
        "raccoonLoot" => Scene::Raccoon("loot"),
        "raccoonSleep" => Scene::Raccoon("sleep"),
        "raccoonAngry" => Scene::Raccoon("angry"),
        _ => Scene::Sheet(pose::IDLE, 2),
    }
}

impl Scene {
    fn size(self) -> Size {
        match self {
            Scene::Sheet(..) => SPRITE,
            Scene::File(_, wide) => Size::new(130. * wide, 130.),
            Scene::Raccoon(_) => raccoon::FRAME,
        }
    }

    fn draw(self, c: &mut dyn Canvas) {
        match self {
            Scene::Sheet(col, row) => draw_sprite(col, row, 1., c),
            Scene::File(file, _) => c.picture(&Picture::of(file), WHOLE, self.size().to_rect(), Tint::None),
            Scene::Raccoon(name) => raccoon::draw(&raccoon::sitting(name), &mut |_| {}, c),
        }
    }
}

fn beside(drawing: &Drawing, x: f64, y: f64, width: f64, turn: f64, c: &mut dyn Canvas) {
    let size = drawing.view * (width / drawing.view.width);
    let rect = Rect::from_origin_size((x, y), size);
    c.begin(Group::Move(Affine::rotate_about(f64::to_radians(turn), rect.center())));
    drawing.paint(rect, c);
    c.end();
}

fn drawn(w: &World, parts: &[String]) -> Node {
    let part = |i: usize| parts.get(i).cloned().unwrap_or_default();
    let name = part(0);
    let haunted = w.is_booh();
    let (width, zoom) = if w.size.width > 900. { (420., 1.6) } else { (260., 1.) };
    let inside = (width - 12.) / zoom;
    let font = Font::new(Face::Sans, 18., 800, 1.15);
    let above = w.block(part(1), font, inside - 60., Align::Middle);
    let below = w.block(part(2), font, inside - if haunted { 44. } else { 16. }, Align::Middle);
    let picture = scene(&name);
    let size = picture.size();
    let pill = if haunted { Vec2::new(14., 6.) } else { Vec2::ZERO };
    let middle = 12. + above.size.height + 6.;
    let bottom = middle + size.height + 6.;
    let whole = Size::new(inside, bottom + below.size.height + 2. * pill.y + 12.);
    let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
        card(node.size.to_rect(), 0., WHITE, c);
        c.begin(Group::Move(Affine::translate((6., 6.)) * Affine::scale(zoom)));
        let ground = whole.to_rect().to_path(0.1);
        let chart = name == "chart";
        let fade = |top, low| Gradient::new_linear((0., 0.), (0., whole.height)).with_stops([rgb(top), rgb(low)]);
        match (chart, haunted) {
            (true, _) => c.fill(&ground, &rgb(0x1d3f6e).into()),
            (_, true) => c.fill(&ground, &fade(0x5b4b8a, 0xb497c9).into()),
            _ => c.fill(&ground, &fade(0x8fc3d8, 0xcfe3c0).into()),
        }
        let age = node.age(w.now);
        // Two pictures and two texts take turns: the breath, and what comes of it.
        let breath = name == "inhale";
        let out = age % 2400. >= 0.55 * 2400.;
        let ink = |light| Ink::plain(if light { WHITE } else { rgb(0x1b1a17) });
        let centred = |block: &Block, y: f64| Point::new((inside - block.size.width) / 2., y);
        if !breath || !out {
            c.text(&above, centred(&above, 12.), &ink(chart || haunted));
        }
        c.begin(Group::Move(Affine::translate(((inside - size.width) / 2., middle))));
        if chart {
            beside(&CHART, -38., 0., 214., 0., c);
        }
        if breath && out {
            scene("honk").draw(c)
        } else {
            picture.draw(c)
        }
        if name == "stick" {
            beside(&STICK, 62., 62., 110., -14., c);
        }
        if name == "shades" {
            let down = ((age % 4000. / 2000. * 12.).floor() / 12.).min(1.);
            beside(&SHADES, 60., 11. - 46. * (1. - down), 46., 0., c);
        }
        c.end();
        if !breath || out {
            let at = centred(&below, bottom + pill.y);
            if haunted {
                let rect = Rect::from_origin_size(at, below.size).inflate(pill.x, pill.y);
                c.fill(&rect.to_rounded_rect(18.).to_path(0.1), &WHITE.into());
            }
            c.text(&below, at, &ink(chart));
        }
        c.end();
    };
    Node::new(Kind::Scrap, Size::new(width, whole.height * zoom + 12.), look).litter()
}

/// A letter cut out of a paper, and where it is glued.
struct Snippet {
    letter: Block,
    at: Point,
    turn: f64,
    ground: Color,
}

/// Her demand for the stolen pointer, in letters cut from magazines.
pub(crate) fn ransom(w: &mut World) -> Node {
    const GROUNDS: [u32; 5] = [0xf6e27a, 0xffffff, 0xf4b3c2, 0xb9e2f5, 0xd9d9d9];
    const FACES: [Face; 4] = [Face::Serif, Face::Sans, Face::Mono, Face::Hand];
    const WIDE: f64 = 240.;
    let (mut x, mut y, line) = (14., 14., 29.);
    let mut snippets = vec![];
    let text = w.text("ransom");
    for word in text.split_whitespace() {
        let cut: Vec<Block> = letters(word)
            .into_iter()
            .map(|letter| {
                let face = FACES[w.rng.usize(..FACES.len())];
                w.block(letter, Font::new(face, 18., 700, 1.2), 210., Align::Start)
            })
            .collect();
        let width: f64 = cut.iter().map(|l| l.size.width + 8.).sum();
        if x > 14. && x + width > 226. {
            (x, y) = (14., y + line);
        }
        for letter in cut {
            let at = Point::new(x + 4., y + (line - letter.size.height) / 2.);
            x += letter.size.width + 8.;
            let ground = rgb(GROUNDS[w.rng.usize(..GROUNDS.len())]);
            snippets.push(Snippet { letter, at, turn: w.between(-8., 8.), ground });
        }
        x += 10.;
    }
    if leftward(&text) {
        snippets.iter_mut().for_each(|s| s.at.x = WIDE - s.at.x - s.letter.size.width);
    }
    let look = move |node: &Node, _: &World, c: &mut dyn Canvas| {
        card(node.size.to_rect(), 0., rgb(0xfbf8ef), c);
        for Snippet { letter, at, turn, ground } in &snippets {
            let rect = Rect::from_origin_size(*at, letter.size).inflate(3., 0.);
            c.begin(Group::Move(Affine::rotate_about(turn.to_radians(), rect.center())));
            c.fill(&rect.to_path(0.1), &(*ground).into());
            c.text(letter, *at, &Ink::plain(rgb(0x1d1b1b)));
            c.end();
        }
    };
    let mut node = Node::new(Kind::Prop, Size::new(WIDE, y + line + 14.), look);
    node.turn = -3.;
    node
}

impl World {
    /// Puts a thing into her beak, or his hand.
    pub(crate) fn take(&mut self, id: Id) {
        let depth = if self.is_booh() { Depth::Behind } else { Depth::Before };
        self.stage.shift(id, depth);
        if let Some(errand) = &mut self.errand {
            errand.held = Some(id);
        }
    }

    /// The nearest place where a thing of this size lies on the screen.
    pub(super) fn within_reach(&self, at: Point, size: Size) -> Point {
        Point::new(held(at.x, 8., self.size.width - size.width - 8.), held(at.y, 8., self.size.height - size.height - 60.))
    }

    /// Lays a thing down where it is, as far on the screen as it takes to reach it.
    pub(crate) fn put_down(&mut self, id: Id) {
        if let Some(errand) = self.errand.as_mut().filter(|e| e.held == Some(id)) {
            (errand.held, errand.backwards, errand.drags) = (None, false, None);
        }
        let turn = self.between(-4., 4.);
        self.stage.shift(id, Depth::Behind);
        let Some(at) = self.stage.get(id).map(|n| self.within_reach(n.at, n.size)) else { return };
        let Some(node) = self.stage.get_mut(id) else { return };
        node.at = at;
        node.pivot = (node.size.to_vec2() / 2.).to_point();
        node.scale = Vec2::new(1., 1.);
        node.turn = turn;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Input;
    use crate::goose::tests::{Paper, goose};
    use crate::mind::Errand;

    #[test]
    fn a_ransom_note_reads_the_way_its_language_does() {
        for (words, way) in [
            (include_str!("../../../../src/words/en.json"), 1.),
            (include_str!("../../../../src/words/he.json"), -1.),
            (include_str!("../../../../src/words/ar.json"), -1.),
        ] {
            let mut goose = goose(json!({}));
            goose.input(Input::Words(words.into()));
            let mut paper = Paper::default();
            goose.play.with(|w| {
                let node = ransom(w);
                (node.look)(&node, w, &mut paper);
            });
            let first: String = goose.play.with(|w| w.text("ransom")).split_whitespace().take(2).collect();
            let xs: Vec<f64> = paper.texts.iter().take(letters(&first).len().min(3)).map(|(_, at)| at.x).collect();
            assert!(xs.windows(2).all(|pair| (pair[1] - pair[0]) * way > 0.), "{xs:?}");
            assert!(paper.texts.iter().all(|(_, at)| (0. ..240.).contains(&at.x)));
            assert_eq!(xs[0] > 120., way < 0., "{xs:?}");
        }
    }

    #[test]
    fn what_he_carries_stays_in_his_hands_when_something_else_comes_down() {
        let goose = goose(json!({ "helper": "raccoon" }));
        goose.play.with(|w| {
            let [paper, sock] = [note(w), note(w)].map(|node| w.stage.put(node, Depth::Behind, w.now));
            w.errand = Some(Errand { backwards: true, drags: Some("drag-paper"), ..Errand::default() });
            w.take(paper);
            w.put_down(sock);
            let errand = w.errand.as_ref().unwrap();
            assert_eq!((errand.held, errand.backwards, errand.drags), (Some(paper), true, Some("drag-paper")));
            w.put_down(paper);
            let errand = w.errand.as_ref().unwrap();
            assert_eq!((errand.held, errand.backwards, errand.drags), (None, false, None));
        });
    }
}
