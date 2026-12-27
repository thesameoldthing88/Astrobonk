//! Where the game meets the desk. Nothing in here makes a sound: these systems listen to what
//! happens in the game and pass it on, down one bounded line, to the `mixer` on the audio
//! thread, which decides what it sounds like. A full line means that nobody is listening (no
//! sound card, or it was pulled out), so a word never waits, and a lost one costs nothing.
//!
//! All of it is PRESENTATION and runs on every machine from what that machine can see for
//! itself: blows as they land (`hear_the_blows`), the dead as they leave (`hear_the_fallen`),
//! the body of its own astronaut (`hear_body`), and on a joiner, who has no simulation to tell
//! him, what the streamed world gives away (`hear_the_wire`). The music has a conductor of its
//! own (`music.rs`).

use crate::config::{ORBIT_HOLD, ORBIT_TWINKLE_AT};
use crate::enemies::Enemy;
use crate::foley;
use crate::interact::Pot;
use crate::messages::{Sfx, SfxMsg};
use crate::mixer::{Cmd, Cue, Mixer, Studio};
use crate::net::NetRole;
use crate::orbit::{Gone, Heft};
use crate::pickups::{Pickup, PickupKind};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::content::planets::PlanetKind;
use crate::run::{PlayerState, RunPhase};
use crate::sfx::{Hold, LETS_GO, STANDSTILL};
use crate::synth::Door;
use crate::voice;
use bevy::audio::{AddAudioSource, AudioPlayer, Decodable, PlaybackSettings, Source};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::view::screenshot::Screenshot;
use std::collections::HashSet;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Words that may wait for the desk. It reads the line every few milliseconds, so this only
/// ever fills when there is no desk.
const LINE: usize = 512;

/// The line to the desk.
#[derive(Resource)]
pub struct Desk(SyncSender<Cmd>);

impl Desk {
    pub fn say(&self, cmd: Cmd) {
        // full or cut, either way the game carries on
        let _ = self.0.try_send(cmd);
    }
}

/// The far end of the line: the recordings, and the receiver until somebody picks it up.
#[derive(Resource, Clone)]
pub struct Rack {
    studio: Arc<Studio>,
    line: Arc<Mutex<Option<Receiver<Cmd>>>>,
}

impl Rack {
    /// Whether this score has been recorded yet.
    pub fn has(&self, t: crate::score::Tune) -> bool {
        self.studio.song(t).is_some()
    }

    /// Pick the line up without a desk: the smoke counts what was asked for.
    pub fn listen(&self) -> Option<Receiver<Cmd>> {
        self.line.lock().ok()?.take()
    }

    /// The line, and a tape to put on it (`--tape <file.wav>`), if both can be had.
    fn thread_a_tape(&self) -> Option<(Receiver<Cmd>, crate::ears::Tape)> {
        let path = std::env::args().skip_while(|a| a != "--tape").nth(1)?;
        match (crate::ears::Tape::new(&path), self.listen()) {
            (Ok(tape), Some(line)) => Some((line, tape)),
            _ => {
                warn!("--tape: cannot write {path}");
                None
            }
        }
    }

    /// Sit down at the desk and start recording. Only now, because this is called by whoever
    /// has a sound card in his hand: a machine without one should not spend ten seconds of its
    /// processor on a band that nobody will hear.
    fn sit_down(&self) -> Option<Box<Mixer>> {
        self.listen().map(|line| self.open_up(line))
    }

    fn open_up(&self, line: Receiver<Cmd>) -> Box<Mixer> {
        let hands = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        self.studio.open(hands);
        crate::reels::reels().open();
        Box::new(Mixer::new(self.studio.clone(), line))
    }
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        let (desk, line) = sync_channel(LINE);
        app.insert_resource(Desk(desk))
            .insert_resource(Rack { studio: Arc::new(Studio::default()), line: Arc::new(Mutex::new(Some(line))) })
            // Last thing in the frame, so everything said during it is heard in it, and a
            // panel has already opened or closed when its sound is chosen.
            .add_systems(
                PostUpdate,
                (
                    play_sfx,
                    hear_the_blows,
                    hear_the_fallen,
                    hear_the_wire.run_if(crate::net::is_client),
                    hear_body,
                    crate::music::conduct,
                ),
            )
            .init_resource::<foley::Mic>()
            .add_systems(PostUpdate, (foley::play_placed, foley::hear_the_weapons, foley::hear_the_ground, foley::hear_the_bosses, foley::hear_the_misses, foley::hear_milo))
            .init_resource::<voice::Control>()
            // (the smoke has no title, and nobody in the tank)
            .add_message::<crate::turtle::Knock>()
            .add_systems(PostUpdate, voice::cue_the_actors);
        // (the smoke has no `AudioPlugin`: there the line simply rings)
        if app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            app.add_audio_source::<Broadcast>().add_systems(Startup, go_on_air).add_systems(Update, note_recording);
            if crate::dev_flag("--tape") && crate::dev_flag("--film") {
                sound_film(app);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The way out
// ---------------------------------------------------------------------------------------------

/// The whole of the game's sound, as one thing Bevy can play.
#[derive(Asset, TypePath, Clone)]
pub struct Broadcast(Rack);

/// The desk, on the audio thread, and the door its sound leaves by.
pub struct OnAir {
    desk: Option<Box<Mixer>>,
    door: Door,
    /// The right half of the frame the last sample was the left of.
    right: Option<f32>,
}

impl Decodable for Broadcast {
    type DecoderItem = f32;
    type Decoder = OnAir;

    /// Bevy asks for this on the first frame there is a device to play on.
    fn decoder(&self) -> OnAir {
        let desk = self.0.sit_down();
        crate::playlog::line(if desk.is_some() { "SOUND on air" } else { "SOUND the desk is taken" });
        OnAir { desk, door: Door::new(), right: None }
    }
}

impl Iterator for OnAir {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let desk = self.desk.as_mut()?;
        let (l, r) = self.door.next(|| desk.frame());
        self.right = Some(r);
        Some(l)
    }
}

impl Source for OnAir {
    /// rodio starts its resampler afresh every this many samples, and left to itself that is
    /// every 512: a buzz. Twenty-five turns of the door's pattern is a whole number of its
    /// steps for every card there is, so nothing is bent across a join.
    fn current_frame_len(&self) -> Option<usize> {
        Some(Door::OUT * 25 * 2)
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        Door::RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// One player for the whole game, never despawned: scenes come and go under it.
fn go_on_air(mut commands: Commands, rack: Res<Rack>, mut air: ResMut<Assets<Broadcast>>) {
    if crate::dev_flag("--tape") && !crate::dev_flag("--film") {
        roll_tape(&rack);
    }
    commands.spawn((Name::new("The desk"), AudioPlayer(air.add(Broadcast(rack.clone()))), PlaybackSettings::ONCE));
}

/// `--dev --tape <file.wav>`: write down what a player would be hearing, live, as it happens,
/// and every ten seconds a line in the session log of what it was. It takes the desk itself
/// and keeps time by the clock on the wall, so it needs no sound card, which is what the
/// machine this is developed on does not have.
fn roll_tape(rack: &Rack) {
    let Some((line, mut tape)) = rack.thread_a_tape() else { return };
    let (say, inbox) = sync_channel(LINE);
    let mut mixer = rack.open_up(inbox);
    let mut heard = crate::ears::Heard::default();
    let run = move || {
        let start = std::time::Instant::now();
        let (mut done, mut told) = (0u64, 0u64);
        loop {
            std::thread::sleep(Duration::from_millis(10));
            while let Ok(cmd) = line.try_recv() {
                heard.note(cmd);
                let _ = say.try_send(cmd);
            }
            if start.elapsed().as_secs() / 10 > told {
                told += 1;
                crate::playlog::line(format!("SOUND so far: {}", heard.tally()));
            }
            let due = (start.elapsed().as_secs_f64() * crate::synth::SR as f64) as u64;
            while done < due {
                let (l, r) = mixer.frame();
                tape.write(l, r);
                done += 1;
            }
            // whoever is running this will pull the plug, not say goodbye
            if tape.catch_up().is_err() {
                return;
            }
        }
    };
    let _ = std::thread::Builder::new().name("tape".into()).spawn(run);
    info!("SOUND taping");
}

/// `--dev --film SCENE --tape <file.wav>`: the sound of a film (`film.rs`), which has a clock of
/// its own: a thirtieth of a second per picture, however long the picture took. It begins with
/// the first picture that is kept. (`SOUND=1 tools/dev/film.sh` puts the two together.)
fn sound_film(app: &mut App) {
    let rack = app.world().resource::<Rack>().clone();
    let Some((line, tape)) = rack.thread_a_tape() else { return };
    // the clapper waits for the band: nothing may be missing from the first second
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get());
    rack.studio.open(hands).into_iter().for_each(|h| drop(h.join()));
    // (neither may be shared, only owned, and a system has to be both; so, a lock nobody takes)
    let mut reel = Mutex::new((Mixer::new(rack.studio.clone(), line), tape));
    let (mut done, mut rolling) = (0u64, false);
    app.add_systems(Last, move |time: Res<Time<Real>>, pictures: Query<(), Added<Screenshot>>| {
        let Ok((mixer, tape)) = reel.get_mut() else { return };
        rolling |= !pictures.is_empty();
        let due = (time.elapsed_secs_f64() * crate::synth::SR as f64).round() as u64;
        while done < due {
            let (l, r) = mixer.frame();
            if rolling {
                tape.write(l, r);
            }
            done += 1;
        }
        let _ = tape.catch_up();
    });
}

/// One line in the session log when the last recording is in: how long it took and what it
/// weighs, on machines nobody here will ever see.
fn note_recording(rack: Res<Rack>, mut noted: Local<bool>) {
    if *noted {
        return;
    }
    if let Some(secs) = rack.studio.took() {
        *noted = true;
        let (fx, songs) = rack.studio.weight();
        let line = format!("SOUND all recorded in {secs:.1} s, {:.0} MB", (fx + songs) as f32 / 1e6);
        info!("{line}");
        crate::playlog::line(line);
    }
}

// ---------------------------------------------------------------------------------------------
// What happens in the game
// ---------------------------------------------------------------------------------------------

/// What `play_sfx` is in the middle of.
#[derive(Default)]
pub struct Told {
    said: Vec<(Sfx, u32)>,
    lid: Lid,
    /// The last level he was congratulated on.
    level: u32,
    /// What was left of him a frame ago (`left`).
    had: f32,
}

/// The box he is bent over.
#[derive(Clone, Copy, Default, PartialEq)]
enum Lid {
    #[default]
    Shut,
    /// It has creaked, and there is nothing to see in it yet, and there had better be in this
    /// many seconds: what a squad has between them is his host's to deal, and that takes a moment.
    Creaking(f32),
    /// He is looking at what is in it.
    Open,
}

/// What a blow has to go through before he is down.
fn left(ps: &PlayerState) -> f32 {
    ps.hp.max(0.0) + ps.shield.max(0.0)
}

/// Everything the game says out loud.
pub fn play_sfx(
    desk: Res<Desk>,
    phase: Res<RunPhase>,
    time: Res<Time<Real>>,
    me: Query<(&Player, &PlayerState), With<LocalPlayer>>,
    mut told: Local<Told>,
    mut reader: MessageReader<SfxMsg>,
) {
    let Told { said, lid, level, had } = &mut *told;
    let (was, looking) = (*lid, *phase == RunPhase::Modal);
    let (body, sheet) = me.iter().next().unzip();
    let now = sheet.map_or(0, |ps| ps.level);
    *level = (*level).min(now).max(1);
    let has = sheet.map_or(0.0, left);
    let had = std::mem::replace(had, has);
    for SfxMsg(s) in reader.read() {
        let s = match s {
            // A chest says the same thing twice: when the lid opens on a panel, and when the
            // panel closes on what was inside.
            Sfx::Chest if was == Lid::Open && !looking => Sfx::ChestPop,
            // The fanfare is for a level. Somebody else's cage coming open is a present.
            Sfx::LevelUp if *phase != RunPhase::LevelUp && now <= *level => Sfx::Boon,
            // A host moves everybody's boots, and is told about all of them. He is only wearing
            // two: it is his, if it is what he has just done
            Sfx::Slide if body.is_none_or(|p| p.slide_timer <= 0.0 || p.slide_age > 0.15) => continue,
            Sfx::Bhop if body.is_none_or(|p| !p.rising || p.height > 1.5) => continue,
            s => *s,
        };
        match said.iter_mut().find(|(x, _)| *x == s) {
            Some((_, n)) => *n += 1,
            None => said.push((s, 1)),
        }
    }
    let heard = |s: Sfx| said.iter().any(|(x, _)| *x == s);
    *lid = match if heard(Sfx::Chest) { Lid::Creaking(2.0) } else { was } {
        Lid::Creaking(_) | Lid::Open if looking => Lid::Open,
        // (a hand of cards that came up in between is not the box's fault)
        Lid::Creaking(t) if t > 0.0 => Lid::Creaking(if *phase == RunPhase::Playing { t - time.delta_secs() } else { t }),
        _ => Lid::Shut,
    };
    if was == Lid::Open && *lid == Lid::Shut && heard(Sfx::Pick) && !heard(Sfx::ChestPop) {
        // (a miniboss's cache says it only once, and it is the bigger box: so here is the rest)
        said.push((Sfx::ChestPop, 1));
    }
    for (s, n) in said.drain(..) {
        // ten at once are not ten sounds, they are a bigger one
        let more = (1.4 * (n as f32).log2()).min(5.0);
        let cue = Cue { db: more, ..Cue::new(s) };
        match s {
            // each gem is a note of its own
            Sfx::Pickup => (0..n.min(12)).for_each(|_| desk.say(Cmd::Gem { pan: 0.0 })),
            // One floor up from the last one (`stings::FLOORS`), and the higher the prouder. It
            // is the thing he hears most of all that is not a blow, so it starts out modest.
            Sfx::LevelUp => {
                *level = now;
                let floor = sheet.map_or(0, |ps| ps.hand_level()).saturating_sub(2) % 4;
                desk.say(Cmd::Play(Cue { db: [-2.0, -1.5, -1.0, 0.5][floor as usize], take: Some(floor as u8), ..cue }));
            }
            Sfx::Hurt => desk.say(Cmd::Play(sting(had - has, had))),
            _ => desk.say(Cmd::Play(cue)),
        }
    }
}

/// How bad it was, by the share it took of what he had left, exactly as the edges of the glass
/// say it (`ui::hud::sting`). In a crowd he is bitten twice a second, and a bite is a knock on
/// the suit; the alarm in it is for a tenth of him or more.
fn sting(took: f32, had: f32) -> Cue {
    let share = took / had.max(1.0);
    Cue { db: -3.0 * (1.0 - (share / 0.25).clamp(0.0, 1.0)), of: u8::from(share < 0.1), ..Cue::new(Sfx::Hurt) }
}

/// Where a thing in the world is, to somebody holding the camera.
#[derive(SystemParam)]
pub struct Ear<'w, 's> {
    cam: Query<'w, 's, &'static GlobalTransform, With<PlayerRig>>,
    me: Query<'w, 's, &'static Transform, With<LocalPlayer>>,
}

impl Ear<'_, '_> {
    /// How far to the side it is, and the decibels it loses on the way from there to him.
    pub fn place(&self, pos: Vec3) -> (f32, f32) {
        let pan = self.cam.iter().next().map_or(0.0, |cam| {
            let d = pos - cam.translation();
            (d.dot(*cam.right()) / (0.6 * d.length() + 4.0)).clamp(-0.8, 0.8)
        });
        (pan, -((self.far(pos) - 5.0).max(0.0) * 0.3).min(14.0))
    }

    /// The same for something an astronaut did there. A friend's is a friend's: it is quieter
    /// than your own would be, or nobody could tell whose crit that was.
    pub fn place_by(&self, who: Option<Entity>, pos: Vec3) -> (f32, f32) {
        let (pan, db) = self.place(pos);
        (pan, if who.is_none_or(|e| self.me.contains(e)) { db } else { db - 5.0 })
    }

    /// Metres from him to there.
    pub fn far(&self, pos: Vec3) -> f32 {
        self.me.iter().next().map_or(0.0, |me| me.translation.distance(pos))
    }
}

/// Blows, where and when they land, whatever dealt them: a foe that has been hit turns white
/// (`Enemy::flash`, which a joiner is sent), and that is the moment. The tick of a field or a
/// beam only makes it blink, and says nothing: three of those a second are weather, not blows.
pub fn hear_the_blows(desk: Res<Desk>, ear: Ear, foes: Query<(Entity, &Enemy, &Transform), Without<Pot>>, mut white: Local<[HashSet<Entity>; 2]>) {
    let [was, now] = &mut *white;
    std::mem::swap(was, now);
    now.clear();
    let (mut n, mut near) = (0u32, (0.0, f32::MIN, 1.0f32));
    for (e, foe, tf) in &foes {
        if foe.flash < 0.5 {
            continue;
        }
        now.insert(e);
        if !was.contains(&e) {
            n += 1;
            let (pan, db) = ear.place(tf.translation);
            if db > near.1 {
                near = (pan, db, foe.scale);
            }
        }
    }
    if n > 0 {
        // a swing through five of them is one blow, and a heavier one
        let more = (1.5 * (n as f32).log2()).min(4.0);
        let pitch = (-4.0 * near.2.max(0.2).log2()).clamp(-5.0, 4.0) - 0.5 * more;
        desk.say(Cmd::Play(Cue { db: near.1 + more, pitch, pan: near.0, ..Cue::new(Sfx::Hit) }));
    }
}

/// One death, as far as the ears are concerned.
#[derive(Clone, Copy)]
pub struct Fall {
    pan: f32,
    db: f32,
    /// How big it was, 1 being a Shambler.
    size: f32,
    big: bool,
}

/// Seconds after the blow at which a body has gone far enough to glint (`orbit` holds it for a
/// moment first, and a big one for longer).
fn star(heft: Heft) -> f32 {
    ORBIT_HOLD[heft as usize] + ORBIT_TWINKLE_AT
}

/// Play the deaths of one frame. A dozen at once is one crunch with a few stragglers and not a
/// dozen pops on the same sample, which is how the old game used to clip.
fn play_falls(desk: &Desk, falls: &mut [Fall]) {
    let n = falls.iter().filter(|f| !f.big).count();
    falls.sort_by(|a, b| b.db.total_cmp(&a.db));
    let mut told = 0;
    for f in falls.iter() {
        // the smaller the higher, an octave from the runt of the litter to the brute
        let pitch = (-8.0 * f.size.max(0.2).log2()).clamp(-6.0, 6.0);
        if f.big {
            desk.say(Cmd::Play(Cue { db: f.db * 0.5, pitch: pitch * 0.5, pan: f.pan * 0.6, ..Cue::new(Sfx::BigKill) }));
            desk.say(Cmd::Play(Cue { db: 5.0, pan: f.pan * 0.4, late: star(Heft::Elite), ..Cue::new(Sfx::Twinkle) }));
            continue;
        }
        if told == 4 {
            continue;
        }
        let crunch = if told == 0 { (1.5 * (n as f32 / 4.0).max(1.0).log2()).min(3.0) } else { 0.0 };
        desk.say(Cmd::Play(Cue {
            db: f.db + crunch - 1.5 * told as f32,
            pitch: pitch - crunch * 0.7,
            pan: f.pan,
            late: 0.031 * told as f32,
            ..Cue::new(Sfx::Kill)
        }));
        if told == 0 {
            // one star will do for all of them
            desk.say(Cmd::Play(Cue { pan: f.pan * 0.5, late: star(Heft::Crowd), ..Cue::new(Sfx::Twinkle) }));
        }
        told += 1;
    }
}

/// Everything you bonk leaves, and this is what it sounds like. The host's own dead and the
/// ones a joiner is told about go up the same way, so everybody hears them from here. (A pot
/// does not go anywhere. It has a voice of its own.)
#[allow(clippy::too_many_arguments)]
pub fn hear_the_fallen(
    desk: Res<Desk>,
    role: Res<NetRole>,
    time: Res<Time<Real>>,
    planet: Option<Res<CurrentPlanet>>,
    ear: Ear,
    mut gone: MessageReader<Gone>,
    mut falls: Local<Vec<Fall>>,
    (mut bosses, mut heard, mut hush): (Local<u8>, Local<u32>, Local<f32>),
) {
    let alone = crate::fx::freezes(&role);
    let still = if alone { STANDSTILL } else { 0.0 };
    for g in gone.read() {
        let (pan, db) = ear.place(g.pos);
        match g.heft {
            // the beads of a worm, pulled up after its head one by one, each a little higher
            _ if g.wait > 0.0 => {
                desk.say(Cmd::Play(Cue { db: db - 3.0, pitch: 9.0 * g.wait - 7.0, pan, late: g.wait + still, ..Cue::new(Sfx::Kill) }));
            }
            // the stage boss, held in the air for as long as the picture holds it
            Heft::Boss => {
                let clock = usize::from(g.crit) + usize::from(alone);
                *bosses = bosses.wrapping_add(1);
                let of = planet.as_ref().and_then(|p| crate::music::boss_of(p.kind)).unwrap_or(0);
                let take = clock as u8 + LETS_GO.len() as u8 * (*bosses % 4);
                desk.say(Cmd::Play(Cue { pan: pan * 0.4, of, take: Some(take), ..Cue::new(Sfx::BossDown) }));
                desk.say(Cmd::Play(Cue { db: 8.0, pan: pan * 0.4, late: LETS_GO[clock] + ORBIT_TWINKLE_AT, ..Cue::new(Sfx::Twinkle) }));
                *hush = 2.5;
            }
            heft => falls.push(Fall { pan, db, size: g.scale, big: heft == Heft::Elite }),
        }
    }
    *hush -= time.delta_secs();
    if falls.is_empty() {
        return;
    }
    // Somebody going up, telling everybody: not every time, or it would stop being funny. The
    // small ones are the highest, an elite always has something to say, and when a crowd goes
    // there are two of them at it.
    let most = falls.iter().map(|f| f.db).fold(f32::MIN, f32::max);
    if *hush <= 0.0 {
        let n = falls.len();
        let loud = falls.iter().find(|f| f.big).or_else(|| falls.iter().find(|f| f.db == most));
        // (as good as a coin with 45 in a hundred, and the smoke can count on it)
        let coin = (*heard as f32 * 0.618).fract() < 0.45;
        *heard = heard.wrapping_add(1);
        if let Some(f) = loud.filter(|f| f.big || n >= 4 || coin) {
            let pitch = if f.big { -5.0 } else { (-7.0 * f.size.max(0.2).log2()).clamp(-6.0, 4.0) };
            let late = ORBIT_HOLD[if f.big { Heft::Elite } else { Heft::Crowd } as usize];
            let one = Cue { db: f.db * 0.6 + if f.big { 2.5 } else { 0.0 }, pitch, pan: f.pan, late, ..Cue::new(Sfx::Wheee) };
            desk.say(Cmd::Play(one));
            if n >= 4 {
                desk.say(Cmd::Play(Cue { db: one.db - 2.0, pitch: pitch + 4.0, pan: -f.pan * 0.6, late: late + 0.31, ..one }));
            }
            *hush = 1.1;
        }
    }
    play_falls(&desk, &mut falls);
    falls.clear();
}

/// What a joiner remembers of the last frame.
#[derive(Default)]
pub struct Wire {
    /// His purse, his health and his powerups, once he has been seen. (Blows are counted for him:
    /// `net::PlayerVitals::blows`.)
    sheet: Option<(u64, f32, usize)>,
    /// Gems close enough to be on their way into his suit.
    gems: HashSet<Entity>,
}

/// A joiner's world has no pickups in it, only their results: gold and health that went up. And a
/// gem that vanishes at your feet is yours.
pub fn hear_the_wire(
    desk: Res<Desk>,
    me: Query<(&PlayerState, &Transform), With<LocalPlayer>>,
    loot: Query<(Entity, &Pickup, &Transform)>,
    mut taken: RemovedComponents<Pickup>,
    mut was: Local<Wire>,
) {
    let Ok((ps, at)) = me.single() else {
        // between two worlds everything vanishes at once, and nobody picked it up
        *was = Wire::default();
        taken.clear();
        return;
    };
    let was = &mut *was;
    let gems = taken.read().filter(|e| was.gems.remove(e)).count();
    for _ in 0..gems.min(12) {
        desk.say(Cmd::Gem { pan: 0.0 });
    }
    if let Some((gold, hp, powerups)) = was.sheet {
        let say = |s: Sfx| desk.say(Cmd::Play(Cue::new(s)));
        if ps.gold > gold {
            say(Sfx::Coin);
        }
        if ps.powerups.len() > powerups {
            say(Sfx::Boon);
        }
        if ps.hp > hp + ps.stats.max_hp * 0.15 {
            say(Sfx::Heal);
        }
    }
    was.sheet = Some((ps.gold, ps.hp, ps.powerups.len()));
    was.gems.clear();
    let mine = |p: &Pickup, tf: &Transform| matches!(p.kind, PickupKind::Xp(_)) && tf.translation.distance(at.translation) < 3.5;
    was.gems.extend(loot.iter().filter(|(_, p, tf)| mine(p, tf)).map(|(e, ..)| e));
}

/// What his body was doing a frame ago.
#[derive(Clone, Copy)]
pub struct Body {
    landings: u32,
    air_jumps: u32,
    launches: u32,
    rising: bool,
    diving: bool,
    speed: f32,
    /// Where the run cycle was, in boots: each whole number is one of them coming down.
    boots: f32,
    /// How long he has been running without a break, 0..1. A sound that never stops is not a
    /// sound, it is a noise, so his steps withdraw once he is on his way.
    settled: f32,
    since_bonk: f32,
}

/// The sounds of being somebody with boots: his steps, jumps and landings, the shell on the
/// ground, the rail, the dive, and his head on a rock at a full sprint, which is the noise he
/// named his turtle after. All of it is read off the body from outside.
#[allow(clippy::type_complexity)]
pub fn hear_body(
    desk: Res<Desk>,
    time: Res<Time>,
    phase: Res<RunPhase>,
    (planet, rocks): (Option<Res<CurrentPlanet>>, Res<crate::planet::PropColliders>),
    me: Query<(&Player, &PlayerState, &crate::techs::MoveTech, Option<&crate::milo::Milo>), With<LocalPlayer>>,
    mut was: Local<Option<Body>>,
    mut held: Local<[(f32, f32); 2]>,
) {
    let dt = time.delta_secs();
    let mut hold = [(0.0, 1.0); 2];
    // what it is that he is walking on
    let ground = planet.as_ref().map_or(0, |p| match p.kind {
        PlanetKind::Moon => 0,
        PlanetKind::Mars => 1,
        PlanetKind::DarkMoon => 2,
        // (nearest there is: glass is rock, snow is dust, and so is a lawn)
        PlanetKind::Pebble | PlanetKind::Camp => 0,
        PlanetKind::Brrrr9 | PlanetKind::Home => 1,
    });
    if let Ok((p, ps, tech, milo)) = me.single() {
        let speed = p.vel_t.length();
        let sliding = p.slide_timer > 0.0 && p.grounded;
        let grinding = tech.grind.is_some();
        let pace = speed / crate::config::PLAYER_RUN_SPEED;
        let mut now = Body {
            landings: p.landings,
            air_jumps: p.air_jumps,
            launches: p.launches,
            rising: p.rising,
            diving: tech.slam.is_some(),
            speed,
            boots: milo.map_or(0.0, |m| m.stride() * 2.0),
            settled: 0.0,
            since_bonk: 9.0,
        };
        let w = was.unwrap_or(now);
        now.since_bonk = w.since_bonk + dt;
        if *phase == RunPhase::Playing && dt > 0.0 && !ps.dead {
            let play = |sfx: Sfx, db: f32, pitch: f32, pan: f32| desk.say(Cmd::Play(Cue { db, pitch, pan, of: ground, ..Cue::new(sfx) }));
            let rate = 0.8 + 0.25 * pace.min(2.0);
            if sliding {
                hold[0] = ((pace * 0.7).clamp(0.25, 1.0), rate);
            }
            if grinding {
                hold[1] = (0.9, rate);
            }

            // ---- boots
            let running = p.grounded && !sliding && !grinding && speed > 1.5;
            now.settled = (w.settled + if running { dt / 2.5 } else { -dt * 2.0 }).clamp(0.0, 1.0);
            if running && now.boots.floor() != w.boots.floor() {
                let side = if now.boots < 1.0 { -1.0 } else { 1.0 };
                // (on the ice they are strokes, and there are fewer of them)
                let glides = planet.as_ref().is_some_and(|w| w.kind == PlanetKind::Brrrr9 && crate::worlds::brrrr9::lay::snow(p.dir) < 0.0);
                play(if glides { Sfx::Stride } else { Sfx::Step }, 5.0 * (pace.min(1.0) - 1.0) - 5.0 * now.settled, 0.3 * side, 0.14 * side);
            }

            // ---- leaving the ground, and coming back to it
            if p.air_jumps != w.air_jumps {
                play(Sfx::Jump, 0.0, 4.0, 0.0);
                play(Sfx::Whoosh, -3.0, 4.0, 0.0);
            } else if p.rising && !w.rising {
                play(Sfx::Jump, 0.0, 0.0, 0.0);
            }
            if p.launches != w.launches {
                // the ground let go of him, and it was not his idea
                play(Sfx::Whoosh, 0.0, 0.0, 0.0);
            }
            if p.landings != w.landings && p.impact > 1.5 && !w.diving {
                // (the Slam brings its own)
                let hard = ((p.impact - 3.0) / 14.0).clamp(0.0, 1.4);
                play(Sfx::Land, 12.0 * (hard - 1.0), 1.5 - 2.5 * hard, 0.0);
                now.settled = 0.0;
            }
            if now.diving && !w.diving {
                play(Sfx::Whoosh, 5.0, -5.0, 0.0);
            }

            // ---- bonk. Nothing else takes this much speed off him in one frame, and there is
            // a rock right there. (In a long frame his own boots could, so there it takes more.)
            let brakes = crate::config::PLAYER_FRICTION * dt + 1.0;
            let stopped = w.speed > 7.0 && w.speed - speed > brakes.max(5.0) && dt < 0.15;
            if stopped && now.since_bonk > 0.5 && !grinding && !now.diving && !w.diving {
                let reach = crate::config::PLAYER_RADIUS + 0.3;
                if planet.is_some_and(|planet| rocks.resolve(p.dir, p.height, reach, planet.radius).is_some()) {
                    now.since_bonk = 0.0;
                    play(Sfx::Bonk, (w.speed - 10.0) * 0.5, 0.0, 0.0);
                    if now.air_jumps % 2 == now.landings % 2 {
                        // (as good as tossing a coin, and the smoke can count on it)
                        desk.say(Cmd::Play(Cue { late: 0.14, ..Cue::new(Sfx::Oof) }));
                    }
                }
            }
        }
        *was = Some(now);
    } else {
        *was = None;
    }
    // a held sound is only spoken about when something about it changes
    for (h, want, had) in [(Hold::Slide, hold[0], 0), (Hold::Grind, hold[1], 1)] {
        let (level, rate) = held[had];
        if (want.0 - level).abs() > 0.04 || (want.0 == 0.0) != (level == 0.0) || (want.0 > 0.0 && (want.1 - rate).abs() > 0.05) {
            held[had] = want;
            desk.say(Cmd::Hold(h, want.0, want.1));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Proof
// ---------------------------------------------------------------------------------------------

/// Things the smoke's bot never does are jumping, opening a box, and being a joiner. So: a world
/// with next to nothing in it, one thing at a time happens there, and somebody listens.
pub fn self_check() -> Result<(), String> {
    use crate::armory::{Arced, WeaponFired};
    use crate::content::weapons::WeaponKind;
    use crate::messages::{HitBy, HitMsg, NumKind, NumberMsg, SfxAt};
    use crate::planet::{PropCollider, PropColliders};
    use bevy::time::TimeUpdateStrategy::ManualDuration;
    let planet = CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Moon);
    // this many metres round from the pole, where he stands
    let at = move |arc: f32| Quat::from_rotation_z(-arc / planet.radius) * Vec3::Y;
    let put = move |arc: f32| Transform::from_translation(at(arc) * planet.radius);
    let gone = |arc: f32, heft: Heft, wait: f32| Gone {
        mesh: Handle::default(),
        mat: Handle::default(),
        tag: default(),
        pos: at(arc) * planet.radius,
        scale: 1.0,
        way: Vec3::ZERO,
        heft,
        crit: false,
        tint: Vec3::ZERO,
        body: Vec3::ONE,
        wait,
        net: None,
    };
    let gem = |arc: f32| (Pickup::new(PickupKind::Xp(1.0), at(arc), 0.0), put(arc));

    let (desk, line) = sync_channel(LINE);
    let mut app = App::new();
    app.add_plugins(bevy::time::TimePlugin)
        .insert_resource(ManualDuration(Duration::from_millis(16)))
        .insert_resource(Desk(desk))
        .insert_resource(planet)
        .init_resource::<PropColliders>()
        .init_resource::<RunPhase>()
        .init_resource::<NetRole>()
        .insert_resource(crate::run::RunState::new(crate::content::characters::SuitKind::Buzz, PlanetKind::Moon, &crate::save::MetaSave::default()))
        .add_message::<Gone>()
        .add_message::<SfxMsg>()
        .add_message::<SfxAt>()
        .add_message::<HitMsg>()
        .add_message::<NumberMsg>()
        .add_message::<WeaponFired>()
        .add_message::<Arced>()
        .add_message::<crate::bosses::Began>()
        .add_systems(Update, (hear_the_blows, hear_the_fallen, hear_the_wire, hear_body))
        .add_systems(Update, (play_sfx, foley::play_placed, foley::hear_the_weapons, foley::hear_the_bosses, foley::hear_the_misses));
    let world = app.world_mut();
    let sheet = PlayerState::new(crate::content::characters::SuitKind::Buzz, &crate::save::MetaSave::default());
    let body = (Player::standing(Vec3::Y, Vec3::X), sheet, crate::techs::MoveTech::default(), put(0.0), LocalPlayer);
    let me = world.spawn(body).id();
    let foe = Enemy {
        kind: crate::content::enemies::EnemyKind::Shambler,
        dir: at(8.0),
        hover: 0.0,
        speed: 0.0,
        damage: 0.0,
        xp: 0.0,
        hp: 1.0,
        max_hp: 1.0,
        elite: false,
        contact_cd: 0.0,
        slow: 0.0,
        knock: Vec3::ZERO,
        flash: 0.0,
        scale: 1.0,
        wobble: 0.0,
        stride: 0.0,
    };
    let foe = world.spawn((foe, put(8.0))).id();
    let friend = world.spawn((Player::standing(at(60.0), Vec3::X), put(60.0))).id();
    let (mine, theirs) = (world.spawn(gem(1.0)).id(), world.spawn(gem(20.0)).id());

    let mut step = |what: &str, want: &str, happen: &mut dyn FnMut(&mut World)| {
        happen(app.world_mut());
        app.update();
        let mut heard: Vec<String> = line
            .try_iter()
            .map(|cmd| match cmd {
                Cmd::Play(cue) if cue.db < -12.0 => format!("{:?} a long way off", cue.sfx),
                Cmd::Play(cue) if cue.sfx == Sfx::Hurt && cue.of > 0 => "a bite".into(),
                Cmd::Play(cue) => format!("{:?}", cue.sfx),
                Cmd::Gem { .. } => "gem".into(),
                Cmd::Hold(h, level, _) => format!("{h:?} {}", if level > 0.0 { "on" } else { "off" }),
                _ => "?".into(),
            })
            .collect();
        heard.sort();
        let heard = heard.join(", ");
        if heard == want { Ok(()) } else { Err(format!("sound, {what}: heard '{heard}', expected '{want}'")) }
    };
    fn on<C: Component<Mutability = bevy::ecs::component::Mutable>>(w: &mut World, e: Entity, f: impl FnOnce(&mut C)) {
        if let Some(mut c) = w.get_mut::<C>(e) {
            f(&mut c);
        }
    }

    // ---- what anybody hears
    step("a foe stands there", "", &mut |_| {})?;
    step("a blow lands on it", "Hit", &mut |w| on::<Enemy>(w, foe, |f| f.flash = 1.0))?;
    step("and it is still white", "", &mut |w| on::<Enemy>(w, foe, |f| f.flash = 0.6))?;
    step("something cold ticks", "", &mut |w| on::<Enemy>(w, foe, |f| f.flash = crate::enemies::BLINK))?;
    step("a blow on a machine that crawls", "Hit", &mut |w| on::<Enemy>(w, foe, |f| f.flash = crate::enemies::fade(1.0, 0.25)))?;
    step("and it has faded", "", &mut |w| on::<Enemy>(w, foe, |f| f.flash = 0.0))?;
    step("two foes and an elite leave", "BigKill, Kill, Kill, Twinkle, Twinkle, Wheee", &mut |w| {
        for (arc, heft) in [(8.0, Heft::Crowd), (10.0, Heft::Elite), (12.0, Heft::Crowd)] {
            w.write_message(gone(arc, heft, 0.0));
        }
    })?;
    let word = |w: &mut World, arc: f32, kind: NumKind| {
        w.write_message(NumberMsg { pos: put(arc).translation, amount: 0.0, kind });
    };
    step("a beam on two shields", "Shield", &mut |w| {
        word(w, 6.0, NumKind::Block);
        word(w, 9.0, NumKind::Block);
    })?;
    step("that does not let go", "", &mut |w| word(w, 6.0, NumKind::Block))?;
    step("something that goes past his ear", "Whoosh", &mut |w| word(w, 0.0, NumKind::Dodge))?;
    step("a boss, and what it trails", "BossDown, Kill, Twinkle", &mut |w| {
        w.write_message(gone(20.0, Heft::Boss, 0.0));
        w.write_message(gone(21.0, Heft::Elite, 0.4));
    })?;
    // ---- a joiner, who is only ever told how things turned out
    step("his gem, and a friend's across the field", "gem", &mut |w| {
        w.despawn(mine);
        w.despawn(theirs);
    })?;
    step("gold", "Coin", &mut |w| on::<PlayerState>(w, me, |ps| ps.gold += 5))?;
    step("his oxygen leaks", "", &mut |w| on::<PlayerState>(w, me, |ps| ps.hp -= 40.0))?;
    step("a snack", "Heal", &mut |w| on::<PlayerState>(w, me, |ps| ps.hp += 30.0))?;
    step("and nothing at all", "", &mut |_| {})?;

    // ---- the one whose world it is, who is told that he was hit, and looks how bad it was
    for (what, want, lost) in [("a shield", "", -30.0), ("and what it took for him", "Hurt", 26.0), ("which was not all of it", "a bite", 4.0)] {
        step(what, want, &mut |w| {
            on::<PlayerState>(w, me, |ps| ps.shield -= lost);
            if lost > 0.0 {
                w.write_message(SfxMsg(Sfx::Hurt));
            }
        })?;
    }

    // ---- boxes, and presents
    let say = |w: &mut World, phase: RunPhase, s: Sfx| {
        w.insert_resource(phase);
        w.write_message(SfxMsg(s));
    };
    step("a chest", "Chest", &mut |w| say(w, RunPhase::Modal, Sfx::Chest))?;
    step("and what was in it", "ChestPop", &mut |w| say(w, RunPhase::Playing, Sfx::Chest))?;
    step("another", "Chest", &mut |w| say(w, RunPhase::Modal, Sfx::Chest))?;
    step("which he leaves where it is", "Click", &mut |w| say(w, RunPhase::Playing, Sfx::Click))?;
    step("a miniboss's cache", "Chest", &mut |w| say(w, RunPhase::Modal, Sfx::Chest))?;
    step("and the card he took out of it", "ChestPop, Pick", &mut |w| say(w, RunPhase::Playing, Sfx::Pick))?;
    step("the same as a joiner, whose host has to deal it first", "Chest", &mut |w| say(w, RunPhase::Playing, Sfx::Chest))?;
    step("which takes a moment", "", &mut |_| {})?;
    step("and there it is", "", &mut |w| w.insert_resource(RunPhase::Modal))?;
    step("and what he took", "ChestPop, Pick", &mut |w| say(w, RunPhase::Playing, Sfx::Pick))?;
    step("a level", "LevelUp", &mut |w| {
        on::<PlayerState>(w, me, |ps| ps.level += 1);
        say(w, RunPhase::LevelUp, Sfx::LevelUp);
    })?;
    step("a card", "Pick", &mut |w| say(w, RunPhase::Playing, Sfx::Pick))?;
    step("a cage", "Boon", &mut |w| say(w, RunPhase::Playing, Sfx::LevelUp))?;

    // ---- whose was that?
    step("his kunai", "Thwip", &mut |w| {
        w.write_message(WeaponFired { owner: me, kind: WeaponKind::Kunai, aim: Vec3::X, reach: 0.0, ring: false });
    })?;
    step("a friend's, round the bend", "Thwip a long way off", &mut |w| {
        w.write_message(WeaponFired { owner: friend, kind: WeaponKind::Kunai, aim: Vec3::X, reach: 0.0, ring: false });
    })?;
    step("his own crit, and his own bell", "Crit, Toll", &mut |w| {
        w.write_message(SfxAt::of(me, Sfx::Crit, put(8.0).translation));
        w.write_message(SfxAt::of(me, Sfx::Toll, put(0.0).translation));
    })?;
    step("a friend's", "Crit a long way off, Toll a long way off", &mut |w| {
        w.write_message(SfxAt::of(friend, Sfx::Crit, put(52.0).translation));
        w.write_message(SfxAt::of(friend, Sfx::Toll, put(60.0).translation));
    })?;
    let blow = |target: Entity, by: WeaponKind| HitMsg { source: Some(me), target, amount: 1.0, crit: true, knock: Vec3::ZERO, by: HitBy::Weapon(by) };
    step("his yo-yo, whoever settles what it did", "Yoyo", &mut |w| {
        w.write_message(blow(foe, WeaponKind::YoYo));
    })?;
    step("a friend's rockets, for a joiner", "Rocket a long way off", &mut |w| {
        w.write_message(WeaponFired { owner: friend, kind: WeaponKind::RocketPod, aim: Vec3::X, reach: 0.0, ring: false });
    })?;

    step("a friend throws himself on his shell, and hops off again", "", &mut |w| {
        w.write_message(SfxMsg(Sfx::Slide));
        w.write_message(SfxMsg(Sfx::Bhop));
    })?;
    step("a friend's crit right beside him, and something that dives at him from over there", "Crit, Whine", &mut |w| {
        w.write_message(SfxAt::of(friend, Sfx::Crit, put(4.0).translation));
        w.write_message(SfxAt::new(Sfx::Whine, put(38.0).translation));
    })?;

    // ---- lights that have a voice, which is held for as long as they are on
    let mut laser = Entity::PLACEHOLDER;
    step("his laser", "Beam on", &mut |w| {
        laser = w
            .spawn(crate::combat::Beam {
                owner: me,
                weapon: WeaponKind::MiningLaser,
                heading: Vec3::X,
                range: 20.0,
                width: 1.0,
                damage: 1.0,
                ticks_left: 9,
                tick_cd: 0.1,
                ghost: false,
                age: 0.0,
            })
            .id();
    })?;
    step("a hand of cards, and the world stops with the laser on", "Beam off", &mut |w| w.insert_resource(RunPhase::LevelUp))?;
    step("he takes one", "Beam on", &mut |w| w.insert_resource(RunPhase::Playing))?;
    step("another, in a world that waits for nobody", "", &mut |w| {
        w.insert_resource(RunPhase::LevelUp);
        w.insert_resource(NetRole::Host);
    })?;
    step("and there is the Judge, looking for him", "Verdict on", &mut |w| {
        let judge = crate::enemies::Boss { kind: crate::content::enemies::BossKind::Anubot, phase: 0 };
        let fight = crate::bosses::Fight::new(Vec3::Y, Vec3::X);
        w.entity_mut(foe).insert((judge, fight, crate::enemies::AnubotBeam { way: Vec3::X, state: 2, since: 3.0, whole: 7.0 }));
        on::<Enemy>(w, foe, |f| f.hp = 1000.0);
    })?;
    step("and finding him: whatever was on is still on, and nobody hears it", "Beam off, Verdict off", &mut |w| w.insert_resource(RunPhase::Dead))?;
    step("somebody sweeps up", "", &mut |w| {
        w.despawn(laser);
        w.entity_mut(foe).remove::<(crate::enemies::Boss, crate::bosses::Fight, crate::enemies::AnubotBeam)>();
        w.insert_resource(RunPhase::Playing);
        w.insert_resource(NetRole::Solo);
    })?;

    // ---- a body, read from outside
    step("a jump", "Jump", &mut |w| on::<Player>(w, me, |p| p.rising = true))?;
    step("a second one off thin air", "Jump, Whoosh", &mut |w| on::<Player>(w, me, |p| p.air_jumps += 1))?;
    step("a lip that throws him", "Whoosh", &mut |w| on::<Player>(w, me, |p| (p.rising, p.launches) = (false, 1)))?;
    step("the ground", "Land", &mut |w| on::<Player>(w, me, |p| (p.landings, p.impact) = (1, 9.0)))?;
    step("the shell", "Slide, Slide on", &mut |w| {
        on::<Player>(w, me, |p| (p.slide_timer, p.slide_age, p.vel_t) = (0.5, 0.016, Vec3::X * 12.0));
        w.write_message(SfxMsg(Sfx::Slide));
    })?;
    step("up off it", "Slide off", &mut |w| on::<Player>(w, me, |p| p.slide_timer = 0.0))?;
    step("a sudden stop in the open", "", &mut |w| on::<Player>(w, me, |p| p.vel_t = Vec3::X))?;
    step("off again", "", &mut |w| on::<Player>(w, me, |p| p.vel_t = Vec3::X * 12.0))?;
    step("his head on a rock, and what he has to say about it", "Bonk, Oof", &mut |w| {
        w.resource_mut::<PropColliders>().0.push(PropCollider { dir: at(1.2), radius: 0.8, height: 3.0 });
        on::<Player>(w, me, |p| p.vel_t = Vec3::X);
    })?;
    // and again, on a laptop that manages eight pictures a second
    for _ in 0..5 {
        step("a run-up", "", &mut |w| {
            w.insert_resource(ManualDuration(Duration::from_millis(125)));
            on::<Player>(w, me, |p| p.vel_t = Vec3::X * crate::config::PLAYER_RUN_SPEED);
        })?;
    }
    step("the same rock", "Bonk, Oof", &mut |w| on::<Player>(w, me, |p| p.vel_t = Vec3::ZERO))?;
    for _ in 0..5 {
        step("a run-up to nothing in particular", "", &mut |w| on::<Player>(w, me, |p| p.vel_t = Vec3::X * crate::config::PLAYER_RUN_SPEED))?;
    }
    step("he only stops", "", &mut |w| on::<Player>(w, me, |p| p.vel_t = Vec3::X * 3.3))
}
