//! THE KIT: what every screen is built from. **Start here.**
//!
//! A space programme run by one very small astronaut, for a turtle. Three materials and
//! nothing else:
//!
//! 1. **Embroidered patches** for anything with a picture: [`Kit::patch`], `patches.rs`.
//! 2. **Label tape** for short words, buttons and headings: [`Kit::tape`], [`Kit::button`].
//! 3. **Cream paper** with an ink edge for anything you read: [`Kit::paper`], [`Kit::card`].
//!
//! ```ignore
//! fn my_screen(mut commands: Commands, kit: Res<Kit>) {
//!     commands.spawn(overlay_root()).with_children(|p| {
//!         p.spawn(Sticker::new("LAUNCH DAY", 44.0, CREAM));              // big outlined lettering
//!         p.spawn(kit.paper(Node { padding: SHEET_PAD, ..column(8.0) })) // a sheet of paper
//!             .with_children(|p| {
//!                 p.spawn(kit.print("What it does, in plain words.", 16.0, INK));
//!                 p.spawn(kit.scrawl("do not lick this one again. - Milo", 18.0));
//!                 p.spawn(kit.patch(Patch::Item(ItemKind::MoonCheese), 64.0));
//!             });
//!         kit.button(p, Tape::Mint, Some(Act::Big), "GO", 22.0).insert(MyGoButton);
//!     });
//! }
//! ```
//!
//! The bigger parts, each in a module of its own:
//! - [`super::cards::deal`]: a hand of cards, flipped in one after another. A `CardSpec` says
//!   what is on one; `CardSpec::of` fills it in from a level-up offer and `loot` from an item.
//! - [`super::facts`]: what a thing would DO, as real before and after numbers.
//! - [`super::visor::Visor`]: anybody's helmet, any size, with living eyes in it.
//! - [`super::table`], [`super::tray`]: a build laid out to be read, and to be glanced at.
//! - [`Tip`] on any node: something to read when it is pointed at. [`Dim`]: the backdrop, fading in.
//!
//! **Look at it.** `--dev --sheet type,weapons,patches,small,parts,cards,deck,deck2` photographs
//! the kit itself (and says which card's words do not fit); `--autodrop --dev --tour cards,pause`
//! photographs the live run in any state there is (`tour.rs` lists them). Both take
//! `--photo-out PREFIX` and quit when they are done.
//!
//! **Lettering.** Six cuts of four faces (`typeface.rs`). `Sticker` is the display face on its
//! ink backing, two text nodes kept in step: change `Sticker::text` or `color` and both follow.
//! `print` is for reading (never under 13), `scrawl` is Milo in the margin, and the words on tape
//! are set by `tape` and `button`. The reading face is also the app's DEFAULT font, so a bare
//! `Text` is never wrong, only plain. Keep to the few sizes already in use: every new size of
//! every face is another glyph atlas on the GPU. To make words grow, scale them ([`Motion`]).
//! [`Kit::measure`] and [`Kit::lines`] say how much room words will need before they are laid out;
//! [`Kit::typeset`] breaks a sentence or two the way a person would, for anything that wraps.
//!
//! **Units.** Lay out for 1280x720. `settings::apply_ui_scale` multiplies the player's UI scale
//! by the size of the window, so 1080p and 4K are the same picture, sharper (a patch, too: one that
//! has more pixels here than in the atlas is drawn again at its size, by itself: `enlarge`).
//!
//! **Motion** ([`Motion`]) owns a node's `UiTransform`: how it arrives, how it leans when pointed
//! at, squashes when pressed, and jumps when [`Motion::punch`]ed. It is real time (the world is
//! stopped under a panel) and only ever how a thing LOOKS: the node that is clicked never moves,
//! so nothing on screen can delay a key or a click. [`Feel`] carries the accessibility settings;
//! ask it before anything shakes or flashes. A page laid out again over itself does not come in a
//! second time: [`settled`].
//!
//! **Never animate a node's layout.** Moving, turning and growing are `UiTransform`; a `Node` that
//! changes every frame lays the whole screen out again every frame.
//!
//! **Only write what changed.** Setting a `Text`, a `Sticker` or a `Node` costs a new layout even
//! when the value is the same. [`say`] and [`set`] compare first; use them in every per-frame
//! system.
//!
//! **Colour.** The palette is below. `palette.danger()` is for danger and nothing else; on
//! anything dark put it through `legible`, because not every player's danger is a bright red.

use super::caps::{CapFor, Does, Keycap};
use super::patches::{self, hue, Patch, Sheet};
use super::stock::{self, Trim};
use super::{still, typeface};
use crate::content::characters::SuitKind;
use crate::content::Rarity;
use crate::save::MetaSave;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::relationship::RelatedSpawnerCommands;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{futures::check_ready, AsyncComputeTaskPool, Task};
use bevy::ui::widget::NodeImageMode;
use bevy::ui::UiSystems;
use std::sync::Arc;

pub type Nest<'a> = RelatedSpawnerCommands<'a, ChildOf>;

/// `0xRRGGBB` as a colour.
pub const fn hex(c: u32) -> Color {
    Color::srgb(((c >> 16) & 0xFF) as f32 / 255.0, ((c >> 8) & 0xFF) as f32 / 255.0, (c & 0xFF) as f32 / 255.0)
}

/// A colour, lightened only as far as it takes to stand `times` to one against ink: 3 for a
/// shape, 5 for lettering. The red of danger is bright enough as it comes; the blue that
/// red-green colour-blind players get in its place is two to one, and a clock written in it at
/// night is no clock at all.
pub fn legible(c: Color, times: f32) -> Color {
    let ink = INK.to_linear().luminance() + 0.05;
    let stands = |c: &Color| (c.to_linear().luminance() + 0.05) / ink >= times;
    (0..20).map(|i| c.mix(&CREAM, i as f32 * 0.05)).find(stands).unwrap_or(CREAM)
}

pub const INK: Color = hex(hue::INK);
pub const CREAM: Color = hex(hue::CREAM);
pub const GOLD: Color = hex(hue::GOLD);
pub const MINT: Color = hex(hue::MINT);
pub const SKY: Color = hex(hue::SKY);
pub const VIOLET: Color = hex(hue::VIOLET);
pub const PINK: Color = hex(hue::PINK);
/// Ink that has been thinned: second-line text on paper.
pub const FADED: Color = hex(0x5B5A78);
/// Good news on paper, where the mint itself would not be readable.
pub const LEAF: Color = hex(0x14775F);
/// The felt pen.
pub const PEN: Color = hex(0x3A4AA8);

/// Clear space inside a sheet of paper.
pub const SHEET_PAD: UiRect = UiRect { left: Val::Px(20.0), right: Val::Px(23.0), top: Val::Px(16.0), bottom: Val::Px(20.0) };

pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(gap), ..default() }
}

pub fn row(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(gap), ..default() }
}

/// Write a text only if it says something new.
pub fn say(t: &mut Mut<Text>, s: impl AsRef<str>) {
    if t.0 != s.as_ref() {
        t.0 = s.as_ref().to_string();
    }
}

/// Write anything only if it is different.
pub fn set<T: PartialEq>(at: &mut Mut<T>, v: T)
where
    T: Component,
{
    if **at != v {
        **at = v;
    }
}

// ------------------------------------------------------------------ the resource

/// Fonts, patches and stock, made at boot.
#[derive(Resource, Clone)]
pub struct Kit {
    pub display: Handle<Font>,
    pub display_ink: Handle<Font>,
    pub text: Handle<Font>,
    pub text_ink: Handle<Font>,
    pub label: Handle<Font>,
    pub hand: Handle<Font>,
    atlas: Handle<Image>,
    /// What is in the atlas, in order.
    order: Arc<Vec<Patch>>,
    pub paper: Handle<Image>,
    pub slate: Handle<Image>,
    pub strip: Handle<Image>,
    pub card: Handle<Image>,
    pub back: Handle<Image>,
    trims: [Handle<Image>; 5],
    pub stamp: Handle<Image>,
    pub burst: Handle<Image>,
    pub rays: Handle<Image>,
    pub glow: Handle<Image>,
    /// Two of them, to be swapped and turned over ([`stock::snow`]).
    pub snow: [Handle<Image>; 2],
    pub edges: Handle<Image>,
    lasso: Handle<Image>,
    /// How wide the letters are, by [`Script`].
    widths: Arc<[typeface::Widths; 4]>,
}

/// Which face something is set in, to measure it by.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Script {
    Display,
    Text,
    /// The letters on tape.
    Label,
    Hand,
}

/// Which words get which strip.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tape {
    Mint,
    Sky,
    Gold,
    Pink,
    Violet,
    Cream,
    Ink,
    /// Nothing doing: a button that would refuse.
    Dull,
    /// Danger, in the player's own palette; or any colour that means something.
    Of(Color),
}

impl Tape {
    /// The plastic, and the letters punched into it.
    pub fn colors(self) -> (Color, Color) {
        match self {
            Tape::Mint => (hex(0x35B892), CREAM),
            Tape::Sky => (hex(0x3E97E0), CREAM),
            Tape::Gold => (hex(0xF5B52E), INK),
            Tape::Pink => (hex(0xE0649A), CREAM),
            Tape::Violet => (hex(0x7B5BE0), CREAM),
            Tape::Cream => (hex(0xFFF0D0), INK),
            Tape::Ink => (hex(0x3A3A78), CREAM),
            Tape::Dull => (hex(0x7F7F98), hex(0xD6D3D6)),
            Tape::Of(c) => (c, if c.to_linear().luminance() > 0.42 { INK } else { CREAM }),
        }
    }
}

impl Kit {
    /// Reading text.
    pub fn print(&self, s: impl Into<String>, size: f32, color: Color) -> (Text, TextFont, TextColor) {
        (Text::new(s), self.font(&self.text, size), TextColor(color))
    }

    /// Milo's felt pen.
    pub fn scrawl(&self, s: impl Into<String>, size: f32) -> (Text, TextFont, TextColor) {
        (Text::new(s), self.font(&self.hand, size), TextColor(PEN))
    }

    /// Any of the faces.
    pub fn font(&self, face: &Handle<Font>, size: f32) -> TextFont {
        TextFont { font: face.clone(), font_size: size, ..default() }
    }

    /// How long a line of words comes out, before the kerning takes a hair off it. For choosing
    /// a size or a layout before there is one; the screen still does its own laying out.
    pub fn measure(&self, script: Script, words: &str, size: f32) -> f32 {
        let w = &self.widths[script as usize];
        words.chars().map(|c| w.get(&c).copied().unwrap_or(0.6)).sum::<f32>() * size
    }

    /// `size`, or whatever smaller size it takes to get the words on one line this wide.
    pub fn fitting(&self, script: Script, words: &str, size: f32, wide: f32) -> f32 {
        size * (wide / self.measure(script, words, size).max(1.0)).min(1.0)
    }

    /// How many lines the words take in a column this wide.
    pub fn lines(&self, script: Script, words: &str, size: f32, wide: f32) -> usize {
        let space = self.measure(script, " ", size);
        words
            .lines()
            .map(|para| {
                let (mut n, mut at) = (1, 0.0);
                for word in para.split(' ') {
                    let w = self.measure(script, word, size);
                    if at > 0.0 && at + space + w > wide {
                        n += 1;
                        at = 0.0;
                    }
                    at += if at > 0.0 { space + w } else { w };
                }
                n
            })
            .sum()
    }

    /// The narrowest column in which the words take no more lines than they do in this one: lines of
    /// one length, and no last word left standing by itself.
    pub fn snug(&self, script: Script, words: &str, size: f32, wide: f32) -> f32 {
        let n = self.lines(script, words, size, wide);
        let mut w = wide;
        while n > 1 && self.lines(script, words, size, w - 3.0) == n {
            w -= 3.0;
        }
        (w + 3.0).min(wide)
    }

    /// Words for a column at most this wide, and how wide to make it: no more lines than they need,
    /// all of one length; and where two sentences make two lines of it, a line for each.
    pub fn typeset(&self, script: Script, words: &str, size: f32, wide: f32) -> (String, Val) {
        let two = !words.contains('\n') && self.lines(script, words, size, wide) == 2;
        let set = two.then(|| breath(words, wide, |s| self.measure(script, s, size))).flatten().unwrap_or_else(|| words.into());
        let wide = self.snug(script, &set, size, wide);
        (set, Val::Px(wide))
    }

    /// A patch, `size` units across.
    pub fn patch(&self, p: Patch, size: f32) -> (Node, ImageNode) {
        (Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() }, self.patch_image(p))
    }

    /// The picture alone, for swapping one patch for another on a node that has one.
    pub fn patch_image(&self, p: Patch) -> ImageNode {
        let i = self.order.iter().position(|q| *q == p).unwrap_or(0);
        let at = Sheet::corner(i);
        ImageNode { image: self.atlas.clone(), rect: Some(Rect::from_corners(at, at + patches::CELL as f32)), image_mode: NodeImageMode::Stretch, ..default() }
    }

    /// A plain picture out of the stock, tinted.
    pub fn picture(&self, image: &Handle<Image>, color: Color) -> ImageNode {
        ImageNode { image: image.clone(), color, image_mode: NodeImageMode::Stretch, ..default() }
    }

    /// A sheet of paper round whatever goes in it.
    pub fn paper(&self, node: Node) -> (Node, ImageNode) {
        (node, self.sliced(&self.paper, Vec2::splat(stock::PAPER), CREAM_WHITE))
    }

    /// The same in night colours.
    pub fn slate(&self, node: Node) -> (Node, ImageNode) {
        (node, self.sliced(&self.slate, Vec2::splat(stock::PAPER), CREAM_WHITE))
    }

    fn sliced(&self, image: &Handle<Image>, edge: Vec2, color: Color) -> ImageNode {
        let tile = SliceScaleMode::Stretch;
        ImageNode {
            image: image.clone(),
            color,
            image_mode: NodeImageMode::Sliced(TextureSlicer {
                border: BorderRect { min_inset: edge, max_inset: edge },
                center_scale_mode: SliceScaleMode::Tile { stretch_value: 1.0 / stock::FINE },
                sides_scale_mode: tile,
                max_corner_scale: 1.0 / stock::FINE,
            }),
            ..default()
        }
    }

    /// The line of a marker round something ([`stock::lasso`]).
    pub fn lasso(&self) -> ImageNode {
        self.sliced(&self.lasso, stock::LASSO, Color::WHITE)
    }

    /// The stitching for a rarity.
    pub fn trim(&self, r: Rarity) -> &Handle<Image> {
        &self.trims[Trim::ALL.iter().position(|t| *t == trim_of(r)).unwrap_or(0)]
    }

    /// The strip a label is punched on: put it on the node that holds the words.
    pub fn strip(&self, tape: Tape) -> ImageNode {
        self.sliced(&self.strip, stock::TAPE, tape.colors().0)
    }

    /// The words on a strip.
    pub fn punched(&self, tape: Tape, words: impl Into<String>, size: f32) -> impl Bundle {
        let (plastic, letters) = tape.colors();
        let dark = letters != INK;
        let shade = if dark { plastic.mix(&INK, 0.62) } else { plastic.mix(&Color::WHITE, 0.55) };
        (
            Text::new(words),
            self.font(&self.label, size),
            TextColor(letters),
            TextLayout::new_with_no_wrap(),
            TextShadow { offset: Vec2::new(0.0, size * if dark { 0.085 } else { 0.06 }), color: shade },
        )
    }

    /// A strip of label tape with a word on it, stuck down not quite straight.
    pub fn tape<'a>(&self, p: &'a mut Nest, tape: Tape, words: impl Into<String>, size: f32, tilt: f32) -> EntityCommands<'a> {
        let mut e = p.spawn((
            Node { padding: UiRect { left: Val::Px(size * 0.72), right: Val::Px(size * 0.72), top: Val::Px(size * 0.22), bottom: Val::Px(size * 0.30) }, flex_shrink: 0.0, ..row(0.0) },
            self.strip(tape),
            Motion::tilted(tilt),
        ));
        e.with_children(|p| {
            p.spawn(self.punched(tape, words, size));
        });
        e
    }

    /// The key for something: never a letter, but what it does. It says whatever does that now,
    /// on whatever he has in his hand (`caps.rs`).
    pub fn key<'a>(&self, p: &'a mut Nest, does: impl Into<Does>, size: f32) -> EntityCommands<'a> {
        p.spawn((Keycap::new(does.into(), size, false), Node { flex_shrink: 0.0, ..row(size * 0.3) }))
    }

    /// And every key there is for it.
    pub fn keys<'a>(&self, p: &'a mut Nest, does: impl Into<Does>, size: f32) -> EntityCommands<'a> {
        p.spawn((Keycap::new(does.into(), size, true), Node { flex_shrink: 0.0, ..row(size * 0.3) }))
    }

    /// A button: a strip of tape, with its key beside the word. What is returned is the part
    /// that is clicked: it carries `Button`, holds still, and is where your marker goes.
    pub fn button<'a>(&self, p: &'a mut Nest, tape: Tape, key: impl Into<CapFor>, words: impl Into<String>, size: f32) -> EntityCommands<'a> {
        self.button_with(p, tape, key, words, size, |_| {})
    }

    /// A button with something after the word: a count, a price, a patch.
    pub fn button_with<'a>(&self, p: &'a mut Nest, tape: Tape, key: impl Into<CapFor>, words: impl Into<String>, size: f32, more: impl FnOnce(&mut Nest)) -> EntityCommands<'a> {
        let CapFor(key) = key.into();
        let mut e = p.spawn((Button, Tactile, Node { flex_shrink: 0.0, ..default() }));
        e.with_children(|p| {
            p.spawn((
                TapeStrip(tape),
                Node { padding: UiRect { left: Val::Px(size * 0.8), right: Val::Px(size * 0.8), top: Val::Px(size * 0.34), bottom: Val::Px(size * 0.42) }, justify_content: JustifyContent::Center, ..row(size * 0.45) },
                self.strip(tape),
                Motion::default(),
            ))
            .with_children(|p| {
                if let Some(k) = key {
                    self.key(p, k, size * 0.78);
                }
                p.spawn((ButtonWords, self.punched(tape, words, size)));
                more(p);
            });
        });
        e
    }

    /// A tube with something in it. Returns the tube; pour with [`Meter::to`].
    pub fn meter<'a>(&self, p: &'a mut Nest, node: Node, height: f32, color: Color, level: f32) -> EntityCommands<'a> {
        self.tube(p, node, height, color, level, Light::None)
    }

    /// The same, to be read off to the last drop, and with a number written on it. The level has
    /// an edge that is light whatever the liquid is (in some palettes danger is a dark blue, in a
    /// dark tube), and what was lost is not so pale that cream figures drown in it.
    pub fn marked_meter<'a>(&self, p: &'a mut Nest, node: Node, height: f32, color: Color, level: f32) -> EntityCommands<'a> {
        self.tube(p, node, height, color, level, Light::Edge)
    }

    /// The same with a bright end, for one that is filled while you watch.
    pub fn bright_meter<'a>(&self, p: &'a mut Nest, node: Node, height: f32, color: Color, level: f32) -> EntityCommands<'a> {
        self.tube(p, node, height, color, level, Light::Tip)
    }

    /// The same, and it lights what is above it: for one that runs off both edges of the glass,
    /// or the light would have corners.
    pub fn lit_meter<'a>(&self, p: &'a mut Nest, node: Node, height: f32, color: Color, level: f32) -> EntityCommands<'a> {
        self.tube(p, node, height, color, level, Light::Flood)
    }

    fn tube<'a>(&self, p: &'a mut Nest, node: Node, height: f32, color: Color, level: f32, lit: Light) -> EntityCommands<'a> {
        let edge = (height * 0.14).clamp(2.0, 4.0);
        let round = BorderRadius::MAX;
        let mut fill = Entity::PLACEHOLDER;
        let mut ghost = Entity::PLACEHOLDER;
        let mut e = p.spawn((
            Node { height: Val::Px(height), border: UiRect::all(Val::Px(edge)), border_radius: round, flex_shrink: 0.0, ..node },
            BackgroundColor(hex(0x2B2B57).with_alpha(0.92)),
            BorderColor::all(INK),
        ));
        e.with_children(|p| {
            let layer = || Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), width: Val::Percent(level * 100.0), border_radius: round, display: wet(level), ..default() };
            let lost = if lit == Light::Edge { CREAM.mix(&hex(0x2B2B57), 0.45) } else { CREAM };
            ghost = p.spawn((layer(), BackgroundColor(lost))).id();
            fill = p
                .spawn((layer(), BackgroundColor(color), liquid(color)))
                .with_children(|p| {
                    if lit == Light::Edge {
                        p.spawn((
                            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), border: UiRect::right(Val::Px((height * 0.13).max(3.0))), border_radius: round, ..default() },
                            BorderColor::all(CREAM),
                        ));
                    }
                    if lit == Light::Flood {
                        let light = LinearGradient::to_top(vec![ColorStop::new(color.with_alpha(0.42), Val::Percent(0.0)), ColorStop::new(color.with_alpha(0.0), Val::Percent(100.0))]);
                        p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), bottom: Val::Percent(100.0), height: Val::Px(height * 1.5), ..default() }, BackgroundGradient::from(light)));
                    }
                    if matches!(lit, Light::Tip | Light::Flood) {
                        let r = (height * 1.7).min(20.0);
                        p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(-r), top: Val::Px(height * 0.4 - r), width: Val::Px(r * 2.0), height: Val::Px(r * 2.0), ..default() }, self.picture(&self.glow, color.mix(&Color::WHITE, 0.65))));
                    }
                })
                .id();
            // the shine along the top of the glass
            p.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(height * 0.32), right: Val::Px(height * 0.32), top: Val::Percent(12.0), height: Val::Percent(20.0), border_radius: round, ..default() },
                BackgroundColor(Color::WHITE.with_alpha(0.42)),
            ));
        });
        e.insert(Meter { to: level, shown: level, ghosted: level, fill, ghost });
        e
    }
}

/// How much of a tube's own light gets out of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Light {
    None,
    /// Only a line where the liquid ends.
    Edge,
    Tip,
    Flood,
}

const CREAM_WHITE: Color = Color::WHITE;

/// The body of a liquid: light at the top, deep at the bottom.
pub fn liquid(c: Color) -> BackgroundGradient {
    BackgroundGradient::from(LinearGradient::to_bottom(vec![
        ColorStop::new(c.mix(&Color::WHITE, 0.28), Val::Percent(0.0)),
        ColorStop::new(c, Val::Percent(45.0)),
        ColorStop::new(c.mix(&INK, 0.28), Val::Percent(100.0)),
    ]))
}

pub fn trim_of(r: Rarity) -> Trim {
    match r {
        Rarity::Common => Trim::Running,
        Rarity::Rare => Trim::Double,
        Rarity::Epic => Trim::Satin,
        Rarity::Legendary => Trim::Royal,
        Rarity::Cursed => Trim::Wound,
    }
}

// ------------------------------------------------------------------ lettering

/// Which face a sticker is cut in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Letters {
    #[default]
    Display,
    Text,
}

/// Words cut out as a sticker: colour in front, ink behind. The one way to write over the
/// world, where there is no telling what is behind.
#[derive(Component, Clone, PartialEq, Debug)]
#[require(Node)]
pub struct Sticker {
    pub text: String,
    pub size: f32,
    pub color: Color,
    pub ink: Color,
    pub letters: Letters,
    /// Breaks lines and sets them so; one line, unbroken, if not.
    pub wrap: Option<Justify>,
}

impl Sticker {
    pub fn new(text: impl Into<String>, size: f32, color: Color) -> Self {
        Self { text: text.into(), size, color, ink: INK, letters: Letters::Display, wrap: None }
    }

    /// The reading face, for small print over the world.
    pub fn small(text: impl Into<String>, size: f32, color: Color) -> Self {
        Self { letters: Letters::Text, ..Self::new(text, size, color) }
    }

    pub fn wrapped(self, justify: Justify) -> Self {
        Self { wrap: Some(justify), ..self }
    }

    /// Say something else, if it is something else.
    pub fn say(this: &mut Mut<Sticker>, s: impl AsRef<str>) -> bool {
        let new = this.text != s.as_ref();
        if new {
            this.text = s.as_ref().to_string();
        }
        new
    }

    pub fn paint(this: &mut Mut<Sticker>, c: Color) {
        if this.color != c {
            this.color = c;
        }
    }
}

#[derive(Component)]
struct Layer(bool);

#[allow(clippy::type_complexity)]
fn cut_stickers(
    mut commands: Commands,
    kit: Res<Kit>,
    q: Query<(Entity, &Sticker, Option<&Children>), Changed<Sticker>>,
    mut layers: Query<(&Layer, &mut Text, &mut TextColor, &mut TextFont)>,
) {
    for (e, s, kids) in &q {
        let mut dressed = false;
        for kid in kids.into_iter().flatten() {
            if let Ok((l, mut text, mut color, mut font)) = layers.get_mut(*kid) {
                dressed = true;
                say(&mut text, &s.text);
                set(&mut color, TextColor(if l.0 { s.ink } else { s.color }));
                if font.font_size != s.size {
                    font.font_size = s.size;
                }
            }
        }
        if dressed {
            continue;
        }
        let (front, ink) = match s.letters {
            Letters::Display => (&kit.display, &kit.display_ink),
            Letters::Text => (&kit.text, &kit.text_ink),
        };
        let layout = match s.wrap {
            Some(j) => TextLayout::new_with_justify(j),
            None => TextLayout::new_with_no_wrap(),
        };
        let under = (Layer(true), Text::new(&s.text), kit.font(ink, s.size), TextColor(s.ink), layout);
        let over = (
            Layer(false),
            Text::new(&s.text),
            kit.font(front, s.size),
            TextColor(s.color),
            layout,
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), ..default() },
        );
        // (only if the page is still there by the time this is carried out: letters cut for one that
        // has just been taken away belong to nobody, and lie in the corner of the screen for good)
        commands.entity(e).queue_silenced(move |mut it: EntityWorldMut| {
            it.with_children(|p| {
                p.spawn(under);
                p.spawn(over);
            });
        });
    }
}

/// A number that gets where it is going by counting. Sits on a [`Sticker`]; set `to`.
#[derive(Component)]
pub struct Rolling {
    pub to: f64,
    shown: f64,
    write: fn(i64) -> String,
}

impl Rolling {
    pub fn new(v: f64, write: fn(i64) -> String) -> Self {
        Self { to: v, shown: v, write }
    }
}

/// 12,345.
pub fn commas(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::with_capacity(s.len() + 4);
    if n < 0 {
        out.push('-');
    }
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn roll_numbers(time: Res<Time<Real>>, mut q: Query<(&mut Rolling, &mut Sticker, Option<&mut Motion>)>) {
    let dt = time.delta_secs().min(0.05) as f64;
    for (mut r, mut s, motion) in &mut q {
        if r.shown == r.to && !s.is_added() {
            continue;
        }
        let was = r.shown.round() as i64;
        let gap = r.to - r.shown;
        let step = gap * (1.0 - (-11.0 * dt).exp()) + gap.signum() * dt * 6.0;
        r.shown = if step.abs() >= gap.abs() { r.to } else { r.shown + step };
        let now = r.shown.round() as i64;
        let text = (r.write)(now);
        if Sticker::say(&mut s, text) && now > was {
            if let Some(mut m) = motion {
                m.punch(0.35);
            }
        }
    }
}

// ------------------------------------------------------------------ motion

/// The accessibility settings, as motion cares about them.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Feel {
    /// How much anything may shake (the screenshake slider; less again if photosensitive).
    pub shake: f32,
    /// Whether anything may flash at all.
    pub flash: bool,
    /// The most any motion gets through in one frame, seconds: a hitch must not swallow an
    /// arrival. (The photographer's tools let it hurry.)
    pub step: f32,
}

impl Default for Feel {
    fn default() -> Self {
        // (`--dev --hurry`: for working the pages by hand where a frame takes half a second)
        Self { shake: 1.0, flash: true, step: if crate::dev_flag("--hurry") { 0.2 } else { 0.034 } }
    }
}

fn read_feel(save: Res<MetaSave>, mut feel: ResMut<Feel>) {
    if save.is_changed() {
        let a = &save.accessibility;
        let new = Feel { shake: save.shake_scale * if a.photosensitive { 0.4 } else { 1.0 }, flash: !(a.flash_reduction || a.photosensitive), ..*feel };
        feel.set_if_neq(new);
    }
}

/// How a thing turns up.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Entrance {
    #[default]
    Already,
    /// Grows from nothing, a little too far, and settles.
    Pop,
    /// Comes in from this far off, UI units, and overshoots.
    From(Vec2),
    /// Slapped down: big, then stuck.
    Slap,
}

/// How long an entrance takes.
const ARRIVE: f32 = 0.30;

/// Everything that moves a node about: see the module doc.
#[derive(Component, Clone, Debug)]
#[require(UiTransform)]
pub struct Motion {
    /// How crooked it sits, radians, clockwise.
    pub tilt: f32,
    /// How big it is at rest.
    pub size: f32,
    pub entrance: Entrance,
    /// Seconds before it turns up (nothing shows until then).
    pub delay: f32,
    age: f32,
    /// Breathing: how much bigger it gets, and how fast.
    pub throb: (f32, f32),
    /// Trembling, UI units.
    pub shiver: f32,
    /// A steady push, for whoever wants to lay it out by hand.
    pub nudge: Vec2,
    /// How far it lifts off the page when pointed at, UI units.
    pub rise: f32,
    /// Springs, each a place and a speed: pointed at, pressed, punched.
    lift: Vec2,
    squash: Vec2,
    kick: Vec2,
}

impl Default for Motion {
    fn default() -> Self {
        Self { tilt: 0.0, size: 1.0, entrance: Entrance::Already, delay: 0.0, age: 0.0, throb: (0.0, 0.0), shiver: 0.0, nudge: Vec2::ZERO, rise: 2.0, lift: Vec2::ZERO, squash: Vec2::ZERO, kick: Vec2::ZERO }
    }
}

impl Motion {
    pub fn tilted(tilt: f32) -> Self {
        Self { tilt, ..default() }
    }

    pub fn pop(delay: f32) -> Self {
        Self { entrance: Entrance::Pop, delay, ..default() }
    }

    pub fn from(way: Vec2, delay: f32) -> Self {
        Self { entrance: Entrance::From(way), delay, ..default() }
    }

    pub fn slap(tilt: f32, delay: f32) -> Self {
        Self { tilt, entrance: Entrance::Slap, delay, ..default() }
    }

    /// Any of the above, stuck on crooked.
    pub fn leaning(self, tilt: f32) -> Self {
        Self { tilt, ..self }
    }

    /// Any of the above, breathing: this much bigger, so many times a second.
    pub fn throbbing(self, by: f32, hz: f32) -> Self {
        Self { throb: (by, hz), ..self }
    }

    /// Any of the above, coming up further to meet the pointer.
    pub fn rising(self, rise: f32) -> Self {
        Self { rise, ..self }
    }

    /// Jump: something just happened to this. 1 is a good hard one.
    pub fn punch(&mut self, how_hard: f32) {
        self.kick.y = (self.kick.y + 9.0 * how_hard).min(12.0);
    }

    /// Turn up again.
    pub fn replay(&mut self) {
        self.age = 0.0;
    }
}

/// Lays something on a page that was there before. (`with_children` is for one that is made in the
/// same breath: if somebody has just taken this one away, its new contents would lie in the corner
/// of the screen for the rest of the evening.)
pub fn onto(commands: &mut Commands, page: Entity, lay: impl FnOnce(&mut Nest)) {
    hand_over(commands, page, false, lay);
}

/// Takes off whatever lies on a page and lays something else on it. (Not `despawn_related`: on a
/// page that has just been taken away the engine ends the game over it.)
pub fn anew(commands: &mut Commands, page: Entity, lay: impl FnOnce(&mut Nest)) {
    hand_over(commands, page, true, lay);
}

/// It is all put on a tray first. If there is no page any more by the time this is carried out, it
/// goes where the tray goes.
fn hand_over(commands: &mut Commands, page: Entity, clear: bool, lay: impl FnOnce(&mut Nest)) {
    let tray = commands.spawn(Node::default()).id();
    commands.entity(tray).with_children(lay);
    commands.entity(page).queue_silenced(move |mut page: EntityWorldMut| {
        if clear {
            page.despawn_related::<Children>();
        }
        let all: Vec<Entity> = page.world().get::<Children>(tray).map_or_else(Vec::new, |kids| kids.iter().collect());
        page.add_children(&all);
    });
    commands.entity(tray).despawn();
}

/// Everything on this page turned up long ago: for one that is laid out again over itself, and
/// was there all along as far as anybody could see. (`commands.spawn(page).queue(kit::settled)`)
pub fn settled(mut page: EntityWorldMut) {
    let root = page.id();
    page.world_scope(|world| {
        let mut line = vec![root];
        while let Some(e) = line.pop() {
            if let Some(mut m) = world.get_mut::<Motion>(e) {
                m.age = 1.0e3;
            }
            line.extend(world.get::<Children>(e).into_iter().flat_map(|kids| kids.iter()));
        }
    });
}

/// Out past the end and back: 0 to 1 with one overshoot.
pub fn overshoot(t: f32, k: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + (k + 1.0) * u * u * u + k * u * u
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn spring(s: &mut Vec2, to: f32, stiff: f32, damp: f32, dt: f32) {
    // small steps, however long the frame was: a stiff spring taken in one stride flies apart
    let n = (dt / 0.017).ceil().max(1.0);
    let h = dt / n;
    for _ in 0..n as u32 {
        s.y += ((to - s.x) * stiff - s.y * damp) * h;
        s.x += s.y * h;
    }
    if (s.x - to).abs() < 1e-4 && s.y.abs() < 1e-3 {
        *s = Vec2::new(to, 0.0);
    }
}

fn animate(time: Res<Time<Real>>, feel: Res<Feel>, mut q: Query<(&mut Motion, &mut UiTransform, Option<&ChildOf>)>, pressed: Query<&Interaction, With<Tactile>>) {
    let dt = time.delta_secs().min(feel.step);
    let t = time.elapsed_secs();
    for (mut m, mut tf, parent) in &mut q {
        // none of this is news to anybody else: do not wake change detection for it
        let m = m.bypass_change_detection();
        m.age += dt;
        let touch = parent.and_then(|p| pressed.get(p.parent()).ok());
        let (over, down) = match touch {
            Some(Interaction::Hovered) => (1.0, 0.0),
            Some(Interaction::Pressed) => (1.0, 1.0),
            _ => (0.0, 0.0),
        };
        spring(&mut m.lift, over, 420.0, 24.0, dt);
        spring(&mut m.squash, down, 900.0, 26.0, dt);
        spring(&mut m.kick, 0.0, 520.0, 20.0, dt);

        let mut scale = Vec2::splat(m.size);
        let mut turn = m.tilt;
        let mut push = m.nudge;
        let u = (m.age - m.delay) / ARRIVE;
        match m.entrance {
            Entrance::Already => {}
            _ if u < 0.0 => scale = Vec2::ZERO,
            Entrance::Pop if u < 1.0 => scale *= if feel.shake > 0.0 { overshoot(u, 2.2).max(0.0) } else { ease_out(u) },
            Entrance::From(way) if u < 1.0 => push += way * (1.0 - if feel.shake > 0.0 { overshoot(u, 1.5) } else { ease_out(u) }),
            Entrance::Slap if u < 0.6 => {
                let k = 1.0 - ease_out(u / 0.6);
                scale *= 1.0 + 0.75 * k;
                turn += 0.16 * k;
            }
            _ => {}
        }
        if m.lift != Vec2::ZERO || m.squash != Vec2::ZERO || m.kick != Vec2::ZERO {
            scale *= 1.0 + 0.055 * m.lift.x + m.kick.x;
            scale *= Vec2::new(1.0 + 0.05 * m.squash.x, 1.0 - 0.13 * m.squash.x);
            turn += m.lift.x * if m.tilt > 0.0 { -0.022 } else { 0.022 };
            push.y += 2.0 * m.squash.x - m.rise * m.lift.x;
        }
        if m.throb.0 != 0.0 {
            scale *= 1.0 + m.throb.0 * (0.5 - 0.5 * (t * m.throb.1 * std::f32::consts::TAU).cos());
        }
        if m.shiver != 0.0 && feel.shake > 0.0 {
            // a tremble, not noise: thirty new places a second at most
            let k = (t * 30.0).floor();
            let n = |a: f32| ((k * 12.9898 + a).sin() * 43_758.547).fract() * 2.0;
            push += Vec2::new(n(1.0), n(5.0)) * m.shiver * feel.shake * 0.5;
        }
        let new = UiTransform { translation: Val2::px(push.x, push.y), scale, rotation: Rot2::radians(turn) };
        if *tf != new {
            *tf = new;
        }
    }
}

/// The dark behind a panel: comes up to this much, quickly, wherever it started.
#[derive(Component)]
pub struct Dim(pub f32);

fn dim(time: Res<Time<Real>>, mut q: Query<(&Dim, &mut BackgroundColor)>) {
    for (d, mut c) in &mut q {
        let a = c.0.alpha();
        if (a - d.0).abs() > 1e-3 {
            let step = d.0 * time.delta_secs().min(0.05) / 0.13;
            c.0.set_alpha(if a < d.0 { (a + step).min(d.0) } else { (a - step).max(d.0) });
        }
    }
}

// ------------------------------------------------------------------ buttons

/// A button built by the kit: the old hover tint leaves it alone, and its strip (its child)
/// does the moving.
#[derive(Component)]
pub struct Tactile;

/// The strip of a button and the tape it is cut from; change it and the strip is repainted.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct TapeStrip(pub Tape);

/// The words on a button.
#[derive(Component)]
pub struct ButtonWords;

/// Tape is brighter under the pointer.
#[allow(clippy::type_complexity)]
fn light_buttons(q: Query<(&Interaction, &Children), (With<Tactile>, Changed<Interaction>)>, mut strips: Query<(&TapeStrip, &mut ImageNode)>) {
    for (i, kids) in &q {
        for kid in kids {
            if let Ok((strip, mut img)) = strips.get_mut(*kid) {
                let base = strip.0.colors().0;
                let c = if *i == Interaction::None { base } else { base.mix(&Color::WHITE, 0.16) };
                if img.color != c {
                    img.color = c;
                }
            }
        }
    }
}

// ------------------------------------------------------------------ tubes

/// A level in a tube. Set `to`; the liquid follows, and what was lost shows pale for a moment.
#[derive(Component)]
pub struct Meter {
    pub to: f32,
    shown: f32,
    ghosted: f32,
    fill: Entity,
    ghost: Entity,
}

impl Meter {
    /// The liquid itself, to colour it or hang something on the end of it.
    pub fn fill(&self) -> Entity {
        self.fill
    }

    /// Empty, at once and with nothing to mourn: the next tube of the same.
    pub fn restart(&mut self) {
        (self.shown, self.ghosted) = (0.0, 0.0);
    }
}

/// An empty tube has nothing in it to glow.
fn wet(level: f32) -> Display {
    if level > 0.0 { Display::Flex } else { Display::None }
}

fn pour(time: Res<Time<Real>>, mut q: Query<&mut Meter>, mut nodes: Query<&mut Node>) {
    let dt = time.delta_secs().min(0.05);
    for mut m in &mut q {
        let to = m.to.clamp(0.0, 1.0);
        if m.shown == to && m.ghosted == to {
            continue;
        }
        let m = m.bypass_change_detection();
        let near = |a: f32, b: f32| (a - b).abs() < 0.0015;
        m.shown += (to - m.shown) * (1.0 - (-18.0 * dt).exp());
        if near(m.shown, to) {
            m.shown = to;
        }
        // it lingers, then goes
        m.ghosted = if m.ghosted < m.shown { m.shown } else { m.ghosted - (0.10 + (m.ghosted - to) * 3.2) * dt };
        if m.ghosted < to || near(m.ghosted, to) {
            m.ghosted = to;
        }
        for (e, level) in [(m.fill, m.shown), (m.ghost, m.ghosted)] {
            if let Ok(mut n) = nodes.get_mut(e) {
                let (w, d) = (Val::Percent((level * 1000.0).round() * 0.1), wet(level));
                if n.width != w || n.display != d {
                    (n.width, n.display) = (w, d);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ dials

/// The shadow over a patch that is not ready yet, drawn back like the hand of a clock. Put it
/// on a round node over the patch and set `left`: 1 is all of the wait still to come.
#[derive(Component, Clone, Copy, PartialEq)]
#[require(Node, BackgroundGradient)]
pub struct Sweep {
    pub left: f32,
    pub shade: Color,
}

impl Sweep {
    /// Over a patch: what is not ready is in the dark.
    pub fn shadow() -> Self {
        Self { left: 0.0, shade: INK.with_alpha(0.66) }
    }
}

fn sweep(mut q: Query<(&Sweep, &mut BackgroundGradient), Changed<Sweep>>) {
    use std::f32::consts::TAU;
    for (s, mut g) in &mut q {
        // sixty-four steps round: nobody can see more on something this small
        let from = (1.0 - s.left.clamp(0.0, 1.0)) * TAU;
        let clear = s.shade.with_alpha(0.0);
        let stops = vec![
            AngularColorStop::new(clear, 0.0),
            AngularColorStop::new(clear, from),
            AngularColorStop::new(s.shade, from),
            AngularColorStop::new(s.shade, TAU),
        ];
        let new = if s.left <= 0.002 { BackgroundGradient::default() } else { BackgroundGradient::from(ConicGradient::new(UiPosition::CENTER, stops)) };
        g.set_if_neq(new);
    }
}

// ------------------------------------------------------------------ notes that follow the pointer

/// A number and what it is a number of are one word: no line ends between the 2 and the s.
pub fn whole(words: &str) -> String {
    let mut out = String::with_capacity(words.len() + 4);
    for word in words.split(' ') {
        let unit = matches!(word.trim_end_matches(['.', ',', ':']), "s" | "m" | "HP");
        if !out.is_empty() {
            out.push(if unit && out.ends_with(|c: char| c.is_ascii_digit()) { '\u{a0}' } else { ' ' });
        }
        out += word;
    }
    out
}

/// Two lines, broken where whoever says it draws breath, if both of them fit; the evenest pair.
fn breath(words: &str, wide: f32, measure: impl Fn(&str) -> f32) -> Option<String> {
    let stops = words.match_indices(' ').filter(|(i, _)| words[..*i].ends_with(['.', '?', '!', ';', ':']));
    let long = |i: usize| measure(&words[..i]).max(measure(&words[i + 1..]));
    let (at, _) = stops.map(|(i, _)| (i, long(i))).filter(|(_, w)| *w <= wide).min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(format!("{}\n{}", &words[..at], &words[at + 1..]))
}

/// Point at this to read about it. Needs an `Interaction` on a node (both added for you: what
/// hangs on something that is no node is laid out nowhere, and the word ASSISTED once hung there).
/// With nothing in it, nothing turns up.
#[derive(Component, Clone, Default)]
#[require(Interaction, Node)]
pub struct Tip {
    pub head: String,
    pub body: String,
    /// What Milo thinks.
    pub aside: String,
}

#[derive(Component)]
struct TipNote;
#[derive(Component)]
struct TipPart(u8);

#[allow(clippy::type_complexity)]
fn show_tips(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut asked: Local<(f32, f32)>,
    kit: Res<Kit>,
    (tips, notes, acts): (Query<(&Tip, &Interaction, &InheritedVisibility)>, Query<&Tip>, Res<crate::input::Acts>),
    (finger, kids, places): (Res<super::finger::Finger>, Query<&Children>, Query<(&ComputedNode, &bevy::ui::UiGlobalTransform)>),
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    ui_scale: Res<UiScale>,
    mut note: Query<(&mut Node, &ComputedNode, &mut Visibility), With<TipNote>>,
    mut parts: Query<(&TipPart, &mut Text, &mut Node), Without<TipNote>>,
) {
    // (what the finger is on may only have one inside it: a row, and the patch at the end of it)
    let on = finger.on().filter(|_| finger.is_out());
    let tip = if finger.is_out() {
        on.and_then(|e| std::iter::once(e).chain(kids.iter_descendants(e)).filter_map(|e| notes.get(e).ok()).find(|t| !t.head.is_empty()))
    } else {
        tips.iter().find(|(t, i, v)| **i != Interaction::None && v.get() && !t.head.is_empty()).map(|(t, ..)| t)
    };
    let Ok((mut node, size, mut vis)) = note.single_mut() else {
        if tip.is_some() {
            commands
                .spawn((
                    TipNote,
                    kit.paper(Node { position_type: PositionType::Absolute, max_width: Val::Px(330.0), padding: SHEET_PAD, ..column(4.0) }),
                    GlobalZIndex(900),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    p.spawn((TipPart(0), Text::default(), kit.font(&kit.display, 18.0), TextColor(INK), Pickable::IGNORE));
                    p.spawn((TipPart(1), Text::default(), kit.font(&kit.text, 14.0), TextColor(INK), Pickable::IGNORE));
                    p.spawn((TipPart(2), Text::default(), kit.font(&kit.hand, 16.0), TextColor(PEN), Pickable::IGNORE));
                });
        }
        return;
    };
    /// A pointer on its way across the page is not a question; one that has come to rest is. And
    /// whoever has had one answer gets the next at once.
    const REST: f32 = 0.13;
    const TALKING: f32 = 0.35;
    let (rest, talking) = &mut *asked;
    *talking = (*talking - time.delta_secs()).max(0.0);
    let Some(tip) = tip else {
        vis.set_if_neq(Visibility::Hidden);
        *rest = 0.0;
        return;
    };
    *rest += time.delta_secs();
    for (part, mut text, mut n) in &mut parts {
        let s = whole(&super::caps::in_words([&tip.head, &tip.body, &tip.aside][part.0 as usize], &acts));
        say(&mut text, &s);
        let d = if s.is_empty() { Display::None } else { Display::Flex };
        if n.display != d {
            n.display = d;
        }
    }
    // (a sheet left to find its own width measures its height as if nothing in it wrapped)
    let wide = [&tip.head, &tip.body, &tip.aside].iter().flat_map(|s| s.lines()).any(|l| l.chars().count() > 38);
    let width = if wide { Val::Px(330.0) } else { Val::Auto };
    if node.width != width {
        node.width = width;
    }
    let Some(w) = windows.iter().next() else { return };
    let k = ui_scale.0.max(0.01);
    let room = Vec2::new(w.width(), w.height()) / k;
    let size = size.size * size.inverse_scale_factor;
    let to = if let Some((node, at)) = on.and_then(|e| places.get(e).ok()) {
        let (scale, _, mid) = at.to_scale_angle_translation();
        let s = node.inverse_scale_factor;
        beside(mid * s, node.size * scale * s * 0.5, size, room)
    } else {
        let Some(at) = w.cursor_position() else { return };
        let at = at / k;
        let mut to = at + Vec2::new(18.0, 14.0);
        if to.x + size.x > room.x - 6.0 {
            to.x = (at.x - size.x - 12.0).max(6.0);
        }
        if to.y + size.y > room.y - 6.0 {
            to.y = (at.y - size.y - 12.0).max(6.0);
        }
        to
    };
    let (l, t) = (Val::Px(to.x.round()), Val::Px(to.y.round()));
    if node.left != l || node.top != t {
        (node.left, node.top) = (l, t);
    }
    if *rest > REST || *talking > 0.0 {
        *talking = TALKING;
        vis.set_if_neq(Visibility::Inherited);
    }
}

/// Where a note goes that is about the thing under the finger: not over it, and not under his hand,
/// which comes from below on the right.
fn beside(mid: Vec2, half: Vec2, size: Vec2, room: Vec2) -> Vec2 {
    const OFF: f32 = 16.0;
    const HAND: f32 = 54.0;
    let across = |y: f32| Vec2::new((mid.x - size.x * 0.5).clamp(6.0, (room.x - size.x - 6.0).max(6.0)), y);
    let along = |x: f32| Vec2::new(x, (mid.y - half.y).clamp(6.0, (room.y - size.y - 6.0).max(6.0)));
    let above = across(mid.y - half.y - OFF - size.y);
    let below = across(mid.y + half.y + HAND);
    let (left, right) = (along(mid.x - half.x - OFF - size.x), along(mid.x + half.x + HAND));
    let fits = |at: &Vec2| at.cmpge(Vec2::splat(5.0)).all() && (*at + size).cmple(room - 5.0).all();
    // (over a line of a list is the line he reads next)
    let order = if super::finger::is_a_line(half) { [right, left, above, below] } else { [above, right, left, below] };
    order.into_iter().find(fits).unwrap_or(above.max(Vec2::splat(6.0)))
}

// ------------------------------------------------------------------ making it all

pub struct KitPlugin;

/// The last hand on every page before it is laid out. Whoever takes a page away after `Update` goes
/// before this (`panels::clear_away`).
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct LastTouch;

impl Plugin for KitPlugin {
    fn build(&self, app: &mut App) {
        let world = app.world_mut();
        let kit = make(world);
        world.insert_resource(kit);
        app.init_resource::<Feel>()
            .init_resource::<Enlarger>()
            .init_resource::<super::LastFit>()
            .add_systems(PreUpdate, read_feel)
            .add_systems(Update, (light_buttons, show_tips))
            // last thing before layout, so what a system asked for this frame is on screen
            // this frame
            // (and before anybody works out what can be seen and what lies over what: the letters
            // of a sticker are cut in here, and on a page that was laid out again they were under
            // the dark behind it for a frame, headline and prices and all; and a key that is drawn
            // after that is blank for a frame)
            .add_systems(
                PostUpdate,
                (super::caps::print, super::caps::name_them, roll_numbers, cut_stickers, pour, sweep, dim, super::cards::animate_cards, super::cards::animate_ghosts, animate)
                    .chain()
                    .in_set(LastTouch)
                    .before(UiSystems::Prepare)
                    .before(UiSystems::Stack)
                    .before(VisibilitySystems::VisibilityPropagate),
            )
            // (the layout says how large)
            .add_systems(PostUpdate, enlarge.after(UiSystems::Layout));
    }
}

/// What is on a weapon's patch, and a head altogether, is a photograph of the model.
fn finish(p: Patch, b: &mut super::ink::Board) {
    match p {
        Patch::Weapon(k) => still::weapon(b, k, patches::UNITS),
        Patch::Head(k) => still::helmet(b, k, patches::UNITS),
        _ => {}
    }
}

/// A picture for the GPU: its bytes, and those of so many smaller copies of it behind them.
fn texture(w: u32, h: u32, levels: u32, data: Vec<u8>) -> Image {
    let size = Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let mut img = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.sampler = ImageSampler::linear();
    img.texture_descriptor.mip_level_count = levels;
    img.data = Some(data);
    img
}

/// Draw everything there is to draw. Half a second of one core; it is spread over several.
fn make(world: &mut World) -> Kit {
    let started = std::time::Instant::now();
    let (faces, sheet, stock) = std::thread::scope(|s| {
        let faces = s.spawn(typeface::make_all);
        let stock = s.spawn(|| {
            let white = |b: super::ink::Board, bleed: u32| (b.w as u32, b.h as u32, b.bytes(bleed));
            let mut v = vec![
                white(stock::paper(), hue::INK),
                white(stock::slate(), hue::INK),
                white(stock::tape(), hue::INK),
                white(stock::card(), hue::INK),
                white(stock::card_back(), hue::INK),
                white(stock::stamp(), 0xFFFFFF),
                white(stock::burst(), hue::INK),
            ];
            v.extend(Trim::ALL.map(|t| white(stock::trim(t), hue::INK)));
            v.push(white(stock::lasso(), hue::INK));
            v
        });
        let sheet = Sheet::make(finish);
        (faces.join(), sheet, stock.join())
    });
    let mut stock = stock.unwrap_or_default().into_iter();

    let mut images = world.resource_mut::<Assets<Image>>();
    let atlas = images.add(texture(sheet.width, sheet.height, sheet.levels, sheet.data));
    let order = Arc::new(sheet.order);
    let mut picture = |w: u32, h: u32, data: Vec<u8>| images.add(texture(w, h, 1, data));
    let mut next = |picture: &mut dyn FnMut(u32, u32, Vec<u8>) -> Handle<Image>| stock.next().map(|(w, h, d)| picture(w, h, d)).unwrap_or_default();
    let [paper, slate, strip, card, back, stamp, burst] = std::array::from_fn(|_| next(&mut picture));
    let trims = std::array::from_fn(|_| next(&mut picture));
    let lasso = next(&mut picture);
    let glow = picture(128, 128, soft_disc());
    let snow = [0x2545_F491, 0x9E37_79B1].map(|seed| {
        let (w, h, d) = stock::snow(seed);
        picture(w, h, d)
    });
    let [edges, rays] = [stock::edges(), stock::rays()].map(|(w, h, d)| picture(w, h, d));

    for h in &snow {
        if let Some(i) = images.get_mut(h) {
            // flecks with edges on them
            i.sampler = ImageSampler::nearest();
        }
    }

    let mut fonts = world.resource_mut::<Assets<Font>>();
    let mut add = |bytes: Vec<u8>| match Font::try_from_bytes(bytes) {
        Ok(f) => fonts.add(f),
        Err(e) => {
            error!("a typeface did not parse, falling back: {e:?}");
            Handle::default()
        }
    };
    let made = faces.unwrap_or_else(|_| typeface::make_all());
    let widths = Arc::new(made.each_ref().map(|m| m.widths.clone()));
    let mut made = made.into_iter();
    let mut cut = || made.next().map(|m| (m.front, m.ink)).unwrap_or_default();
    let (d, d_ink) = cut();
    let (t, t_ink) = cut();
    let (l, _) = cut();
    let (h, _) = cut();
    let default_face = t.clone();
    let display = add(d);
    let text = add(t);
    let kit = Kit {
        display_ink: d_ink.map(&mut add).unwrap_or_else(|| display.clone()),
        text_ink: t_ink.map(&mut add).unwrap_or_else(|| text.clone()),
        display,
        text,
        label: add(l),
        hand: add(h),
        atlas,
        order,
        paper,
        slate,
        strip,
        card,
        back,
        trims,
        stamp,
        burst,
        rays,
        glow,
        snow,
        edges,
        lasso,
        widths,
    };
    // Bevy's own font is a monospace with half the characters missing (KNOWN_ISSUES L66: an em
    // dash was a box). Ours takes its place, so nothing can fall back to it.
    if let Ok(f) = Font::try_from_bytes(default_face) {
        let _ = fonts.insert(AssetId::default(), f);
    }
    info!("the kit is made: {} patches, 6 cuts of type, in {:.0} ms", kit.order.len(), started.elapsed().as_secs_f32() * 1000.0);
    kit
}

/// The large pictures there are, and the ones that are being drawn.
#[derive(Resource, Default)]
struct Enlarger {
    done: Vec<(Patch, usize, Handle<Image>)>,
    drawing: Vec<(Patch, usize, Task<Vec<u8>>)>,
}

/// So many of them are kept for the next time.
const KEPT: usize = 64;

/// A patch that has more pixels on this screen than in the atlas is drawn again at the size it has
/// here: a card's picture is three times the atlas's on a 4K screen, and was soft. It is done off to
/// one side; the small one stands in for the few frames it takes, while the page is still arriving.
/// Nobody has to ask for it, and whoever lays another patch on a node lays it as ever.
fn enlarge(kit: Res<Kit>, mut e: ResMut<Enlarger>, mut images: ResMut<Assets<Image>>, mut shown: Query<(&ComputedNode, &mut ImageNode)>) {
    let Enlarger { done, drawing } = &mut *e;
    // too many: only those that somebody is looking at stay (asked before new ones come in, which
    // nobody has a hold of yet)
    if done.len() > KEPT {
        done.retain(|(.., h)| matches!(h, Handle::Strong(h) if Arc::strong_count(h) > 1));
    }
    drawing.retain_mut(|(p, px, task)| {
        let Some(data) = check_ready(task) else { return true };
        done.push((*p, *px, images.add(texture(*px as u32, *px as u32, 2, data))));
        false
    });
    for (node, mut image) in &mut shown {
        let wide = node.size().max_element();
        let (small, fits) = (image.image == kit.atlas, wide <= patches::CELL as f32);
        if small && fits || !matches!(image.image_mode, NodeImageMode::Stretch) {
            continue;
        }
        // which patch it is, the picture says
        let which = if small { image.rect.and_then(|r| kit.order.get(Sheet::index(r.min)).copied()) } else { done.iter().find(|(.., h)| *h == image.image).map(|d| d.0) };
        let Some(p) = which else { continue };
        if fits {
            // the window has been made smaller
            let back = kit.patch_image(p);
            (image.image, image.rect) = (back.image, back.rect);
            continue;
        }
        // a little over, for one that is pointed at; and in steps, or a window that is being pulled
        // larger would have them all drawn again at every pixel of it
        let px = ((wide * 1.1) as usize).next_multiple_of(64).min(768);
        if let Some((.., large)) = done.iter().find(|d| (d.0, d.1) == (p, px)) {
            if image.image != *large {
                image.image = large.clone();
                image.rect = None;
            }
        } else if !drawing.iter().any(|d| (d.0, d.1) == (p, px)) {
            let task = AsyncComputeTaskPool::get().spawn(async move {
                let mut b = patches::draw(p, px);
                finish(p, &mut b);
                let mut data = b.bytes(hue::INK);
                data.extend(b.halved().bytes(hue::INK));
                data
            });
            drawing.push((p, px, task));
        }
    }
}

/// A soft round light, 128 across.
fn soft_disc() -> Vec<u8> {
    (0..128 * 128)
        .flat_map(|i| {
            let p = Vec2::new((i % 128) as f32 - 63.5, (i / 128) as f32 - 63.5) / 64.0;
            let k = (1.0 - p.length()).clamp(0.0, 1.0);
            [255, 255, 255, (k * k * (3.0 - 2.0 * k) * 255.0) as u8]
        })
        .collect()
}

/// A page that is laid out anew has the new things on it and nothing else; and of one that has been
/// taken away in the same breath nothing is left.
fn anew_check() -> Result<(), String> {
    let mut w = World::new();
    let two = |p: &mut Nest| {
        p.spawn(Node::default()).with_child(Node::default());
    };
    let page = w.spawn(Node::default()).id();
    for lay in [anew, anew, onto] {
        lay(&mut w.commands(), page, two);
        w.flush();
    }
    let count = |w: &mut World| w.query::<&Node>().iter(w).count();
    let (on_it, there) = (w.get::<Children>(page).map_or(0, |kids| kids.len()), count(&mut w));
    if (on_it, there) != (2, 5) {
        return Err(format!("a page laid out twice and added to has {on_it} things on it, and there are {there} altogether"));
    }
    let mut commands = w.commands();
    commands.entity(page).despawn();
    for lay in [anew, onto] {
        lay(&mut commands, page, two);
    }
    w.flush();
    match count(&mut w) {
        0 => Ok(()),
        n => Err(format!("of a page that was taken away {n} things are left lying about")),
    }
}

/// Everything there is a picture of, and nobody is missing one.
pub fn self_check() -> Result<(), String> {
    anew_check()?;
    let all = Patch::all();
    if let Some((i, p)) = all.iter().enumerate().find(|(i, p)| all[..*i].contains(p)) {
        return Err(format!("patch {i}, {p:?}, is on the sheet twice"));
    }
    if let Some(i) = (0..all.len()).find(|i| Sheet::index(Sheet::corner(*i)) != *i) {
        return Err(format!("the atlas does not find patch {i} again"));
    }
    for (i, m) in typeface::make_all().into_iter().enumerate() {
        for bytes in [Some(m.front), m.ink].into_iter().flatten() {
            Font::try_from_bytes(bytes).map_err(|e| format!("typeface {i} does not parse: {e:?}"))?;
        }
    }
    let mut words: Vec<String> = Vec::new();
    for p in &all {
        match p {
            Patch::Weapon(k) => words.extend([k.def().name.into(), k.def().desc.into()]),
            Patch::Item(k) => words.extend([k.def().name.into(), k.def().desc.into(), k.effect(1.0).unwrap_or_default()]),
            Patch::Tome(k) => words.extend([k.def().name.into(), k.def().desc.into()]),
            Patch::Stat(k) => words.push(k.label(0.5)),
            Patch::Head(k) => words.extend([k.def().name.into(), k.def().desc.into()]),
            _ => {}
        }
    }
    for w in &words {
        let gone = typeface::missing(w);
        if !gone.is_empty() {
            return Err(format!("the typeface has no {gone:?} for {w:?}"));
        }
    }
    let bound = "Stand still 2\u{a0}s, and it goes up. At 1\u{a0}HP: once, within 9\u{a0}m. Or a s";
    if whole(&bound.replace('\u{a0}', " ")) != bound {
        return Err(format!("{:?} is what becomes of {bound:?}", whole(&bound.replace('\u{a0}', " "))));
    }
    // (a letter is one wide here)
    for (words, want) in [
        ("Hang on by a thread. Thrive there", Some("Hang on by a thread.\nThrive there")),
        ("one. two of them. and three", Some("one. two of them.\nand three")),
        ("Never misses. The scope keeps watching after", None),
        ("Paid by the rock and no more", None),
    ] {
        let got = breath(words, 24.0, |s| s.len() as f32);
        if got.as_deref() != want {
            return Err(format!("{words:?} is broken as {got:?}"));
        }
    }
    let stock = [("paper", stock::paper()), ("tape", stock::tape()), ("card", stock::card()), ("card's back", stock::card_back()), ("stamp", stock::stamp()), ("burst", stock::burst())];
    if let Some((what, _)) = stock.iter().chain(&super::scraps::cuttings()).find(|(_, b)| b.runs_off()) {
        return Err(format!("the {what} runs over the edge of its own picture, and goes in steps at an angle"));
    }
    if SuitKind::ALL.iter().any(|k| still::window(*k).half.min_element() < 0.05) {
        return Err("a helmet on a patch has no window to put eyes in".into());
    }
    Ok(())
}
