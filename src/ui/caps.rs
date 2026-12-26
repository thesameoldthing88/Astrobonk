//! THE KEYS ON THE GLASS. A cap ([`Keycap`]) does not say a letter: it says WHAT IT DOES, and
//! prints whatever does that now, on whatever he has in his hand. He puts the pad down and touches
//! the keyboard, or gives JUMP another key, and every cap there is changes with him, the one on the
//! button, the one on the prompt and the one in the middle of a sentence.
//!
//! A sentence with keys in it is written with the names of the table in square brackets, never
//! with a letter: `[walk] to move. [look] to look.` ([`read`]; the names are `input::TABLE`'s, and
//! `walk` and `look`). [`spoken`] sets one with its caps in it, [`in_words`] says it where nothing
//! can be drawn, and [`Named`] keeps saying it: on a card, on a note.
//!
//! A button of a pad is told by where it is: four dots, and the one that is meant is filled
//! (`input::Mark`, drawn in `patches`). That is right on every pad there is.

use super::kit::{row, Kit, Motion, Nest, CREAM, INK};
use super::patches::Patch;
use crate::input::{Act, Acts, Face, Mark, Way};
use bevy::prelude::*;

/// Something with a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Act(Act),
    /// All four of them, or the stick.
    Walk,
    Look,
    /// Left and right, on a page.
    Aside,
    /// An answer that has a key of its own (E takes what is in a chest, and walks away from a
    /// shop). On a pad the lower button is yes and the right one is back, everywhere, and that is
    /// what it says there: the first on keys, the second on a pad.
    Answer(Act, Act),
}

impl From<Act> for Does {
    fn from(a: Act) -> Self {
        Does::Act(a)
    }
}

/// What is on a button beside the word: a key, or none.
pub struct CapFor(pub Option<Does>);

impl From<Option<Act>> for CapFor {
    fn from(a: Option<Act>) -> Self {
        Self(a.map(Does::Act))
    }
}

impl From<Does> for CapFor {
    fn from(d: Does) -> Self {
        Self(Some(d))
    }
}

impl Does {
    /// By the name it has in the table. (`E` is what `use` was called while keys were letters.)
    fn named(name: &str) -> Option<Does> {
        Some(match name {
            "walk" => Does::Walk,
            "look" => Does::Look,
            "aside" => Does::Aside,
            "E" => Does::Act(Act::Use),
            _ => Does::Act(crate::input::TABLE.iter().find(|r| r.name == name)?.act),
        })
    }

    /// How many of its caps belong together. (Any more are another way to do the same.)
    fn at_once(self) -> usize {
        match self {
            Does::Walk => 4,
            Does::Aside => 2,
            _ => 1,
        }
    }

    pub fn faces(self, acts: &Acts) -> Vec<Face> {
        match self {
            Does::Act(a) => acts.faces(a),
            Does::Walk => acts.walking(),
            Does::Look => vec![acts.looking_with()],
            Does::Answer(keys, pad) => acts.faces(if acts.on_pad() { pad } else { keys }),
            Does::Aside => [Way::Left, Way::Right].into_iter().filter_map(|w| acts.face(Act::Point(w))).collect(),
        }
    }
}

/// The cap, or all there are for it. What is on it is [`print`]'s.
#[derive(Component)]
pub struct Keycap {
    does: Does,
    size: f32,
    all: bool,
    /// The [`Acts::version`] it was last drawn for, and what it said then.
    drawn: u32,
    says: Vec<Face>,
}

impl Keycap {
    pub fn new(does: Does, size: f32, all: bool) -> Self {
        Self { does, size, all, drawn: 0, says: Vec::new() }
    }

    /// For the pad that plays by itself (`input::robot`): is this one for that, and is that on it?
    pub fn is_for(&self, name: &str) -> bool {
        match (Does::named(name), self.does) {
            (Some(Does::Act(a)), Does::Answer(keys, pad)) => a == keys || a == pad,
            (does, mine) => does == Some(mine),
        }
    }
    pub fn says(&self, what: &str) -> bool {
        self.says.iter().any(|f| match f {
            Face::Word(w) => w == what,
            Face::Mark(m) => format!("{m:?}") == what,
        })
    }
}

/// How tall a mark stands beside letters of this size.
fn mark(size: f32) -> f32 {
    (size * 1.62).round()
}

/// One face, on its cap: a word on a cream key, or a drawing that is one.
pub fn cap(p: &mut Nest, kit: &Kit, face: &Face, size: f32, motion: Motion) {
    match face {
        Face::Word(w) => {
            p.spawn((
                Node {
                    min_width: Val::Px(size * 1.55),
                    padding: UiRect::axes(Val::Px(size * 0.36), Val::Px(size * 0.02)),
                    border: UiRect { left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(2.0), bottom: Val::Px(4.0) },
                    border_radius: BorderRadius::all(Val::Px(size * 0.42)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(CREAM),
                BorderColor::all(INK),
                motion,
            ))
            .with_children(|p| {
                p.spawn((Text::new(w.clone()), kit.font(&kit.display, size), TextColor(INK), TextLayout::new_with_no_wrap()));
            });
        }
        Face::Mark(m) => {
            p.spawn((kit.patch(Patch::Pad(*m), mark(size)), motion));
        }
    }
}

/// How wide a cap is, near enough to lay out by.
pub fn wide(kit: &Kit, face: &Face, size: f32) -> f32 {
    match face {
        Face::Word(w) => (kit.measure(super::kit::Script::Display, w, size) + size * 0.72 + 4.0).max(size * 1.55),
        Face::Mark(_) => mark(size),
    }
}

/// Keep every cap true. (After everything that puts one up, and before it is laid out: none is
/// ever seen blank.)
pub fn print(mut commands: Commands, kit: Res<Kit>, acts: Res<Acts>, mut caps: Query<(Entity, &mut Keycap, &mut Node)>) {
    for (e, mut cap_, mut node) in &mut caps {
        if cap_.drawn == acts.version() {
            continue;
        }
        let first = cap_.drawn == 0;
        cap_.drawn = acts.version();
        let mut faces = cap_.does.faces(&acts);
        if !cap_.all {
            faces.truncate(cap_.does.at_once());
        }
        // (on a pad a card has no button: the finger goes there)
        let there = if faces.is_empty() { Display::None } else { Display::Flex };
        if node.display != there {
            node.display = there;
        }
        let size = cap_.size;
        commands.entity(e).despawn_related::<Children>().with_children(|p| {
            for f in &faces {
                let mut m = Motion::default();
                if !first {
                    m.punch(0.7);
                }
                cap(p, &kit, f, size, m);
            }
        });
        cap_.says = faces;
    }
}

/// A sentence that names a key, on a node that has a `Text`: that is [`name_them`]'s to write.
#[derive(Component)]
pub struct Named(pub String);

/// Keep those true as well.
pub fn name_them(acts: Res<Acts>, mut lines: Query<(&Named, &mut Text)>) {
    for (line, mut t) in &mut lines {
        super::kit::say(&mut t, super::kit::whole(&in_words(&line.0, &acts)));
    }
}

// ------------------------------------------------------------------ sentences with keys in them

#[derive(Clone, PartialEq, Debug)]
pub enum Piece<'a> {
    Words(&'a str),
    Cap(Does),
}

/// `[walk] to move.`: a cap and three words.
pub fn read(line: &str) -> Vec<Piece<'_>> {
    let mut all = Vec::new();
    let mut rest = line;
    while let Some((before, name, after)) = rest.split_once('[').and_then(|(b, r)| r.split_once(']').map(|(n, a)| (b, n, a))) {
        if !before.is_empty() {
            all.push(Piece::Words(before));
        }
        if let Some(d) = Does::named(name) {
            all.push(Piece::Cap(d));
        }
        rest = after;
    }
    if !rest.is_empty() {
        all.push(Piece::Words(rest));
    }
    all
}

/// The same where nothing can be drawn: the name of the key, or where the button is.
pub fn in_words(line: &str, acts: &Acts) -> String {
    let mut said = String::new();
    for piece in read(line) {
        match piece {
            Piece::Words(w) => said.push_str(w),
            Piece::Cap(d) => {
                let names: Vec<String> = d.faces(acts).iter().take(d.at_once()).map(name).collect();
                let name = names.join(" ");
                // (at the head of a sentence)
                if said.trim_end().is_empty() || said.trim_end().ends_with(['.', '!', '?']) {
                    let mut c = name.chars();
                    said.extend(c.next().map(|f| f.to_uppercase().collect::<String>()));
                    said.push_str(c.as_str());
                } else {
                    said.push_str(&name);
                }
            }
        }
    }
    said
}

/// As long as it can come out, near enough to lay out by.
pub fn at_length(line: &str) -> String {
    read(line).into_iter().map(|p| if let Piece::Words(w) = p { w } else { "The right trigger" }).collect()
}

/// What to call it.
fn name(face: &Face) -> String {
    let side = |w: &Way| if *w == Way::Left { "left" } else { "right" };
    match face {
        Face::Word(w) => w.clone(),
        Face::Mark(m) => match m {
            Mark::Dot(Way::Down) => "the lower button".into(),
            Mark::Dot(Way::Up) => "the upper button".into(),
            Mark::Dot(w) => format!("the {} button", side(w)),
            Mark::Bumper(w) => format!("the {} bumper", side(w)),
            Mark::Trigger(w) => format!("the {} trigger", side(w)),
            Mark::Stick(w) => format!("the {} stick", side(w)),
            Mark::Press(w) => format!("the {} stick, pushed in,", side(w)),
            Mark::Cross(_) => "the cross".into(),
            Mark::Menu => "the menu button".into(),
            Mark::View => "the view button".into(),
            Mark::Mode => "the middle button".into(),
            Mark::Mouse => "the mouse".into(),
            Mark::ClickLeft => "a left click".into(),
            Mark::ClickRight => "a right click".into(),
            Mark::ClickMiddle => "the wheel".into(),
            Mark::ClickBack | Mark::ClickForward => "the button on its side".into(),
        },
    }
}

/// A row exactly as wide as what is in it breaks before its last word, if the sum came out a hair
/// smaller the first time it was done. So there is a hair more in it.
const HAIR: f32 = 1.0;

/// A line of words with the keys in it as keys: one row, that wraps where there is no more room.
/// `words` makes one word of it, in the face and the colour of wherever this is.
pub fn spoken<B: Bundle>(p: &mut Nest, line: &str, size: f32, node: Node, words: impl Fn(&str) -> B) -> Entity {
    let gap = size * 0.28;
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, column_gap: Val::Px(gap), row_gap: Val::Px(2.0), ..node })
        .with_children(|p| {
            for piece in read(line) {
                match piece {
                    // (word by word: a row does not break a text in two)
                    Piece::Words(w) => {
                        for w in w.split_whitespace() {
                            p.spawn((words(w), TextLayout::new_with_no_wrap()));
                        }
                    }
                    Piece::Cap(d) => {
                        p.spawn((Keycap::new(d, size * 0.86, false), row(3.0)));
                    }
                }
            }
            p.spawn(Node { width: Val::Px(HAIR), ..default() });
        })
        .id()
}

/// How much room such a line takes, in the display face, if it may be so wide.
pub fn room(kit: &Kit, acts: &Acts, line: &str, size: f32, most: f32) -> Vec2 {
    let gap = size * 0.28;
    let (mut x, mut rows, mut widest) = (0.0f32, 1.0, 0.0f32);
    let mut put = |w: f32| {
        x = match x {
            0.0 => w,
            _ if x + gap + w > most => {
                rows += 1.0;
                w
            }
            _ => x + gap + w,
        };
        widest = widest.max(x);
    };
    for piece in read(line) {
        match piece {
            Piece::Words(w) => w.split_whitespace().for_each(|w| put(kit.measure(super::kit::Script::Display, w, size))),
            Piece::Cap(d) => {
                put(d.faces(acts).iter().take(d.at_once()).map(|f| wide(kit, f, size * 0.86) + 3.0).sum::<f32>() - 3.0);
            }
        }
    }
    Vec2::new(widest + gap + HAIR, rows * size * 1.45 + (rows - 1.0) * 2.0)
}

/// Every name in brackets is one there is, and comes out as something a hand can find.
pub fn self_check() -> Result<(), String> {
    let acts = Acts::default();
    let line = "[walk] to move. [look] to look.";
    if read(line) != [Piece::Cap(Does::Walk), Piece::Words(" to move. "), Piece::Cap(Does::Look), Piece::Words(" to look.")] {
        return Err(format!("'{line}' is read as {:?}", read(line)));
    }
    if in_words(line, &acts) != "WASD to move. The mouse to look." {
        return Err(format!("'{line}' comes out as '{}'", in_words(line, &acts)));
    }
    // (the lessons are written in the script and what a thing does in its table, where nothing else
    // would notice)
    let known = |line: &str| {
        let caps = read(line).iter().filter(|p| matches!(p, Piece::Cap(_))).count();
        if caps == line.matches('[').count() { Ok(()) } else { Err(format!("nobody knows which keys are meant by '{line}'")) }
    };
    for p in crate::voice::script() {
        known(p.hint.as_deref().unwrap_or(""))?;
    }
    for i in crate::content::items::ItemKind::pool() {
        known(&i.effect(1.0).unwrap_or_default())?;
    }
    for (name, want) in [("use", Some(Does::Act(Act::Use))), ("E", Some(Does::Act(Act::Use))), ("jump", Some(Does::Act(Act::Jump))), ("shout", None)] {
        if Does::named(name) != want {
            return Err(format!("[{name}] is {:?}", Does::named(name)));
        }
    }
    Ok(())
}
