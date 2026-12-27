//! THE CAMP (`docs/ACT_THREE.md` §3): where he wakes up, and where one comes back to a hundred times.
//! The ground of it, and where everything stands, is `worlds::camp`. Here are its rules: what one can
//! lay a hand on ([`Place`]), sitting down, the one who is there to be hit, and whose camp it is.
//!
//! **Whose**: in a squad the host's. What is on the mast, and with it everything that has turned up
//! since ([`Host`]), is read off what the host wears, which every machine knows (`worn::NetWorn`).
//! The books, the photographs, the ring overhead and who is on the television are everybody's own.
//!
//! **Sitting** is a rule and not only a picture: he does not slide off the chair on a friend's
//! screen. Which seat he has taken is said by the machine he sits at (`InputIntent::seat`, and up to
//! the host with the rest of what his hands do); every machine that moves his body puts him there
//! ([`sit`]); and the pose is `NetTransform::sat`.
//!
//! Below it, what it looks like: `house` puts it up out of `looks`, `mast` and `wires`; `alive` moves
//! it; `line` is the photographs on the washing line; `ring` is what hangs overhead; `view` where the
//! lens goes when he sits down or bends over a picture. None of those is registered in `headless.rs`
//! ([`house::LooksPlugin`]). `page` lays the pages of the front of house over it, `door` is the way
//! out, and `porch` says on the glass who is there and who is ready.

pub mod alive;
pub mod door;
pub mod house;
pub mod line;
pub mod looks;
pub mod mast;
pub mod noise;
pub mod page;
pub mod porch;
pub mod ring;
pub mod view;
pub mod wires;

use crate::content::journey;
use crate::input::{Act, Acts};
use crate::interact::{InteractKind, Interactable, Pot, Thing};
use crate::messages::{HitMsg, NumKind, NumberMsg, Sfx, SfxAt};
use crate::net::NetTransform;
use crate::planet::CurrentPlanet;
use crate::player::{InputIntent, LocalPlayer, Player, PlayerId};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::worlds::camp::{self as ground, Spot, SEATS};
use crate::worn::{NetWorn, Parts, Worn};
use crate::AppState::InRun;
use bevy::prelude::*;
use page::nothing_over;

/// What one can lay a hand on, besides the door. (Its place in here is its `interact::Thing`.)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Place {
    /// The hole in the ship: the wardrobe.
    Hatch,
    /// The books.
    Shelf,
    /// The television, and a chair.
    Set,
    /// Give it a knock, and the picture is better for a while.
    Mast,
    /// Whom he has written to, and who has written; and pictures of how it went.
    Line,
}

impl Place {
    pub const ALL: [Place; 5] = [Place::Hatch, Place::Shelf, Place::Set, Place::Mast, Place::Line];

    /// Where one has to be for it (and [`REACH`] round it).
    pub fn spot(self) -> Spot {
        match self {
            Place::Hatch => ground::HATCH,
            Place::Shelf => ground::SHELF,
            Place::Set => ((SEATS[0].0 + SEATS[1].0) * 0.5, (SEATS[0].1 + SEATS[1].1) * 0.5),
            Place::Mast => ground::MAST,
            Place::Line => ground::LINE,
        }
    }

    /// What the paper at the foot of the glass says.
    pub fn says(self) -> &'static str {
        match self {
            Place::Hatch => "[use] Get changed",
            Place::Shelf => "[use] Read something",
            Place::Set => "[use] Sit down",
            Place::Mast => "[use] Give it a knock",
            Place::Line => "[use] Look at the pictures",
        }
    }
}

/// How near he has to be, metres. Everything stands close together here.
pub const REACH: f32 = 2.5;

/// LOCAL: the man at this machine has laid a hand on it.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touched(pub Place);

/// Whose camp it is, by what he has brought back.
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct Host(pub Parts);
/// ...and whether anybody knows by now. (Nothing is put up before that, or it would be put up twice.)
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub struct HostIsHere(pub bool);

/// What has just been knocked, and how long ago (seconds).
#[derive(Resource, Clone, Copy, Debug)]
pub struct Stirred {
    pub mast: f32,
    /// ...the dummy: from which way, and how hard (radians).
    pub dummy: (f32, Vec3, f32),
}

impl Default for Stirred {
    fn default() -> Self {
        Self { mast: 99.0, dummy: (99.0, Vec3::X, 0.0) }
    }
}

/// Where the smoke comes from, as long as there is any: the top of the wreck, where the parachute was.
pub fn smokes_from() -> Vec3 {
    let planet = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Camp);
    house::Site { planet: &planet }.hull(0.0, 2.75)
}

/// What he is bent over, if he is: a picture on the line (which of them). He stands still meanwhile.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bent(pub Option<usize>);

/// What somebody behind the camera wants him to do here (`--visit camp:chair`, `camp:picture:2`,
/// `camp:dummy`; `camp:pieces:3` is the place as it was when he had brought back three). Nothing asks
/// for it in a game.
#[derive(Resource, Default, Clone, PartialEq, Debug)]
pub struct Asked {
    pub of: String,
    pub nth: usize,
}

/// He does as he is told: he is there, and lays a hand on it.
fn told(mut asked: ResMut<Asked>, run: Res<RunState>, mut bent: ResMut<Bent>, mut touch: MessageWriter<Touched>, mut me: Query<(&mut Player, &mut InputIntent, &mut PlayerState, Ref<LocalPlayer>)>, mut rig: ResMut<crate::player::CamRig>) {
    let Ok((mut p, mut intent, mut sheet, mark)) = me.single_mut() else { return };
    // (first he wakes up: [`wake`], a picture before this one)
    if asked.of.is_empty() || run.stage != journey::CAMP || mark.is_added() {
        return;
    }
    let mut stand = |at: Spot, to: Spot| {
        (p.dir, p.vel_t, intent.seat, p.sat, bent.0) = (ground::spot(at), Vec3::ZERO, 0, false, None);
        let to = ground::spot(to);
        p.facing = (to - p.dir * to.dot(p.dir)).normalize_or(p.facing);
        rig.forward = p.facing;
    };
    match asked.of.as_str() {
        "chair" => {
            stand(SEATS[0], ground::SET);
            touch.write(Touched(Place::Set));
        }
        "picture" => {
            // (right in front of it, as anybody would)
            stand((ground::LINE.0 + 1.0, ground::LINE.1 - 0.5), ground::LINE);
            bent.0 = Some(asked.nth);
        }
        "dummy" => stand((ground::DUMMY.0 - 1.5, ground::DUMMY.1 + 1.0), ground::DUMMY),
        "door" => stand((0.0, 4.6), (0.0, 7.0)),
        "pieces" => {
            stand((0.0, 0.0), (0.0, 7.0));
            (p.sat, intent.seat) = (true, ON_THE_SLAB);
            sheet.worn.parts = crate::parts::ALL.into_iter().take(asked.nth).fold(Parts::default(), |all, p| all.with(p, crate::worn::Shine::Scuffed));
        }
        "mast" => {
            stand((ground::MAST.0 - 1.6, ground::MAST.1 + 0.4), ground::MAST);
            touch.write(Touched(Place::Mast));
        }
        _ => {}
    }
    *asked = default();
}

pub(crate) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The one who is there to be hit. He is a [`Pot`] that is broken already, as far as anybody is
/// concerned who walks, thinks or dies: nobody chases with him, and nobody can kill him.
#[derive(Component)]
pub struct Dummy;

/// Who stands in front of him just now (`PlayerId`s), and how long ago the last one did.
#[derive(Resource, Default, Debug)]
pub struct Sparring {
    pub who: Vec<u8>,
    since: f32,
}

/// How near one has to be before he is hit, metres.
const SPARS: f32 = 3.4;

pub fn here(run: Option<Res<RunState>>) -> bool {
    run.is_some_and(|r| r.stage == journey::CAMP)
}

/// Is anybody's weapon wanted? (A moment longer than somebody is there, so that what went round him
/// goes away again.)
pub fn somebody_spars(sparring: Option<Res<Sparring>>) -> bool {
    sparring.is_some_and(|s| s.since < 0.5)
}

pub struct CampPlugin;

impl Plugin for CampPlugin {
    fn build(&self, app: &mut App) {
        page::rules(app);
        door::rules(app);
        app.init_resource::<Host>()
            .init_resource::<HostIsHere>()
            .init_resource::<Stirred>()
            .init_resource::<Sparring>()
            .init_resource::<Bent>()
            .add_message::<Touched>()
            .add_systems(OnEnter(InRun), begin)
            .add_systems(PreUpdate, whose.run_if(in_state(InRun)))
            .add_systems(
                Update,
                (straighten_up, wake, told.run_if(resource_exists::<Asked>), bend, sit, spar)
                    .chain()
                    .after(crate::player::gather_local_input)
                    .before(crate::player::player_input)
                    .run_if(in_state(InRun).and(crate::world_live).and(nothing_over)),
            )
            .add_systems(Update, (take_it, settle).chain().after(crate::combat::weapon_fire).run_if(in_state(InRun)).run_if(here));
    }
}

fn begin(run: Res<RunState>, mut stirred: ResMut<Stirred>, mut sparring: ResMut<Sparring>, mut bent: ResMut<Bent>, mut rig: ResMut<crate::player::CamRig>) {
    (*stirred, *sparring, *bent) = (default(), Sparring { who: Vec::new(), since: 99.0 }, Bent(None));
    // (wherever he was looking when he fell: here he looks out over his own front door)
    if run.stage == journey::CAMP {
        *rig = default();
    }
}

/// How many pictures there are to look at: his own, on everybody's own machine.
pub fn pictures(save: &crate::save::MetaSave) -> usize {
    save.runs.iter().filter(|r| r.whole()).count().min(house::CARDS)
}

/// Is there anything to be done with it? An empty line is an empty line, and there is nothing to knock
/// on before there is a mast.
pub fn offers(place: Place, save: &crate::save::MetaSave, host: Parts) -> bool {
    match place {
        Place::Line => pictures(save) > 0,
        Place::Mast => mast::count(host) > 0,
        _ => true,
    }
}

/// Looking at the pictures: one after the other with left and right, and with anything else he
/// straightens up again. He stands beside it meanwhile, and goes there on his own feet: whoever looks at
/// it through this glass would have his helmet in front of it.
#[allow(clippy::too_many_arguments)]
fn bend(
    (time, acts, run, save): (Res<Time>, Res<Acts>, Res<RunState>, Res<crate::save::MetaSave>),
    planet: Option<Res<CurrentPlanet>>,
    mut touched: MessageReader<Touched>,
    mut bent: ResMut<Bent>,
    mut me: Query<(&mut InputIntent, &PlayerState, &Player), With<LocalPlayer>>,
    mut sfx: MessageWriter<crate::messages::SfxMsg>,
    mut stick: Local<f32>,
    mut goes: Local<(Option<usize>, f32)>,
) {
    let asked = touched.read().any(|t| t.0 == Place::Line);
    let n = pictures(&save);
    let Ok((mut intent, ps, p)) = me.single_mut() else { return };
    let Some(nth) = bent.0 else {
        if asked && n > 0 && run.stage == journey::CAMP {
            (bent.0, *stick) = (Some(0), 1.0);
            sfx.write(crate::messages::SfxMsg(Sfx::Deal));
        }
        return;
    };
    let push = acts.walk();
    let over = std::mem::replace(&mut *stick, if push.x.abs() > 0.5 { push.x.signum() } else { 0.0 });
    let step = if *stick != 0.0 && over != *stick { *stick as i32 } else { 0 };
    let up = push.y < -0.6 || intent.jump || intent.slide || intent.blink || intent.interact || acts.just(Act::Back);
    if up || ps.dead || run.stage != journey::CAMP || nth >= n {
        bent.0 = None;
    } else if step != 0 {
        let to = (nth as i32 + step).clamp(0, n as i32 - 1) as usize;
        if to != nth {
            bent.0 = Some(to);
            sfx.write(crate::messages::SfxMsg(Sfx::Deal));
        }
    }
    *intent = InputIntent { forward: intent.forward, light: intent.light, ..default() };
    let (Some(nth), Some(planet)) = (bent.0, planet) else { return };
    if goes.0 != bent.0 {
        *goes = (bent.0, 0.0);
    }
    // (seconds under way; from `THERE` on he is where he was going)
    const THERE: f32 = 2.6;
    goes.1 += time.delta_secs();
    let site = house::Site { planet: &planet };
    let (to, card) = (house::beside(&site, nth), house::card_at(&site, nth).translation);
    let far = sphere::arc_dist(p.dir, to, ground::RADIUS);
    // (somebody may stand there already, and then where he is will do)
    if far > 0.14 && goes.1 < THERE {
        intent.wish = (to - p.dir * to.dot(p.dir)).normalize_or_zero() * (far / 0.7).clamp(0.22, 0.75);
    } else {
        // to it: a wish that gets nobody anywhere turns him all the same, on everybody's screen
        goes.1 = goes.1.max(THERE);
        if goes.1 < THERE + 0.3 {
            intent.wish = (card - p.dir * card.dot(p.dir)).normalize_or_zero() * 0.03;
        }
    }
}

/// The host is player 0 on everybody's machine; on a joiner's what is his comes over the wire.
fn whose((mut host, mut here): (ResMut<Host>, ResMut<HostIsHere>), sheets: Query<(&PlayerId, &PlayerState), With<Player>>, wire: Query<(&PlayerId, &NetWorn), Without<Player>>, role: Res<crate::net::NetRole>) {
    let parts = if *role == crate::net::NetRole::Client {
        wire.iter().find(|(id, _)| id.0 == 0).map(|(_, w)| Worn::from_wire(w.0).parts)
    } else {
        sheets.iter().find(|(id, _)| id.0 == 0).map(|(_, ps)| ps.worn.parts)
    };
    here.set_if_neq(HostIsHere(parts.is_some()));
    if let Some(parts) = parts {
        host.set_if_neq(Host(parts));
    }
}

/// Put down what there is to lay a hand on, and to hit (`interact::spawn_interactables`).
pub fn lay_out(commands: &mut Commands, planet: &CurrentPlanet) {
    for (nth, place) in Place::ALL.into_iter().enumerate() {
        commands.spawn((
            Thing(nth as u8),
            Interactable { kind: InteractKind::Camp(place), used: false, chest_item: None, stock: Vec::new() },
            crate::interact::stood(planet, ground::spot(place.spot()), 0.9),
        ));
    }
    let dir = ground::spot(ground::DUMMY);
    commands.spawn((
        Dummy,
        Pot { broken: true, silver: false, nth: 127 },
        crate::enemies::Enemy {
            kind: crate::content::enemies::EnemyKind::Shambler,
            dir,
            hover: 0.0,
            speed: 0.0,
            damage: 0.0,
            xp: 0.0,
            hp: 1.0e9,
            max_hp: 1.0e9,
            elite: false,
            contact_cd: f32::INFINITY,
            slow: 0.0,
            knock: Vec3::ZERO,
            flash: 0.0,
            scale: 1.0,
            wobble: 0.0,
            stride: 0.0,
        },
        crate::interact::stood(planet, dir, 0.95),
    ));
}

/// The seat that is not in front of the television: the slab he wakes up on, at the end of the seats.
const SLAB: usize = SEATS.len();
/// `InputIntent::seat` of it.
const ON_THE_SLAB: u8 = SLAB as u8 + 1;

fn seat(i: usize) -> Spot {
    SEATS.get(i).copied().unwrap_or((0.0, 0.0))
}

/// Which seat somebody sits on who sits there.
fn seat_at(dir: Vec3) -> usize {
    let far = |i: &usize| sphere::arc_dist(ground::spot(seat(*i)), dir, ground::RADIUS);
    (0..=SLAB).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
}

/// He sits, and there is a television in front of him.
pub fn watches(p: &Player) -> bool {
    p.sat && seat_at(p.dir) != SLAB
}

/// The nearest one that nobody has.
fn free_seat(from: Vec3, taken: &[(u8, usize)], me: u8) -> Option<usize> {
    let far = |i: &usize| sphere::arc_dist(ground::spot(SEATS[*i]), from, ground::RADIUS);
    (0..SEATS.len()).filter(|i| !taken.iter().any(|(id, s)| s == i && *id != me)).min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// BACK, out there: he straightens up from what he is bent over, and gets up from where he sits.
/// Whoever has nothing to get up from means the page behind it (`ui::panels`), or the stars
/// (`page::back_up`).
fn straighten_up(mut acts: ResMut<Acts>, run: Res<RunState>, mut bent: ResMut<Bent>, mut me: Query<&mut InputIntent, With<LocalPlayer>>) {
    let Ok(mut intent) = me.single_mut() else { return };
    let busy = bent.0.is_some() || (intent.seat != 0 && intent.seat != ON_THE_SLAB);
    if run.stage == journey::CAMP && busy && acts.take(Act::Pause) {
        (bent.0, intent.seat) = (None, 0);
    }
}

/// Seconds he goes on sitting there, once there is something to see. (Whoever has come down to him out of
/// the stars has been looking at him for a while.)
const DAWDLES: (f32, f32) = (1.1, 0.35);

/// Whoever has the camp to himself wakes up sitting on his slab. He sits there for a moment, and
/// then he gets up, and dusts his knees. (It is morning, and nothing has happened.)
#[allow(clippy::type_complexity)]
fn wake(
    time: Res<Time>,
    run: Res<RunState>,
    curtain: Option<Res<crate::curtain::Curtain>>,
    down: Option<Res<crate::title::Flight>>,
    mut me: Query<(&PlayerId, &mut InputIntent, &mut Player, Option<&mut crate::milo::Milo>, Ref<LocalPlayer>)>,
    mut sits: Local<Option<f32>>,
) {
    let Ok((id, mut intent, mut p, milo, mark)) = me.single_mut() else {
        *sits = None;
        return;
    };
    if mark.is_added() {
        *sits = (run.stage == journey::CAMP && id.0 == 0).then_some(0.0);
        if sits.is_some() {
            (p.sat, intent.seat) = (true, ON_THE_SLAB);
            (p.dir, p.facing) = (ground::spot((0.0, 0.0)), looks_ahead());
            p.look = p.facing;
        }
    }
    let Some(t) = sits.as_mut() else { return };
    if intent.seat != ON_THE_SLAB || run.stage != journey::CAMP {
        // (he has been told to move, and that can wait)
        *sits = None;
        return;
    }
    let seen = curtain.is_none_or(|c| c.is_gone()) && down.as_ref().is_none_or(|f| f.is_over());
    if seen {
        *t += time.delta_secs().min(0.1);
    }
    if *t > if down.is_some_and(|f| f.by_air) { DAWDLES.1 } else { DAWDLES.0 } {
        (*sits, intent.seat) = (None, 0);
        if let Some(mut m) = milo {
            m.does(crate::milo::Gesture::DustsHimself);
        }
    }
}

/// From the slab: out over his own front door.
fn looks_ahead() -> Vec3 {
    let (at, to) = (ground::spot((0.0, 0.0)), ground::spot((0.0, 4.0)));
    (to - at * to.dot(at)).normalize()
}

/// So much of the way round from one way of looking to another. (Between two opposite ones a straight line
/// goes through him, and he would stand there for ever.)
fn turned(from: Vec3, to: Vec3, up: Vec3, k: f32) -> Vec3 {
    let a = from.cross(to).dot(up).atan2(from.dot(to));
    Quat::from_axis_angle(up, a * k) * from
}

/// How much of a step it takes to get him up.
const UP: f32 = 0.30;
/// Seconds after which he believes the host, who says that he is not sitting there.
const BELIEVES: f32 = 1.2;

/// Sitting down, staying there, and getting up: on every body this machine moves.
#[allow(clippy::type_complexity)]
pub fn sit(
    time: Res<Time>,
    run: Res<RunState>,
    mut touched: MessageReader<Touched>,
    mut bodies: Query<(&PlayerId, &mut InputIntent, &mut Player, Option<&PlayerState>, Has<LocalPlayer>)>,
    friends: Query<(&PlayerId, &NetTransform), Without<Player>>,
    mut refused: Local<f32>,
    mut sfx: MessageWriter<SfxAt>,
    planet: Option<Res<CurrentPlanet>>,
) {
    let asked = touched.read().any(|t| t.0 == Place::Set);
    if run.stage != journey::CAMP {
        for (_, mut intent, mut p, ..) in &mut bodies {
            if p.sat || intent.seat != 0 {
                (p.sat, intent.seat) = (false, 0);
            }
        }
        return;
    }
    // whoever sits, sits; and whoever sat down first has it
    let mut taken: Vec<(u8, usize)> = bodies.iter().filter(|(.., p, _, _)| p.sat).map(|(id, _, p, ..)| (id.0, seat_at(p.dir))).collect();
    let mine = bodies.iter().find(|(.., local)| *local).map(|(id, ..)| id.0);
    taken.extend(friends.iter().filter(|(id, nt)| nt.sat && Some(id.0) != mine).map(|(id, nt)| (id.0, seat_at(nt.dir))));
    let dt = time.delta_secs();
    for (id, mut intent, mut p, sheet, local) in &mut bodies {
        if local {
            if asked && !p.sat {
                intent.seat = free_seat(p.dir, &taken, id.0).map_or(0, |s| s as u8 + 1);
            }
            if intent.seat != 0 && (intent.wish.length() > UP || intent.jump || intent.slide || intent.blink) {
                intent.seat = 0;
            }
            // (two of them on one chair: the host knows who was there first)
            let told = friends.iter().find(|(f, _)| f.0 == id.0).map(|(_, nt)| nt.sat);
            *refused = if p.sat && told == Some(false) { *refused + dt } else { 0.0 };
            if *refused > BELIEVES {
                intent.seat = 0;
            }
        }
        let seat = (intent.seat as usize).checked_sub(1).filter(|s| *s <= SLAB && sheet.is_none_or(|ps| !ps.dead));
        let seat = seat.filter(|s| !taken.iter().any(|(who, t)| t == s && *who != id.0));
        let sits = seat.is_some();
        if sits != p.sat {
            p.sat = sits;
            if let Some(planet) = planet.as_deref() {
                // (canvas, or a crate; and the slab is a stone, which says nothing)
                let on = if seat.unwrap_or_else(|| seat_at(p.dir)) == SLAB { Sfx::Step } else { Sfx::Chair };
                sfx.write(SfxAt { pitch: if sits { 0.0 } else { 3.0 }, ..SfxAt::new(on, planet.surface_point(p.dir)) });
            }
        }
        let Some(seat) = seat else { continue };
        if !taken.iter().any(|(who, _)| *who == id.0) {
            taken.push((id.0, seat));
        }
        // to it, and turned to the picture
        let (at, set) = (ground::spot(self::seat(seat)), ground::spot(if seat == SLAB { (0.0, 4.0) } else { ground::SET }));
        let k = 1.0 - (-dt * 11.0).exp();
        p.dir = p.dir.lerp(at, k).normalize_or(at);
        let to = (set - at * set.dot(at)).normalize_or(p.facing);
        p.facing = {
            let (up, f) = (p.dir, turned(p.facing, to, p.dir, k));
            (f - up * f.dot(up)).normalize_or(to)
        };
        p.look = p.facing;
        p.vel_t = Vec3::ZERO;
    }
}

/// Who stands in front of the one who is there to be hit?
fn spar(time: Res<Time>, run: Res<RunState>, mut sparring: ResMut<Sparring>, dummy: Query<&Transform, With<Dummy>>, squad: Query<(&PlayerId, &Player, &Transform), Without<Dummy>>) {
    let s = &mut *sparring;
    s.since = (s.since + time.delta_secs()).min(99.0);
    s.who.clear();
    if run.stage != journey::CAMP {
        return;
    }
    let Ok(he) = dummy.single() else { return };
    s.who.extend(squad.iter().filter(|(_, p, tf)| !p.sat && tf.translation.distance(he.translation) < SPARS).map(|(id, ..)| id.0));
    if !s.who.is_empty() {
        s.since = 0.0;
    }
}

/// Whatever hits him says so, on the screen of whoever hit. He has been told not to take it
/// personally.
#[allow(clippy::type_complexity)]
fn take_it(
    mut hits: MessageReader<HitMsg>,
    dummies: Query<&Transform, With<Dummy>>,
    shooters: Query<(&Transform, Has<LocalPlayer>), Without<Dummy>>,
    mut stirred: ResMut<Stirred>,
    mut numbers: MessageWriter<NumberMsg>,
    mut sfx: MessageWriter<SfxAt>,
) {
    let mut sounded = false;
    for hit in hits.read() {
        let Ok(he) = dummies.get(hit.target) else { continue };
        let (from, mine) = hit.source.and_then(|s| shooters.get(s).ok()).map_or((he.translation, false), |(tf, l)| (tf.translation, l));
        let up = he.translation.normalize_or(Vec3::Y);
        let way = he.translation - from;
        let way = (way - up * way.dot(up)).normalize_or(stirred.dummy.1);
        // (a blow that comes while he still rocks makes him rock more, up to a point)
        let left = stirred.dummy.2 * (-stirred.dummy.0 * 2.3).exp();
        stirred.dummy = (0.0, way, (left * 0.6 + 0.16 + 0.10 * (hit.amount / 40.0).min(1.0) + if hit.crit { 0.10 } else { 0.0 }).min(0.42));
        if mine {
            numbers.write(NumberMsg { pos: he.translation + up * 0.75, amount: hit.amount, kind: if hit.crit { NumKind::Crit } else { NumKind::Hit } });
        }
        if !sounded {
            sounded = true;
            sfx.write(SfxAt { by: hit.source, pitch: -2.0, ..SfxAt::new(if hit.crit { Sfx::Crit } else { Sfx::Hit }, he.translation) });
        }
    }
}

fn settle(time: Res<Time>, mut stirred: ResMut<Stirred>, mut touched: MessageReader<Touched>, mut deals: MessageReader<crate::interact::Deal>) {
    let dt = time.delta_secs();
    // (he hears his own at once, and a friend's when the host has passed it on)
    let knocked = touched.read().filter(|t| t.0 == Place::Mast).count() + deals.read().filter(|d| d.what == crate::interact::Owed::Knock).count();
    if knocked > 0 {
        stirred.mast = 0.0;
    }
    stirred.mast = (stirred.mast + dt).min(99.0);
    stirred.dummy.0 = (stirred.dummy.0 + dt).min(99.0);
}

pub fn self_check() -> Result<(), String> {
    ground::self_check()?;
    mast::self_check()?;
    alive::self_check()?;
    ring::self_check()?;
    line::self_check()?;
    view::self_check()?;
    page::self_check()?;
    door::self_check()?;
    // from the slab he is offered nothing, and from in front of a thing exactly that thing
    let far = |a: Spot, b: Spot| sphere::arc_dist(ground::spot(a), ground::spot(b), ground::RADIUS);
    for place in Place::ALL {
        if far((0.0, 0.0), place.spot()) < REACH {
            return Err(format!("the camp: he wakes up with his hand on the {place:?}"));
        }
        for other in Place::ALL {
            if other != place && far(place.spot(), other.spot()) < 2.2 {
                return Err(format!("the camp: the {place:?} and the {other:?} are one thing to a hand"));
            }
        }
    }
    // four of them sit on four seats, and a fifth stands
    let mut taken = Vec::new();
    for id in 0..5u8 {
        match free_seat(ground::spot((1.0, 2.0)), &taken, id) {
            Some(s) if (id as usize) < SEATS.len() => taken.push((id, s)),
            None if id as usize == SEATS.len() => {}
            other => return Err(format!("the camp: the {id}th to sit down gets {other:?}")),
        }
    }
    // whoever sits down with his back to it turns round to it
    for from in [Vec3::X, Vec3::Z, Vec3::NEG_Z, Vec3::new(0.6, 0.0, 0.8)] {
        let to = looks_ahead();
        let round = (0..40).fold(from, |f, _| turned(f, to, Vec3::Y, 0.3));
        if round.dot(to) < 0.999 {
            return Err(format!("the camp: he sits down looking {from} and ends up looking {round}, not {to}"));
        }
    }
    if (0..SEATS.len()).any(|i| seat_at(ground::spot(SEATS[i])) != i) {
        return Err("the camp: somebody sits on a seat and it is taken for another".into());
    }
    Ok(())
}
