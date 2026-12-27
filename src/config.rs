//! Central tuning constants. Change numbers here, not in systems.

pub const PLAYER_RUN_SPEED: f32 = 8.5;
pub const PLAYER_ACCEL: f32 = 60.0;
/// Reversing on the ground digs in: the share of ground acceleration ADDED when the wish
/// runs straight against the momentum (scaled down to nothing at a right angle), so a
/// turn-around reads as a plant and a push rather than a drift.
pub const PLAYER_TURN_BITE: f32 = 0.9;
/// The drawn body turns after the aim at this rate (per second): quick, but a turn.
pub const PLAYER_TURN_EASE: f32 = 15.0;
pub const PLAYER_FRICTION: f32 = 42.0;
/// Speed above what the ground gives you (a slide that ended, a landing out of a bhop chain)
/// is walked off at this many m/s per second, not cut in one frame.
pub const PLAYER_OVERSPEED_DRAG: f32 = 20.0;
/// Air control, §4 table: "~60% authority — curve over a crater lip, not cheese a full
/// 180". The share of ground acceleration a wish gets in the air...
pub const PLAYER_AIR_CONTROL: f32 = 0.6;
/// ...and the share of THAT which may push against your own momentum. Curving keeps the
/// whole 60%; braking gets a third of it, so a run-speed hop can be slowed but never turned
/// round before it lands. Neither ever ADDS speed past your run (or slide) speed — see
/// `player::steer`: speed above it is only banked (a slide, a slope, a rail) and kept.
pub const PLAYER_AIR_BRAKE: f32 = 0.20;
/// The jump. Held, it rises about 3 m and hangs; tapped, it is a hop. Falling pulls harder
/// than rising (a leap that floats up and lands with weight), and the top of a held jump
/// hangs for a moment: that is the window the air builds shoot from, and the moment a player
/// looks for a landing spot on the far side of a crowd.
pub const PLAYER_JUMP_VEL: f32 = 11.2;
pub const PLAYER_GRAVITY: f32 = 20.5;
pub const PLAYER_FALL_GRAVITY: f32 = 1.45;
/// Let go of the key while still rising and gravity multiplies by this until you are not.
pub const PLAYER_JUMP_CUT: f32 = 2.7;
/// With the key held, |vertical speed| under this hangs at this share of gravity.
pub const PLAYER_APEX_SPEED: f32 = 2.2;
pub const PLAYER_APEX_GRAVITY: f32 = 0.55;
/// A jump (or a slide) pressed this long before landing still happens on landing.
pub const INPUT_BUFFER_SECS: f32 = 0.14;
/// Speed is lift. A world this small turns away under a fast body: v²/r comes off gravity,
/// for real. A sprint barely notices, a redline floats, and a build with double move speed
/// all but orbits, which is why there is a floor: everyone comes down in the end.
pub const ORBIT_MIN_GRAVITY: f32 = 4.5;

// ── Lips and ramps ───────────────────────────────────────────────────────────
/// The ground lets go of you when it drops away faster than you can fall. How much faster
/// (m/s) it must be before it does: a slide leaves the lip almost at once, a run sticks to
/// everything short of a real edge (walking over a rise must not become a hop).
pub const LIP_SLIDE: f32 = 0.35;
pub const LIP_RUN: f32 = 2.4;
/// The climb a lip throws you with is the ground's over about this long.
pub const CLIMB_SMOOTH_SECS: f32 = 0.06;
/// Never from slower than this, and never thrown up faster than this.
pub const LIP_MIN_SPEED: f32 = 5.0;
pub const LIP_MAX_THROW: f32 = 12.5;
/// A jump off rising ground keeps this share of the climb on top of the jump.
pub const RAMP_JUMP_KEEP: f32 = 0.7;
/// Landing in a slide on ground that falls away turns this share of the fall into speed
/// down the slope: read the hills, land on the far side of them.
pub const SKI_GAIN: f32 = 0.75;
pub const PLAYER_HEIGHT: f32 = 1.7;
/// Mercy after a hit lands on an astronaut (seconds).
pub const HIT_IFRAMES: f32 = 0.4;
pub const PLAYER_RADIUS: f32 = 0.45;

pub const SLIDE_BOOST: f32 = 1.65; // multiplier over run speed
pub const SLIDE_TIME: f32 = 0.85;
/// Before the next slide KICKS. Pressing sooner still puts you on your back at the speed
/// you have; it just doesn't add any.
pub const SLIDE_COOLDOWN: f32 = 1.1;
/// Held past its kick, a slide coasts: it loses this share of its speed per second on the
/// flat (hills do the rest) and you get up once it is slower than this.
pub const SLIDE_COAST_DRAG: f32 = 0.42;
pub const SLIDE_COAST_MIN: f32 = 5.5;
pub const BHOP_WINDOW: f32 = 0.16; // seconds after landing to keep slide speed
pub const SPEED_HARD_CAP: f32 = 2.1; // × run speed, bhop chains can't exceed

// ── Movement techs (GDD §4) ──────────────────────────────────────────────────
/// Slide slope-boost (§4 "accelerates downhill"): a sliding astronaut is pulled along the
/// ground's fall line at gravity × sin(slope) × this — and slowed the same way uphill, so a
/// crater is a half-pipe, not a treadmill. Walking ignores slope entirely (ground feel).
pub const SLIDE_SLOPE_GAIN: f32 = 1.0;
/// A slide heading down a grade steeper than this (rise per metre) doesn't run out: the
/// whole wall of a crater is one slide.
pub const SLIDE_SUSTAIN_SLOPE: f32 = 0.06;
/// Slide knockback (§4 "knocks back enemies you plow through"): crowd enemies within this
/// reach of a sliding (or grinding) astronaut are shoved aside at this speed (m/s, decaying
/// at 7/s like every knock ≈ 2 m). Pure physics — no damage, and the astronaut never slows.
pub const SLIDE_PLOW_REACH: f32 = 1.2;
pub const SLIDE_PLOW_KNOCK: f32 = 15.0;

/// Orbital Slingshot's Slam (§4): holding slide this long in the air (after pressing it
/// there) commits the dive — long enough that a tap meant for a landing slide doesn't
/// throw a jump away.
pub const SLAM_HOLD_SECS: f32 = 0.12;
/// No slam from a hop that has barely left the ground.
pub const SLAM_MIN_HEIGHT: f32 = 0.6;
/// The dive: straight down at this speed, keeping this share of the horizontal speed —
/// the rest is what the shockwave is made of.
pub const SLAM_DIVE_SPEED: f32 = 30.0;
pub const SLAM_KEEP: f32 = 0.15;
/// "Whiff the ramp, whiff the bomb": the banked speed, in units of the slammer's OWN run
/// speed (base × move-speed stat), maps onto the shockwave from nothing at SLAM_MIN_POWER
/// to the full bomb at SLAM_FULL_POWER (redline — the bhop hard cap). The floor sits just
/// over a slide's own boost, so a slide-jump off flat ground is a dud: the bomb is made of
/// the speed a slope (or a hot rail) added on top of it.
pub const SLAM_MIN_POWER: f32 = SLIDE_BOOST + 0.05;
pub const SLAM_FULL_POWER: f32 = SPEED_HARD_CAP;
/// Speed builds: a redline that is faster in metres per second hits harder — the bomb's
/// damage scales with the move-speed stat, up to this.
pub const SLAM_SPEED_SCALE_MAX: f32 = 2.0;
/// The shockwave at full power: damage (× the slammer's damage multiplier, rolls crits),
/// radius (grows from MIN at the first useful speed) and outward knock (m/s).
pub const SLAM_DAMAGE: f32 = 90.0;
pub const SLAM_RADIUS_MIN: f32 = 3.0;
pub const SLAM_RADIUS_MAX: f32 = 7.0;
pub const SLAM_KNOCK: f32 = 26.0;
/// The slammer's own screen: a kick of shake that grows with the bomb (§13 budget — a
/// full-power slam sits with the elite/boss slams, a dud barely registers).
pub const SLAM_SHAKE_MIN: f32 = 0.06;
pub const SLAM_SHAKE_MAX: f32 = 0.26;
/// The shockwave's ring grows to its radius over this long.
pub const SLAM_RING_SECS: f32 = 0.35;

/// Grind-Lines (§4): a rail runs at base run speed × move speed × this ("+50% speed"). A
/// faster entry keeps its extra and bleeds it off slowly; a slower one is brought up fast.
pub const GRIND_SPEED_MULT: f32 = 1.5;
pub const GRIND_ACCEL: f32 = 18.0;
pub const GRIND_OVERSPEED_DECAY: f32 = 2.5;
/// Catching a rail: a sliding astronaut within this arc of a spine, no higher than
/// GRIND_CATCH_HEIGHT off the ground, heading within ~60° of the rail's run.
pub const GRIND_CATCH_ARC: f32 = 1.1;
pub const GRIND_CATCH_HEIGHT: f32 = 0.9;
pub const GRIND_ALIGN_MIN: f32 = 0.5;
/// After leaving a rail (jumped, ran off its end) it can't catch you again for this long.
pub const GRIND_RECATCH_SECS: f32 = 0.4;
/// The rail stands this far above the crest (more where it goes straight over a dip:
/// `techs::Spine`), and a grinder's boots ride on it.
pub const GRIND_RAIL_LIFT: f32 = 0.22;
/// Spine extraction (`relief::Terrain::ridge_spines`): the ridge term a crest must hold to
/// carry a rail, the shortest rail worth laying, the trace's step, the sharpest turn per
/// step, and how many seed points cover the sphere.
pub const GRIND_CREST_MIN: f32 = 0.1;
pub const GRIND_MIN_LEN: f32 = 15.0;
pub const GRIND_STEP: f32 = 1.5;
pub const GRIND_MAX_TURN_DEG: f32 = 35.0;
pub const GRIND_SEEDS: usize = 12000;
/// A rail stops this far short of a solid prop rather than running through it.
pub const GRIND_PROP_CLEARANCE: f32 = 0.6;
/// Chests, shrines and vendors are placed at least this far off a rail (inside the rail
/// lookup's ~4 m reach), so none stands on one.
pub const GRIND_INTERACT_CLEARANCE: f32 = 2.5;
/// Metres an interactable (pot, chest, shrine…) keeps clear of a solid prop's rim (L7).
pub const INTERACT_PROP_CLEARANCE: f32 = 1.0;
/// ...and whatever has a front to be read from (the Shady Guy's open case, a shrine, the Moai).
pub const FRONT_PROP_CLEARANCE: f32 = 2.5;
/// ...and a charge ring, which is 4.2 m of ground you have to stand on; and the landing pad.
pub const RING_PROP_CLEARANCE: f32 = 4.6;
pub const TELEPORTER_CLEARANCE: f32 = 3.2;
/// Great-circle metres around the drop point (`Vec3::Y`, where every stage starts) kept free
/// of props, so the first view of a planet is never from inside a boulder (the chase camera
/// sits CAM_DISTANCE back and avoids terrain, not props).
pub const START_CLEAR_ARC: f32 = 12.0;
/// The way through between any two solid things (m): wide enough to lead a horde by.
pub const SCENERY_LANE: f32 = 4.2;
/// Within this arc of a spine (it must be inside the rail lookup's reach, ~4 m), a player
/// who has not ridden one yet this run is told how.
pub const GRIND_HINT_ARC: f32 = 4.0;

/// Antipode Blink (§4, §7): recharge at the item's native grade; a bigger grade (or a
/// second copy) divides it, down to BLINK_MIN_COOLDOWN. Boomerang Insurance's escape rides
/// the same recharge (one mechanic, §15) — alone, at the base.
pub const BLINK_COOLDOWN: f32 = 14.0;
pub const BLINK_MIN_COOLDOWN: f32 = 5.0;
/// A blink lands with this much grace: as long as the camera's glide to the far side
/// takes (CAM_TELEPORT_GLIDE_SECS), so nothing hits you before you can see it.
pub const BLINK_IFRAMES: f32 = 0.5;
/// The antipode read (§4 "the off-screen threat ring shows antipode density"): enemies
/// within this arc of the far pole, recounted this often. Bands: under THIN is clear, from
/// WALL up it's a wall.
pub const ANTIPODE_SCAN_ARC: f32 = 14.0;
pub const ANTIPODE_SCAN_SECS: f32 = 0.25;
pub const ANTIPODE_THIN: u32 = 3;
pub const ANTIPODE_CROWDED: u32 = 10;
pub const ANTIPODE_WALL: u32 = 25;

/// Vertical field of view up to a run, and how much wider it opens by the redline.
pub const CAM_FOV_DEG: f32 = 58.0;
pub const CAM_FOV_SPEED_DEG: f32 = 13.0;
/// The boom: its length at a run, what the redline adds, and what each metre of height over
/// the ground adds (up to a limit), so a big jump shows you where you are going to land.
pub const CAM_DISTANCE: f32 = 7.8;
pub const CAM_DISTANCE_SPEED: f32 = 1.8;
pub const CAM_DISTANCE_AIR: f32 = 0.28;
pub const CAM_DISTANCE_AIR_MAX: f32 = 4.0;
/// How the chase camera frames him (`player::chase_pose`): the tilt a run starts at, the
/// extra height of the lens, and the point over and ahead of him it looks at (metres).
pub const CAM_PITCH: f32 = 0.55;
pub const CAM_LIFT: f32 = 1.0;
/// Metres it stands further back for every radian it is tipped back for a giant.
pub const CAM_LIFT_BACK: f32 = 14.0;
pub const CAM_AIM_UP: f32 = 0.8;
pub const CAM_AIM_AHEAD: f32 = 0.5;
pub const CAM_STIFFNESS: f32 = 14.0;
/// The boom and the lens ease toward those at this rate: slowly enough to feel like the
/// world stretching, never like a cut.
pub const CAM_SPEED_EASE: f32 = 3.2;
/// How far the view leads the way you are moving, seconds of travel, and the rate it swings.
pub const CAM_LEAD_SECS: f32 = 0.13;
pub const CAM_LEAD_AHEAD: f32 = 0.4;
pub const CAM_LEAD_EASE: f32 = 3.0;
/// A hard landing sinks the camera this much per m/s of fall (metres, up to a limit) on a
/// spring this stiff.
pub const CAM_DIP_PER_MS: f32 = 0.028;
pub const CAM_DIP_MAX: f32 = 0.42;
pub const CAM_DIP_SPRING: f32 = 15.0;
/// Arc metres the local body may jump in one frame (beyond what its speed covers) before
/// the camera treats it as a teleport — a Tether rewind, a blink — and glides across.
pub const CAM_TELEPORT_ARC: f32 = 3.0;
/// How long that glide takes: long enough to read as a move, short enough not to leave
/// you blind to the horde at the landing spot.
pub const CAM_TELEPORT_GLIDE_SECS: f32 = 0.45;

/// How hard a co-op teammate's drawn pose chases the last replicated snapshot. Raise it and
/// motion becomes stuttery in lockstep with the packet rate; lower it and teammates lag.
pub const REMOTE_SMOOTH_RATE: f32 = 14.0;
/// Arc metres of error past which we teleport a teammate instead of easing (stage changes,
/// teleporter use — easing across half a planet would look like a ghost gliding through it).
pub const REMOTE_SNAP_ARC: f32 = 8.0;
pub const CAM_SENS: f32 = 0.0032;

pub const ENEMY_CAP: usize = 1200;
pub const ENEMY_SEPARATION_CELL: f32 = 2.2;
pub const SPAWN_ARC_MIN: f32 = 42.0; // meters beyond the player (over the horizon)
pub const SPAWN_ARC_MAX: f32 = 58.0;
pub const CONTACT_TICK: f32 = 0.5; // seconds between contact hits from one enemy
/// A Beamer's telegraph: how long it paints the aim line, and the final stretch where the
/// line stops tracking and holds (the dodge window). A co-op client derives the same sweep
/// from these, so they are the one copy of the numbers.
pub const BEAMER_CHARGE_SECS: f32 = 1.1;
pub const BEAMER_LOCK_SECS: f32 = 0.25;
/// A Burrower's ambush: seconds underground (its crack decal spreads for exactly this long,
/// on every machine), and the eruption's reach.
pub const BURROW_SECS: f32 = 1.3;
pub const BURROW_ERUPT_RADIUS: f32 = 2.6;
/// A boss slam's ring only hurts OUTSIDE this share of its radius — inside is the dodge.
pub const SLAM_SAFE_FRACTION: f32 = 0.35;
/// How far above the ground telegraph rings float: enough to stay above small bumps in the
/// terrain, low enough to read as painted on it.
pub const TELEGRAPH_LIFT: f32 = 0.3;
/// A Beamer's aim line length, metres.
pub const AIM_LINE_LEN: f32 = 24.0;

// ── GDD §9 new enemies, batch 1 (P08) — behaviour in `bestiary.rs` ─────────────
/// Rollo rolls a great circle toward its mark: it eases to CRUISE on the flat, gains
/// SLOPE_ACCEL m/s² per unit of downhill grade (loses it uphill) between MIN and MAX, and
/// turns at most TURN_RATE rad/s — slower than a player circling it, so a side-step makes it
/// overshoot. Rolling into a crater wall (uphill grade over WALL_GRADE) or a rock above
/// BONK_SPEED stuns it for STUN_SECS and costs it BONK_SELF of its max HP: bait it.
pub const ROLLO_CRUISE_SPEED: f32 = 7.0;
pub const ROLLO_MIN_SPEED: f32 = 2.0;
pub const ROLLO_MAX_SPEED: f32 = 12.5;
pub const ROLLO_EASE: f32 = 0.9;
pub const ROLLO_SLOPE_ACCEL: f32 = 16.0;
pub const ROLLO_TURN_RATE: f32 = 0.9;
pub const ROLLO_WALL_GRADE: f32 = 0.42;
pub const ROLLO_BONK_SPEED: f32 = 5.5;
pub const ROLLO_STUN_SECS: f32 = 1.8;
pub const ROLLO_BONK_SELF: f32 = 0.35;
/// The Trencher: surfaced, it dives once its mark is between MIN and DIVE arc metres, sinks
/// for SINK_SECS, tunnels at TUNNEL_SPEED (a sprint just outruns it) for up to TUNNEL_SECS,
/// then marks the spot for WINDUP_SECS and uppercuts everyone GROUNDED within RADIUS — they
/// take DAMAGE_MULT × its bite and are launched at LAUNCH_VEL. Airborne astronauts are not
/// touched: it punishes staying on the ground. COOLDOWN before it dives again.
pub const TRENCH_MIN_ARC: f32 = 4.0;
pub const TRENCH_DIVE_ARC: f32 = 20.0;
pub const TRENCH_SINK_SECS: f32 = 0.45;
pub const TRENCH_TUNNEL_SPEED: f32 = 8.0;
pub const TRENCH_TUNNEL_SECS: f32 = 4.0;
pub const TRENCH_WINDUP_SECS: f32 = 0.75;
pub const TRENCH_UPPERCUT_RADIUS: f32 = 3.0;
pub const TRENCH_DAMAGE_MULT: f32 = 1.4;
pub const TRENCH_LAUNCH_VEL: f32 = 13.0;
pub const TRENCH_ERUPT_SECS: f32 = 0.5;
pub const TRENCH_COOLDOWN: f32 = 6.0;
/// Metres over the ground above which an astronaut counts as airborne for the uppercut.
pub const TRENCH_AIRBORNE_HEIGHT: f32 = 0.35;
/// Metres of tunnel between two ridge mounds, and how long a mound stands.
pub const TRENCH_MOUND_STEP: f32 = 0.7;
pub const TRENCH_MOUND_SECS: f32 = 1.8;
/// The Aegis Drone's shield: a cone of SHIELD_HALF radians either side of where it faces,
/// swung toward its mark at TURN_RATE rad/s (a player running a 5 m circle at run speed
/// outpaces it). A blocked hit lands BLOCK_FRACTION of its damage.
pub const AEGIS_SHIELD_HALF: f32 = 1.15;
pub const AEGIS_TURN_RATE: f32 = 1.4;
pub const AEGIS_BLOCK_FRACTION: f32 = 0.1;
/// Least seconds between two BLOCK read-outs from one drone.
pub const AEGIS_BLOCK_FX_SECS: f32 = 0.35;
/// The Sunskimmer cruises at ALTITUDE (metres over the ground), commits once its mark is
/// within DIVE_ARC, marks the landing and dives for DIVE_SECS, then blows up over RADIUS.
/// Anyone this high over the ground rides the blast out. The whine plays for a local
/// astronaut within WHINE_ARC when one commits (§9: at night you hear it first).
pub const SKIM_ALTITUDE: f32 = 12.0;
pub const SKIM_DIVE_ARC: f32 = 15.0;
pub const SKIM_DIVE_SECS: f32 = 1.3;
pub const SKIM_BLAST_RADIUS: f32 = 3.2;
pub const SKIM_BLAST_CLEAR_HEIGHT: f32 = 2.5;
pub const SKIM_WHINE_ARC: f32 = 38.0;
/// Where a column-hitbox flier (`EnemyKind::column_hitbox`) is filed in the spatial hash:
/// this far over the ground, where the weapons fly.
pub const COLUMN_HIT_HEIGHT: f32 = 1.0;
/// The Beacon Tick's tracker: TRACKER_SECS on the astronaut it touched. While it lasts the
/// horde reads that astronaut as LURE × their real distance (so off-screen enemies path to
/// them over a nearer teammate), and anything farther than SPEEDUP_ARC from its mark moves
/// SPEED_MULT faster toward them.
pub const TRACKER_SECS: f32 = 6.0;
pub const TRACKER_LURE: f32 = 0.35;
pub const TRACKER_SPEEDUP_ARC: f32 = 30.0;
pub const TRACKER_SPEED_MULT: f32 = 1.35;
/// The Mimic Chest: the share of stage chests that are mimics (rolled with the layout), how
/// long it telegraphs its 360° shockwave (RADIUS, DAMAGE_MULT × its bite) after the lid is
/// tried, and how long it flees at FLEE_SPEED (under run speed: it can be caught) before it
/// digs out with the gold it swallowed.
pub const MIMIC_CHEST_CHANCE: f64 = 0.14;
pub const MIMIC_SHOCK_SECS: f32 = 0.45;
pub const MIMIC_SHOCK_RADIUS: f32 = 5.0;
pub const MIMIC_SHOCK_DAMAGE_MULT: f32 = 1.5;
pub const MIMIC_FLEE_SPEED: f32 = 6.8;
pub const MIMIC_FLEE_SECS: f32 = 12.0;
/// Seconds between a disguised mimic's breaths — the tell a sharp eye can catch.
pub const MIMIC_TELL_SECS: (f32, f32) = (3.5, 6.5);
/// The Longshot Beamer Prime: holds STANDOFF arc metres off, paints anyone within RANGE —
/// over the horizon — for CHARGE_SECS (the last LOCK_SECS locked), leading its mark by the
/// railbolt's flight time. The bolt flies BOLT_SPEED on a line of fire over the curve, and
/// any terrain that rises above that line stops it: cover is a hill's shadow.
pub const PRIME_STANDOFF: f32 = 38.0;
pub const PRIME_RANGE: f32 = 62.0;
pub const PRIME_CHARGE_SECS: f32 = 1.6;
pub const PRIME_LOCK_SECS: f32 = 0.35;
pub const PRIME_COOLDOWN: f32 = 4.5;
pub const PRIME_BOLT_SPEED: f32 = 46.0;
pub const PRIME_AIM_LINE_LEN: f32 = 36.0;
/// How far below the line of fire the ground must stay for the bolt to pass.
pub const PRIME_BOLT_CLEARANCE: f32 = 0.25;
/// The enemy-state lane (`netenemy::stream_enemy_states`): what a client cannot derive of
/// the new kinds (under-crust, dive height, shield facing, sniper aim), per second.
pub const NET_ENEMY_STATE_HZ: f32 = 10.0;

// ── The seven new neighbours (docs/ACT_TWO.md §2, P11; `neighbours.rs`) ──────────────────
/// SPLITSHROOM, the whole one, the two in it, the four in those: how big, which share of the
/// whole one's health, how fast, how hard, and what it leaves. All the experience is in the four
/// small ones: a whole one is worth 8, which is a Shambler's rate for the 112 hp of all seven.
pub const SHROOM_SCALE: [f32; 3] = [1.9, 1.3, 0.85];
pub const SHROOM_HP: [f32; 3] = [1.0, 0.42, 0.18];
pub const SHROOM_SPEED: [f32; 3] = [2.5, 3.6, 6.4];
pub const SHROOM_DAMAGE: [f32; 3] = [11.0, 6.0, 3.0];
pub const SHROOM_XP: [f32; 3] = [0.0, 0.0, 2.0];
/// How they come out of it: seconds in the air, metres a second outwards, metres up.
pub const SHROOM_HOP: (f32, f32, f32) = (0.55, 5.5, 1.9);
/// CHORUS NODE: a beep every so many seconds, as long as somebody is near enough to hear it.
pub const NODE_EVERY: f32 = 4.0;
pub const NODE_HEARS: f32 = 44.0;
/// Broken, it pays a gem for every message nobody has listened to; but not for more than so many.
pub const NODE_PAYS: u8 = 15;
/// Where the machines are left lying: under the horizon, and well inside of an ear's reach.
pub const NODE_SPAWN_ARC: (f32, f32) = (30.0, 38.0);
/// ORBITER WISP: metres off, the ground it covers in a second, how high it hangs.
pub const ORBITER_RING: f32 = 9.0;
pub const ORBITER_SPEED: f32 = 6.6;
pub const ORBITER_ALTITUDE: f32 = 1.4;
/// Chased, it backs off as fast as this (Milo does 8.5), and a slope steeper than `HILL` or a rock
/// at its back is the end of that: it sees stars for so long, down where a hand reaches.
pub const ORBITER_BACKS_OFF: f32 = 7.4;
pub const ORBITER_HILL: f32 = 0.34;
pub const ORBITER_DIZZY: f32 = 1.7;
/// Its shot: how long it takes aim, and how fast that flies (the Spitter's does 11, a UFO's 16).
pub const ORBITER_AIM: f32 = 0.7;
pub const ORBITER_SHOT: f32 = 13.0;
/// GRAVITON: how far and how wide it breathes in (metres; radians either side of its nose), and
/// how hard at the most (m/s; small enemies are lighter, and what lies about comes faster still).
pub const VAC_REACH: f32 = 16.0;
pub const VAC_HALF: f32 = 0.46;
pub const VAC_PULL: f32 = 5.0;
pub const VAC_SMALL_PULL: f32 = 7.5;
pub const VAC_GEM_PULL: f32 = 9.0;
/// It drives up to `STANDS` metres, takes `WINDUP` to fill its lungs, breathes in, and has to sit.
pub const VAC_STANDS: f32 = 11.0;
pub const VAC_WINDUP: f32 = 0.9;
pub const VAC_BREATH: f32 = 3.0;
pub const VAC_REST: f32 = 4.5;
/// Its nose follows you round no faster than this while it does (rad/s).
pub const VAC_TURN: f32 = 0.35;
/// What is this near to its mouth is gone. A man is not: he is bitten, and coughed up again.
pub const VAC_MOUTH: f32 = 1.7;
pub const VAC_COUGH: (f32, f32) = (9.0, 5.0);
/// What fits: things, and small enemies up to this size.
pub const VAC_BAG: usize = 60;
pub const VAC_EATS: usize = 8;
pub const VAC_EATS_SCALE: f32 = 1.25;
/// TIDEWALKERS, in the dark, while nobody has them in his picture (`neighbours::lens`): so fast as
/// long as they are further off than `HURRIES`, which is faster than anybody runs, and nearer than
/// that a slow walk after wherever he goes. A lamp in the eyes holds one for so long after it has gone.
pub const GNOME_RUNS: f32 = 11.5;
pub const GNOME_HURRIES: f32 = 12.0;
pub const GNOME_SPEED: f32 = 3.4;
pub const GNOME_DAZZLED: f32 = 1.6;
/// The first you see of one is a hat over the edge of the world, or somebody who waits beside a thing
/// you were going to stop at (from so near to so far from you, and so near to the thing). One you have
/// never had in your picture does not come nearer than `SHY`; one you have goes for the place behind
/// your camera, stops this short of the lens, and the next of them stands a `ROW` further back.
pub const GNOME_SPAWN_ARC: (f32, f32) = (44.0, 50.0);
pub const GNOME_WAITS: (f32, f32) = (18.0, 70.0);
pub const GNOME_BESIDE: (f32, f32) = (3.6, 5.2);
pub const GNOME_SHY: f32 = 16.0;
pub const GNOME_LENS: f32 = 2.6;
pub const GNOME_ROW: f32 = 3.5;
/// One that everybody has left so far behind, for so long, turns up ahead of somebody again.
pub const GNOME_LEFT: (f32, f32) = (42.0, 6.0);
/// From so near, if they have one in the picture, his weapons see that it is no garden ornament. (It
/// has to be a thing he does, going up to one. From nine metres it happened to him all the time.)
pub const GNOME_SMASH: f32 = 4.5;
/// The touch. Everything close to Milo is in the picture, so it cannot walk up to him: it waits
/// just outside of it, no further off than this and for so long; then for `WINDUP` seconds the ground
/// where he is going to be by then (no further from him than `LEAD`) says how wide it is, and then it
/// is there. It has him for `HOLDS` seconds, in which nothing happens at all. What it does to him then:
/// metres a second along the ground, and up. It never takes the last of anybody.
pub const GNOME_REACH: f32 = 9.4;
pub const GNOME_PATIENCE: f32 = 0.9;
pub const GNOME_WINDUP: f32 = 0.9;
pub const GNOME_LEAD: f32 = 8.0;
pub const GNOME_TOUCH: f32 = 2.1;
pub const GNOME_HOLDS: f32 = 0.5;
pub const GNOME_SHOVE: (f32, f32) = (9.0, 5.0);
pub const GNOME_REST: f32 = 4.0;
/// Seconds in the dark until one of them, whichever, may put out a hand: the first time, after one that
/// got as far as somebody, and after one that did not. It is once or twice a night that it happens, or
/// it is something that happens.
pub const GNOME_NERVE: (f32, f32, f32) = (18.0, 55.0, 10.0);
/// The day takes so long over one, and then he is there for good: how wide and how high a stone.
pub const GNOME_STONE_SECS: f32 = 1.4;
pub const GNOME_STONE: (f32, f32) = (0.52, 2.3);
/// STATIC HERALD: how near you have to be for the world to go behind a wall (the mixer's share of it
/// is all there by `HUSH.1`), and how near she comes herself.
pub const HERALD_SPAWN_ARC: (f32, f32) = (32.0, 38.0);
pub const HERALD_HUSH: (f32, f32) = (18.0, 12.0);
pub const HERALD_STANDS: f32 = 12.0;
/// She points every so often, for so long; whom she points at within this reach comes at so many
/// times his own speed (but no faster than that), for so long.
pub const HERALD_EVERY: f32 = 6.5;
pub const HERALD_POINTS: f32 = 1.5;
pub const HERALD_REACH: f32 = 30.0;
pub const HERALD_FETCH: (f32, f32, f32) = (2.2, 9.5, 5.0);
/// GLOWSPORE HORROR: it runs a little slower than Milo does, for so long, once he is this near.
pub const PINATA_SPAWN_ARC: (f32, f32) = (24.0, 30.0);
pub const PINATA_SPEED: f32 = 7.3;
pub const PINATA_SECS: f32 = 12.0;
pub const PINATA_SEES: f32 = 20.0;
/// In the last so many seconds of those it finds a gear that he has not (m/s); and then it is off over
/// the edge of the world in one leap: for so long, so high, so fast.
pub const PINATA_BOLTS: (f32, f32) = (2.0, 14.0);
pub const PINATA_LEAP: (f32, f32, f32) = (1.6, 7.0, 18.0);
/// Sweets: at most this many knocked out of it while it runs, no faster than one in so long, and
/// how many more when it breaks.
pub const PINATA_SWEETS: u8 = 18;
pub const PINATA_EVERY: f32 = 0.12;
pub const PINATA_BURST: u8 = 10;
/// How many of each there may be at a time (Tidewalkers, Herald, Horror: the others' caps are in the
/// spawn tables), and from which minute of a chain on (`scaling::mix_secs`). And how many stones there
/// may be on one world before no more of them come.
pub const GNOME_CAP: u32 = 5;
pub const GNOME_STONES: usize = 14;
pub const NIGHT_FROM: f32 = 240.0;

// ── Glitched elite affixes (GDD §9, P10; `affixes.rs`, `content::enemies::Affix`) ────────
/// How many an elite stacks: always one; a second at `Scaling::affix_extra` — §3's shape
/// again, rising with run minutes, chain depth and Δ, capped — and a third at that times
/// THIRD_SHARE. Around 20% two-affix elites at 10:00 of a first world, ~60% on a T3 finale.
pub const AFFIX_EXTRA_BASE: f32 = 0.08;
pub const AFFIX_EXTRA_T: f32 = 0.012;
pub const AFFIX_EXTRA_D: f32 = 0.10;
pub const AFFIX_EXTRA_DELTA: f32 = 0.05;
pub const AFFIX_EXTRA_CAP: f32 = 0.8;
pub const AFFIX_THIRD_SHARE: f32 = 0.4;
/// Cursed-Touched's roll weight (the others weigh 1), plus this per Δ point: the Cursed
/// items call the black-gold elites.
pub const AFFIX_CURSED_WEIGHT: f32 = 0.45;
pub const AFFIX_CURSED_WEIGHT_DELTA: f32 = 0.15;
/// Overclocked: +60% move speed, and its attack cooldowns (spit, railbolt, mortar, bite,
/// the Trencher's dive) run 60% faster.
pub const OVERCLOCK_SPEED: f32 = 1.6;
pub const OVERCLOCK_ATTACK: f32 = 1.6;
/// Leaden: HP ×HP on top of the elite's, a slower heavier walk that shrugs off knockback,
/// and on death a gravity well of RADIUS for SECS: astronauts are dragged toward its core at
/// up to PULL m/s (a run is 8.5 — you can walk out, slowly), the horde at ENEMY_PULL, and
/// anyone inside CORE is crushed for CRUSH × the elite's bite every contact tick.
pub const LEADEN_HP: f32 = 2.5;
pub const LEADEN_SPEED: f32 = 0.8;
pub const LEADEN_KNOCK: f32 = 0.25;
pub const LEADEN_WELL_SECS: f32 = 5.0;
pub const LEADEN_WELL_RADIUS: f32 = 11.0;
pub const LEADEN_WELL_PULL: f32 = 4.5;
pub const LEADEN_WELL_ENEMY_PULL: f32 = 3.0;
pub const LEADEN_WELL_CORE: f32 = 2.4;
pub const LEADEN_WELL_CRUSH: f32 = 0.6;
/// Warden: a front shield (a cone of HALF radians either side of where it faces, turned
/// toward its mark at TURN_RATE rad/s — circle it faster and you are behind it) holding
/// FRAC × the elite's max HP. Hits into it drain the shield instead; broken, it is down for
/// DOWN_SECS and comes back whole; untouched for REGEN_DELAY it refills at REGEN_RATE of the
/// shield per second.
pub const WARDEN_SHIELD_FRAC: f32 = 0.35;
pub const WARDEN_SHIELD_HALF: f32 = 1.05;
pub const WARDEN_TURN_RATE: f32 = 1.2;
pub const WARDEN_DOWN_SECS: f32 = 5.0;
pub const WARDEN_REGEN_DELAY: f32 = 2.5;
pub const WARDEN_REGEN_RATE: f32 = 0.2;
/// Contagious: each of these HP fractions crossed by a hit it survives buds one copy of it
/// (a plain foe of its kind with SPLIT_HP × that kind's scaled HP). A burst that kills it
/// through them buds nothing.
pub const CONTAGIOUS_THRESHOLDS: [f32; 3] = [0.75, 0.5, 0.25];
pub const CONTAGIOUS_SPLIT_HP: f32 = 2.0;
/// Magnetar: your projectiles within RADIUS metres of it are bent toward it at up to PULL
/// rad/s (full at its body, none at the edge) — shots meant for the horde around it curve
/// into it. Seekers home through it (their pull × SEEKER_RESIST); piercers go through it.
pub const MAGNETAR_RADIUS: f32 = 9.0;
pub const MAGNETAR_PULL: f32 = 7.0;
pub const MAGNETAR_SEEKER_RESIST: f32 = 0.3;
/// Nightborne: nothing hurts it while it stands in the day; on the night side its bite is
/// ×NIGHT_DMG and it moves ×NIGHT_SPEED (not the full double — a doubled elite Sprinter
/// would outrun every astronaut, and the answer is meant to be "fight it at dawn", not
/// "you cannot leave").
pub const NIGHTBORNE_NIGHT_DMG: f32 = 2.0;
pub const NIGHTBORNE_NIGHT_SPEED: f32 = 1.35;
/// Least seconds between two IMMUNE / BLOCK read-outs from one elite.
pub const AFFIX_READOUT_SECS: f32 = 0.4;
/// Meteoric: every CD seconds (rolled in the range), with a standing astronaut between
/// MIN_ARC and MAX_ARC, it hurls itself skyward (APEX metres) and comes down AIR_SECS later
/// where that astronaut stood, slamming a ring of RING_RADIUS for SLAM_MULT × its bite (the
/// ring's edge band hurts — step inside or out). Its shadow crosses the ground under it.
pub const METEOR_CD: (f32, f32) = (5.0, 8.0);
pub const METEOR_MIN_ARC: f32 = 5.0;
pub const METEOR_MAX_ARC: f32 = 24.0;
pub const METEOR_AIR_SECS: f32 = 1.5;
pub const METEOR_APEX: f32 = 11.0;
pub const METEOR_RING_RADIUS: f32 = 5.5;
pub const METEOR_SLAM_MULT: f32 = 1.6;
/// Cursed-Touched: HP and bite ×; on death its killer takes a Legendary item (§11 "Legendary
/// elite drops go to the killing blow"; GOLD instead when nothing can drop) and a mini-Static
/// of MINI_STATIC ghosts rises around the corpse, ARC metres out.
pub const CURSED_TOUCHED_HP: f32 = 1.5;
pub const CURSED_TOUCHED_DMG: f32 = 1.25;
pub const CURSED_MINI_STATIC: u32 = 5;
pub const CURSED_MINI_STATIC_ARC: (f32, f32) = (3.0, 6.0);
pub const CURSED_LEGENDARY_GOLD: u64 = 150;
/// Loot grows with the stack: each affix past the first adds LOOT_PER_EXTRA to the coin
/// count and POWERUP_PER_EXTRA to the powerup odds (two or more make the powerup certain).
pub const AFFIX_LOOT_PER_EXTRA: f32 = 0.5;
pub const AFFIX_POWERUP_PER_EXTRA: f32 = 0.65;
/// The callout: an elite coming within ARC of this machine's astronaut is named on a
/// banner (its affixes and the counterplay), at most once per GAP seconds.
pub const AFFIX_CALLOUT_ARC: f32 = 45.0;
pub const AFFIX_CALLOUT_GAP: f32 = 12.0;

pub const GEM_CAP: usize = 550;
pub const PICKUP_BASE_RANGE: f32 = 3.2;
pub const PICKUP_FLY_SPEED: f32 = 26.0;
/// From the blow that ends a run to its results: long enough to watch him go and the world drop
/// away (`farewell`), short enough to go again.
pub const FAREWELL_SECS: f32 = 2.9;
pub const FAREWELL_SKIP_AFTER: f32 = 1.2;
/// Loot is thrown out of whatever had it, bouncing once, for this long; and when something pulls
/// it, it starts by drawing back (m/s, away).
pub const LOOT_POP_SECS: f32 = 0.52;
pub const LOOT_RECOIL: f32 = -5.0;
/// XP from here up is a big blue gem.
pub const BIG_GEM_XP: f32 = 10.0;

pub const STAGE_SECONDS: [f32; 3] = [600.0, 540.0, 480.0];
pub const MINIBOSS_MARKS: [f32; 2] = [420.0, 120.0]; // timer values (counting down)
pub const BOSS_MARK: f32 = 90.0;
/// A boss comes from the way the squad is looking (this far to either side of it, in radians), this
/// many metres off: near enough to be seen as it comes over the horizon, too far to have done
/// anything yet. Every new fight it begins it hits this much harder (`bosses`).
pub const BOSS_ARRIVES_M: f32 = 30.0;
pub const BOSS_ARRIVES_WITHIN: f32 = 0.7;
/// Those who come up out of the ground: near enough for that ground to be on this side of the horizon.
/// And so much of it has to be free of rocks (`bosses::enters_at`).
pub const BOSS_SURFACES_M: f32 = 18.0;
pub const BOSS_WANTS_ROOM: f32 = 4.5;
pub const BOSS_ANGRIER: f32 = 1.15;
/// Whoever steps into a shaft that goes right through a planet comes up out of the other end of it
/// this fast (m/s, `bosses::ride`).
pub const RIDE_UP_VEL: f32 = 13.0;

// ── Difficulty scaling (GDD §3 "Difficulty scaling model") ────────────────────
// t = run minutes (whole chain), d = chain depth (stage index), T = planet threat,
// Δ = Difficulty points. See `run::scaling` for the formulas these feed.
/// HP_base / DMG_base anchors: multipliers on every `EnemyDef` number, which the §15 ledger
/// says to anchor on ("from code"). Pinned at 1 by the cold open ("I have room"): the
/// trickle is one Shambler (14 HP) a second, which the Wrench (14), Boomerang (15) and
/// Rocket Pod (26) starters one-shot; any anchor above 1 doubles the swings a level-1 hero
/// needs per Shambler. The price: late T1 is softer than the retired ad-hoc curve (×2.7 at
/// 10:00 vs ×8). But `t` runs across the whole chain, so a T3 finale reaches about ×11 where
/// the old curve reset to ×1 at every teleporter. `--headless N --balance` prints the horde's
/// live numbers against the party's kill rate.
pub const SCALE_HP_BASE: f32 = 1.0;
pub const SCALE_DMG_BASE: f32 = 1.0;
pub const SCALE_HP_T: f32 = 0.11;
pub const SCALE_HP_EXP: f32 = 1.35;
pub const SCALE_HP_D: f32 = 0.20;
pub const SCALE_HP_DELTA: f32 = 0.06;
pub const SCALE_DMG_T: f32 = 0.08;
pub const SCALE_DMG_D: f32 = 0.15;
pub const SCALE_DMG_DELTA: f32 = 0.05;
pub const SCALE_RATE_T: f32 = 0.14;
pub const SCALE_RATE_D: f32 = 0.10;
pub const SCALE_RATE_DELTA: f32 = 0.04;
pub const ELITE_CHANCE_T: f32 = 0.02;
pub const ELITE_CHANCE_D: f32 = 0.05;
pub const ELITE_CHANCE_DELTA: f32 = 0.03;
pub const ELITE_CHANCE_CAP: f32 = 0.35;
/// The sheet's Difficulty stat is a fraction ("+15% Difficulty"); Δ counts it in points of
/// +10%, so one Cursed Moon Rock (+15%) is Δ 1.5 and a maxed Cursed Tome (+40%) is Δ 4.
pub const DIFFICULTY_POINTS_PER_UNIT: f32 = 10.0;
/// Δ added per Tier above 1 — a longer chain is a harder run from its first stage.
pub const TIER_DIFFICULTY_POINTS: f32 = 1.0;
/// Elites are rolled on a cadence, not per crowd enemy: at the formula's 10-35% a per-body
/// roll would make a tenth of a 1,200 horde loot-guaranteed 8× HP giants. One roll every
/// 6 s puts a mid-stage elite at ~60 s — the §3 "chest/elite ping" rhythm.
pub const ELITE_ROLL_SECS: f32 = 6.0;
/// Past the cold open, never go longer than this without an elite (early t rolls ~0%).
pub const ELITE_PITY_SECS: f32 = 75.0;
/// Rate_base: the §3 run-arc beats as (stage timer left, spawns/s) keypoints, linearly
/// interpolated. Cold open trickle → first escalation → miniboss → density ramp → hazards
/// live → endgame. Keyed on the countdown so shorter chained stages join the arc mid-way.
pub const SPAWN_RATE_BEATS: [(f32, f32); 7] = [
    (600.0, 1.0),
    (540.0, 1.8),
    (450.0, 4.0),
    (420.0, 4.4),
    (270.0, 7.2),
    (150.0, 9.0),
    (0.0, 10.0),
];
/// How much of the horde comes from where he is going (`enemies::from_where`), at a run. It used
/// to come from anywhere, and nothing that walks at 3 m/s catches a man doing 8.5 from behind:
/// half of what was sent never met him. At 0.6 half of it comes from within 63° of straight ahead.
pub const SPAWN_LEAN: f32 = 0.6;
/// The reception (`enemies::receive`). From over the horizon a Shambler walks for 14-19 s, so
/// every world began with a quarter of a minute of nothing, and the first level-up came at 35 s.
/// Now it has tenants. This many stand in front of him when the iris opens, in a crescent, and
/// stare.
pub const RECEPTION_PARTY: usize = 6;
/// Metres ahead of him, in the middle of the crescent and at its horns, and radians from the
/// middle to a horn. (`START_CLEAR_ARC` keeps the boulders out of the picture.)
pub const RECEPTION_ARC: (f32, f32) = (12.5, 9.5);
pub const RECEPTION_SPREAD: f32 = 0.62;
/// The stare: they start this slow (`Enemy::slow`), and it wears off in 2.6 s.
pub const RECEPTION_STARE: f32 = 0.9;
/// The rest are already on their way, from every side: as many as would be, had the horde set
/// out before he landed.
pub const RECEPTION_WALKERS: usize = 12;
pub const RECEPTION_WALKERS_ARC: std::ops::Range<f32> = 18.0..42.0;
/// They have been standing about for years and are out of practice: this much of a real bite. The
/// first seconds are for finding out what the wrench does.
pub const RECEPTION_BITE: f32 = 0.6;
/// "Hold/miniboss": while a miniboss is up the horde stops escalating around it.
pub const SPAWN_HOLD_MULT: f32 = 0.7;
/// "Exhale/loot": after any boss falls, the horde thins for a breath so the reward lands.
pub const SPAWN_EXHALE_MULT: f32 = 0.35;
pub const SPAWN_EXHALE_SECS: f32 = 15.0;
/// The Static's own base rate (then scaled like everything else) — it never stops growing.
pub const STATIC_RATE_BASE: f32 = 4.2;
pub const STATIC_RATE_GROWTH: f32 = 0.065; // per second of overtime
/// Seconds of the §3 spawn-mix arc a chained world starts ahead per step of depth, on top
/// of joining the arc where its shorter countdown begins (`scaling::mix_secs`).
pub const MIX_DEPTH_HEAD_START_SECS: f32 = 60.0;
/// The HUD's horizon test (`hud::update_edge_markers`) treats the planet as a ball this
/// many metres under its mean surface (or under the target's own ground, if lower): what
/// the camera-to-target line passes through that ball for is over the horizon.
pub const EDGE_MARKER_OCCLUDER_INSET: f32 = 0.5;
/// The overflow valve (`enemies::director_spawn`, GDD §9). A crowd enemy this many arc
/// metres from every astronaut is over any horizon — the spawn band is 42–58 m, and on the
/// Dark Moon, the smallest world, nothing is more than 330 m away — so dissolving it into The Static costs
/// the fight nothing, and its slot spawns fresh where the players are.
pub const STATIC_RECYCLE_ARC: f32 = 100.0;
/// Spawns the cap had no room for, banked for The Static at most this many per stage.
pub const STATIC_BACKLOG_MAX: f32 = 300.0;
/// Extra ghosts per second the backlog adds once The Static rises (room permitting).
pub const STATIC_BACKLOG_DRAIN: f32 = 4.0;
/// Backlog size at which the host is told The Static is gathering (once per stage).
pub const STATIC_GATHERING_TELL: f32 = 40.0;
/// Party spawn scaling (GDD §11): 100 / 175 / 240 / 300 %.
pub const PARTY_SPAWN_SCALE: [f32; 4] = [1.0, 1.75, 2.4, 3.0];
/// The rest of the §11 table: per-enemy HP 100 / 110 / 120 / 130 % ("the encirclement ring
/// is fuller, not just faster") and boss HP 100 / 165 / 225 / 285 % — sub-linear, so a
/// coordinated squad still gets its fast-kill hit. Indexed by LIVING astronauts: a downed
/// one does not keep the horde at full party size (KNOWN_ISSUES L17).
pub const PARTY_HP_SCALE: [f32; 4] = [1.0, 1.1, 1.2, 1.3];
pub const PARTY_BOSS_HP_SCALE: [f32; 4] = [1.0, 1.65, 2.25, 2.85];

// ── Silver payout (GDD §10) ──────────────────────────────────────────────────
pub const SILVER_SURVIVAL_SECS_PER: f32 = 6.0; // 1 Silver per 6 s survived
pub const SILVER_KILLS_PER: f32 = 4.0; // 1 Silver per 4 kills
pub const SILVER_PER_BOSS: u64 = 150;
pub const SILVER_PER_TIER: u64 = 50;
pub const SILVER_PER_STATIC_SEC: f32 = 1.0;
pub const SILVER_GOLDEN_TOME_PER_LEVEL: f32 = 0.05;
pub const SILVER_CURSED_ROCK_EACH: f32 = 0.15;

// ── Tomes (GDD §7) ───────────────────────────────────────────────────────────
/// Ranks per tome, and the Silver price of the next one: `100 × 1.6^rank` (a full tome is
/// ~18,000 Silver — "even a bad run funds a fraction of a tier").
pub const TOME_MAX_RANK: u32 = 10;
pub const TOME_COST_BASE: f32 = 100.0;
pub const TOME_COST_GROWTH: f32 = 1.6;
/// Loadout slots every save starts with ("limited to 4 of the pool"); quest rewards widen
/// it (`Reward::TomeSlot`) up to TOME_SLOTS_MAX.
pub const TOME_BASE_SLOTS: u32 = 4;
pub const TOME_SLOTS_MAX: u32 = 8;
/// Tome of Encirclement counts the foes within this many metres of you, up to this many.
pub const TOME_CROWD_RADIUS: f32 = 8.0;
pub const TOME_CROWD_CAP: u32 = 30;
/// Tome of Momentum: the bonus builds over this many seconds of unbroken movement above
/// MOMENTUM_MIN_SPEED and drains MOMENTUM_DRAIN× as fast once you stop — a landing or a
/// sharp turn does not wipe it, standing around does.
pub const MOMENTUM_RAMP_SECS: f32 = 6.0;
pub const MOMENTUM_MIN_SPEED: f32 = 3.0;
pub const MOMENTUM_DRAIN: f32 = 3.0;
/// Tome of Ricochet: a shot that comes down skips once — a fresh leg of RICOCHET_LIFE s
/// (× Duration) aimed at the nearest foe within RICOCHET_SEEK m, hopping RICOCHET_HOP m up
/// over RICOCHET_HOP_SECS so the skip reads.
pub const RICOCHET_LIFE: f32 = 1.1;
pub const RICOCHET_SEEK: f32 = 16.0;
pub const RICOCHET_HOP: f32 = 1.3;
pub const RICOCHET_HOP_SECS: f32 = 0.3;
/// Tome of the Horizon: XP lying more than this arc from you is over the horizon (§4: "the
/// horizon is a curved lip ~40 m out"). After `1 / HorizonCollect` s on the ground it flies
/// home along the surface at HORIZON_FLY_SPEED, lifting up to HORIZON_FLY_LIFT m so a gem
/// crossing the planet reads as a streak rather than a crawl through the dirt.
/// The flight sets off at HORIZON_FLY_START m/s, gains HORIZON_FLY_ACCEL m/s every second
/// up to HORIZON_FLY_SPEED, and within HORIZON_HANDOFF_ARC m of its caller the ordinary
/// magnet flight takes it in (host and client share these, so both draw one flight).
pub const HORIZON_ARC: f32 = 40.0;
pub const HORIZON_FLY_START: f32 = 8.0;
pub const HORIZON_FLY_ACCEL: f32 = 40.0;
pub const HORIZON_FLY_SPEED: f32 = 60.0;
pub const HORIZON_FLY_LIFT: f32 = 3.0;
pub const HORIZON_HANDOFF_ARC: f32 = 2.5;
/// The astronaut's weapon-mounted flashlight (§4, §13: toggled with F). Tome of Nightfall
/// multiplies the intensity by its Flashlight stat and the reach by half as much again (a 2×
/// beam throws 1.5× as far).
pub const FLASHLIGHT_INTENSITY: f32 = 6_000_000.0;
/// How much of the beam full daylight washes out.
// (all of it: a fourteenth part was still a pale disc on the ground at noon)
pub const FLASHLIGHT_DAY_DIM: f32 = 1.0;
pub const FLASHLIGHT_RANGE: f32 = 55.0;
/// The bobble on his antenna, a lamp wherever the sun is not: as strong on his helmet as a sun of
/// so many lux, from that many metres away, and how far it carries (`milo::light_bobbles`).
pub const BOBBLE_LUX: f32 = 6000.0;
pub const BOBBLE_FAR: f32 = 1.6;
pub const BOBBLE_RANGE: f32 = 8.0;

pub const XP_BASE: f32 = 6.0;
pub const XP_PER_LEVEL: f32 = 3.4;
pub const XP_QUAD: f32 = 0.18;

pub const CHEST_BASE_COST: u64 = 25;
pub const CHEST_COST_GROWTH: f32 = 1.75;
/// §11: in a squad there is a card in every chest for everybody, and whoever opens it rolls his
/// with this much more Luck.
pub const CHEST_OPENER_LUCK: f32 = 1.0;
/// Metres: the circle a charge ring is, and how long one astronaut has to stand in it. More of
/// them fill it that much faster.
pub const RING_RADIUS: f32 = 4.2;
pub const RING_SECS: f32 = 8.0;
/// Luck added to the guaranteed miniboss-#1 cache roll: the first build fork should feel
/// like a reward, not another Common.
pub const REWARD_CACHE_LUCK: f32 = 0.35;
/// Items offered by the miniboss cache (pick one).
pub const REWARD_CACHE_CHOICES: usize = 3;

// ── Items (GDD §7) ───────────────────────────────────────────────────────────
/// Effect added per Rarity Grade an item is rolled ABOVE its native grade: a Rare-native
/// item rolled Legendary carries ×2.0 of the same effect (§7 "a bigger roll of the same
/// effect"). Cursed items never roll, so they always carry ×1.
pub const ITEM_GRADE_STEP: f32 = 0.5;
/// Stack limit for the items §7 lets stack "additively and near-infinitely". A number, not
/// "no cap", so the card can still say (n/cap) — nobody reaches it in a 30-minute chain.
pub const ITEM_STACKS_UNCAPPED: u32 = 99;
/// Share of chest / vendor / shrine rolls that come up Cursed, before the normal grade roll.
/// Luck never touches it: Cursed is a temptation, not a reward tier.
pub const CURSED_LOOT_CHANCE: f64 = 0.07;
/// A Cursed item's chance to make each of its level-up pool slots (commons pass at 0.9).
pub const CURSED_CARD_PASS: f64 = 0.2;
/// Shady Guy price of a Cursed item: cheap, because the price is paid in risk.
pub const CURSED_ITEM_PRICE: f32 = 90.0;
/// Share of a loot roll at grade G that deals an item NATIVE to G; the rest is a
/// lower-grade item rolled up to G (a Legendary roll is mostly Legendaries, sometimes a
/// huge Borgar). A share, not a per-item weight, so the 4 Legendaries aren't outvoted by
/// the 28 items below them.
pub const GRADE_NATIVE_SHARE: f32 = 0.75;

/// Orbital Yo-Yo: every YOYO_PERIOD s a chunk orbits you once, hitting each foe once for
/// YOYO_DAMAGE. The swing radius scales with the planet (§7 "bigger world, wider swing"):
/// YOYO_RADIUS on a planet of YOYO_REF_PLANET_RADIUS.
pub const YOYO_PERIOD: f32 = 4.0;
pub const YOYO_DAMAGE: f32 = 40.0;
pub const YOYO_RADIUS: f32 = 5.0;
pub const YOYO_REF_PLANET_RADIUS: f32 = 140.0;
pub const YOYO_ORBIT_SECS: f32 = 1.1;
/// Extra stacks add chunks up to this many (spaced evenly), sharing the stack's damage.
pub const YOYO_MAX_CHUNKS: u32 = 4;

/// Comet Tail: a burning patch every COMET_TAIL_DROP_SECS while moving faster than
/// COMET_TAIL_MOVING_SPEED; patches live COMET_TAIL_LIFE — longer than the stand-still, so
/// the loop you just ran is still burning when you stop and ignite it.
pub const COMET_TAIL_DROP_SECS: f32 = 0.25;
pub const COMET_TAIL_LIFE: f32 = 4.0;
pub const COMET_TAIL_RADIUS: f32 = 1.4;
pub const COMET_TAIL_DPS: f32 = 14.0;
pub const COMET_TAIL_TICK: f32 = 0.5;
pub const COMET_TAIL_MOVING_SPEED: f32 = 1.5;
/// Stand (nearly) still this long to ignite the trail around you.
pub const COMET_TAIL_STILL_SECS: f32 = 2.0;
pub const COMET_TAIL_STILL_SPEED: f32 = 0.6;
/// Ignition: a burst at every live patch and a ring around you; patches then burn hotter.
pub const COMET_TAIL_IGNITE_DAMAGE: f32 = 45.0;
pub const COMET_TAIL_IGNITE_RADIUS: f32 = 4.5;
pub const COMET_TAIL_IGNITED_DPS_MULT: f32 = 2.0;

/// The Overheat: every Nth volley jams all guns for OVERHEAT_JAM_SECS.
pub const OVERHEAT_JAM_EVERY: u32 = 10;
pub const OVERHEAT_JAM_SECS: f32 = 1.0;

/// Downhill Momentum: +1% damage per metre of altitude lost over the last second.
pub const DOWNHILL_DMG_PER_M: f32 = 0.01;
pub const DOWNHILL_WINDOW_SECS: f32 = 1.0;

/// Second Astronaut: the ghost fires one of your weapons at this share of its damage, and
/// picks a new one every GHOST_SWAP_SECS.
pub const GHOST_MIRROR: f32 = 0.5;
pub const GHOST_SWAP_SECS: f32 = 20.0;

/// Encirclement Bonus: +2% per compass octant (of 8) with an enemy inside ENCIRCLE_RADIUS.
pub const ENCIRCLE_DMG_PER_DIR: f32 = 0.02;
pub const ENCIRCLE_RADIUS: f32 = 12.0;
pub const ENCIRCLE_SCAN_SECS: f32 = 0.2;

/// Icarus Boots: +40% damage airborne, −10% grounded.
pub const ICARUS_AIR_BONUS: f32 = 0.40;
pub const ICARUS_GROUND_PENALTY: f32 = 0.10;

/// Anti-Grav Boots: hover budget per airtime (refilled on landing), and the fewest shots a
/// straight-firing weapon puts in its 360° ring — a "ring" of one shot is not a ring.
pub const ANTIGRAV_HOVER_SECS: f32 = 2.0;
pub const ANTIGRAV_RING_SHOTS: u32 = 6;
/// Beams fan out into this many spokes while airborne.
pub const ANTIGRAV_RING_BEAMS: u32 = 3;

/// Little Black Hole: every BLACK_HOLE_PERIOD s, a singularity opens BLACK_HOLE_AHEAD m in
/// front of you and drags everything within BLACK_HOLE_RADIUS into it over the pull.
pub const BLACK_HOLE_PERIOD: f32 = 6.0;
pub const BLACK_HOLE_RADIUS: f32 = 8.0;
pub const BLACK_HOLE_AHEAD: f32 = 3.0;
pub const BLACK_HOLE_PULL_SECS: f32 = 0.9;
pub const BLACK_HOLE_MAX_PULL_SPEED: f32 = 26.0;

/// Dead Man's Tether: rewind this far, and stay untouchable this long after.
pub const TETHER_REWIND_SECS: f32 = 3.0;
pub const TETHER_IFRAMES: f32 = 1.5;

/// Widow's Ring: +30% to every stat while at 1 HP (below WIDOW_HP_BAND, since HP is
/// fractional). Its 1-HP save recharges, or it would be immortality with extra steps.
pub const WIDOW_STAT_BONUS: f32 = 0.30;
pub const WIDOW_HP_BAND: f32 = 1.5;
pub const WIDOW_SAVE_COOLDOWN: f32 = 20.0;
pub const WIDOW_IFRAMES: f32 = 1.0;

/// Boomerang Insurance arms its antipode escape when a hit leaves you under this HP share.
pub const BOOMERANG_INSURANCE_HP: f32 = 0.20;

/// The Static Radio: The Static arrives this many seconds early, and angrier.
pub const STATIC_RADIO_LEAD_SECS: f32 = 90.0;
pub const STATIC_RADIO_HP: f32 = 1.35;
pub const STATIC_RADIO_DMG: f32 = 1.25;
pub const STATIC_RADIO_RATE: f32 = 1.3;

/// Signal Flare: the horde rates your distance at this fraction when picking whom to chase,
/// and your share of each wave lands this close.
pub const SIGNAL_FLARE_LURE: f32 = 0.5;
pub const SIGNAL_FLARE_SPAWN_ARC_MIN: f32 = 30.0;
pub const SIGNAL_FLARE_SPAWN_ARC_MAX: f32 = 42.0;

// ── Day/night (GDD §4) and diegetic difficulty (§3) ───────────────────────────
/// Full turns of the sun over one stage's clock: the terminator sweeps the whole surface
/// once per stage (§4 "the terminator sweeps the surface over the 10:00 run"). At ~1.4 m/s
/// on the equator a runner can chase the day or stay in the night — it is a biome you pick.
pub const SUN_TURNS_PER_STAGE: f32 = 1.0;
/// Where the sun stands at the crash site when a stage begins: this far (radians) short of
/// noon, so the first night reaches the crash site about a third of the way in.
pub const SUN_START_BEFORE_NOON: f32 = 0.5;
/// Half-width of the twilight band in `dot(dir, sunward)` — where `Sun::daylight` ramps.
pub const TWILIGHT_BAND: f32 = 0.05;
/// §4 night risk: the horde moves this much faster on the night side...
pub const NIGHT_ENEMY_SPEED: f32 = 0.15;
/// ...and a wave aimed at an astronaut standing in the night lands this much closer (it
/// crests the horizon INSIDE your vision).
pub const NIGHT_SPAWN_ARC_MULT: f32 = 0.8;
/// §4 night risk: "The Static is near-invisible — you hear it before you see it". A ghost on
/// the night side fades to this opacity (by day it is 0.55).
pub const GHOST_NIGHT_ALPHA: f32 = 0.12;
/// §4 night reward: gold from kills on the night side.
pub const NIGHT_GOLD_MULT: f32 = 1.25;
/// Diegetic difficulty (§3): every SUN_EAT_SECS the day side shrinks toward night-lock
/// (RunState::sun_shrink, 0..1) — by SUN_SHARD_STEP while a Devoured Sun Shard is carried,
/// plus SUN_CURSED_STEP per unit of the party's Difficulty (Cursed Moon Rock, Cursed Tome,
/// Greed): the more danger invited, the more of the sun goes out.
pub const SUN_EAT_SECS: f32 = 60.0;
pub const SUN_SHARD_STEP: f32 = 0.1;
pub const SUN_CURSED_STEP: f32 = 0.1;
/// The key light dims by this share as the sun is eaten (it goes out entirely at 1).
pub const SUN_DIM_AT_FULL_SHRINK: f32 = 0.5;
/// How fast (per second) the ambient eases between day and night levels as you cross the
/// terminator — a dusk, not a light switch.
pub const AMBIENT_EASE: f32 = 1.2;

// ── World gimmicks (GDD §8) ───────────────────────────────────────────────────
/// The Moon's Earthlight: a cyan fill from the fixed Earth on the Earthside hemisphere.
pub const EARTHLIGHT_LUX: f32 = 420.0;
/// Farside (the hemisphere facing away from the Earth): the DAY's ambient drops by this share
/// (its night is as bright as any), gems glow brighter, and the elite roll is this much
/// likelier (scaled by the share of the party standing on Farside).
pub const FARSIDE_AMBIENT_DROP: f32 = 0.45;
pub const FARSIDE_ELITE_BONUS: f32 = 0.2;
pub const FARSIDE_GEM_GLOW: f32 = 2.6;
/// Mars's thorn flora: touching a bush (below its height, within this many metres of its
/// stem per unit of scale) slows you to THORN_SLOW of your speed, lingering THORN_LINGER s.
pub const THORN_REACH: f32 = 0.85;
pub const THORN_HEIGHT: f32 = 0.9;
pub const THORN_SLOW: f32 = 0.55;
pub const THORN_LINGER: f32 = 0.45;
/// The Dark Moon's fungus: an astronaut within SPORE_TRIGGER m primes a ripe cap; after a
/// SPORE_FUSE s telegraph it detonates (SPORE_RADIUS, the burst hurts astronauts AND the
/// horde) and leaves a spore cloud (SPORE_CLOUD_RADIUS, SPORE_CLOUD_SECS) that eats HP
/// every SPORE_TICK s. The cap regrows over SPORE_REGROW s.
pub const SPORE_TRIGGER: f32 = 6.0;
pub const SPORE_FUSE: f32 = 1.5;
pub const SPORE_RADIUS: f32 = 5.0;
pub const SPORE_BURST_DAMAGE: f32 = 12.0;
pub const SPORE_ENEMY_DAMAGE: f32 = 40.0;
pub const SPORE_CLOUD_RADIUS: f32 = 4.2;
pub const SPORE_CLOUD_SECS: f32 = 4.0;
pub const SPORE_CLOUD_DPS: f32 = 5.0;
pub const SPORE_TICK: f32 = 0.5;
pub const SPORE_REGROW: f32 = 20.0;
/// The Dark Moon's CRAWL: The Static masses under the crust (seen through it) for
/// CRAWL_MASS_SECS before it erupts at that site; the site then spews ghosts for
/// CRAWL_ERUPT_SECS, and its successor starts massing CRAWL_MASS_SECS before it closes, so
/// the next eruption is always on show. CRAWL_SITES + one per extra astronaut stand at once,
/// CRAWL_ARC_MIN..MAX m from an astronaut (over the horizon); ghosts erupt within
/// CRAWL_SPREAD m of a site.
pub const CRAWL_MASS_SECS: f32 = 15.0;
pub const CRAWL_ERUPT_SECS: f32 = 25.0;
pub const CRAWL_SITES: usize = 3;
pub const CRAWL_ARC_MIN: f32 = 38.0;
pub const CRAWL_ARC_MAX: f32 = 60.0;
pub const CRAWL_SPREAD: f32 = 5.0;

pub const WEAPON_SLOTS: usize = 4;
pub const MAX_WEAPON_LEVEL: u32 = 7;
/// Evolved weapons one astronaut may own per run (GDD §15 ledger). Tome of Ascension adds
/// one more through `PlayerState::evo_cap`.
pub const EVOLUTION_CAP: u32 = 1;

// ── The Tier-1 weapons' own behaviours (GDD §6; `arsenal.rs`) ────────────────
/// Meatball Comet: the arc peaks this high over the ground (m), plus LOB_PEAK_PER_M per
/// metre of range — a far lob climbs higher, so it reads as going OVER the horizon.
pub const LOB_PEAK: f32 = 5.0;
pub const LOB_PEAK_PER_M: f32 = 0.22;
/// The flight stretches with range: `flight × (LOB_FLIGHT_BASE + range / LOB_FLIGHT_RANGE)`.
pub const LOB_FLIGHT_BASE: f32 = 0.6;
pub const LOB_FLIGHT_RANGE: f32 = 45.0;
/// How many live foes in range a lob weighs as landing spots (spread over the crowd), and
/// how close two meatballs of one volley may land (in AoE radii).
pub const LOB_CANDIDATES: usize = 24;
pub const LOB_TARGET_SEPARATION: f32 = 1.6;
/// RAGÙ RAIN: the three pieces land this far (arc m) round the target, splitting at this
/// point of the fall (0.5 = the apex).
pub const RAGU_SPREAD: f32 = 5.5;
pub const RAGU_SPLIT_AT: f32 = 0.55;
/// The sauce splat left where a meatball lands (seconds; cosmetic).
pub const SPLAT_SECS: f32 = 1.4;

/// Static Cling: damage at the field's edge as a share of damage at contact, and the
/// extra damage per foe hugging you (capped at HUG_CROWD_CAP of them).
pub const HUG_EDGE_SHARE: f32 = 0.45;
pub const HUG_PER_HUGGER: f32 = 0.08;
pub const HUG_CROWD_CAP: u32 = 10;
/// At most this many cling zaps drawn per tick (the damage lands on every hugger).
pub const HUG_ZAPS: usize = 3;
/// FULL DISCHARGE: seconds of charge per nova (attack speed shortens it), and the nova's
/// damage as a multiple of one field tick.
pub const FULL_DISCHARGE_SECS: f32 = 5.0;
pub const FULL_DISCHARGE_NOVA_MULT: f32 = 6.0;
pub const FULL_DISCHARGE_KNOCK: f32 = 14.0;

/// Ricochet Disc: each hit re-arms the disc against the same foe after this long, and a
/// disc out of bounces rolls on round its great circle, cutting through this many more
/// foes before it shatters (THE OMNIDISC never runs out). A disc lives for one lap of the
/// planet at its speed, plus DISC_LAP_SLACK — then it has come all the way home.
pub const DISC_REHIT_SECS: f32 = 0.6;
pub const DISC_CRUISE_PIERCE: i32 = 6;
pub const DISC_LAP_SLACK: f32 = 1.04;
/// A disc steers onto its bounce target this hard (rad/s-ish), and one owner keeps at most
/// DISC_MAX_LIVE in the air (the oldest shatters) so lapping discs can't pile up forever.
pub const DISC_TURN: f32 = 22.0;
pub const DISC_MAX_LIVE: usize = 12;

/// Sonic Whoopee: the shove (m/s knock impulse) and the stun it leaves; with
/// WHOOPEE_PANIC_CROWD or more foes inside WHOOPEE_PANIC_RADIUS it recharges this many
/// times faster — the "oh god I'm surrounded" button.
pub const WHOOPEE_KNOCK: f32 = 22.0;
pub const WHOOPEE_STUN_SECS: f32 = 1.1;
pub const WHOOPEE_PANIC_RADIUS: f32 = 4.0;
pub const WHOOPEE_PANIC_CROWD: usize = 6;
pub const WHOOPEE_PANIC_RATE: f32 = 2.5;
/// THE BROWN NOTE: the repulsor ring rolls out at this speed (m/s), shoving and stunning.
pub const BROWN_NOTE_SPEED: f32 = 24.0;
pub const BROWN_NOTE_KNOCK: f32 = 30.0;
pub const BROWN_NOTE_STUN_SECS: f32 = 1.6;

/// Cosmonaut's Bell: a toll marks what it hits for this long (a toll every 4 s keeps a
/// crowd marked), and any hit on a marked foe gets this much extra crit chance — anyone's
/// hit, so a teammate's Critshow feeds on your bell.
pub const BELL_MARK_SECS: f32 = 4.5;
pub const BELL_MARK_CRIT: f32 = 0.35;
/// Halos drawn over marked foes at most (the mark itself has no cap).
pub const BELL_HALO_CAP: usize = 80;
/// THE ANGELUS: each toll raises up to its projectile count of the foes that died within
/// ANGELUS_REACH (arc m) of the bell in the last ANGELUS_MEMORY_SECS, as friendly wisps
/// that hunt for WISP_LIFE s, hitting for WISP_DAMAGE × the toll's damage every
/// WISP_HIT_SECS. One bell keeps at most ANGELUS_WISP_CAP.
pub const ANGELUS_REACH: f32 = 24.0;
pub const ANGELUS_MEMORY_SECS: f32 = 6.0;
pub const ANGELUS_WISP_CAP: usize = 8;
pub const WISP_LIFE: f32 = 10.0;
pub const WISP_SPEED: f32 = 9.0;
pub const WISP_DAMAGE: f32 = 0.45;
pub const WISP_HIT_SECS: f32 = 0.4;

/// Yo-Yo of Damocles: one combo stack per YOYO_COMBO_METRES moved without taking a hit, up
/// to YOYO_COMBO_MAX; standing still bleeds YOYO_COMBO_DECAY stacks/s, and any hit that
/// lands clears it. Each stack is +YOYO_COMBO_DMG damage and +YOYO_COMBO_REACH reach.
pub const YOYO_COMBO_METRES: f32 = 5.0;
pub const YOYO_COMBO_MAX: f32 = 20.0;
pub const YOYO_COMBO_DECAY: f32 = 2.0;
pub const YOYO_COMBO_DMG: f32 = 0.06;
pub const YOYO_COMBO_REACH: f32 = 0.02;
pub const YOYO_HIT_SECS: f32 = 0.25;
/// SWORD-YO at max combo: the cord pays out to this radius (m) over SWORDYO_PAYOUT_SECS and
/// the cord itself cuts, hitting each foe along it at most once per SWORDYO_REHIT_SECS.
pub const SWORDYO_GARROTE_RADIUS: f32 = 13.0;
pub const SWORDYO_PAYOUT_SECS: f32 = 0.5;
pub const SWORDYO_REHIT_SECS: f32 = 0.45;
pub const SWORDYO_CORD_WIDTH: f32 = 0.9;

/// The evolution fanfare (§12): the gold shockwave ring grows to this radius (m) over
/// this long; the "assembly" shards fly in from this radius; the world drains to this
/// saturation (shadows and midtones only — the gold ring and sparks keep their colour)
/// and comes back over FANFARE_DESAT_SECS.
pub const FANFARE_RING_RADIUS: f32 = 16.0;
pub const FANFARE_RING_SECS: f32 = 0.9;
pub const FANFARE_SHARDS: usize = 12;
pub const FANFARE_SHARD_RADIUS: f32 = 3.2;
pub const FANFARE_SHARD_SECS: f32 = 0.34;
pub const FANFARE_POP_SECS: f32 = 0.3;
pub const FANFARE_DESAT: f32 = 0.12;
pub const FANFARE_DESAT_SECS: f32 = 1.1;

// ── Hitstop canon (GDD §13) and the screenshake budget ───────────────────────
/// Only YOUR killing blows stop time: a crowd kill 50 ms, an elite (or miniboss) 90, the
/// stage boss 130 and then HITSTOP_DILATE_SECS at HITSTOP_DILATE_SPEED. An evolved
/// weapon's kill is HITSTOP_EVOLVED_BONUS heavier.
pub const HITSTOP_KILL_SECS: f32 = 0.05;
pub const HITSTOP_ELITE_SECS: f32 = 0.09;
pub const HITSTOP_BOSS_SECS: f32 = 0.13;
pub const HITSTOP_EVOLVED_BONUS: f32 = 0.02;
pub const HITSTOP_DILATE_SECS: f32 = 0.15;
pub const HITSTOP_DILATE_SPEED: f32 = 0.85;
/// The freeze runs the world at this speed (not 0, so nothing downstream divides by a
/// zero step).
pub const HITSTOP_FREEZE_SPEED: f32 = 0.05;
/// Kept SPARSE: a crowd kill stops time only when nothing has for HITSTOP_KILL_GAP
/// seconds, an elite when nothing has for HITSTOP_ELITE_GAP. A horde dies at dozens a
/// second; a freeze per kill is a slideshow, so the stop marks the rhythm, not every body.
pub const HITSTOP_KILL_GAP: f32 = 2.5;
pub const HITSTOP_ELITE_GAP: f32 = 0.75;
/// §13 shake budget: trauma per source (`offset = trauma² × max`, the total clamped).
pub const SHAKE_PLAYER_HIT: f32 = 0.12;
pub const SHAKE_ENEMY_SLAM_MIN: f32 = 0.22;
pub const SHAKE_ENEMY_SLAM_MAX: f32 = 0.35;
pub const SHAKE_EVOLVE: f32 = 0.25;
/// A slam further than this from you shakes nothing; nearer, it fades in toward the table.
pub const SHAKE_ENEMY_SLAM_FALLOFF: f32 = 24.0;
/// Hard clamp on the camera's shake: the total offset, as an angle about the point it looks
/// at, never exceeds this (§13: "total camera offset ≤ 1.8° pitch/yaw").
pub const SHAKE_MAX_DEG: f32 = 1.8;

// ── Level-up choice economy (GDD §3 table, §15 ledger) ───────────────────────
/// Cards dealt per level-up. The §15 ledger sets no count, so the shipped four stay.
pub const LEVELUP_CARDS: usize = 4;
/// Free Refreshes per run; after that each Refresh costs Gold.
pub const FREE_REFRESHES: u32 = 2;
/// Gold price of the first PAID refresh, growing by REFRESH_COST_GROWTH per paid use —
/// chasing a card is allowed, but it competes with chests for the same Gold.
pub const REFRESH_BASE_COST: u64 = 15;
pub const REFRESH_COST_GROWTH: f32 = 1.5;
/// Banish charges per run.
pub const BANISH_CHARGES: u32 = 3;
/// Skip pays a small XP boost (this fraction of the current level's bar) plus a Gold tip
/// that grows with level so it stays worth a thought late in the run.
pub const SKIP_XP_FRACTION: f32 = 0.2;
pub const SKIP_GOLD_BASE: f32 = 8.0;
pub const SKIP_GOLD_PER_LEVEL: f32 = 1.0;

pub const DAMAGE_NUMBER_POOL: usize = 64;

pub const INTERACT_RANGE: f32 = 3.0;

// Comet Combo — the signature scored lap-kill.
pub const WAKE_RADIUS: f32 = 14.0; // enemies this close (and behind you) join the tail
pub const COMET_MIN_TAIL: u32 = 8; // tail must reach this to start charging
pub const COMET_CHARGE_GOAL: f32 = 900.0; // charge = Σ(tail_count · speed · dt)
pub const COMET_RADIUS: f32 = 22.0; // cash-out detonation radius
pub const COMET_GRACE: f32 = 0.7; // seconds the tail can dip before the combo breaks

pub const SAVE_DIR: &str = "astrobonk";
pub const SAVE_FILE: &str = "save.json";

// ── Co-op enemy streaming ────────────────────────────────────────────────────
// A client cannot receive 1200+ enemies as replicated ENTITIES, so the crowd rides a
// custom quantized batch message. Positions are sent as a great-circle offset from the
// receiving client's OWN astronaut, in that astronaut's tangent frame, in arc metres —
// on a sphere a position is a direction, so two numbers beat three floats.

/// Half-width of the quantized position range, in arc metres. Must exceed the largest
/// interest radius. 16 bits over ±128 m gives a 3.9 mm step — the slowest enemy (Lobber,
/// 1.8 m/s) still advances ~31 steps per snapshot, so nothing stair-steps.
pub const NET_ENEMY_RANGE: f32 = 128.0;
/// Snapshot rate. Matches NET_ENEMY_SMOOTH_RATE's time constant, so the interpolation
/// filter is itself the reconstructor and 30 Hz would buy nothing visible.
pub const NET_ENEMY_HZ: f32 = 15.0;
/// Every enemy near a joiner is described to him again from scratch once in this many snapshots
/// (1.3 s), in case the first description never reached him. Eight bytes instead of six.
pub const NET_ENEMY_RETELL: usize = 20;
/// Inside this arc, an enemy is sent EVERY snapshot. Comfortably covers the whole combat
/// volume (auto-target 40 m, longest weapon 26 m, director spawn band 42–58 m).
pub const NET_ENEMY_NEAR_ARC: f32 = 50.0;
/// Enters interest at IN, leaves at OUT — the gap is hysteresis so an enemy pacing the
/// boundary doesn't spawn/despawn every snapshot. Indexed like PlanetKind::ALL.
/// Must stay past the spawn band (58 m) and past the furthest a body shows over the horizon
/// (~45 m from the chase camera on these small worlds).
pub const NET_ENEMY_INTEREST_IN: [f32; 3] = [72.0, 78.0, 68.0];
pub const NET_ENEMY_INTEREST_OUT: [f32; 3] = [82.0, 88.0, 78.0];
/// The far tier fills a snapshot up to this many records and no further. (What is near is always
/// sent, every time: it is the fight.)
pub const NET_ENEMY_MAX_RECORDS: usize = 1200;
/// So many newcomers are described to a client in one snapshot. The rest of a crowd he walks into
/// waits for the next one, a fifteenth of a second later.
pub const NET_ENEMY_MAX_NEW: usize = 300;
/// Payload bytes per chunk. Under renet's SLICE_SIZE (1200) so a chunk is never
/// auto-fragmented, which would make it all-or-nothing on an unreliable channel.
pub const NET_ENEMY_CHUNK_BYTES: usize = 1024;
/// How hard a proxy chases its last streamed position (framerate-independent).
pub const NET_ENEMY_SMOOTH_RATE: f32 = 12.0;
/// Arc error past which a proxy teleports instead of easing.
pub const NET_ENEMY_SNAP_ARC: f32 = 12.0;
/// Seconds an unseen proxy survives before despawning — long enough that a dropped
/// unreliable packet doesn't flicker the horde.
pub const NET_ENEMY_GRACE: f32 = 2.0;

// ── Co-op session lifecycle ──────────────────────────────────────────────────
/// Real seconds between the host sending SessionEndMsg and dropping the transport. Disconnect
/// packets go out instantly, so without this gap they overtake the reliable goodbye and a
/// joiner only ever learns "connection lost", never why.
pub const NET_SESSION_CLOSE_SECS: f32 = 0.5;
/// Seconds of the real clock without one packet after which netcode itself hangs up, at both ends.
/// It cannot tell a machine that is gone from one that is busy: a weak one that builds a world for
/// the first time can take many seconds over a single frame, and at the usual 15 it came back to
/// find itself thrown out. What is said to the player goes by the two counts below, which can.
pub const NET_TIMEOUT_SECS: i32 = 40;
/// A connected client that has heard NOTHING from the host for this long (not even renet's
/// keep-alives, which flow while the host is paused or on a menu) treats it as gone. Any longer is
/// a long time to stare at a frozen planet; much less, and a host whose graphics driver thinks
/// about the next world for a moment loses his friends over it.
pub const NET_HOST_SILENCE_SECS: f32 = 10.0;
/// And an address where nobody answers is given up after this long, counted the same way.
pub const NET_ANSWER_SECS: f32 = 12.0;
/// From here on the joiner is told that this is what is going on.
pub const NET_HOST_SILENCE_SIGN_SECS: f32 = 2.0;
/// No frame of the joiner's own counts for more silence than this: one that took seconds says
/// nothing about the host, who may have talked all through it.
pub const NET_HOST_SILENCE_FRAME: f32 = 0.25;
/// CLIENT reconciliation: how far the host's authoritative copy of our astronaut may sit
/// off the path we ran before we pull ourselves toward it. Measured against our recent PATH,
/// not our current position — the copy trails us by speed × latency (metres at a low frame
/// rate or mid-bhop), and correcting that lag would drag every joiner backwards. What it
/// catches is real divergence: a host hitstop or open panel that froze our server-side body
/// while we ran on, a lost jump packet.
pub const NET_RECONCILE_DEADZONE: f32 = 1.0;
/// How much of our own path to remember for that comparison. Must exceed the copy's lag.
pub const NET_RECONCILE_WINDOW_SECS: f32 = 1.0;
/// How fast the excess beyond the deadzone is closed, per second (exponential, so a big
/// error eases home in about a second instead of snapping the camera).
pub const NET_RECONCILE_RATE: f32 = 2.5;

// ── Accessibility (GDD §13 "Accessibility — humane by default") ─────────────
/// UI scale range, §13 "UI scale 75–150%".
pub const UI_SCALE_MIN: f32 = 0.75;
pub const UI_SCALE_MAX: f32 = 1.5;
/// The smallest canvas, in UI units, every screen is laid out to hold: 1280x720 at the 150%
/// maximum. A window too small for the chosen scale gets the largest scale that still gives
/// the UI this much room (1280x720 and the Steam Deck's 1280x800 both allow the full 150%).
pub const UI_FIT_CANVAS: (f32, f32) = (1280.0 / 1.5, 720.0 / 1.5);
/// In-run choice panels (level-up, chest, shop) keep clear of the HUD's top band (timer) and
/// bottom band (weapon tray, HP, XP, level), in UI units — the HUD scales with the UI too.
pub const HUD_TOP_BAND: f32 = 64.0;
/// The top band while a boss bar is up under the timer (80 px + its name line + the bar).
pub const HUD_TOP_BAND_BOSS: f32 = 120.0;
pub const HUD_BOTTOM_BAND: f32 = 118.0;
/// Damage-number size multiplier range.
pub const NUMBER_SIZE_MIN: f32 = 0.6;
pub const NUMBER_SIZE_MAX: f32 = 2.0;
/// Full mode's merge rule, §13: hits within 0.3 m / 0.1 s coalesce into a running sum...
pub const NUMBER_MERGE_RADIUS_FULL: f32 = 0.3;
pub const NUMBER_MERGE_SECS_FULL: f32 = 0.1;
/// ...and "at high counts" — once this share of the pool is on screen — every hit folds
/// into the nearest live number within NUMBER_MERGE_RADIUS, which is Merged mode's rule.
/// Twelve in the air is a crowd: at three quarters of the pool a horde was confetti first.
pub const NUMBER_CROWDED_FRACTION: f32 = 0.18;
pub const NUMBER_MERGE_RADIUS: f32 = 1.6;
/// ...or into the one it would touch on the glass: how much room a number wants round it there,
/// in its own sizes. (A metre and a half of crowd is one number up close and a heap of them at
/// the horizon.)
pub const NUMBER_ELBOW_ROOM: f32 = 1.3;
/// Photosensitivity mode: nothing that strobes may repeat faster than this. WCAG 2.3.1
/// allows three flashes in any one second; 0.36 s keeps every source under 2.8 a second.
pub const PHOTO_MIN_FLASH_INTERVAL: f32 = 0.36;
/// Telegraph rings pulse faster as impact nears (Hz at spawn → at impact). Photosensitivity
/// caps the rate below three a second.
pub const TELEGRAPH_PULSE_HZ: (f32, f32) = (1.5, 5.0);
pub const TELEGRAPH_PULSE_HZ_PHOTO: f32 = 2.5;
/// Beamer aim lines: dashes per line, and how fast they march toward the target while the
/// line is still tracking. A locked line stops marching — the "dodge now" tell.
pub const AIM_DASHES: usize = 12;
pub const AIM_DASH_SPEED: f32 = 9.0;
/// Camera bloom at rest and under flash reduction (Bloom::NATURAL is 0.15). The toon look
/// keeps it sparing: flat cel colors read cleaner without a haze over them.
pub const BLOOM_INTENSITY: f32 = 0.1;
pub const BLOOM_INTENSITY_REDUCED: f32 = 0.04;
/// ...and only the brightest pixels feed it (soft knee), so a lit suit or a pale rock never
/// glows — suns, stars, glows and hit flashes still do.
pub const BLOOM_THRESHOLD: f32 = 0.6;
pub const BLOOM_THRESHOLD_SOFTNESS: f32 = 0.5;

// ── Toon look (locked direction #7, `toon.rs`) ────────────────────────────────
/// Cel bands on N·L for every lit StandardMaterial: below the first edge a face gets no
/// direct light (ambient only), between the edges the MID level, above the second FULL.
/// Each step is smoothed over ±TOON_BAND_SOFT of N·L so a band edge isn't a jagged pixel stair.
pub const TOON_BAND_EDGES: (f32, f32) = (0.06, 0.38);
pub const TOON_BAND_MID: f32 = 0.3;
pub const TOON_BAND_FULL: f32 = 0.72;
pub const TOON_BAND_SOFT: f32 = 0.035;
/// A lit rim just inside every silhouette turned toward the sun (drawn by the ink pass, so
/// only real edges get it, never a grazing stretch of ground): brightens the surface by this
/// share. Scales with the sun (a shrunken sun, a lower rim); the night side never has one.
pub const TOON_RIM_STRENGTH: f32 = 0.35;
/// By night the sky does the same in the colour of the world's night fill, along the top edge of
/// whatever stands on the ground (never the ground itself): added light, so a dark thing gets
/// as much of it as a pale one, and that is what tells a dark thing from dark ground.
pub const TOON_NIGHT_RIM: f32 = 0.34;
/// Specular turns into a hard cel highlight: glossy parts (visors) keep a crisp spot above
/// this brightness, rough ones (rock, dust, cloth) lose their soft sheen.
pub const TOON_SPEC_EDGE: (f32, f32) = (0.08, 0.14);
/// The flashlight cone in two cel steps: a dimmer outer ring at this share, the full core.
/// Edges are in the spot's own 0..1 falloff (1 = inside the inner angle).
pub const TOON_CONE_RING: f32 = 0.4;
pub const TOON_CONE_EDGES: (f32, f32) = (0.03, 0.4);
/// Ink outlines (post-process over the depth + normal prepass): line width in pixels at
/// 720p (scaled with the window height), and ×this in the §13 high-contrast mode.
pub const TOON_INK_PX: f32 = 1.0;
pub const TOON_INK_HIGH_CONTRAST: f32 = 2.0;
/// A silhouette is inked where the depth's second difference, relative to the pixel's own
/// depth, exceeds this (planes are linear in reverse-Z depth, so they never trip it)...
pub const TOON_INK_DEPTH_EDGE: f32 = 0.025;
/// ...and a crease where neighbouring normals turn by more than this (1 − cos), at this
/// opacity — a touch lighter than the silhouette, so an outline still reads as the outside.
pub const TOON_INK_NORMAL_EDGE: f32 = 0.3;
pub const TOON_INK_CREASE_ALPHA: f32 = 0.85;
/// Ink fades out between these view distances (m): the planet's far limb is well inside,
/// the starfield and the sun disc (1400 m+) never get a line.
pub const TOON_INK_FADE: (f32, f32) = (180.0, 320.0);
/// Every glow below lives on UNLIT materials, which draw their base color and ignore
/// emissive (bevy_pbr's unlit branch), so a flash is softened by dimming its base color —
/// the camera bloom then has less to spread, too.
/// The enemy hit-flash under flash reduction: a pale grey instead of pure white. Still a flat
/// read (it is the single most important readability tool, §12), minus the glare that turns
/// a swarm under an aura into a strobing white cloud.
pub const HIT_FLASH_GREY_REDUCED: f32 = 0.62;
/// Particle brightness under flash reduction (share of the canon color).
pub const PARTICLE_BRIGHTNESS_REDUCED: f32 = 0.55;
/// The full-screen hurt tint: peak alpha when a hit takes a quarter of the HP and shield that
/// were left (a smaller one shows less, `ui::hud::sting`), and under flash reduction, fading out
/// over HURT_TINT_SECS.
pub const HURT_TINT_PEAK: f32 = 0.22;
pub const HURT_TINT_PEAK_REDUCED: f32 = 0.12;
pub const HURT_TINT_SECS: f32 = 0.4;
/// The evolution white-flash (flash reduction removes it outright).
pub const EVOLVE_FLASH_ALPHA: f32 = 0.75;
pub const EVOLVE_FLASH_SECS: f32 = 0.4;
/// Photosensitivity mode (§13 "disables Storm Core strobe, softens Death Ray bloom"): the
/// DEATH RAY drops to this opacity — a dim, see-through beam instead of a bar of light...
pub const PHOTO_WEAPON_ALPHA: f32 = 0.45;
/// ...and a chain zap, instead of popping on for 0.12 s at the fire rate, fades in and out
/// over this long, at most once per PHOTO_MIN_FLASH_INTERVAL on the whole screen.
pub const PHOTO_ZAP_SECS: f32 = 0.45;

// ── Difficulty as options (GDD §13) ───────────────────────────────────────────
/// Enemy density slider: scales the spawn rate AND the live-enemy cap. Only ever eases.
pub const ASSIST_DENSITY_MIN: f32 = 0.25;
/// Enemy damage slider: scales every hit an astronaut takes. Only ever eases.
pub const ASSIST_DAMAGE_MIN: f32 = 0.1;
/// "One more chance": the would-be-lethal hit instead leaves the astronaut at this share of
/// max HP, with these seconds of invulnerability...
pub const REVIVE_TOKEN_HP_FRAC: f32 = 0.5;
pub const REVIVE_TOKEN_IFRAMES: f32 = 3.0;
/// ...and shoves the crowd back this far (knock impulse, m/s, decaying at 7/s ≈ 6 m), so
/// the second chance does not open inside the same ring that closed the first.
pub const REVIVE_NOVA_RADIUS: f32 = 7.0;
pub const REVIVE_NOVA_KNOCK: f32 = 42.0;

// ── Co-op rules (GDD §11, P18): down & revive, drop-in, friendly physics, ultimates ──
/// The Tumbling Beacon: a downed astronaut rolls down the terrain's fall line (the same
/// noise field the mesh and collision use), pulled at gravity × sin(slope) × this…
pub const BEACON_ROLL_GAIN: f32 = 1.4;
/// …losing this share of its speed per second (it comes to rest in a crater's bowl)…
pub const BEACON_ROLL_DRAG: f32 = 1.1;
/// …never faster than this (m/s), and not at all on ground flatter than BEACON_MIN_GRADE.
pub const BEACON_ROLL_MAX: f32 = 7.5;
pub const BEACON_MIN_GRADE: f32 = 0.03;
/// The rolling body is a log this thick: roll angle = distance / radius.
pub const BEACON_BODY_RADIUS: f32 = 0.45;
/// The distress flare: a column this many planet radii tall, so its top clears the horizon
/// from most of the planet (the HUD's beacon markers cover the far side).
pub const BEACON_FLARE_RADII: f32 = 1.1;
/// Within this far of the column (the camera's distance from its axis, m) it is not drawn,
/// fading in by BEACON_FLARE_FADE_FAR: up close it would be a wall of light.
pub const BEACON_FLARE_FADE_NEAR: f32 = 7.0;
pub const BEACON_FLARE_FADE_FAR: f32 = 16.0;
/// A teammate standing within this arc of a Beacon for REVIVE_SECS brings it back up. Out
/// of the ring, progress drains over REVIVE_DECAY_SECS instead of resetting — a dodge out
/// and back in is not a restart.
pub const REVIVE_RADIUS: f32 = 3.5;
pub const REVIVE_SECS: f32 = 3.0;
pub const REVIVE_DECAY_SECS: f32 = 6.0;
/// Up again at this share of max HP, with a breath of invulnerability.
pub const REVIVE_HP_FRAC: f32 = 0.5;
pub const REVIVE_IFRAMES: f32 = 2.0;
/// The Static Meter fills over this long while down (a half-lap sprint on the Moon plus the
/// revive), faster while The Static is up; full, The Static claims the astronaut until the
/// next teleporter, where it rejoins at REJOIN_HP_FRAC.
pub const STATIC_METER_SECS: f32 = 40.0;
pub const STATIC_METER_OVERTIME: f32 = 1.5;
pub const REJOIN_HP_FRAC: f32 = 0.5;
/// Hero's Adrenaline: the rescuer runs this much faster for this long.
pub const ADRENALINE_SPEED: f32 = 0.2;
pub const ADRENALINE_SECS: f32 = 5.0;
/// Friendly fire is OFF for damage, ON for physics (§11). A knockback swing, a rocket's
/// blast or a Slam boops a teammate caught in it — at most this fast (m/s along the ground;
/// a blast adds a FRIENDLY_POP hop, a swing only nudges), and at most once per
/// FRIENDLY_SHOVE_CD for one astronaut, so fighting shoulder to shoulder is a jostle, not a
/// juggle.
pub const FRIENDLY_SHOVE_MAX: f32 = 7.0;
pub const FRIENDLY_SWING_SHOVE: f32 = 3.5;
pub const FRIENDLY_BLAST_SHOVE: f32 = 6.5;
pub const FRIENDLY_POP: f32 = 3.0;
pub const FRIENDLY_SHOVE_CD: f32 = 1.2;
/// A teammate's cryo field chills you too: this much slower while inside it.
pub const FRIENDLY_CHILL_SLOW: f32 = 0.25;
pub const FRIENDLY_CHILL_SECS: f32 = 0.6;
/// A Tesla arc passing this close to a teammate jolts them into a hop.
pub const FRIENDLY_JOLT_RADIUS: f32 = 1.6;
pub const FRIENDLY_JOLT_POP: f32 = 4.5;
/// Drop-in (§11 onboarding): a peer seated this far into a run is a drop-in. It lands at
/// half the squad's average level, falling from orbit (DROPIN_HEIGHT) onto the planet, and
/// fights on autopilot whenever its player is idle for DROPIN_GRACE_SECS.
pub const DROPIN_MIN_ELAPSED: f32 = 20.0;
pub const DROPIN_GRACE_SECS: f32 = 30.0;
pub const DROPIN_HEIGHT: f32 = 40.0;
/// The landing is a shove: the crowd within this arc is knocked back (m/s), no damage.
pub const DROPIN_LAND_RADIUS: f32 = 6.0;
pub const DROPIN_LAND_KNOCK: f32 = 22.0;
/// Autopilot: kite away from the crowd within AUTOPILOT_SENSE, circle rather than stall, and
/// head for the nearest teammate when further than AUTOPILOT_REGROUP (arc m) from them.
pub const AUTOPILOT_SENSE: f32 = 14.0;
pub const AUTOPILOT_REGROUP: f32 = 30.0;
/// STATIC CASCADE (§11 flagship ultimate): two storm-callers (Tesla Coil / STORM CORE) at
/// least this far apart round the sphere charge a link over CASCADE_CHARGE_SECS, then wrap
/// the whole planet in a lightning belt along the great circle through both: every foe
/// within CASCADE_BAND metres of it takes both owners' chain hit × CASCADE_DAMAGE_MULT
/// (bosses × CASCADE_BOSS_MULT of that). One belt per CASCADE_COOLDOWN.
pub const CASCADE_MIN_SEP_DEG: f32 = 120.0;
pub const CASCADE_CHARGE_SECS: f32 = 3.0;
pub const CASCADE_COOLDOWN: f32 = 20.0;
pub const CASCADE_BAND: f32 = 5.0;
pub const CASCADE_DAMAGE_MULT: f32 = 8.0;
pub const CASCADE_BOSS_MULT: f32 = 0.35;
/// How long the belt crackles on screen, and how far above the ground it rides.
pub const CASCADE_VIS_SECS: f32 = 1.4;
pub const CASCADE_VIS_LIFT: f32 = 1.4;
/// Named duo combos (§11): a teammate's setup hit (chill / herd / rivet) counts for this
/// long; the finisher's payoff: Deep Freeze Protocol shatters (a burst of the kill's max HP ×
/// DUO_SHATTER_FRAC within DUO_SHATTER_RADIUS), Magnet Circus melts (laser × DUO_MELT_MULT),
/// Rivet & Rescue pins (thorns / wrench × DUO_RIVET_MULT).
pub const DUO_WINDOW: f32 = 2.0;
pub const DUO_SHATTER_RADIUS: f32 = 3.5;
pub const DUO_SHATTER_FRAC: f32 = 0.5;
pub const DUO_MELT_MULT: f32 = 1.3;
pub const DUO_RIVET_MULT: f32 = 1.5;
/// At most one duo burst per this long crosses the wire (the tally always counts).
pub const DUO_FX_MIN_INTERVAL: f32 = 0.25;

/// How fast the wardrobe's mannequin turns (rad/s), so that the helmet, the trim and the turtle
/// patch on his back all show.
pub const WARDROBE_SPIN: f32 = 0.7;

// ---------------------------------------------------------------- the launch and the ring
/// How long a struck body holds, flattened, before it goes (crowd, elite, boss): hit-lag on the
/// body, so the game itself never has to stop for it.
pub const ORBIT_HOLD: [f32; 3] = [0.045, 0.10, 0.34];
/// How fast it leaves, m/s, and how quickly that bleeds off (per second).
pub const ORBIT_SPEED: [f32; 3] = [58.0, 52.0, 36.0];
pub const ORBIT_DRAG: f32 = 0.55;
/// Radians a second it tumbles when it goes (it slows as it climbs).
pub const ORBIT_TUMBLE: f32 = 17.0;
/// When it is a twinkle; when the ring begins to take it, and how long that takes.
pub const ORBIT_TWINKLE_AT: f32 = 0.92;
pub const ORBIT_SETTLE_AT: f32 = 0.62;
pub const ORBIT_SETTLE_SECS: f32 = 5.0;
/// How far the ring's plane is tipped off a world's line of sight, in radians: enough that it
/// goes under the chin and not across the eyes.
pub const ORBIT_COLLAR: f32 = 0.52;
/// The ring's edges in planet radii, and its turn in radians a second.
pub const ORBIT_NEAR: f32 = 1.50;
pub const ORBIT_FAR: f32 = 1.84;
pub const ORBIT_TURN: f32 = 0.035;
/// The ring is laid down in bands from the inside out, this many bodies to a band; past the
/// last one it starts again and thickens.
pub const ORBIT_BANDS: usize = 24;
pub const ORBIT_PER_BAND: u32 = 25;
pub const ORBIT_DUST_ALPHA: f32 = 0.62;
/// Bodies in flight at once, and bodies kept whole in the ring (older ones are its dust).
pub const ORBIT_FLIERS: usize = 140;
pub const ORBIT_RIDERS: usize = 420;

// ── The sky does something (docs/ACT_TWO.md §1, `events.rs`) ─────────────────
/// ECLIPSE: how much faster than at any dusk the light from everywhere goes, and how much of the
/// night's own fill goes with it; and the light the ring of fire puts along the edges of things
/// (added on the screen, so a black shape gets as much of it as a pale one).
pub const ECLIPSE_HASTE: f32 = 3.2;
pub const ECLIPSE_DEEP: f32 = 0.62;
pub const ECLIPSE_RIM: f32 = 2.2;
pub const ECLIPSE_WRAP: f32 = 0.6;
pub const ECLIPSE_EMBER: bevy::math::Vec3 = bevy::math::Vec3::new(1.0, 0.36, 0.13);
/// ...and the light it throws on the ground, lux: every sunset on Earth, on the Moon.
pub const ECLIPSE_GLOW_LUX: f32 = 2100.0;
/// FALLING STARS: what one does to him (the big one half as much again) and to the horde, as the
/// hour's scaling has it; and what lies in the hole: this share of what the next chest costs, but
/// never less than the first nor more than the second (nobody else drops that much gold in one
/// piece: that is how it is known for a star). The big one has silver in it, too.
pub const STAR_DAMAGE: f32 = 17.0;
pub const STAR_BLOW: f32 = 95.0;
pub const STAR_CHEST_SHARE: f32 = 0.14;
pub const STAR_GOLD: (u64, u64) = (26, 150);
pub const STAR_SILVER: u64 = 6;
/// DUST DEVILS: how fast one throws him (that is fifteen metres), how long he comes down like a
/// seed instead of like a man in a suit, on what share of the pull and no faster than this, and how
/// long nothing can touch him; what a slam out of it counts for (the ring reaches further by less
/// than it hits harder); and what the ride does to one of the horde.
pub const DEVIL_THROW: f32 = 24.8;
pub const DEVIL_FLOAT_SECS: f32 = 2.6;
pub const DEVIL_FLOAT_PULL: f32 = 0.30;
pub const DEVIL_FLOAT_FALL: f32 = 6.5;
pub const DEVIL_IFRAMES: f32 = 0.9;
pub const DEVIL_SLAM: f32 = 1.5;
pub const DEVIL_SLAM_RADIUS: f32 = 1.3;
pub const DEVIL_SLAM_POWER: f32 = SLAM_FULL_POWER * DEVIL_SLAM;
pub const DEVIL_BLOW: f32 = 70.0;
/// SPORE BLOOM: what a cap that the wave has set off does to one of the horde, and how fast it sends
/// him off (m/s). Not the few points an ordinary cap is worth: this is what they were led there for.
pub const BLOOM_BLOW: f32 = 80.0;
pub const BLOOM_KNOCK: f32 = 20.0;
/// WHITEOUT: how far the lens goes up to look at those who walk past, radians.
pub const WHITEOUT_LIFT: f32 = 0.32;
/// So high up the lens tips down, for whoever wants to see where he is going to land: metres at
/// which it begins, metres at which it is done, radians.
pub const CAM_LOFT_LOOK: (f32, f32, f32) = (5.0, 14.0, 0.42);

// ---------------------------------------------------------------- hands (`input.rs`)
/// How much of a stick's way says nothing. New sticks come back to within 0.08 of the middle and
/// worn ones to 0.15; past 0.3 a small step is no longer one a thumb can make.
pub const STICK_DEAD: f32 = 0.18;
pub const STICK_DEAD_MIN: f32 = 0.06;
pub const STICK_DEAD_MAX: f32 = 0.48;
/// Where it counts as all the way (many never get to 1).
pub const STICK_RIM: f32 = 0.95;
pub const STICK_SPEED_MIN: f32 = 0.4;
pub const STICK_SPEED_MAX: f32 = 2.0;
/// The long triggers are down past the first of these and up again under the second.
pub const TRIGGER_DOWN: f32 = 0.35;
pub const TRIGGER_UP: f32 = 0.25;
/// Looking round with a stick, radians a second: all the way over, up and down, and what the rim
/// adds once it has wound itself up. Half a turn takes about as long as it takes with a mouse.
pub const LOOK_TURN: f32 = 3.7;
pub const LOOK_TILT: f32 = 1.9;
pub const LOOK_EDGE: f32 = 3.6;
/// The power a push is raised to: a third of the way over is a seventh of the speed.
pub const LOOK_CURVE: f32 = 1.75;
pub const LOOK_RIM: f32 = 0.9;
pub const LOOK_WIND_SECS: f32 = 0.22;
pub const LOOK_UNWIND_SECS: f32 = 0.08;
/// How much of a push along one axis is taken off the other.
pub const LOOK_CROSS: f32 = 0.14;
/// A stick further than this from where it has been lying is in somebody's hand. Where it lies is
/// learned this fast while nobody pushes it, and this slowly while somebody does (or it is worn
/// out, and then it has always been pushed). Plugged in with it further over than that, it is held.
pub const STICK_TOUCH: f32 = 0.3;
pub const STICK_REST_SECS: f32 = 0.8;
pub const STICK_WEAR_SECS: f32 = 20.0;
pub const STICK_LIES: f32 = 0.6;
/// A stick takes the words on the glass over from a key, and the mouse from a pad, only when
/// nobody has touched that for this long. (A key and a button take them at once.)
pub const GRIP_SECS: f32 = 0.5;
/// So many counts of a mouse in a moment are a hand, and so many a second a desk that trembles.
pub const NUDGE: f32 = 18.0;
pub const NUDGE_FORGOTTEN: f32 = 60.0;
/// A page nobody asked for does not listen to the keys he jumps, slides and blinks with for this
/// long (the results: until they have landed), nor to one he has only just hit.
pub const REFLEX_SECS: f32 = 0.5;
pub const REFLEX_RESULTS_SECS: f32 = 1.0;
pub const REST_SECS: f32 = 0.35;
/// PRESS ONCE: how long it takes to leave the ground, or to be sliding.
pub const ONCE_SECS: f32 = 0.15;
/// The finger, on a page: how far a stick has to go for it to go, how far back before it has let
/// go, how far round (radians) for another way; and when a way that is held goes on by itself.
pub const POINT_TAKES: f32 = 0.6;
pub const POINT_LET_GO: f32 = 0.4;
pub const POINT_TURNED: f32 = 0.9;
pub const POINT_AFTER: f32 = 0.38;
pub const POINT_EVERY: f32 = 0.13;
/// How fast the stick that looks round turns a list that is longer than its page, units a second.
pub const SCROLL_SPEED: f32 = 900.0;
/// What can be felt, to begin with, and how much the camera helps a stick (`rumble`, `lean`).
pub const RUMBLE: f32 = 0.7;
pub const LEAN: f32 = 0.5;
/// One blow of his after a rest, how long that rest has to be before there is another, and how long
/// for a whole one; and what a horde of them comes to.
pub const RUMBLE_TAP: f32 = 0.36;
pub const RUMBLE_TAP_REST: f32 = 0.11;
pub const RUMBLE_TAP_FULL: f32 = 0.30;
pub const RUMBLE_PURR: f32 = 0.20;
/// Metres past which nothing that is hit or falls is felt.
pub const RUMBLE_FAR: f32 = 26.0;
/// How long before something comes down on him his hands know, and how that climbs, on the heavy
/// motor and on the light one.
pub const HUM_SECS: f32 = 0.4;
pub const HUM_LOW: (f32, f32) = (0.16, 0.72);
pub const HUM_HIGH: (f32, f32) = (0.10, 0.34);
/// The help for a stick: how far trouble may be, how far round, how far off the middle of the view
/// is near enough, how hard it pulls (a second) and the most it ever turns, radians a second with
/// the slider all the way up; how long the stick has to have been at rest, and how softly it comes.
pub const LEAN_FAR: f32 = 22.0;
pub const LEAN_WIDE: f32 = 2.1;
pub const LEAN_ENOUGH: f32 = 0.22;
pub const LEAN_PULL: f32 = 1.3;
pub const LEAN_MOST: f32 = 0.9;
pub const LEAN_REST: f32 = 0.4;
pub const LEAN_EASE: f32 = 0.35;
