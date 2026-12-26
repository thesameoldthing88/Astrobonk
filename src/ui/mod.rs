pub mod badge;
pub mod caps;
pub mod cards;
pub mod chips;
pub mod clicks;
pub mod console;
pub mod coop_hud;
pub mod dark;
pub mod dial;
pub mod facts;
pub mod finger;
pub mod front;
pub mod glove;
pub mod hands;
pub mod hud;
pub mod ink;
pub mod kit;
pub mod leg;
pub mod lettering;
pub mod logo;
pub mod markers;
pub mod marks;
pub mod menus;
pub mod numbers;
pub mod panels;
pub mod patches;
pub mod peel;
pub mod radio;
pub mod receipt;
pub mod reel;
pub mod route;
pub mod scraps;
pub mod settings;
pub mod shelf;
pub mod sheet;
pub mod still;
pub mod stock;
pub mod table;
pub mod title;
pub mod tour;
pub mod tray;
pub mod typeface;
pub mod visit;
pub mod visor;
pub mod wardrobe;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;

// ------------------------------------------------------------ what is on the glass

/// Something to be read or pressed: the radio does not print over it (`radio.rs`). Goes on the
/// node that holds the place, not on the one inside it that jumps about. Buttons, and the pieces
/// of a page laid out in a [`fit_column`], need no telling.
#[derive(Component)]
pub struct Taken;

/// What is where, in UI units from the top left corner of the window.
#[derive(SystemParam)]
pub struct Glass<'w, 's> {
    pages: Query<'w, 's, (&'static FitToScreen, &'static Children)>,
    taken: Query<'w, 's, Entity, Or<(With<Taken>, With<kit::Tactile>)>>,
    nodes: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform, &'static InheritedVisibility)>,
    hud: Query<'w, 's, Entity, With<hud::HudRoot>>,
    windows: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    ui: Res<'w, UiScale>,
}

impl Glass<'_, '_> {
    /// How big it is.
    pub fn size(&self) -> Vec2 {
        self.windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| Vec2::new(w.width(), w.height())) / self.ui.0.max(0.01)
    }

    /// The place a node has, if it is there to be seen.
    pub fn place(&self, node: Entity) -> Option<Rect> {
        self.nodes.get(node).ok().filter(|(.., v)| v.get()).and_then(|(n, at, _)| place_of(n, at))
    }

    /// The pieces of the page that lies on it, if one does. (Shown or not: a page is hidden for the
    /// frame it takes to find out how big it is, and has no pieces before that.)
    fn page(&self) -> impl Iterator<Item = Rect> + '_ {
        let pages = self.pages.iter().filter(|(p, _)| **p == FitToScreen::Panel);
        pages.flat_map(|(_, kids)| kids.iter()).filter_map(|k| self.nodes.get(k).ok()).filter_map(|(n, at, _)| place_of(n, at))
    }

    /// Whether a page lies on it, and has found its place. (The phase of the run says so a frame
    /// or two before there is anything to make room for.)
    pub fn has_page(&self) -> bool {
        self.page().next().is_some()
    }

    /// Every place that is taken. (He puts the HUD on like a helmet, and it swings a little past its
    /// place before it sits, `hud::helmet`. What counts is where it sits: asked in the middle of
    /// that, the strip found the clock in its way, and hung beside it until the next page.)
    pub fn taken(&self) -> Vec<Rect> {
        let mid = 0.5 * self.size();
        let worn = self.hud.iter().next().and_then(|e| self.nodes.get(e).ok()).filter(|(.., seen)| seen.get());
        let swing = worn.map_or(1.0, |(_, at, _)| at.to_scale_angle_translation().0.x.max(0.01));
        let sits = |r: Rect| Rect::from_corners(mid + (r.min - mid) / swing, mid + (r.max - mid) / swing);
        self.taken.iter().filter_map(|e| self.place(e)).map(sits).chain(self.page()).collect()
    }
}

/// Where a node is drawn, in UI units.
pub fn place_of(node: &ComputedNode, at: &UiGlobalTransform) -> Option<Rect> {
    let (scale, _, mid) = at.to_scale_angle_translation();
    let k = node.inverse_scale_factor;
    let size = node.size * scale.abs() * k;
    (size.min_element() > 0.5).then(|| Rect::from_center_size(mid * k, size))
}

/// Full-screen centered overlay container.
pub fn overlay_root() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        top: Val::Px(0.0),
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(14.0),
        // the margin `FitToScreen` keeps clear of the window edge
        padding: UiRect::all(Val::Px(8.0)),
        ..default()
    }
}

/// `overlay_root` for a panel shown over a live run: its content centers in, and fits to,
/// the space between the HUD's top and bottom bands, so a card never lands on the timer, the
/// boss bar or the HP bar at any UI scale (`hud::keep_panels_clear_of_hud` keeps the top band
/// matched to whether a boss bar is up).
pub fn run_overlay_root() -> impl Bundle {
    (
        RunOverlay,
        Node {
            padding: UiRect {
                left: Val::Px(8.0),
                right: Val::Px(8.0),
                top: Val::Px(crate::config::HUD_TOP_BAND),
                bottom: Val::Px(crate::config::HUD_BOTTOM_BAND),
            },
            ..overlay_root()
        },
    )
}

/// An overlay laid out by `run_overlay_root`.
#[derive(Component)]
pub struct RunOverlay;

// ------------------------------------------------------------ fitting the screen
//
// §13 offers the UI at up to 150%, which on a 1280x720 screen leaves 853x480 UI units, and a
// few screens hold more than that. Each layout reflows first (the choice cards narrow, the
// long lists scroll); what still does not fit is brought down to size one of two ways:
//  * a menu screen, the only thing on screen, eases the UI scale itself while it is up
//    (`MenuFit`): text stays crisp, and clipping and hit-testing stay exact;
//  * a panel over a live run shrinks just itself with a `UiTransform`, so the HUD behind it
//    keeps its size. Those panels hold no scroll lists: Bevy clips a scrolled node at its
//    untransformed size.

/// Marks the box a screen's content lives in — the one child of its overlay, so there is a
/// single thing to measure against the room the overlay leaves.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum FitToScreen {
    /// Over a live run (choice, chest, shop, pause, settings): shrinks itself.
    Panel,
    /// A whole menu screen: eases the UI scale.
    Menu,
}

/// How far the UI scale is eased below what the window allows so the current menu screen
/// fits (1 = not at all). `settings::apply_ui_scale` multiplies it in.
#[derive(Resource)]
pub struct MenuFit(pub f32);

impl Default for MenuFit {
    fn default() -> Self {
        Self(1.0)
    }
}

/// What the in-run panel on screen was last scaled to.
#[derive(Resource)]
pub struct LastFit(pub f32);

impl Default for LastFit {
    fn default() -> Self {
        Self(1.0)
    }
}

/// The column an in-run panel stacks its content in. Hidden until its first fit (the frame
/// after it is laid out), so an oversized panel never shows at full size first. A panel laid
/// out `again` (a card banished, something sold) takes over the last one's fit and is there
/// from its first frame: to be gone for one would be a flicker.
pub fn fit_column(again: Option<f32>) -> impl Bundle {
    (FitToScreen::Panel, if again.is_some() { Visibility::Inherited } else { Visibility::Hidden }, UiTransform::from_scale(Vec2::splat(again.unwrap_or(1.0))), fit_column_node())
}

/// The column a menu screen stacks its content in. Bounded in height too, so a scroll list
/// inside (`flex_shrink`, a small `min_height`) gives up height before the whole screen has
/// to shrink — only for columns whose other children keep a fixed width: Taffy measures a
/// wrapping row's minimum height at its widest, and would squash it.
pub fn menu_column() -> impl Bundle {
    (FitToScreen::Menu, Visibility::Hidden, Node { max_height: Val::Percent(100.0), ..fit_column_node() })
}

fn fit_column_node() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(14.0),
        // bounded by the overlay, so a row inside can be sized as a share of the screen
        max_width: Val::Percent(100.0),
        ..default()
    }
}

/// Room over need for a fit box, both in physical px at the layout just done: below 1, it
/// does not fit. The need is the box itself, or what its children take laid end to end with
/// its gaps, padding and border if that is more: a height-bounded column is clamped to the
/// room however much it holds (and Taffy's content size would count a scroll list's whole
/// scrolled content). `None` until it has been laid out.
fn fit_ratio(node: &ComputedNode, style: &Node, parent: &ComputedNode, kids: Option<&Children>, sizes: &Query<&ComputedNode>) -> Option<f32> {
    // the parent's padding is what it keeps clear: a margin at the window edge, and the HUD
    // bands for an in-run panel
    let room = parent.size - parent.padding.min_inset - parent.padding.max_inset;
    let mut stack = Vec2::ZERO;
    let mut n = 0u32;
    for kid in kids.into_iter().flatten() {
        let Ok(k) = sizes.get(*kid) else { continue };
        stack.x = stack.x.max(k.size.x);
        stack.y += k.size.y;
        n += 1;
    }
    let gap = match style.row_gap {
        Val::Px(g) => g / node.inverse_scale_factor.max(1e-4),
        _ => 0.0,
    };
    let frame = node.padding.min_inset + node.padding.max_inset + node.border.min_inset + node.border.max_inset;
    stack.y += gap * n.saturating_sub(1) as f32;
    let need = node.size.max(stack + frame);
    (need.min_element() > 0.0 && room.min_element() > 0.0).then(|| (room / need).min_element())
}

#[allow(clippy::type_complexity)]
pub fn fit_panels(
    mut q: Query<(&FitToScreen, &ComputedNode, &Node, &ChildOf, Option<&Children>, &mut UiTransform, &mut Visibility)>,
    sizes: Query<&ComputedNode>,
    mut last: ResMut<LastFit>,
) {
    for (kind, node, style, child_of, kids, mut tf, mut vis) in &mut q {
        if *kind != FitToScreen::Panel {
            continue;
        }
        let Some(ratio) = sizes.get(child_of.parent()).ok().and_then(|p| fit_ratio(node, style, p, kids, &sizes)) else { continue };
        let s = ratio.min(1.0);
        // a small dead band: text reflow nudges sizes by a pixel from frame to frame
        if (tf.scale.x - s).abs() > 0.004 {
            tf.scale = Vec2::splat(s);
        }
        last.0 = tf.scale.x;
        if *vis == Visibility::Hidden {
            *vis = Visibility::Inherited;
        }
    }
}

/// Ease `MenuFit` until every menu screen on show fits, then reveal it. Runs before
/// `apply_ui_scale`, so the layout it measures is the one done at the current `UiScale`.
#[allow(clippy::type_complexity)]
pub fn fit_menus(
    mut q: Query<(Entity, &FitToScreen, &ComputedNode, &Node, &ChildOf, Option<&Children>, &mut Visibility)>,
    sizes: Query<&ComputedNode>,
    ui_scale: Res<UiScale>,
    save: Res<crate::save::MetaSave>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut fit: ResMut<MenuFit>,
    // (the screen being fitted, adjustments in a row without settling): wrapping text can
    // make a screen's height jump as the scale moves, so a fit that keeps hunting stops
    // where it is until the screen changes
    mut tries: Local<(Option<Entity>, u32)>,
) {
    let base = settings::full_ui_scale(save.accessibility.ui_scale, windows.iter().next());
    let mut target: Option<f32> = None;
    let mut first = None;
    for (e, kind, node, style, child_of, kids, _) in &q {
        if *kind != FitToScreen::Menu {
            continue;
        }
        // the screen underneath (the oldest), not an overlay on it like the join panel
        first = Some(first.map_or(e, |f: Entity| f.min(e)));
        let Some(ratio) = sizes.get(child_of.parent()).ok().and_then(|p| fit_ratio(node, style, p, kids, &sizes)) else { return };
        // grow back only with real slack (a closed list), so a screen sitting right at the
        // edge does not hunt
        let r = if ratio > 1.0 && ratio < 1.03 { 1.0 } else { ratio };
        let t = (ui_scale.0 * r).min(base);
        target = Some(target.map_or(t, |x: f32| x.min(t)));
    }
    let Some(target) = target else {
        fit.0 = 1.0;
        *tries = (None, 0);
        return;
    };
    // A new screen starts again from the full scale and eases down only as far as it needs.
    if tries.0 != first {
        *tries = (first, 0);
        if fit.0 != 1.0 {
            fit.0 = 1.0;
            return;
        }
    }
    let want = (target / base.max(0.01)).clamp(0.25, 1.0);
    if (want - fit.0).abs() > 0.004 && tries.1 < 8 {
        fit.0 = want;
        tries.1 += 1;
        return;
    }
    if tries.1 < 8 {
        tries.1 = 0;
    }
    for (_, kind, _, _, _, _, mut vis) in &mut q {
        if *kind == FitToScreen::Menu && *vis == Visibility::Hidden {
            *vis = Visibility::Inherited;
        }
    }
}

/// A scroll list the mouse wheel drives while the pointer is over it (Bevy clips and offsets
/// an `Overflow::scroll_y` node but leaves input to the game). Needs `RelativeCursorPosition`
/// — `wheel_scroll_list()` adds both.
#[derive(Component)]
pub struct WheelScroll;

pub fn wheel_scroll_list() -> impl Bundle {
    (WheelScroll, bevy::ui::RelativeCursorPosition::default())
}

/// Shown only while its list has more than fits ("scroll for more").
#[derive(Component)]
pub struct ScrollHint(pub Entity);

/// UI units per wheel notch.
const WHEEL_LINE: f32 = 48.0;

pub fn wheel_scroll(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut q: Query<(&mut ScrollPosition, &ComputedNode, &bevy::ui::RelativeCursorPosition), With<WheelScroll>>,
) {
    let mut dy = 0.0;
    for ev in wheel.read() {
        dy -= match ev.unit {
            bevy::input::mouse::MouseScrollUnit::Line => ev.y * WHEEL_LINE,
            bevy::input::mouse::MouseScrollUnit::Pixel => ev.y,
        };
    }
    if dy == 0.0 {
        return;
    }
    for (mut pos, node, cursor) in &mut q {
        if !cursor.cursor_over() {
            continue;
        }
        let max = ((node.content_size.y - node.size.y) * node.inverse_scale_factor).max(0.0);
        pos.y = (pos.y + dy).clamp(0.0, max);
    }
}

pub fn scroll_hints(lists: Query<&ComputedNode, With<WheelScroll>>, mut hints: Query<(&ScrollHint, &mut Visibility)>) {
    for (hint, mut vis) in &mut hints {
        let more = lists.get(hint.0).is_ok_and(|n| n.content_size.y > n.size.y + 1.0);
        let want = if more { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}
