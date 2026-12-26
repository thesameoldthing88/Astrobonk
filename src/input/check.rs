//! A few minutes of somebody's hands, without a device in sight: what `headless` holds `input` to
//! before every push.

use super::*;

/// Somebody at a keyboard, a mouse and as many pads as he has.
struct Somebody {
    acts: Acts,
    hands: Habits,
    t: Touch,
}

const DT: f32 = 1.0 / 60.0;

impl Somebody {
    fn new() -> Self {
        let page = Page { state: AppState::InRun, phase: RunPhase::Playing, settings: false };
        Self { acts: Acts::default(), hands: Habits::default(), t: Touch { page, ..default() } }
    }
    fn plug(&mut self, n: u32) {
        self.t.pads.push(PadTouch { who: Entity::from_raw_u32(n), ..default() });
    }
    fn press(&mut self, s: Stroke) {
        match s {
            Stroke::Pad(b) => {
                let p = &mut self.t.pads[0];
                p.down.push(b);
                p.just.push(b);
            }
            _ => {
                self.t.down.push(s);
                self.t.just.push(s);
            }
        }
        self.frame();
    }
    fn release(&mut self, s: Stroke) {
        self.t.down.retain(|o| *o != s);
        for p in &mut self.t.pads {
            p.down.retain(|b| Stroke::Pad(*b) != s);
        }
        self.frame();
    }
    fn tap(&mut self, s: Stroke) {
        self.press(s);
        self.release(s);
    }
    fn frame(&mut self) {
        self.acts.take_in(&self.t, &self.hands, 1.0, DT);
        self.t.just.clear();
        self.t.mouse = Vec2::ZERO;
        for p in &mut self.t.pads {
            p.just.clear();
        }
    }
    fn wait(&mut self, secs: f32) {
        for _ in 0..(secs / DT).ceil() as usize {
            self.frame();
        }
    }
    fn page(&mut self, state: AppState, phase: RunPhase) {
        self.t.page = Page { state, phase, settings: false };
        self.frame();
    }
}

fn say(ok: bool, what: impl Into<String>) -> Result<(), String> {
    if ok { Ok(()) } else { Err(format!("hands: {}", what.into())) }
}

pub fn self_check() -> Result<(), String> {
    table()?;
    changes()?;
    letters()?;
    spending()?;
    grip()?;
    sticks()?;
    once()?;
    super::robot::self_check()
}

/// The table is what it says it is, and an old save has today's keys.
fn table() -> Result<(), String> {
    let as_bought = Map::default();
    for (i, r) in TABLE.iter().enumerate() {
        say(r.act.index() == i, format!("{:?} stands in row {i} and says {}", r.act, r.act.index()))?;
        say(!TABLE[..i].iter().any(|o| o.name == r.name), format!("two rows are called {}", r.name))?;
        say(as_bought.keys(r.act) == r.keys, format!("{} is on {:?} and not on {:?}: two rows want one key", r.name, as_bought.keys(r.act), r.keys))?;
        let pad: Vec<Stroke> = r.pad.iter().map(|b| Stroke::Pad(*b)).collect();
        say(as_bought.buttons(r.act) == pad, format!("{} is on {:?} and not on {pad:?}: two rows want one button", r.name, as_bought.buttons(r.act)))?;
        say(r.at == 0 || (!r.keys.is_empty() && !r.label.is_empty()), format!("{} is on the page and has no key, or no name", r.name))?;
        let blank = r.keys.iter().chain(r.fixed).find(|s| matches!(s, Stroke::Key(c) if written_on(*c) == "?"));
        say(blank.is_none(), format!("nothing is written on the cap of {}: {blank:?}", r.name))?;
    }
    for (code, label) in KEYS {
        say(crate::ui::typeface::missing(label).is_empty(), format!("the typeface cannot write '{label}'"))?;
        say(Stroke::named(&k(code).name()) == Some(k(code)), format!("{code:?} does not come back out of a save"))?;
    }
    for s in BUTTONS.into_iter().map(Stroke::Pad).chain(CLICKS.map(|(m, _)| Stroke::Mouse(m))) {
        say(Stroke::named(&s.name()) == Some(s), format!("{s:?} does not come back out of a save"))?;
        say(Mark::of(s).is_some(), format!("{s:?} has no picture"))?;
    }
    let old: MetaSave = serde_json::from_str("{}").map_err(|e| e.to_string())?;
    say(old.hands == Habits::default(), "an old save does not have today's keys")
}

/// Every key can be changed, and nobody can lock himself out.
fn changes() -> Result<(), String> {
    let mut h = Habits::default();
    say(h.give(Act::Jump, k(K::KeyE)) == Ok(Some(Act::Use)), "E goes to JUMP, and USE is not told")?;
    let m = Map::of(&h);
    say(m.keys(Act::Jump) == [k(K::KeyE)] && m.keys(Act::Use) == [k(K::Space)], format!("they have not changed places: JUMP {:?}, USE {:?}", m.keys(Act::Jump), m.keys(Act::Use)))?;
    // (a restart)
    let paper = serde_json::to_string(&h).map_err(|e| e.to_string())?;
    let mut back: Habits = serde_json::from_str(&paper).map_err(|e| e.to_string())?;
    back.mend();
    say(back == h, "what he has changed is not what comes out of the save")?;
    // and it is what the keys do, and what the caps say
    let mut he = Somebody::new();
    he.hands = back;
    he.press(k(K::KeyE));
    say(he.acts.just(Act::Jump) && !he.acts.just(Act::Use), "E still uses things")?;
    say(he.acts.face(Act::Use) == Some(Face::Word("SPACE".into())) && he.acts.face(Act::Jump) == Some(Face::Word("E".into())), "the caps say what they always said")?;

    // two verbs may have one key where nobody is ever asked about both
    say(h.give(Act::Again, k(K::KeyF)) == Ok(None) && Map::of(&h).keys(Act::Light) == [k(K::KeyF)], "REFRESH on F takes the lamp away")?;
    for (act, s) in [(Act::Jump, k(K::Escape)), (Act::Card(0), k(K::Enter)), (Act::Again, k(K::ArrowUp)), (Act::Skip, Stroke::Pad(B::DPadUp)), (Act::Jump, k(K::F11))] {
        say(h.give(act, s) == Err(Refused::Taken), format!("{act:?} can be put on {s:?}"))?;
    }
    for (act, s) in [(Act::Again, Stroke::Mouse(MouseButton::Left)), (Act::Card(1), Stroke::Pad(B::North))] {
        say(h.give(act, s) == Err(Refused::NotHere), format!("{act:?} can be put on {s:?}"))?;
    }
    // ESC pauses, whatever else does
    say(h.give(Act::Pause, k(K::KeyP)) == Ok(None), "PAUSE cannot be put on P")?;
    let mut he = Somebody::new();
    he.hands = h.clone();
    for key in [K::KeyP, K::Escape] {
        he.press(k(key));
        say(he.acts.just(Act::Pause), format!("{key:?} does not pause any more"))?;
        he.release(k(key));
    }
    // the arrows walk, for somebody who likes them, and still point on a page
    say(h.give(Act::Walk(Way::Up), k(K::ArrowUp)) == Ok(None), "nobody can walk with the arrows")?;
    say(h.give(Act::Jump, Stroke::Mouse(MouseButton::Right)) == Ok(None), "nobody can jump with the mouse")?;
    h.put_back();
    say(h.is_as_bought() && Map::of(&h) == Map::default(), "the button that puts everything back does not")?;

    // whatever he does, everything has a key and no key is two things at once
    let all: Vec<Stroke> = KEYS.iter().map(|(c, _)| k(*c)).chain(BUTTONS.map(Stroke::Pad)).chain(CLICKS.map(|(m, _)| Stroke::Mouse(m))).collect();
    let mut dice = 0x2545_F491_4F6C_DD1Du64;
    let mut roll = |n: usize| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        dice as usize % n
    };
    for turn in 0..3000 {
        let (act, s) = (TABLE[roll(21)].act, all[roll(all.len())]);
        let _ = h.give(act, s);
        let m = Map::of(&h);
        for (i, r) in TABLE.iter().enumerate().filter(|(_, r)| r.at != 0) {
            say(!m.keys(r.act).is_empty(), format!("after {turn} changes nothing does {} any more", r.name))?;
            say(r.act.needs_no_button() || !m.buttons(r.act).is_empty(), format!("after {turn} changes no button does {}", r.name))?;
            for o in TABLE[..i].iter().filter(|o| o.at & r.at != 0) {
                let twice = m.keys(r.act).iter().chain(m.buttons(r.act)).find(|s| m.keys(o.act).contains(s) || m.buttons(o.act).contains(s));
                say(twice.is_none(), format!("after {turn} changes {twice:?} does {} and {}", r.name, o.name))?;
            }
        }
    }
    // (a file somebody has been at)
    let mut torn: Habits = serde_json::from_str(r#"{"keys":{"jump":["Escape"],"use":["KeyW","Nonsense"],"flap":["KeyA"]},"pad":{"yes":[]},"dead_zone":9.0,"stick_speed":-1.0}"#).map_err(|e| e.to_string())?;
    torn.mend();
    let m = Map::of(&torn);
    say(!m.keys(Act::Jump).contains(&k(K::Escape)) && m.keys(Act::Use) == [k(K::KeyE)] && !m.buttons(Act::Yes).is_empty() && torn.dead_zone == STICK_DEAD_MAX && torn.stick_speed == STICK_SPEED_MIN, "a torn save is taken at its word")
}

/// Somebody in France, whose Q is where our A is.
fn letters() -> Result<(), String> {
    let mut he = Somebody::new();
    // what is pressed, what comes of it, with SHIFT or without, and what the cap says after that
    for (code, said, shift, cap) in [
        (K::KeyQ, "a", false, "A"),
        (K::KeyW, "Z", true, "Z"),
        (K::Comma, ";", false, ";"),
        (K::Comma, ".", true, ";"),
        (K::Semicolon, "m", false, "M"),
        (K::Digit1, "&", false, "1"),
        (K::KeyE, "e", false, "E"),
        // (and he has bought another one)
        (K::KeyQ, "q", false, "Q"),
    ] {
        let mut own = he.hands.letters.clone();
        he.acts.learn(code, &Key::Character(said.into()), shift, &mut own);
        he.hands.letters = own;
        he.frame();
        say(he.acts.face_of(k(code)) == Face::Word(cap.into()), format!("{code:?} says {said:?} (SHIFT: {shift}), and the cap {:?}", he.acts.face_of(k(code))))?;
    }
    let left: Vec<&str> = he.hands.letters.keys().map(String::as_str).collect();
    say(left == ["Comma", "KeyW", "Semicolon"], format!("of his keyboard the save keeps {left:?}"))
}

/// One press is one answer.
fn spending() -> Result<(), String> {
    // the E that shuts a shop does not open it again (L50)
    let e = k(K::KeyE);
    let mut he = Somebody::new();
    he.press(e);
    say(he.acts.just(Act::Use), "E is heard")?;
    he.acts.spend_all();
    say(!he.acts.just(Act::Use) && !he.acts.held(Act::Use), "a key that has been answered is still being pressed")?;
    he.page(AppState::InRun, RunPhase::Modal);
    say(!he.acts.just(Act::Use) && !he.acts.held(Act::Use), "and on the next page too")?;
    he.release(e);
    he.press(e);
    say(he.acts.just(Act::Use), "pressed again it is another answer")?;
    // the lower button that takes a card does not jump, for as long as it is down
    let south = Stroke::Pad(B::South);
    let mut he = Somebody::new();
    he.plug(1);
    he.page(AppState::InRun, RunPhase::LevelUp);
    he.wait(REFLEX_SECS + 0.1);
    he.press(south);
    say(he.acts.take(Act::Yes), "the lower button is not YES on a hand of cards")?;
    he.acts.spend_all();
    he.page(AppState::InRun, RunPhase::Playing);
    say(!he.acts.just(Act::Jump) && !he.acts.held(Act::Jump), "the button that took the card jumps")?;
    he.release(south);
    he.press(south);
    say(he.acts.just(Act::Jump) && he.acts.held(Act::Jump), "and then never again")?;

    // walking goes on under a page that is being shut
    let mut he = Somebody::new();
    he.press(k(K::KeyW));
    he.acts.spend_all();
    say(he.acts.walk() == Vec2::Y && he.acts.held(Act::Walk(Way::Up)), "he stands still because a chest was shut")?;

    // whoever is jumping when a hand of cards comes down has not chosen one (L31, L75)
    for (key, act) in [(south, Act::Yes), (Stroke::Pad(B::East), Act::Back)] {
        let mut he = Somebody::new();
        he.plug(1);
        he.tap(key);
        he.page(AppState::InRun, RunPhase::LevelUp);
        he.wait(0.2);
        he.press(key);
        say(!he.acts.just(act), format!("{act:?} is heard 0.2 s after the cards"))?;
        he.release(key);
        he.wait(0.3);
        // (still hammering)
        he.press(key);
        he.release(key);
        he.wait(0.1);
        he.press(key);
        say(!he.acts.just(act), format!("{act:?} is heard while he hammers it"))?;
        he.release(key);
        he.wait(REST_SECS + 0.05);
        he.press(key);
        say(he.acts.just(act), format!("{act:?} is never heard"))?;
    }
    // but a key that is no reflex is an answer at once
    let mut he = Somebody::new();
    he.page(AppState::InRun, RunPhase::LevelUp);
    he.press(k(K::Digit2));
    say(he.acts.just(Act::Card(1)), "a card's own key has to wait")?;

    // ALT and ENTER are the screen's, SHIFT and TAB go back, and neither is anything else
    let mut he = Somebody::new();
    he.page(AppState::MainMenu, RunPhase::Playing);
    he.press(k(K::AltLeft));
    he.press(k(K::Enter));
    say(he.acts.just(Act::Screen) && !he.acts.just(Act::Big) && !he.acts.just(Act::Yes), "ALT and ENTER launch")?;
    let mut he = Somebody::new();
    he.page(AppState::MainMenu, RunPhase::Playing);
    he.press(k(K::ShiftLeft));
    he.press(k(K::Tab));
    say(he.acts.just(Act::TabLeft) && !he.acts.just(Act::TabRight), "SHIFT and TAB go on instead of back")?;

    // somebody is typing: a letter is a letter
    let mut he = Somebody::new();
    he.page(AppState::MainMenu, RunPhase::Playing);
    he.acts.typing = true;
    he.press(k(K::Space));
    say(!he.acts.just(Act::Big), "a space in an address launches")?;
    he.press(k(K::Enter));
    say(he.acts.just(Act::Big), "ENTER is nothing while he types")?;

    // somebody is choosing a key: it is nothing else
    let mut he = Somebody::new();
    he.page(AppState::MainMenu, RunPhase::Playing);
    he.acts.listen();
    he.press(k(K::Escape));
    say(!he.acts.just(Act::Back) && he.acts.hear() == Some(k(K::Escape)), "ESC shuts the page he is choosing a key on")?;
    he.acts.stop_listening();
    he.frame();
    say(!he.acts.held(Act::Back), "and the key he chose does something as well")
}

/// Whatever was touched last is what he has in his hand.
fn grip() -> Result<(), String> {
    let mut he = Somebody::new();
    he.plug(1);
    // a stick that leans, and has always leaned
    he.t.pads[0].left = Vec2::new(0.34, -0.05);
    he.wait(3.0);
    let v = he.acts.version();
    say(!he.acts.on_pad(), "a stick that leans has been touched")?;
    he.press(Stroke::Pad(B::West));
    say(he.acts.on_pad() && he.acts.just(Act::Use) && he.acts.version() == v + 1, "a button does not count in the frame it is pressed")?;
    say(he.acts.face(Act::Use) == Some(Face::Mark(Mark::Dot(Way::Left))), "the caps do not say so in the same frame")?;
    // a mouse on a desk that trembles
    for i in 0..120 {
        he.t.mouse = Vec2::X * if i % 2 == 0 { 0.4 } else { -0.4 };
        he.frame();
    }
    say(he.acts.on_pad() && he.acts.version() == v + 1, "a desk that trembles takes the pad out of his hand")?;
    he.release(Stroke::Pad(B::West));
    he.wait(1.0);
    for _ in 0..4 {
        he.t.mouse = Vec2::new(9.0, 2.0);
        he.frame();
    }
    say(!he.acts.on_pad() && he.acts.version() == v + 2, "a hand on the mouse is not noticed")?;
    // and a stick somebody pushes
    he.wait(1.0);
    he.t.pads[0].left = Vec2::new(0.1, 0.9);
    he.frame();
    say(he.acts.on_pad(), "a stick that is pushed is not noticed")?;
    he.press(k(K::KeyA));
    say(!he.acts.on_pad(), "a key is not noticed at once")?;
    // (and the words wait a moment, or they would flicker; but he does not stop walking for it)
    let v = he.acts.version();
    for _ in 0..12 {
        he.frame();
        say(!he.acts.on_pad() && he.acts.version() == v, "it flickers")?;
    }
    he.release(k(K::KeyA));
    say(he.acts.walk().y > 0.9, "a key takes the stick out of his hand")?;
    he.wait(GRIP_SECS);
    say(he.acts.on_pad() && he.acts.version() == v + 1, "and the stick he is still holding never comes back")?;
    // a stick and a trackpad that calls itself a mouse: he walks, and looks round, and it is a pad
    for _ in 0..180 {
        he.t.mouse = Vec2::new(12.0, 1.0);
        he.frame();
        say(he.acts.on_pad() && he.acts.walk().y > 0.9 && he.acts.look.x > 0.0, "nobody can walk with a stick and look round with a trackpad")?;
    }
    // let go of, and left lying on its side while he plays with the keys, it walks nowhere
    he.t.pads[0].left = Vec2::ZERO;
    he.wait(2.0);
    he.press(k(K::Space));
    he.t.pads[0].left = Vec2::new(0.0, 0.29);
    he.wait(1.0);
    say(he.acts.walk() == Vec2::ZERO && !he.acts.on_pad(), "a pad nobody is holding walks")?;

    // two pads: the one that is touched
    let mut he = Somebody::new();
    he.plug(1);
    he.plug(2);
    he.press(Stroke::Pad(B::South));
    let first = he.acts.pad();
    he.t.pads[1].just.push(B::South);
    he.t.pads[1].down.push(B::South);
    he.frame();
    say(first.is_some() && he.acts.pad().is_some() && he.acts.pad() != first, "a second pad is never listened to")?;
    // pulled out in the middle of it
    he.t.pads.truncate(1);
    he.frame();
    say(he.acts.pulled && !he.acts.on_pad(), "a pad that is pulled out is not missed")?;
    // (and nobody hears of it twice: it may have gone flat on the title)
    he.frame();
    say(!he.acts.pulled, "a pad that went flat on the title stops the run he starts with his keys")?;
    // and plugged in again
    he.plug(3);
    he.t.pads[1].just.push(B::Start);
    he.t.pads[1].down.push(B::Start);
    he.frame();
    say(he.acts.on_pad() && he.acts.just(Act::Pause) && !he.acts.pulled, "one that is plugged in later is not listened to")?;
    // nobody misses a pad nobody was holding
    he.tap(k(K::KeyW));
    he.t.pads.clear();
    he.frame();
    say(!he.acts.pulled, "a pad on the shelf stops the game when it goes flat")
}

/// What a stick is worth.
fn sticks() -> Result<(), String> {
    say(pushed(Vec2::X * STICK_DEAD, STICK_DEAD) == Vec2::ZERO && pushed(Vec2::X * 0.96, STICK_DEAD).x == 1.0, "a stick has no rest, or no end")?;
    let small = pushed(Vec2::X * 0.4, STICK_DEAD).x;
    say((0.2..0.4).contains(&small), format!("a small push is {small:.2} of a run"))?;
    // a small push is a small step, and the keys are a whole one, also across the corner
    let mut he = Somebody::new();
    he.plug(1);
    he.frame();
    he.t.pads[0].left = Vec2::new(0.0, 0.5);
    he.frame();
    let len = he.acts.walk().length();
    say((0.3..0.6).contains(&len), format!("half a push is {len:.2} of a run"))?;
    he.press(k(K::KeyW));
    he.press(k(K::KeyD));
    say((he.acts.walk().length() - 1.0).abs() < 1e-4, "two keys at once run faster than one")?;

    // a half turn takes no longer than somebody's hand does with a mouse
    let turned = |push: Vec2, flip: bool| {
        let mut he = Somebody::new();
        he.hands.stick_flip = flip;
        he.plug(1);
        he.press(Stroke::Pad(B::South));
        he.t.pads[0].right = push;
        let (mut round, mut secs) = (Vec2::ZERO, 0.0);
        while round.x.abs() < std::f32::consts::PI && secs < 5.0 {
            he.frame();
            round += he.acts.look;
            secs += DT;
        }
        (round, secs)
    };
    let (round, secs) = turned(Vec2::X, false);
    say(round.x > 0.0 && (0.4..0.62).contains(&secs), format!("a half turn takes {secs:.2} s with a stick"))?;
    say(round.y.abs() < 1e-3, "and he looks at his feet meanwhile")?;
    let (_, slow) = turned(Vec2::X * 0.5, false);
    say(slow > 1.8, format!("half a push turns him round in {slow:.2} s: nobody can aim"))?;
    let up = turned(Vec2::Y, false).0.y;
    say(up < 0.0 && turned(Vec2::Y, true).0.y > 0.0, "up is not up, or cannot be turned round")?;

    // the stick he was running with when the page came up points at nothing
    let mut he = Somebody::new();
    he.plug(1);
    he.t.pads[0].left = Vec2::X;
    he.wait(0.2);
    he.page(AppState::InRun, RunPhase::LevelUp);
    let mut any = false;
    for _ in 0..90 {
        he.frame();
        any |= he.acts.way().is_some();
    }
    say(!any, "the finger runs away with the stick he was running with")?;
    he.t.pads[0].left = Vec2::ZERO;
    he.frame();
    he.t.pads[0].left = Vec2::new(0.9, 0.2);
    let mut ways = Vec::new();
    for _ in 0..(((POINT_AFTER + POINT_EVERY * 1.5) / DT) as usize) {
        he.frame();
        ways.extend(he.acts.way());
    }
    say(ways == [Way::Right; 3], format!("a stick that is held goes {ways:?}"))?;
    // the cross, and a key: once each, and no sooner than they are pressed
    for s in [Stroke::Pad(B::DPadDown), k(K::ArrowDown)] {
        let mut he = Somebody::new();
        he.plug(1);
        he.press(s);
        he.page(AppState::InRun, RunPhase::Paused);
        say(he.acts.way().is_none(), format!("{s:?} was down before the page was up, and points"))?;
        he.release(s);
        he.press(s);
        say(he.acts.way() == Some(Way::Down), format!("{s:?} does not point"))?;
        he.frame();
        say(he.acts.way().is_none(), format!("{s:?} points twice"))?;
    }
    Ok(())
}

/// Jump and slide for hands that get tired.
fn once() -> Result<(), String> {
    let space = k(K::Space);
    let mut he = Somebody::new();
    he.hands.jump_once = true;
    he.hands.slide_once = true;
    he.press(space);
    say(he.acts.jump(true) == (true, true), "PRESS ONCE does not jump")?;
    he.release(space);
    let mut held = 0.0;
    for _ in 0..60 {
        he.frame();
        held += if he.acts.jump(false).1 { DT } else { 0.0 };
    }
    say(held > 0.9, "a jump is let go of in the air")?;
    let mut last = true;
    for _ in 0..3 {
        he.frame();
        last = he.acts.jump(true).1;
    }
    say(!last, "and held for ever once he is down")?;
    // a slide goes on until it is over, or he presses again
    let ctrl = k(K::ControlLeft);
    he.press(ctrl);
    say(he.acts.slide(true, false) == (true, true), "PRESS ONCE does not slide")?;
    he.release(ctrl);
    he.wait(0.3);
    say(he.acts.slide(true, true).1, "a slide is let go of")?;
    he.press(ctrl);
    say(he.acts.slide(true, true) == (false, false), "a second press does not end it")?;
    // and for everybody else a key is a key
    he.hands.slide_once = false;
    he.release(ctrl);
    he.press(ctrl);
    say(he.acts.slide(true, false) == (true, true), "HOLD does not hold")?;
    he.release(ctrl);
    say(he.acts.let_go(Act::Slide), "nobody hears that a key has been let go of")?;
    say(he.acts.slide(true, true) == (false, false), "HOLD holds by itself")?;
    he.frame();
    say(!he.acts.let_go(Act::Slide), "a key is let go of twice")
}
