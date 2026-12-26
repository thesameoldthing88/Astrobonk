// ASTROBONK's horde: how every enemy moves its body and what is drawn on its face.
// See src/horde.rs, which packs the tag, fills the table and builds the meshes.
//
// ONE vertex stage poses everything, and the same one runs in the depth/normal prepass (the ink
// outline reads that) and in the shadow maps: a line or a shadow can never come away from its
// body. What an individual is doing arrives in its MeshTag, how its kind moves comes from the
// material's table, and which limb a vertex belongs to is in the mesh. So 1,200 of them are
// still one draw per kind.
//
// Model space: feet at y = GROUND, facing -Z, +X its right hand.

#import bevy_pbr::{
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::{frag_coord_to_ndc, position_ndc_to_world, position_world_to_clip},
}
#import bevy_render::globals::Globals

#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io
@group(0) @binding(1) var<uniform> globals: Globals;
#else
#import bevy_pbr::{
    mesh_view_bindings::globals,
    forward_io,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#ifdef DEPTH_PREPASS
#import bevy_pbr::prepass_utils
#endif
#endif

const PI: f32 = 3.14159265;
const TAU: f32 = 6.2831853;
const GROUND: f32 = -0.6;
// metres one turn of the gait phase covers (enemies::animate_crowd: 2.3 rad a metre)
const STRIDE: f32 = 2.7318;

// ---- the material's table (horde::Look, horde::Manner)

struct Kind {
    // strides per STRIDE at size 1, share of a stride a foot is down, foot lift, bounce
    gait: vec4<f32>,
    // lean at a run, waddle, squash, which hop the simulation gave it (horde::Hop; 0 hovers)
    body: vec4<f32>,
    // arm swing, jaw (negative: a lower jaw; positive: a lid), leg phase along the body, spin
    limb: vec4<f32>,
    // lid at rest, slant (+ angry, - worried), pupil, glow
    eye: vec4<f32>,
    // the colour of the eye, and how loose its antennae are
    white: vec4<f32>,
    // the colour of the lid, and how much one of them differs from the next
    skin: vec4<f32>,
}

struct Look {
    // the palette's danger colour
    danger: vec4<f32>,
    // the hit flash, w = 1 while flashes are to be reduced
    flash: vec4<f32>,
    // x = 1 draws a black cut-out, y = 1 the light round an elite; z = what he was just hit with
    // (horde::marks): 1 lightning, 2 cold
    mode: vec4<f32>,
    // that light, for nobody, a plain elite, then Affix::ALL: its colour, and how heavily it
    // hangs on the air; what it is where it leaves the body, and w = 1 if that is only a dark
    // with the colour running in it
    aura: array<vec4<f32>, 10>,
    heart: array<vec4<f32>, 10>,
    kinds: array<Kind, 64>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> look: Look;
// his middle, and how wide a porthole he is left there: nought, none (horde::sight). By itself,
// because it changes with every frame and the table above does not.
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<storage, read> him: vec4<f32>;

// ---- the tag (horde::Act)

// They are nearly half of any crowd, so there is more than one way to be one (horde::self_check
// holds it to this row of the table).
const SHAMBLER: u32 = 0u;
// The seven new neighbours (src/horde/neighbours.rs), some of whom say something where another's
// seed is: how many messages, how full a bag, how he stands and how much of him is stone.
const SHROOM: u32 = 16u;
const NODE: u32 = 17u;
const WISP: u32 = 18u;
const VACUUM: u32 = 19u;
const GNOME: u32 = 20u;
const HERALD: u32 = 21u;
const PINATA: u32 = 22u;
// Pebble's tin mouse (src/horde/toys.rs): what it is doing, 1 run down, 2 his, 3 being wound; and
// which way the shaft of its key points.
const WINDUP: u32 = 23u;
const KEY: vec3<f32> = vec3<f32>(0.0, 0.80, 0.60);
// The table has the crowd from the top, everybody there is only one of from here on, and the
// Craterpillar's beads at the very end (horde::Body::row).
const BOSSES: u32 = 32u;
const BEAD: u32 = 63u;
// And there is one of him, so his tag need not say which: where another's seed is, his says how
// far he is leaning over his bench.
const JUDGE: u32 = 35u;
// From here to the beads: bodies that are put together piece by piece every frame (bosses::rig).
// Nothing here moves them but a limb of their own, and what is left of their tag is the piece's.
const RIGS: u32 = 36u;
// One of them is bigger than the world (src/bosses/hand.rs).
const HAND: u32 = 43u;
fn rigged(kind: u32) -> bool { return kind >= RIGS && kind != BEAD; }

const ALIVE: u32 = 0u;
const STUNNED: u32 = 1u;
const DEAD: u32 = 2u;
const BAKED: u32 = 3u;

struct Act {
    phase: f32,
    go: f32,
    turn: f32,
    hit: f32,
    bite: f32,
    heat: f32,
    state: u32,
    word: u32,
    aura: u32,
    seed: f32,
    seed2: f32,
    bow: f32,
    // whatever a piece of somebody has to say for itself, 0..1 in 127 steps
    own: f32,
}

fn hash(p: f32) -> f32 {
    var x = fract(p * 0.1031);
    x *= x + 33.33;
    x *= x + x;
    return fract(x);
}

fn decode(tag: u32, kind: u32) -> Act {
    var a: Act;
    a.phase = f32(tag & 127u) / 128.0;
    a.go = f32((tag >> 7u) & 7u) * 0.2;
    // two's complement, so an untagged mesh looks straight ahead
    a.turn = f32(((tag >> 10u) & 15u) ^ 8u) / 7.0 - 8.0 / 7.0;
    a.hit = f32((tag >> 14u) & 3u) / 3.0;
    let act = f32((tag >> 16u) & 31u) / 31.0;
    let winding = ((tag >> 21u) & 1u) == 1u;
    a.bite = select(act, 0.0, winding);
    a.heat = select(0.0, act, winding);
    a.state = (tag >> 22u) & 3u;
    let elite = ((tag >> 27u) & 1u) == 1u;
    let hi = (tag >> 28u) & 15u;
    a.aura = select(0u, hi, elite);
    let own = ((tag >> 24u) & 7u) + select(hi * 8u, 0u, elite);
    a.bow = select(0.0, f32(own) / 127.0, kind == JUDGE);
    a.own = select(0.0, f32(own) / 127.0, rigged(kind));
    let id = f32(select(own, 0u, kind == JUDGE || rigged(kind))) + f32(kind) * 7.0;
    a.seed = hash(id + 3.0);
    a.seed2 = hash(id * 1.7 + 41.0);
    if kind == NODE || kind == VACUUM || kind == GNOME || kind == WINDUP {
        a.word = own;
        // (two of these never take a step, and have their seed where their steps would be)
        let still = f32(select(tag & 127u, 0u, kind == VACUUM || kind == WINDUP)) + f32(kind) * 7.0;
        a.seed = hash(still + 3.0);
        a.seed2 = hash(still * 1.7 + 41.0);
    }
    return a;
}

// A tag has few bits for a turn or a wind-up, and on something the size of a house every step of
// them shows. So a body carries what its tag rounds off in its own scale, a thousandth of it at
// most: across for the turn, along for the bite, the wind-up or else the bow (horde::Act::scale).
// One whose scale is even has nothing to add, and the Craterpillar's beads are squashed for reasons
// of their own.
const REST: f32 = 0.001;

fn unrounded(coarse: Act, kind: u32, m: mat4x4<f32>) -> Act {
    if kind == BEAD { return coarse; }
    var a = coarse;
    let across = vec2<f32>(length(m[0].xyz), length(m[2].xyz)) / body_size(m) - 1.0;
    let rest = clamp(across / REST, vec2<f32>(-1.0), vec2<f32>(1.0));
    a.turn += rest.x / 7.0;
    if a.heat > 0.0 { a.heat += rest.y / 31.0; }
    else if a.bite > 0.0 { a.bite += rest.y / 31.0; }
    else if a.bow > 0.0 { a.bow += rest.y / 127.0; }
    return a;
}

// Half of the Shamblers were put together the other way round: the big eye on the other side of
// the nose, the tooth and the aerial with it.
fn other_way(a: Act) -> bool { return hash(a.seed * 91.0 + 5.0) < 0.5; }

// ---- posing

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(5) color: vec4<f32>,
    // joint, and a code: LimbTag, kind, which way is out (`which_limb`, `which_kind`, `outward`)
    @location(8) limb: vec4<f32>,
}

// (horde::code: the lower half of the table is written below nought)
fn spelled(code: f32) -> u32 { return u32(select(code, -1.0 - code, code < 0.0)); }
fn which_limb(code: f32) -> u32 { return spelled(code) & 31u; }
fn which_kind(code: f32) -> u32 { return ((spelled(code) >> 5u) & 31u) + select(0u, 32u, code < 0.0); }

// Away from the body, the same for every vertex at a corner (horde::outward): normals would tear
// a swollen box open at its edges.
fn outward(code: f32) -> vec3<f32> {
    let c = spelled(code) >> 10u;
    let e = vec2<f32>(f32(c & 127u), f32((c >> 7u) & 127u)) / 63.5 - 1.0;
    var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

struct Posed {
    p: vec3<f32>,
    n: vec3<f32>,
}

// How far up a vacuum cleaner's neck is all neck (`graviton` in horde/neighbours.rs).
const HOSE: f32 = 0.86;

// About Y, then Z, then X: a body twists before it rolls and rolls before it leans.
fn turn_about(v: vec3<f32>, a: vec3<f32>) -> vec3<f32> {
    let s = sin(a);
    let c = cos(a);
    let y = vec3<f32>(v.x * c.y + v.z * s.y, v.y, v.z * c.y - v.x * s.y);
    let z = vec3<f32>(y.x * c.z - y.y * s.z, y.x * s.z + y.y * c.z, y.z);
    return vec3<f32>(z.x, z.y * c.x - z.z * s.x, z.y * s.x + z.z * c.x);
}

// He leans over his bench to see who it is, as one does to see a beetle: down on his haunches,
// everything above the belt forward about it, the head up again to keep looking and his hands up
// out of the dust. (`bosses::leant` is this for the lamp he carries, and the numbers are
// `bosses::BOW`: how far over, head back, hands up, hips down. The sines in `tip` are done by hand:
// the whole crowd walks past here.)
const BOW: vec4<f32> = vec4<f32>(1.15, 0.95, 0.60, 0.17);
const BELT: vec3<f32> = vec3<f32>(0.0, -0.06, 0.02);
const NAPE: vec3<f32> = vec3<f32>(0.0, 0.40, 0.02);

fn tip(v: vec3<f32>, a: f32) -> vec3<f32> {
    let w = a * a;
    let s = a * (1.0 - w * (1.0 - w / 20.0) / 6.0);
    let c = 1.0 - w * (1.0 - w / 12.0) * 0.5;
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

// Where a foot is, (forward/back, up), `u` of the way through its stride: down for `duty` of it
// and carried back exactly as fast as the ground goes by, then lifted and swung forward.
fn foot(u: f32, duty: f32, reach: f32, lift: f32) -> vec2<f32> {
    let s = clamp((u - duty) / (1.0 - duty), 0.0, 1.0);
    let e = s * s * (3.0 - 2.0 * s);
    return vec2<f32>(select(0.5 - e, u / duty - 0.5, u < duty) * reach, 4.0 * s * (1.0 - s) * lift);
}

// The hop the simulation put into the body's position (enemies::animate_crowd), in body units.
// Shots and bites are measured from there, so it stays; the picture takes it back out and gives
// the body the bounce its own legs earn.
fn simulated_bob(style: f32, phase: f32, go: f32) -> f32 {
    if style < 0.5 || style > 3.5 { return 0.0; }
    let g = sin(phase * TAU);
    if style > 1.5 && style < 2.5 { return max(sin(g * 2.0), 0.0) * 0.55 * go; }
    return (1.0 - abs(g)) * select(0.12, 0.20, style < 1.5) * go;
}

// A bite, 0..1: rearing back, the snap forward, the follow-through.
fn rear_back(b: f32) -> f32 { return smoothstep(0.0, 0.32, b) * (1.0 - smoothstep(0.34, 0.42, b)); }
fn snap_forward(b: f32) -> f32 { return smoothstep(0.34, 0.42, b) * (1.0 - smoothstep(0.50, 1.0, b)); }

fn pose(pos: vec3<f32>, nrm: vec3<f32>, uv: vec2<f32>, limb: vec4<f32>, a: Act, k: Kind, size: f32) -> Posed {
    var out: Posed;
    if a.state == BAKED {
        out.p = pos;
        out.n = nrm;
        return out;
    }
    let t = globals.time;
    let tag = which_limb(limb.w);
    let j = limb.xyz;
    let left = tag == 1u || tag == 3u || tag == 13u;
    let awake = a.state == ALIVE;
    let dizzy = a.state == STUNNED;
    let dead = a.state == DEAD;
    let helpless = dizzy || dead;
    let other = which_kind(limb.w) == SHAMBLER && other_way(a);
    let go = select(0.0, a.go, awake);
    let on = smoothstep(0.0, 0.2, go);
    let hovers = k.body.w < 0.5;
    let pivot = select(GROUND, 0.0, hovers);
    let sd = a.seed * TAU;

    // strides are whole per turn of the phase, or a foot would jump when it wraps
    let cadence = max(1.0, round(k.gait.x / size));
    let step = fract(a.phase * cadence);
    let beat = step * TAU;

    let rear = rear_back(a.bite);
    let snap = snap_forward(a.bite);
    let wound = a.heat * a.heat;
    let bright = smoothstep(0.05, 0.5, a.heat);

    // The waves everything below is made of. They are few and shared on purpose: this runs six
    // times a frame for every corner of every body, and some machines walk through all of a
    // switch whichever case they need.
    let stride = sin(beat) * on;
    let swing = select(-stride, stride, left);
    let bounce = cos(beat * 2.0) * on;
    let late = sin(beat * 2.0 - 1.2) * on;
    let mine = which_kind(limb.w);
    // (a garden gnome does not breathe)
    let life = select(1.0, 0.0, mine == GNOME);
    let breath = sin(t * 2.1 + sd) * life;
    let idle = sin(t * 1.7 + sd * 2.0 + select(1.4, 0.0, left) + j.x) * life;
    let slack = t * (2.6 + a.seed * 1.4) + sd * 3.0 + f32(tag) * 2.3;
    // (nobody has two of a boss, which is how to know one; and a house does not flinch, it winces)
    let flinch = a.hit * select(1.0, 0.22, k.skin.w <= 0.0);
    let limp = sin(slack);
    let limper = sin(slack * 0.7 + 1.0);

    // the body as a whole
    var lean = -k.body.x * go + rear * 0.42 - snap * 0.62 * (1.0 - 0.7 * a.bow) + wound * 0.20 + flinch * 0.30 + bounce * 0.05;
    var roll = stride * k.body.y + a.turn * 0.16 * go + sin(t * 61.0 + sd) * 0.02 * smoothstep(0.6, 1.0, a.heat);
    let twist = a.turn * 0.42;
    var tall = 1.0 - k.body.z * 0.5 * bounce + 0.018 * breath * (1.0 - on);
    tall += snap * 0.16 - rear * 0.16 - wound * 0.12 - flinch * 0.20;
    if hovers {
        roll += a.turn * 0.42 + breath * 0.10;
    }
    if mine == PINATA {
        // it has no knees and no idea: it goes like a rocking horse
        lean += 0.24 * stride;
    } else if mine == GNOME {
        // he bends down to you a little, and then rather a lot
        lean -= select(0.0, 0.10, (a.word & 7u) == 3u) + select(0.0, 0.24, (a.word & 7u) == 5u);
    }
    if dizzy {
        lean += cos(t * 4.6 + sd) * 0.17;
        roll += sin(t * 4.6 + sd) * 0.17;
        tall -= 0.05;
    }

    // ---- the limb about its joint: how far it turns about each axis, and what else it does
    var q = pos - j;
    var ang = vec3<f32>(0.0);
    var facing = nrm;
    // how much of the body's own motion a vertex is spared: a planted foot stays planted
    var planted = 0.0;

    switch tag {
        case 1u, 2u: { // legs
            if dead {
                ang = vec3<f32>(limper * 0.75, 0.0, limp * 0.35);
            } else {
                let w = clamp((j.y - pos.y) / max(j.y - GROUND, 0.05), 0.0, 1.0);
                let u = fract(step + select(0.5, 0.0, left) + j.z * k.limb.z);
                let f = foot(u, k.gait.y, STRIDE * k.gait.y / (cadence * size), k.gait.z);
                q += vec3<f32>(0.0, f.y, f.x) * w * on;
                planted = w * w * (3.0 - 2.0 * w);
            }
        }
        case 3u, 4u: { // arms, swinging against the legs; up as it rears, down as it bites
            ang.x = swing * k.limb.x + idle * 0.05 + rear * 0.75 - snap * 0.85 + wound * 0.35 + flinch * 0.4;
            if helpless {
                ang = vec3<f32>(limp * select(0.35, 0.95, dead) - select(0.6, 0.0, dead), 0.0, limper * 0.5);
            }
        }
        case 5u: { // jaw
            var open = 0.10 + 0.08 * breath + 0.10 * abs(stride) + rear * 0.95 - snap * 0.25 + wound * 0.55 + flinch * 0.35;
            // a lid that has nothing left to hide flaps as it runs
            if k.limb.y > 0.0 { open += 0.42 + 0.34 * abs(stride); }
            open = select(clamp(open, 0.0, 1.0), select(0.45, 0.80 + 0.12 * limp, dead), helpless);
            ang.x = k.limb.y * open;
            // (it hinges about this axis, so where along it the joint is says how far across the
            // other way round puts it)
            if other { q.x += j.x; }
        }
        case 6u: { // antennae, tails: bend more the further out, always a little late
            ang = vec3<f32>(0.30 * go + 0.34 * late + 0.10 * breath, -0.6 * a.turn, -0.75 * a.turn + 0.12 * idle - roll * 0.8);
            ang.x += rear * 0.7 - snap * 1.3 + flinch * 1.2 + wound * 0.3;
            if helpless { ang = vec3<f32>(limp, 0.0, limper) * 0.8; }
            ang *= length(q) * k.white.w;
            if other { ang.y += PI; }
        }
        case 7u: { // rotors
            ang.y = t * k.limb.w * select(1.0, 0.12, dead) + sd;
        }
        case 8u: { // wheels, a curled shell
            ang.x = -beat;
        }
        case 9u: { // drills
            ang.z = t * select(11.0, 1.0, helpless) + sd;
        }
        case 10u: { // the hammer between two bells
            ang.z = sin(t * 47.0 + sd) * select(0.10 + 0.42 * on + 0.5 * rear, 0.0, helpless);
        }
        case 11u: { // cheeks
            q *= 1.0 + wound * 0.75 - snap * 0.18 + 0.03 * breath + flinch * 0.15;
        }
        case 12u: { // speaker cones: with its feet, or with whatever it is still playing
            var thud = 0.5 + 0.5 * select(cos(t * 6.6 + sd), bounce, on > 0.5);
            thud *= thud * thud;
            q *= 1.0 + select(0.13 * thud + rear * 0.12, 0.0, dead);
        }
        case 13u, 14u: { // wings: a big soft beat, folded back in a dive
            // (held high: spread flat they would be a line from every side)
            var flap = sin(t * 13.0 + sd) * mix(0.42, 0.10, bright) + mix(0.42, 0.77, bright);
            if helpless { flap = 0.35 * limp - 0.35; }
            // the tip is later than the root
            flap *= select(1.0, -1.0, left) * (0.90 + 0.25 * length(q.xz));
            // about the line they grow from, which leans back (cast::WING_PITCH)
            ang = vec3<f32>(0.0, -0.813 * flap, 0.582 * flap);
        }
        case 15u: { // peeking over a shield (and when it is seeing stars it forgets to hide)
            let up = max(smoothstep(-0.7, 0.2, idle + 0.6 * breath) * (1.0 - flinch) * (1.0 - 0.6 * snap), f32(dizzy));
            q.y -= select(0.30 * (1.0 - up), 0.03, dead);
            q.x += 0.05 * limper;
        }
        case 16u: { // a cap that flips up
            ang.x = select(2.0 * smoothstep(0.02, 0.22, a.heat), 1.2 + 0.4 * limp, dead);
        }
        case 17u: { // drawn out by a wind-up, kicked back when it lets go (the joint is the travel)
            q = pos + j * (smoothstep(0.0, 0.9, a.heat) - 0.75 * snap);
        }
        case 18u: { // hanging: keeps plumb while the body leans, and swings after it
            ang = vec3<f32>(a.bow * (BOW.x - BOW.z) - lean + 0.10 * idle + 0.20 * late, 0.0, -roll - 0.45 * a.turn + 0.08 * breath);
        }
        case 19u: { // cloth of static: it ripples below the joint, and every band of it (the
            // joint's x) is a scan line that will not quite stay where it belongs
            let h = max(j.y - pos.y, 0.0);
            let wave = pos.x * 5.0 + pos.z * 4.0 + pos.y * 6.0;
            q.x += (0.10 * sin(wave + t * 4.3 + sd) + 0.30 * a.turn) * h;
            q.z += (0.30 * go + 0.08 * sin(wave * 0.8 - t * 3.6 + sd) - snap * 0.3) * h;
            q.y += 0.07 * sin(wave * 1.4 + t * 5.1) * h;
            let frame = floor(t * mix(12.0, 2.5, look.flash.w));
            let slip = hash(j.x * 7.3 + frame * 1.9 + sd) - 0.5;
            let torn = step(0.80, hash(frame * 0.37 + sd * 1.3)) + step(0.0, flinch - 0.1);
            q.x += slip * (0.035 + 0.30 * min(torn, 1.0) * step(0.22, abs(slip))) * (1.0 - 0.7 * look.flash.w);
        }
        case 20u: { // folded away until it is stunned or dead
            q *= select(0.0, 1.0, helpless);
            ang.x = sin(t * 13.0 + j.x * 17.0 + j.z * 23.0) * 0.5;
        }
        case 21u: { // a mouth that opens too far (the joint is how far)
            let w = 0.5 - 0.5 * clamp(uv.y - 4.0 * floor((uv.y + 2.0) / 4.0), -1.0, 1.0);
            let gape = select(smoothstep(0.0, 1.0, a.heat) * 0.72 + rear * 0.85 + snap, 0.9, dead);
            q = pos + j * w * clamp(gape, 0.0, 1.0);
        }
        case 22u: { // a gavel: up, and up, and down
            ang.x = swing * k.limb.x * 0.5 + idle * 0.04 + rear * 1.7 + smoothstep(0.0, 0.85, a.heat) * 2.3 - snap * 0.95 + flinch * 0.15;
            ang.x += a.bow;
            if helpless {
                ang = vec3<f32>(limp * select(0.3, 0.9, dead) - select(0.4, 0.0, dead), 0.0, limper * 0.5);
            }
        }
        case 23u: { // two eyes that came off different things
            let big = (j.x < 0.0) != other;
            q *= select(1.0, select(0.69, 1.45, j.x > 0.0), other) * select(1.0, 0.88 + 0.24 * a.seed2, big);
        }
        case 30u, 31u: { // the new neighbours' own (src/horde/neighbours.rs)
            let first = tag == 31u;
            if mine == SHROOM { // the half that opens: a clack at every hop, a gape for a bite
                ang.x = 0.09 * max(late, 0.0) + rear * 0.66 - snap * 0.06 + flinch * 0.42;
                if helpless { ang.x = select(0.30 + 0.20 * limp, 1.10 + 0.25 * limp, dead); }
            } else if mine == NODE { // the receiver, when there is somebody on the line
                let ring = max(wound, snap);
                q.y += 0.085 * abs(sin(t * 41.0)) * ring + 0.05 * snap;
                ang.z = 0.15 * sin(t * 33.0) * ring;
                if helpless { ang.z = 0.45 + 0.30 * limp; q.y += 0.12; }
            } else if mine == WISP { // whiskers: back in the wind, and out like a cat's before it fires
                var spread = 0.10 * idle + 0.06 * breath - 0.16 * go + 1.15 * bright + 0.05 * sin(t * 53.0) * wound - 0.5 * snap;
                if helpless { spread = 0.8 * limp; }
                ang = vec3<f32>(-j.y, j.x, 0.0) * spread * 4.6;
            } else if mine == VACUUM && first { // a neck like a snake in a basket's
                let h = clamp((pos.y - j.y) / HOSE, 0.0, 1.0);
                let suck = smoothstep(0.85, 1.0, a.heat);
                // (whatever it got goes down in lumps)
                let gulp = max(sin(h * 9.0 + t * 12.0), 0.0);
                q += outward(limb.w) * 0.060 * gulp * gulp * gulp * suck * (1.0 - h * h * h);
                ang = vec3<f32>(0.07 * sin(t * 1.3 - h * 2.4) - 0.40 * bright + rear * 0.45 - snap * 0.55 + flinch * 0.5, a.turn * 0.8, 0.17 * sin(t * 1.6 - h * 2.0) * (1.0 - 0.7 * bright));
                ang.x += 0.025 * sin(t * 47.0) * suck;
                if helpless { ang = vec3<f32>(limper * 0.8, 0.0, limp); }
                ang *= h;
            } else if mine == VACUUM { // and a bag, which hangs down behind until there is something in it
                let full = f32(a.word) / 127.0;
                let shake = 1.0 + 0.045 * sin(t * 17.0 + pos.y * 9.0) * smoothstep(0.85, 1.0, a.heat);
                q *= vec3<f32>(shake, 1.0, shake) * mix(vec3<f32>(0.60, 0.86, 0.60), vec3<f32>(1.62, 1.34, 1.62), full);
                ang = vec3<f32>(mix(1.05, 0.06, smoothstep(0.0, 0.45, full)) + 0.12 * late + 0.05 * breath, 0.0, 0.10 * stride);
                if helpless { ang = vec3<f32>(1.1 + 0.4 * limp, 0.0, limper * 0.6); }
            } else if mine == GNOME { // one pose at a time, and nobody has ever seen him change it
                let side = select(-1.0, 1.0, j.x > 0.0);
                switch a.word & 7u {
                    // his head on one side
                    case 1u: { ang = select(vec3<f32>(0.0, 0.0, 0.34), vec3<f32>(0.0), first); }
                    // a small wave, the hand beside his hat (his arm is all one piece: elbow out, and up)
                    case 2u: { ang = select(vec3<f32>(0.0, 0.0, -0.16), select(vec3<f32>(0.0), vec3<f32>(-1.734, 2.177, 2.667), j.x > 0.0), first); }
                    // hands at his sides, and forward for a better look
                    case 3u: { ang = select(vec3<f32>(-0.16, 0.0, 0.10), vec3<f32>(-1.05, -0.35 * side, 0.0), first); }
                    // oh, you did not see that, did you
                    case 4u: { ang = select(vec3<f32>(-0.06, 0.0, -0.24), vec3<f32>(0.72, 0.0, -0.10 * side), first); }
                    // there you are
                    case 5u: { ang = select(vec3<f32>(-0.30, 0.0, 0.0), vec3<f32>(0.62, 0.78 * side, 0.0), first); }
                    default: {}
                }
                if dead { ang = vec3<f32>(limp * 0.5, 0.0, limper * 0.4); }
            } else if mine == WINDUP { // the key: half a turn a stride, for it looks the same after half a turn
                let round = a.phase * 0.5 * TAU + a.heat * TAU * 2.0;
                q = mix(KEY * dot(q, KEY), q, cos(round)) + cross(KEY, q) * sin(round);
                facing = mix(KEY * dot(nrm, KEY), nrm, cos(round)) + cross(KEY, nrm) * sin(round);
                q.y += 0.03 * sin(t * 37.0) * wound;
            } else if first { // the arm that points
                ang = vec3<f32>(1.56 * smoothstep(0.0, 0.5, a.heat) + 0.05 * idle + rear * 0.8 + snap * 0.9 + flinch * 0.35, 0.0, -0.05 + 0.03 * breath);
                ang.z += 0.02 * sin(t * 43.0) * wound;
                if helpless { ang = vec3<f32>(limp * 0.7, 0.0, limper * 0.4 - 0.3); }
            } else { // her head, and the finger on its lips
                ang = vec3<f32>(-0.14 * bright - 0.10 * snap, a.turn * 0.6, 0.10 * sin(t * 0.9 + sd));
                if helpless { ang.z = 0.35 * limp; }
            }
        }
        default: {}
    }
    // (these two read the joint as a way to go, not as a point)
    var p = turn_about(q, ang) + select(j, vec3<f32>(0.0), tag == 17u || tag == 21u);
    var n = turn_about(facing, ang);

    if a.bow > 0.0 {
        // (how far up his spine a thing hangs: a limb by its joint, and what is stiff by the one it
        // was given for this; cloth and belly by themselves. Far out to the side is an arm)
        let high = select(pos.y, j.y, j.y > 0.0);
        let hold = select(0.0, a.bow * BOW.z, abs(j.x) > 0.4);
        let nod = a.bow * BOW.y * smoothstep(0.30, 0.50, high) * step(hold, 0.0);
        let over = -a.bow * BOW.x * smoothstep(-0.10, 0.08, high);
        let about = select(NAPE, vec3<f32>(0.0, 0.33, 0.0), hold > 0.0);
        p = tip(tip(p - about, nod + hold) + about - BELT, over) + BELT;
        n = tip(tip(n, nod + hold), over);
        // his knees come forward and apart
        let knee = 4.0 * planted * (1.0 - planted) * a.bow;
        p += vec3<f32>(sign(j.x) * 0.07 * knee, -BOW.w * a.bow * (1.0 - planted), -0.10 * knee);
    }

    if rigged(which_kind(limb.w)) {
        // (where it goes, it was put)
        out.p = p;
        out.n = normalize(n);
        return out;
    }

    // ---- the body about its feet
    p.y -= simulated_bob(k.body.w, a.phase, a.go);
    let free = 1.0 - planted;
    let s = mix(1.0, clamp(tall, 0.55, 1.5), free);
    let wide = 1.0 / sqrt(s);
    // and no two quite alike
    let girth = 1.0 + (a.seed - 0.5) * 0.16 * k.skin.w;
    let height = 1.0 + (a.seed2 - 0.5) * 0.15 * k.skin.w;
    let fit = vec3<f32>(wide * girth, s * height, wide * girth);
    var v = (p - vec3<f32>(0.0, pivot, 0.0)) * fit;
    var m = n / fit;
    if !dead {
        let up = clamp(v.y * 1.4 + select(0.0, 0.7, hovers), 0.0, 1.0);
        let whole = vec3<f32>(lean, twist * up, roll);
        v = mix(v, turn_about(v, whole), free);
        m = mix(m, turn_about(m, whole), free);
        v.y += k.gait.w * 0.5 * (on - bounce) * free;
    }

    if look.mode.z > 1.5 && !dead {
        // brrr
        v.x += 0.020 * sin(t * 71.0 + a.seed * 40.0) * clamp(v.y + 0.6, 0.0, 1.0);
    }

    out.p = vec3<f32>(v.x, v.y + pivot, v.z);
    out.n = normalize(m);
    return out;
}

// Nobody gets to stand in front of the lens. The horde comes up from behind Milo, which is where
// the camera is: a body nearer to it than a couple of times its own height is drawn smaller the
// nearer it is, so an elite the size of a shed never fills the picture (a boss may, nearly). Not
// in the shadow maps, whose view is a lamp's; and whoever is put together out of pieces stays in
// one (`bosses::rig` gives room for all of him). The Craterpillar's beads stay strung together for
// as long as they can: they fly right over the lens, and only what would be all of the picture
// draws itself in, about its middle.
fn give_room(p: vec3<f32>, kind: u32, size: f32, centre: vec3<f32>) -> vec3<f32> {
    if rigged(kind) { return p; }
    let bead = kind == BEAD;
    // (its own height: those two are twice as tall as anybody else of their size)
    let tall = kind == GNOME || kind == HERALD;
    let near = distance(view.world_position.xyz, centre) / (select(select(select(2.2, 1.4, kind >= BOSSES), 1.3, bead), 3.4, tall) * size);
    let feet = vec3<f32>(0.0, select(GROUND, 0.0, bead || look.kinds[kind].body.w < 0.5), 0.0);
    return feet + (p - feet) * clamp(near * sqrt(near), 0.35, 1.0);
}

fn body_size(world_from_local: mat4x4<f32>) -> f32 {
    return max(length(world_from_local[1].xyz), 0.01);
}

// How wide a porthole this one leaves him, and how much nearer to the lens than he is whatever is
// cut out for it has to be. In the crowd only the big ones do: a small one hides his knees, and is
// about to bite them. And only as far as such a one does stand in the line from the eye to him, so
// that the hole opens and shuts like an iris as they pass. A boss is not cut anywhere near him: what
// is coming down on him he has to see.
fn porthole(kind: u32, size: f32, centre: vec3<f32>) -> vec2<f32> {
    if him.w <= 0.0 { return vec2<f32>(0.0); }
    // (the Hand shuts all of it in, and the lens stands outside its fingers as often as not: the thicker they
    // are, the more is left to him of what he stands on, or he would be hit by what he cannot see)
    if kind == HAND { return vec2<f32>(him.w * clamp(1.10 * size, 1.0, 3.0), 3.0); }
    if kind >= BOSSES { return vec2<f32>(him.w, 3.0); }
    let to = him.xyz - view.world_position.xyz;
    let v = centre - view.world_position.xyz;
    let nearer = length(to) - dot(v, normalize(to));
    let aside = abs(dot(v, normalize(cross(to, centre))));
    return vec2<f32>(him.w * smoothstep(1.30, 1.55, size) * smoothstep(0.0, 0.45, nearer)
        * (1.0 - smoothstep(0.50 * size, 0.65 * size + 0.45, aside)), 0.0);
}

// Is this in it? A cone from the eye to him, as is cut in an arch (scenery.wgsl).
fn hides_him(p: vec3<f32>, hole: vec2<f32>) -> bool {
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    // (that is the sun, drawing a shadow map: it has nobody to look for)
    return false;
#else
    let to = him.xyz - view.world_position.xyz;
    let far = max(length(to), 0.01);
    let v = p - view.world_position.xyz;
    let t = dot(v, to) / far;
    return t < far - hole.y && length(v - to * (t / far)) < hole.x * t;
#endif
}

#ifdef PREPASS_PIPELINE

// By the locations that bevy_pbr::prepass_io has them at.
struct PrepassOut {
    @invariant @builtin(position) position: vec4<f32>,
#ifdef VERTEX_UVS_A
    @location(0) uv: vec2<f32>,
#endif
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
    @location(2) world_normal: vec3<f32>,
#endif
    @location(4) world_position: vec4<f32>,
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    @location(6) unclipped_depth: f32,
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    @location(7) instance_index: u32,
#endif
#ifdef VERTEX_COLORS
    @location(8) color: vec4<f32>,
#endif
    // the porthole
    @location(9) @interpolate(flat) hole: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> PrepassOut {
    var out: PrepassOut;
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    let kind = which_kind(v.limb.w);
    let act = unrounded(decode(mesh_functions::get_tag(v.instance_index), kind), kind, world_from_local);
    let size = body_size(world_from_local);
    var posed = pose(v.position, v.normal, v.uv, v.limb, act, look.kinds[kind], size);
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
    posed.p = give_room(posed.p, kind, size, world_from_local[3].xyz);
#endif
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(posed.p, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
#endif
#ifdef VERTEX_UVS_A
    out.uv = v.uv;
#endif
#ifdef NORMAL_PREPASS_OR_DEFERRED_PREPASS
    // These normals are only for the ink. A body a few dozen pixels tall would be all crease
    // lines, so as it gets small its normals ease toward a plain ball's: the outline stays and
    // the scribble inside it goes.
    let centre = world_from_local[3].xyz;
    let away = max(distance(view.world_position.xyz, centre), 0.1);
    let tall_px = size * view.clip_from_view[1][1] * 0.5 * view.viewport.w / away;
    let small = 1.0 - smoothstep(22.0, 64.0, tall_px);
    let n = mesh_functions::mesh_normal_local_to_world(posed.n, v.instance_index);
    out.world_normal = normalize(mix(n, normalize(out.world_position.xyz - centre + view.world_from_view[2].xyz * 0.6 * size), small * 0.85));
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
#ifdef VERTEX_COLORS
    out.color = v.color;
#endif
    out.hole = porthole(kind, size, world_from_local[3].xyz);
    return out;
}

#ifdef PREPASS_FRAGMENT
// (the ink reads this, so a hole has to be cut in it too)
@fragment
fn fragment(in: PrepassOut) -> prepass_io::FragmentOutput {
    if hides_him(in.world_position.xyz, in.hole) { discard; }
    var out: prepass_io::FragmentOutput;
#ifdef NORMAL_PREPASS
    // (the last number: somebody made it. See scenery.wgsl)
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + 0.5, 1.0);
#endif
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif
    return out;
}
#else
// (what one can see through asks for a stage like this when it casts its shadow, and nothing of it)
@fragment
fn fragment() {}
#endif

#else // the main pass

// The scene colour that this world's grade and the ACES curve will turn into `c` (linear), which
// is `toon::scene_color` again: what has to be the same on the Moon at noon and on Mars at
// midnight is not left to the exposure.
fn on_screen(c: vec3<f32>) -> vec3<f32> {
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    let l = dot(c, luma);
    let odt = mat3x3<f32>(0.643038, 0.059269, 0.005962, 0.311187, 0.931436, 0.063929, 0.045775, 0.009295, 0.930118);
    let rrt = mat3x3<f32>(1.764741, -0.147028, -0.036337, -0.675778, 1.160252, -0.162436, -0.088963, -0.013224, 1.198773);
    let f = clamp(odt * (l + (c - l) / view.color_grading.post_saturation), vec3<f32>(0.0), vec3<f32>(0.96));
    let q = 0.0245786 - 0.4329510 * f;
    let k = 1.0 - 0.983729 * f;
    let r = (sqrt(q * q + 4.0 * k * (0.000090537 + 0.238081 * f)) - q) / (2.0 * k);
    let v = max(rrt * r, vec3<f32>(0.0)) / exp2(view.color_grading.exposure);
    let lv = dot(v, luma);
    var x = v;
    for (var i = 0; i < 4; i++) {
        let level = (x.r + x.g + x.b) / 3.0;
        let mid = clamp((level - 0.2) * 5.0 + 0.5, 0.0, 1.0);
        let high = clamp((level - 0.7) * 5.0 + 0.5, 0.0, 1.0);
        let sat = 0.85 * (1.0 - mid) + 1.05 * max(mid - high, 0.0) + high;
        x = max(lv + (v - lv) / sat, vec3<f32>(0.0));
    }
    return x;
}

#ifdef EDGE_LIGHT

// ---- the light round an elite (horde::EdgeLight). Its body is drawn inside itself inside
// itself, innermost first (`Body::edge_mesh`), and a pixel belongs to the first shell that
// reaches it: each writes down that it was there, a hair nearer than the world it lies on. The
// innermost is the body as it stands, which draws nothing and keeps the pixel, so the light is
// only ever round the outside and no arm in front of a belly is ringed with wire.

struct Glow {
    @builtin(position) position: vec4<f32>,
    // colour in the scene, as much of it as there is, and cover: one for a whole shell
    @location(0) @interpolate(flat) lit: vec4<f32>,
    // which shell; its individual; which tear its picture is in (0 none); metres to a unit
    @location(1) @interpolate(flat) what: vec4<f32>,
    // where on the body, and how strongly the light runs in veins there
    @location(2) place: vec4<f32>,
    // the porthole in that body
    @location(3) @interpolate(flat) hole: vec2<f32>,
}

struct Lit {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// A Glitched elite is a bad signal, and now and then its picture comes apart for a few frames.
// Not on every beat, nor two of them together: a metronome is a good signal.
fn tear(a: Act, t: f32) -> f32 {
    let clock = t * 0.80 + (a.seed + f32(a.aura) * 0.377) * 9.0;
    let beat = hash(floor(clock));
    return select(0.0, beat + 0.01, fract(clock) < 0.13 && beat < 0.45) * (1.0 - look.flash.w);
}

@vertex
fn vertex(v: Vertex) -> Glow {
    var out: Glow;
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    let kind = which_kind(v.limb.w);
    let act = unrounded(decode(mesh_functions::get_tag(v.instance_index), kind), kind, world_from_local);
    let size = body_size(world_from_local);
    let centre = world_from_local[3].xyz;
    let t = globals.time;
    let shell = round(v.color.a);
    let torn = tear(act, t);
    out.what = vec4<f32>(shell, act.seed, torn, size);
    out.hole = porthole(kind, size, centre);
    let copy = shell > 9.5;
    if copy && torn == 0.0 {
        // nothing is coming apart: every corner of it in one point is nothing at all
        out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    var posed = pose(v.position, outward(v.limb.w), v.uv, v.limb, act, look.kinds[kind], size);
    posed.p = give_room(posed.p, kind, size, centre);
    // it breathes, slowly, and no two in step
    let breath = 0.5 + 0.5 * sin(t * 2.3 + act.seed * TAU);
    if !copy {
        // in 720ths of the picture, like the ink: as wide from across the planet as from here,
        // but never a cloud with a dot in it, nor a hair round a face up against the lens
        let away = distance(view.world_position.xyz, centre);
        let line = 2.0 * away / (view.clip_from_view[1][1] * 720.0 * size);
        posed.p += posed.n * shell * clamp(1.67 * line, 0.0067, 0.050) * (0.86 + 0.22 * breath);
    }
    var at = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(posed.p, 1.0)).xyz;
    let aura = look.aura[min(act.aura, 9u)];
    let heart = look.heart[min(act.aura, 9u)];
    out.place = vec4<f32>(posed.p, heart.w * step(shell, 5.5));
    if copy {
        // the two halves of a picture that has lost its lock: blue one way, pink the other
        let jump = hash(floor(t * 20.0) + act.seed * 31.0);
        let far = (0.12 + 0.20 * jump) * size * select(1.0, -0.8, shell > 10.5);
        at += view.world_from_view[0].xyz * far;
        out.lit = vec4<f32>(on_screen(select(vec3<f32>(0.02, 0.16, 0.90), vec3<f32>(0.80, 0.04, 0.34), shell > 10.5) * 0.85), 0.85);
    } else {
        // hot where it leaves the body, then its own colour for as long as that will hold (by day it
        // has the whole sky against it), then nothing
        let k = (shell - 1.0) / 8.0;
        // (a dark heart is a wider one, or the light would eat it)
        let c = mix(heart.rgb, aura.rgb, smoothstep(0.0, 0.30, k - 0.40 * heart.w));
        let cover = pow(1.0 - smoothstep(0.15, 1.20, k), 1.0 / aura.a) * (0.86 + 0.14 * breath);
        // (thinned before the curve, not after it: half of a bright gold's scene colour is orange)
        out.lit = vec4<f32>(on_screen(c * cover) * (1.0 + 0.5 * (1.0 - k)), cover);
    }
    out.position = position_world_to_clip(at);
    return out;
}

@fragment
fn fragment(in: Glow) -> Lit {
    var out: Lit;
#ifdef DEPTH_PREPASS
    let behind = prepass_utils::prepass_depth(in.position, 0u);
#else
    let behind = 0.0;
#endif
    let shell = in.what.x;
    if hides_him(position_ndc_to_world(frag_coord_to_ndc(in.position)), in.hole) { discard; }
    if shell < 0.5 {
        out.color = vec4<f32>(0.0);
        out.depth = max(behind, in.position.z) * 1.0004;
        return out;
    }
    // whoever stands well in front of it stands in front of its light (depth is the near plane
    // over the distance, all the way to the sky's nothing)
    let near = view.clip_from_view[3][2];
    if near / max(behind, 1.0e-9) < near / in.position.z - 0.35 * in.what.w { discard; }
    var lit = in.lit;
    let t = globals.time;
    let torn = in.what.z;
    if torn > 0.0 {
        // whole slices of the picture jump sideways, light and all, cut dead level
        let slice = floor(in.place.y * 5.5 + torn * 37.0);
        let gone = hash(slice * 3.7 + floor(t * 14.0) + torn * 91.0) > 0.52;
        if gone != (shell > 9.5) { discard; }
        if gone && fract(in.position.y * 180.0 / view.viewport.w) > 0.66 { discard; }
    }
    if in.place.w > 0.0 {
        // black, with the colour running in it
        let run = sin(dot(in.place.xyz, vec3<f32>(9.0, 13.0, 7.0)) - t * 3.1 + 2.2 * sin(in.place.y * 6.0 + t * 1.3 + in.what.y * 9.0));
        let vein = smoothstep(0.30, 0.55, run);
        lit = vec4<f32>(mix(lit.rgb, on_screen(vec3<f32>(1.0, 0.62, 0.10)) * 1.2, vein), 1.0);
    }
    // (it takes more of the daylight away than it gives back: orange over pale blue ground is
    // pink, and this is a colour that has to be read)
    out.color = vec4<f32>(lit.rgb, pow(lit.a, 0.70));
    out.depth = max(behind * 1.0001, 1.0e-8);
    return out;
}

#else // a body

struct Out {
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // rgb paint, a = height in the model
    @location(5) color: vec4<f32>,
    @location(6) @interpolate(flat) instance_index: u32,
    // kind, tag
    @location(8) @interpolate(flat) who: vec2<u32>,
    // the porthole
    @location(9) @interpolate(flat) hole: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    var out: Out;
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    let kind = which_kind(v.limb.w);
    let tag = mesh_functions::get_tag(v.instance_index);
    let act = unrounded(decode(tag, kind), kind, world_from_local);
    let size = body_size(world_from_local);
    var posed = pose(v.position, v.normal, v.uv, v.limb, act, look.kinds[kind], size);
    posed.p = give_room(posed.p, kind, size, world_from_local[3].xyz);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(posed.p, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(posed.n, v.instance_index);
    out.uv = v.uv;
    // so much of a turn round the colour wheel (ten degrees for the commonest), so much lighter or
    // darker: a crowd, not a stamp
    let vary = look.kinds[kind].skin.w;
    let hue = a_little(act.seed) * select(0.75, 1.35, kind == SHAMBLER) * vary;
    let grey = vec3<f32>(0.57735);
    let paint = v.color.rgb * cos(hue) + cross(grey, v.color.rgb) * sin(hue) + grey * dot(grey, v.color.rgb) * (1.0 - cos(hue));
    out.color = vec4<f32>(max(paint, vec3<f32>(0.0)) * (1.0 + a_little(act.seed2) * vary), v.position.y);
    out.instance_index = v.instance_index;
    out.who = vec2<u32>(kind, tag);
    out.hole = porthole(kind, size, world_from_local[3].xyz);
    return out;
}

fn a_little(x: f32) -> f32 { return (fract(x * 7.31) - 0.5) * 0.26; }

// ---- what is drawn on it. `uv` is the part's own face coordinates, -1..1, with the part's
// number in x and a parameter in y, each four units a step (horde::Part).

const EYE: i32 = 1;
const LENS: i32 = 2;
const CLOCK: i32 = 3;
const SNOW: i32 = 4;
const HOLE: i32 = 5;
const GLASS: i32 = 6;
const LAMPS: i32 = 7;
const HOT: i32 = 8;
const BULB: i32 = 9;
const SPEAKER: i32 = 10;
const EDGE: i32 = 11;
const VISOR: i32 = 12;
const SHINE: i32 = 13;
const NEST: i32 = 14;
const MACHINE: i32 = 15;
const MAW: i32 = 16;
const GNOME_FACE: i32 = 17;
const SPECS: i32 = 18;
const FRINGE: i32 = 19;

struct Paint {
    base: vec3<f32>,
    // light of its own, in display terms (1 is white, above that it blooms)
    glow: vec3<f32>,
    gloss: f32,
    // how much of it is DANGER, which is a colour on the screen and not a paint: the sun may not
    // wash it out, nor the night dim it, or it would be a different warning in every light
    hot: f32,
    // 1 where a face is drawn: what must stay readable whatever else falls on the body
    face: f32,
}

fn plain(c: vec3<f32>) -> Paint { return Paint(c, vec3<f32>(0.0), 0.62, 0.0, 0.0); }

// Alarm, as the eyes show it: it is there or it is not, for halfway from white to red is pink.
fn alarmed(a: Act) -> f32 {
    return smoothstep(0.30, 0.46, max(rear_back(a.bite) + 0.7 * snap_forward(a.bite), smoothstep(0.02, 0.4, a.heat)));
}

const INK: vec3<f32> = vec3<f32>(0.012, 0.010, 0.022);

// 1 inside, 0 outside, with an edge one pixel wide
fn inside(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }

fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return distance(p, a + (b - a) * h);
}

fn turned(p: vec2<f32>, a: f32) -> vec2<f32> {
    return vec2<f32>(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
}

// Two crossed strokes, for the dead.
fn cross_mark(q: vec2<f32>, r: f32, thick: f32) -> f32 {
    return min(segment(q, vec2(-r, -r), vec2(r, r)), segment(q, vec2(-r, r), vec2(r, -r))) - thick;
}

fn spiral(q: vec2<f32>, t: f32) -> f32 {
    let r = length(q);
    return abs(fract(r * 2.2 - atan2(q.y, q.x) / TAU + t) - 0.5) / 2.2 - 0.09;
}

// Shut for a blink every few seconds, never two of them together.
fn blink(a: Act, t: f32) -> f32 {
    let c = t * (0.23 + 0.17 * a.seed2) + a.seed * 13.0;
    let f = fract(c);
    let twice = select(0.0, 1.0 - smoothstep(0.0, 0.022, abs(f - 0.12)), hash(floor(c)) > 0.6);
    return max(1.0 - smoothstep(0.0, 0.026, abs(f - 0.05)), twice);
}

// Eyes lead and the body follows: they are already on you while it is still turning.
fn gaze(a: Act, t: f32) -> vec2<f32> {
    let glance = hash(floor(t * 0.7 + a.seed * 31.0) + a.seed * 57.0);
    let idle = select(0.0, (glance - 0.5) * 6.0, abs(glance - 0.5) < 0.09);
    return vec2<f32>(clamp(-a.turn * 0.9 + idle * (1.0 - abs(a.turn)), -0.8, 0.8), -0.10 + 0.25 * snap_forward(a.bite) - 0.28 * a.bow);
}

// Above 0 is behind the lid: down from the top, slanted by its temper.
fn lid_line(q: vec2<f32>, inner: f32, shut: f32, k: Kind) -> f32 {
    return q.y - (1.0 - 2.05 * clamp(shut, 0.0, 1.0)) + q.x * inner * k.eye.y;
}

fn eye(q: vec2<f32>, inner: f32, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(k.white.rgb);
    o.gloss = 0.25;
    o.face = 1.0;
    let alarm = alarmed(a);
    let white = k.white.rgb;
    // far off, an eye is one bright dot: the pupil and the ring would only grey it
    let near = 1.0 - smoothstep(0.22, 0.65, w);
    let r = length(q);
    var c = white;
    var lit = 1.0;
    if a.state == DEAD {
        let x = inside(cross_mark(q, 0.46, 0.17), w);
        o.base = mix(vec3<f32>(0.46, 0.46, 0.50), INK, max(x, inside(0.86 - r, w)));
        o.glow = vec3<f32>(0.0);
        return o;
    }
    if a.state == STUNNED {
        let x = inside(spiral(q, t * 0.9), w);
        o.base = mix(white, INK, max(x, inside(0.88 - r, w)) * near);
        o.glow = white * k.eye.w * 0.6 * (1.0 - x * near);
        return o;
    }
    let look_at = gaze(a, t) * (0.92 - k.eye.z);
    let pupil = k.eye.z * (1.0 + (a.seed2 - 0.5) * 0.35) * (1.0 - 0.35 * alarm);
    let d = length(q - look_at) - pupil;
    let dark = inside(d, w) * near;
    c = mix(c, INK, dark);
    lit *= 1.0 - dark;
    // the catch-light rides with the pupil, always up on the same side
    let spark = inside(length(q - look_at - vec2<f32>(-0.36, 0.38) * pupil) - pupil * 0.30, w) * near;
    c = mix(c, vec3<f32>(1.0), spark);
    lit = max(lit, spark);
    // the lid comes down from above, slanted by its temper, and all the way in a blink
    let shut = max(k.eye.x + (a.seed - 0.5) * 0.16, blink(a, t)) + a.hit * 0.5 - 0.3 * alarm;
    let lid = lid_line(q, inner, shut, k);
    let under = inside(-lid, w);
    c = mix(c, k.skin.rgb, under);
    lit *= 1.0 - under;
    let crease = inside(abs(lid) - 0.055, w) * near;
    c = mix(c, INK, crease);
    // its own ink ring: the outline pass only sees shapes, not paint
    let ring = inside(0.88 - r, w) * near;
    c = mix(c, INK, ring);
    lit *= 1.0 - max(crease, ring);
    o.base = c;
    o.glow = white * lit * k.eye.w;
    o.hot = alarm * lit * (1.0 - spark);
    return o;
}

// A camera's eye: an iris that closes down as it finds you, and burns as it fires.
fn lens(q: vec2<f32>, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(INK);
    o.gloss = 0.08;
    o.face = 1.0;
    let near = 1.0 - smoothstep(0.30, 0.8, w);
    let r = length(q);
    if a.state == DEAD {
        let x = inside(cross_mark(q, 0.42, 0.13), w);
        o.base = mix(vec3<f32>(0.05, 0.05, 0.07), vec3<f32>(0.34, 0.34, 0.38), x);
        o.glow = vec3<f32>(0.0);
        return o;
    }
    let hot = smoothstep(0.0, 0.85, max(a.heat, rear_back(a.bite)));
    let tint = k.white.rgb;
    let at = gaze(a, t) * 0.30;
    let c = length(q - at);
    if a.state == STUNNED {
        let x = inside(spiral(q, t * 0.9), w);
        o.base = tint * x;
        o.glow = tint * x * k.eye.w;
        return o;
    }
    let shut = blink(a, t) * (1.0 - hot);
    let iris = mix(0.62, 0.34, hot);
    let ring = inside(abs(c - iris) - 0.09, w) * (1.0 - shut);
    let core = inside(c - mix(k.eye.z, 0.26, hot), w) * (1.0 - shut);
    // blades between the two
    let blades = 0.5 + 0.5 * cos(atan2(q.y - at.y, q.x - at.x) * 6.0 + hot * 3.0);
    let glass = mix(vec3<f32>(0.018, 0.016, 0.040), tint * 0.22, inside(c - iris, w) * (0.4 + 0.6 * blades));
    o.base = mix(glass, tint, max(ring, core));
    let rim = inside(0.90 - r, w) * near;
    o.base = mix(o.base, INK, rim);
    o.glow = tint * (ring * 0.8 + core * 1.4) * k.eye.w;
    // it heats from the middle: the pupil first, the iris with it, and then the whole eye is lit
    let filled = inside(c - iris, w) * smoothstep(0.35, 1.0, hot) * (0.35 + 0.35 * blades);
    o.hot = smoothstep(0.02, 0.22, hot) * max(max(ring, core), filled) * (1.0 - rim);
    let spark = inside(length(q - vec2<f32>(-0.36, 0.42)) - 0.13, w);
    o.base = mix(o.base, vec3<f32>(1.0), spark);
    o.glow += spark * 0.5;
    o.hot *= 1.0 - spark;
    return o;
}

// The Sprinter's dial: ten past ten makes a furious pair of brows. Its hands and hours are
// painted with the stuff that glows in the dark.
fn clock(q: vec2<f32>, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(vec3<f32>(0.93, 0.88, 0.72));
    o.gloss = 0.5;
    o.face = 1.0;
    let near = 1.0 - smoothstep(0.10, 0.34, w);
    let r = length(q);
    let alarm = alarmed(a);
    let lume = k.white.rgb;
    var c = o.base;
    var glow = lume * 0.20 * k.eye.w;
    // the hours
    let ang = atan2(q.x, q.y);
    let hour = abs(fract(ang / TAU * 12.0 + 0.5) - 0.5) / 12.0 * TAU * r;
    let tick = inside(max(hour - 0.035, abs(r - 0.83) - 0.075), w) * near;
    c = mix(c, INK, tick);
    let m = vec2<f32>(abs(q.x), q.y);
    let shake = select(0.0, 0.03 * sin(t * 45.0 + a.seed * 9.0), a.go > 0.0);
    let brow_in = vec2<f32>(0.03, 0.00 - 0.05 * alarm);
    let brow_out = vec2<f32>(0.64, 0.42 + shake + 0.10 * alarm);
    if a.state == DEAD || a.state == STUNNED {
        let e = m - vec2<f32>(0.36, 0.06);
        var x = inside(cross_mark(e, 0.17, 0.065), w);
        if a.state == STUNNED { x = inside(length(e) - 0.28, w) * inside(spiral(e * 3.2, t * 0.9) / 3.2, w); }
        c = mix(c, INK, x);
        let mouth = inside(length((q - vec2<f32>(0.0, -0.46)) * vec2<f32>(1.0, 0.8)) - 0.16, w);
        o.base = mix(c, INK, mouth);
        o.glow = glow * select(0.7, 0.0, a.state == DEAD) * (1.0 - x);
        return o;
    }
    // eyes, cut off by the brows
    let e = m - vec2<f32>(0.36, 0.02);
    let along = (brow_out - brow_in) / length(brow_out - brow_in);
    let above = dot(m - brow_in, vec2<f32>(-along.y, along.x));
    let white = inside(max(length(e) - 0.29, above), w);
    let gz = gaze(a, t) * 0.12;
    let ew = vec2<f32>(q.x - sign(q.x) * 0.36, q.y);
    let pupil = inside(max(length(ew - gz) - 0.130, above), w);
    let rim = inside(max(abs(length(e) - 0.29) - 0.035, above), w);
    c = mix(c, vec3<f32>(1.0), white);
    glow = mix(glow, lume * 0.9 * k.eye.w, white);
    let dark = max(pupil, rim) * near;
    c = mix(c, INK, dark);
    glow *= 1.0 - dark;
    o.hot = alarm * white * (1.0 - dark);
    // the hands
    let hands = inside(segment(m, brow_in, brow_out) - mix(0.115, 0.055, clamp((m.x - 0.03) / 0.61, 0.0, 1.0)), w);
    c = mix(c, INK, hands);
    glow *= 1.0 - hands;
    o.hot *= 1.0 - hands;
    // gritted teeth, and then a yell
    let yell = clamp(alarm * 1.2 + 0.12 * a.go, 0.0, 1.0);
    let mq = q - vec2<f32>(0.0, -0.50);
    let box = max(abs(mq.x) - mix(0.34, 0.27, yell), abs(mq.y) - mix(0.085, 0.24, yell));
    let mouth = inside(box - 0.03, w);
    let zig = abs(fract(mq.x * 4.6) - 0.5) * 0.24 - 0.06;
    let teeth = inside(max(box, -(abs(mq.y - zig * (1.0 - yell)) - mix(0.012, 0.15, yell))), w);
    c = mix(c, INK, mouth);
    c = mix(c, vec3<f32>(0.95, 0.93, 0.86), teeth * mouth);
    glow *= 1.0 - mouth;
    o.base = c;
    o.glow = glow;
    return o;
}

// Television snow, in cells that keep their size on screen: a hole cut in the world.
fn static_snow(frag: vec2<f32>, world_up: f32, a: Act, t: f32) -> f32 {
    let cell = max(2.0, view.viewport.w / 300.0);
    let calm = look.flash.w;
    let frame = floor(t * mix(16.0, 4.0, calm)) + a.seed * 91.0;
    let g = floor(frag / cell);
    var n = hash(g.x * 1.31 + g.y * 57.7 + frame * 13.7);
    // dashes, not dots: a scan line smears sideways
    n = mix(n, hash(floor(g.x * 0.34) * 3.1 + g.y * 91.3 + frame * 7.1), 0.45);
    // the picture rolls
    let bar = fract(world_up * 0.55 - t * 0.42 + a.seed);
    n = n * mix(0.72, 1.0, smoothstep(0.0, 0.22, bar)) + 0.26 * (1.0 - smoothstep(0.0, 0.10, bar));
    return mix(n, 0.5, calm * 0.55);
}

// Where in one of the two holes in its face a place is (under 1 is inside), dragged down at the
// outside.
fn socket(q: vec2<f32>, half: vec2<f32>) -> vec2<f32> {
    let s = select(-1.0, 1.0, q.x > 0.0);
    let d = q - vec2<f32>(0.43 * s, 0.20);
    return vec2<f32>(d.x + 0.24 * s * d.y, d.y) / half;
}

// The pilot, seen through the glass: a ball of a head that stays level while the saucer tips.
fn pilot(world: vec3<f32>, normal: vec3<f32>, to_eye: vec3<f32>, instance: u32, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(INK);
    o.gloss = 0.05;
    o.face = 1.0;
    let m = mesh_functions::get_world_from_local(instance);
    let s2 = dot(m[1].xyz, m[1].xyz);
    let to_local = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    let p = to_local * (world - m[3].xyz) / s2;
    let d = -normalize(to_local * to_eye);
    let n = normalize(to_local * normal);
    // the head, and the collar it sulks in
    let duck = a.hit * 0.05 + 0.012 * sin(t * 2.0 + a.seed * 9.0);
    let c = vec3<f32>(0.0, 0.265 - duck, 0.0);
    let rad = 0.235;
    let oc = p - c;
    let b = dot(oc, d);
    let h = b * b - dot(oc, oc) + rad * rad;
    // smoked glass where there is nobody
    var base = mix(vec3<f32>(0.03, 0.05, 0.10), vec3<f32>(0.10, 0.22, 0.30), clamp(p.y * 1.6 - 0.1, 0.0, 1.0));
    var glow = vec3<f32>(0.0);
    if h > 0.0 {
        let hit = p + d * (-b - sqrt(h));
        let hn = (hit - c) / rad;
        // turn the face with the eyes
        let f = turn_about(hn, vec3<f32>(0.0, -a.turn * 0.9, 0.0));
        let shade = 0.62 + 0.38 * smoothstep(-0.2, 0.1, dot(hn, normalize(vec3<f32>(-0.4, 0.8, -0.4))));
        base = k.skin.rgb * shade;
        if f.z < 0.1 {
            let q = f.xy;
            let ew = max(w, 0.02);
            let e = vec2<f32>(abs(q.x) - 0.36, q.y - 0.10);
            let gz = gaze(a, t) * 0.12;
            let white = k.white.rgb;
            // heavy lids; they lift only to shoot
            let lid = e.y - mix(-0.02, 0.22, smoothstep(0.05, 0.4, a.heat)) + (abs(q.x) - 0.36) * -0.35;
            if a.state == DEAD {
                base = mix(base, INK, inside(cross_mark(e, 0.15, 0.06), ew));
            } else if a.state == STUNNED {
                // wide awake for once, and seeing stars
                let ball = inside(length(e) - 0.30, ew);
                let x = ball * inside(spiral(e * 3.0, t * 0.9) / 3.0, ew);
                base = mix(mix(base, INK, inside(length(e) - 0.35, ew)), white, ball);
                base = mix(base, INK, x);
                glow = white * ball * (1.0 - x) * k.eye.w;
            } else {
                let ball = inside(max(length(e) - 0.27, lid), ew);
                base = mix(base, INK, inside(max(length(e) - 0.32, lid - 0.05), ew));
                base = mix(base, white, ball);
                let pu = inside(max(length(vec2<f32>(q.x - sign(q.x) * 0.36, q.y - 0.04) - gz) - 0.12, lid), ew);
                base = mix(base, INK, pu);
                glow = white * ball * (1.0 - pu) * k.eye.w;
                o.hot = alarmed(a) * ball * (1.0 - pu);
            }
            // and he is not pleased
            let frown = abs(length(q - vec2<f32>(0.0, -0.72)) - 0.26) - 0.045;
            base = mix(base, INK, inside(max(frown, -0.60 - q.y), ew));
        }
    }
    // the glass: a hard window of light up on one side, a thin one opposite
    let g = vec2<f32>(dot(n, normalize(vec3<f32>(-0.75, 0.0, -0.45))), n.y);
    let pane = inside(max(abs(g.x - 0.52) - 0.13, abs(g.y - 0.55) - 0.20), 0.03);
    base = mix(base, vec3<f32>(0.92, 0.98, 1.0), pane * 0.85);
    o.hot *= 1.0 - pane;
    let rim = smoothstep(0.55, 0.95, 1.0 - abs(dot(n, d)));
    base = mix(base, vec3<f32>(0.62, 0.92, 1.0), rim * 0.55);
    o.base = base;
    o.glow = glow + vec3<f32>(0.10, 0.30, 0.36) * rim * k.eye.w * select(1.0, 0.0, a.state == DEAD);
    return o;
}

// ---- the new neighbours' own pictures (src/horde/neighbours.rs)

// A nesting doll, painted by the same patient hand in three sizes: and each time the smile came
// out a little wider.
fn doll_face(q: vec2<f32>, skin: vec3<f32>, size: f32, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(skin);
    o.gloss = 0.22;
    o.face = 1.0;
    let near = 1.0 - smoothstep(0.14, 0.42, w);
    let alarm = alarmed(a);
    let grin = clamp((1.95 - size) / 1.05, 0.0, 1.0);
    let m = vec2<f32>(abs(q.x), q.y);
    var c = skin;
    c = mix(c, vec3<f32>(0.90, 0.16, 0.20), 0.8 * inside(length(m - vec2<f32>(0.62, -0.26)) - 0.17, w + 0.05));
    // hair in two wings from a parting, and a curl on each cheek
    let hair = min(length((m - vec2<f32>(0.56, 1.02)) * vec2<f32>(0.86, 1.0)) - 0.60, length(m - vec2<f32>(0.93, 0.10)) - 0.17);
    c = mix(c, vec3<f32>(0.105, 0.030, 0.022), inside(hair, w));
    // eyes that were painted open
    let e = m - vec2<f32>(0.36, 0.06);
    let look = gaze(a, t) * vec2<f32>(0.10, 0.07);
    let ball = length(e * vec2<f32>(1.12, 0.94)) - 0.235;
    let pupil = length(vec2<f32>(q.x - sign(q.x) * 0.36, q.y - 0.06) - look) - 0.135 * (1.0 - 0.3 * alarm);
    let shut = blink(a, t);
    let lid = e.y - 0.26 + 0.52 * shut;
    var white = inside(max(ball, lid), w);
    var dark = inside(max(pupil, lid), w);
    // three lashes, and a line over them
    let lash = min(segment(e, vec2(0.13, 0.17), vec2(0.27, 0.30)), min(segment(e, vec2(0.02, 0.24), vec2(0.06, 0.38)), segment(e, vec2(0.20, 0.07), vec2(0.36, 0.13)))) - 0.026;
    let rim = max(abs(ball) - 0.032, -0.05 - e.y);
    var line = inside(min(rim, lash), w) * near;
    if a.state == DEAD {
        white = 0.0;
        dark = inside(cross_mark(e, 0.17, 0.055), w);
        line = 0.0;
    } else if a.state == STUNNED {
        white = inside(ball, w);
        dark = white * inside(spiral(vec2<f32>(q.x - sign(q.x) * 0.36, e.y) * 3.4, t * 0.9) / 3.4, w);
    }
    c = mix(c, k.white.rgb, white);
    c = mix(c, INK, max(dark, line));
    let spark = inside(length(vec2<f32>(q.x - sign(q.x) * 0.36, q.y - 0.06) - look - vec2<f32>(-0.05, 0.06)) - 0.042, w) * near * f32(a.state == ALIVE) * (1.0 - shut);
    c = mix(c, vec3<f32>(1.0), spark);
    o.hot = alarm * white * (1.0 - max(dark, line)) * (1.0 - spark);
    // the smile: a rosebud, a smile, and all of its teeth
    let wide = mix(0.17, 0.60, grin);
    let sag = mix(0.075, 0.33, grin);
    let x = q.x / wide;
    let curve = -0.58 + sag * x * x;
    let lips = max(abs(q.y - curve) - mix(0.055, 0.035, grin), abs(q.x) - wide);
    let open = smoothstep(0.35, 0.75, grin);
    let mouth = max(max(curve - q.y, q.y + 0.58 - sag * 0.98), abs(q.x) - wide);
    let teeth = inside(mouth, w) * open;
    let gap = inside(min(abs(fract(q.x * 6.5) - 0.5) / 6.5 - 0.010, abs(q.y + 0.58 - sag * 0.60) - 0.012), w) * near;
    c = mix(c, vec3<f32>(0.62, 0.030, 0.050), inside(lips, w));
    c = mix(c, mix(vec3<f32>(0.96, 0.92, 0.82), INK, gap), teeth);
    c = mix(c, INK, inside(max(abs(mouth) - 0.030, abs(q.x) - wide - 0.03), w) * open * near);
    // it is a little way in, behind glass
    let deep = smoothstep(1.02, 0.84, length(q));
    c *= mix(0.30, 1.0, deep);
    o.base = c;
    // (there is a night light in there)
    o.glow = c * (0.20 + 0.42 * white) * k.eye.w * select(1.0, 0.0, a.state == DEAD);
    return o;
}

// A row of flowers round her lower half: -1..1 is once round, and as wide as the band is high.
fn flowers(q: vec2<f32>, lacquer: vec3<f32>, w: f32) -> vec3<f32> {
    let i = floor((q.x * 0.5 + 0.5) * 7.0);
    let p = vec2<f32>((fract((q.x * 0.5 + 0.5) * 7.0) - 0.5) * 0.40, q.y * 0.1175);
    let e = max(w * 0.1175, 0.0015);
    let r = length(p);
    let petals = r - 0.058 - 0.022 * cos(atan2(p.y, p.x) * 5.0 - 1.5708);
    let b = vec2<f32>(abs(p.x) - 0.128, p.y - sign(p.x) * (p.x - sign(p.x) * 0.128) * 0.5);
    let leaf = length(b * vec2<f32>(1.0, 2.2)) - 0.056;
    var c = mix(lacquer, vec3<f32>(0.20, 0.62, 0.24), inside(leaf, e));
    c = mix(c, select(vec3<f32>(1.0, 0.86, 0.60), vec3<f32>(0.92, 0.17, 0.30), fract(i * 0.5) > 0.2), inside(petals, e));
    c = mix(c, vec3<f32>(0.90, 0.46, 0.05), inside(r - 0.026, e));
    // gold above and below, a hair wide
    return mix(c, vec3<f32>(0.86, 0.45, 0.06), inside(abs(abs(q.y) - 0.90) - 0.075, w));
}

// Seven strokes to a digit, as far as they are lit (0..99; the unlit ones are a shadow on the glass).
fn digits(q: vec2<f32>, n: u32, w: f32) -> f32 {
    let tens = q.x < 0.0;
    let d = select(n % 10u, (n / 10u) % 10u, tens);
    var lit = array<u32, 10>(0x3Fu, 0x06u, 0x5Bu, 0x4Fu, 0x66u, 0x6Du, 0x7Du, 0x07u, 0x7Fu, 0x6Fu);
    var p = (q - vec2<f32>(select(0.44, -0.44, tens), 0.0)) / 0.31;
    p.x -= 0.10 * p.y;
    var on = 9.0;
    let m = vec2<f32>(abs(p.x), p.y);
    let bits = lit[d];
    // (across: top, middle, bottom; then down each side)
    if (bits & 1u) != 0u { on = min(on, segment(p, vec2(-0.44, 1.0), vec2(0.44, 1.0))); }
    if (bits & 64u) != 0u { on = min(on, segment(p, vec2(-0.44, 0.0), vec2(0.44, 0.0))); }
    if (bits & 8u) != 0u { on = min(on, segment(p, vec2(-0.44, -1.0), vec2(0.44, -1.0))); }
    let above = select(2u, 32u, p.x < 0.0);
    let below = select(4u, 16u, p.x < 0.0);
    if (bits & above) != 0u { on = min(on, segment(m, vec2(0.56, 0.14), vec2(0.56, 0.86))); }
    if (bits & below) != 0u { on = min(on, segment(m, vec2(0.56, -0.86), vec2(0.56, -0.14))); }
    return inside(on - 0.15, w / 0.31);
}

// An answering machine: what is behind its window, how many there are, and the one light.
fn machine(face: vec2<f32>, what: i32, own: vec3<f32>, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(own);
    // (a picture is drawn for whoever is reading it)
    let q = vec2<f32>(-face.x, face.y);
    let life = select(1.0, 0.0, a.state == DEAD);
    let near = max(smoothstep(0.02, 0.5, a.heat), snap_forward(a.bite));
    if what == 2 {
        // it is the one thing you see from across a crater
        let pulse = 0.30 + 0.30 * smoothstep(-0.2, 0.6, sin(t * 2.6));
        o.base = look.danger.rgb * 0.25;
        o.gloss = 0.1;
        o.hot = max(pulse, near);
        o.glow = look.danger.rgb * near * 0.8 * life;
        return o;
    }
    o.gloss = 0.12;
    if what == 1 {
        let n = digits(q, a.word, w);
        o.base = mix(own * 0.35, k.white.rgb, n);
        o.glow = k.white.rgb * n * mix(0.85, 1.7, near) * life + own * 0.12 * life;
        return o;
    }
    o.face = 1.0;
    // a cassette: a cream shell, a stripe on its label, and the dark slot its two reels look out of
    let shell = max(abs(q.x) - 0.93, abs(q.y) - 0.345);
    var c = mix(vec3<f32>(0.020, 0.018, 0.032), vec3<f32>(0.62, 0.55, 0.40), inside(shell, w));
    c = mix(c, vec3<f32>(0.09, 0.36, 0.42), inside(max(abs(q.x) - 0.86, abs(q.y - 0.255) - 0.038), w));
    let slot = segment(q, vec2<f32>(-0.50, -0.045), vec2<f32>(0.50, -0.045)) - 0.225;
    c = mix(c, INK, inside(slot, w));
    let e = vec2<f32>(abs(q.x) - 0.47, q.y + 0.045);
    let r = length(e);
    // (they stand still while it listens, and look at you)
    let spin = t * 2.3 * sign(q.x);
    let teeth = 0.030 * smoothstep(0.1, 0.5, cos((atan2(e.y, e.x) + spin) * 6.0));
    let alarm = smoothstep(0.02, 0.4, a.heat);
    var white = inside(abs(r - 0.150) - 0.055 + 0.0 * teeth, w);
    white = max(white, inside(max(r - 0.12, 0.070 - teeth * 1.6 - r), w));
    let hub = inside(length(e - gaze(a, t) * vec2<f32>(sign(q.x) * 0.05, 0.05)) - 0.072, w) * alarm;
    white = max(white * (1.0 - hub), 0.0);
    if a.state == DEAD { white = inside(cross_mark(e, 0.13, 0.045), w); }
    if a.state == STUNNED { white = inside(r - 0.20, w) * (1.0 - inside(spiral(e * 4.0, t * 0.9) / 4.0, w)); }
    c = mix(c, vec3<f32>(0.95, 0.93, 0.86), white);
    o.base = c;
    o.hot = alarm * white;
    o.glow = (c * 0.30 + k.white.rgb * white * 0.55) * k.eye.w * life;
    return o;
}

// Down a vacuum cleaner: dark, and while it breathes all the dust of a world running down it.
fn maw(q: vec2<f32>, own: vec3<f32>, w: f32, a: Act, t: f32) -> Paint {
    var o = plain(own * 0.4);
    o.gloss = 0.9;
    let p = q * vec2<f32>(1.0, 2.6);
    let r = length(p) + 0.02;
    let run = sin(atan2(p.y, p.x) * 3.0 - 6.0 * log(r) - t * 13.0);
    let dust = smoothstep(0.35, 0.9, run) * smoothstep(0.12, 0.55, r) * smoothstep(0.80, 1.0, a.heat);
    o.base = mix(o.base, vec3<f32>(0.62, 0.56, 0.52), dust * 0.75);
    o.glow = vec3<f32>(0.20, 0.17, 0.16) * dust;
    return o;
}

// A garden gnome's eyes and his smile. Nothing in them moves while you are looking.
fn gnome(q: vec2<f32>, what: i32, own: vec3<f32>, w: f32, a: Act, k: Kind) -> Paint {
    var o = plain(own);
    o.gloss = 0.2;
    o.face = 1.0;
    let near = 1.0 - smoothstep(0.20, 0.6, w);
    let keen = (a.word & 7u) == 5u;
    if what == 1 {
        // teeth, and more of them than there were
        let wide = select(0.70, 0.95, keen);
        let sag = select(0.40, 0.62, keen);
        let curve = -0.42 + sag * q.x * q.x / (wide * wide);
        let mouth = max(max(curve - q.y, q.y + 0.42 - sag), abs(q.x) - wide);
        let teeth = inside(max(mouth + 0.05, q.y * -1.0 - 0.42 + sag * 0.42), w);
        let gap = inside(abs(fract(q.x * 4.5) - 0.5) / 4.5 - 0.014, w) * near;
        o.base = mix(own, vec3<f32>(0.17, 0.018, 0.022), inside(mouth, w));
        o.base = mix(o.base, mix(vec3<f32>(0.90, 0.86, 0.74), vec3<f32>(0.10, 0.05, 0.04), gap), teeth);
        o.glow = vec3<f32>(0.90, 0.86, 0.74) * teeth * (1.0 - gap) * select(0.02, 0.16, keen);
        return o;
    }
    let r = length(q);
    if a.state == DEAD {
        o.base = mix(vec3<f32>(0.5), INK, max(inside(cross_mark(q, 0.44, 0.15), w), inside(0.88 - r, w)));
        return o;
    }
    // painted blue once, looking at whoever stands in front of him
    let look = vec2<f32>(-a.turn * 0.42, -0.16);
    let d = length(q - look);
    var c = k.white.rgb;
    c = mix(c, vec3<f32>(0.05, 0.22, 0.50), inside(d - 0.50, w));
    c = mix(c, INK, inside(d - 0.28, w) * near);
    // merry: the cheeks push up from below, and a brow like a sill
    let merry = q.y + 0.62 - 0.30 * q.x * q.x;
    let sill = 0.60 - 0.18 * q.x * q.x - q.y;
    c = mix(c, vec3<f32>(0.80, 0.36, 0.24), inside(min(merry, sill), w));
    c = mix(c, INK, inside(min(abs(merry), abs(sill)) - 0.06, w) * near);
    c = mix(c, INK, inside(0.86 - r, w) * near);
    let spark = inside(length(q - look - vec2<f32>(-0.17, 0.20)) - 0.16, w);
    o.base = mix(c, vec3<f32>(1.0), spark);
    // two points of light, which is all there is of him at night
    o.glow = vec3<f32>(1.0, 0.95, 0.82) * (spark * 1.1 + 0.05) * k.eye.w;
    return o;
}

// The day gets to him from the feet up, and what it has touched is stone (he is still smiling).
fn stoned(paint: Paint, y: f32, at: vec3<f32>, much: f32) -> Paint {
    var o = paint;
    let grain = hash(dot(floor(at * 9.0), vec3<f32>(1.0, 57.0, 113.0)));
    let line = mix(-0.80, 1.95, much) + 0.07 * sin(at.x * 5.0 + at.z * 7.0);
    let gone = 1.0 - smoothstep(-0.02, 0.02, y - line);
    let tone = 0.42 + 0.75 * sqrt(clamp(dot(o.base, vec3<f32>(0.30, 0.55, 0.15)), 0.0, 1.0));
    let stone = vec3<f32>(0.300, 0.292, 0.300) * tone * (0.86 + 0.28 * grain);
    o.base = mix(o.base, stone, gone);
    let edge = (1.0 - smoothstep(0.0, 0.10, abs(y - line))) * step(much, 0.97);
    o.glow = o.glow * (1.0 - gone) + vec3<f32>(1.0, 0.62, 0.24) * edge * 0.9;
    o.gloss = mix(o.gloss, 0.92, gone);
    o.hot *= 1.0 - gone;
    return o;
}

// Spectacles with nothing on: and the lips behind that finger.
fn specs(q: vec2<f32>, what: i32, own: vec3<f32>, frag: vec2<f32>, up: f32, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(own);
    o.gloss = 0.15;
    o.face = 1.0;
    if what == 1 {
        o.gloss = 0.6;
        o.base = mix(own, vec3<f32>(0.20, 0.030, 0.060), inside(length(q * vec2<f32>(1.0, 1.5)) - 0.62, w));
        return o;
    }
    let near = 1.0 - smoothstep(0.35, 0.9, w);
    let r = length(q);
    let n = smoothstep(0.34, 0.72, static_snow(frag, up, a, t));
    var c = own * mix(0.18, 1.0, n);
    var lit = mix(0.20, 1.0, n);
    if a.state == DEAD {
        let x = inside(cross_mark(q, 0.44, 0.13), w);
        c = mix(vec3<f32>(0.03), own, x);
        lit = x * 0.4;
    } else if a.state == STUNNED {
        let x = inside(spiral(q, t * 0.9), w);
        c = own * x;
        lit = x;
    }
    // light on the glass, and a black rim
    let shine = inside(max(abs(q.x + 0.34 - 0.5 * q.y) - 0.09, abs(q.y - 0.1) - 0.50), w) * 0.7;
    let rim = inside(0.80 - r, w);
    c = mix(mix(c, vec3<f32>(1.0), shine), INK, rim);
    o.base = c * 0.4;
    o.glow = own * lit * (1.0 - rim) * k.eye.w * 0.95;
    o.hot = alarmed(a) * (1.0 - rim) * (1.0 - 0.6 * n);
    return o;
}

// Paper fringe, row over row, and never two the same colour one above the other.
fn fringe(q: vec2<f32>, w: f32, a: Act, t: f32) -> Paint {
    var o = plain(vec3<f32>(1.0));
    o.gloss = 0.85;
    let metres = q * 0.95;
    let e = w * 0.95;
    let near = 1.0 - smoothstep(0.008, 0.030, e);
    // each strip hangs a little further or less far than the one beside it
    let strip = metres.x / 0.034;
    let y = metres.y / 0.082 + 20.0;
    let rag = (hash(floor(strip) * 3.7 + floor(y) * 17.0) - 0.5) * 0.42 * near;
    let flutter = 0.12 * sin(t * 21.0 + strip) * a.hit * near;
    let row = floor(y + rag + flutter);
    let f = fract(y + rag + flutter);
    var paper = array<vec3<f32>, 5>(vec3(0.94, 0.10, 0.30), vec3(1.0, 0.62, 0.08), vec3(0.11, 0.78, 0.38), vec3(0.13, 0.46, 0.98), vec3(0.96, 0.92, 0.84));
    var c = paper[u32(row) % 5u];
    // tucked in under the row above, and curling up at the tips
    c *= mix(1.0, 0.52, smoothstep(0.55, 1.0, f));
    c = mix(c, vec3<f32>(1.0), 0.22 * smoothstep(0.35, 0.0, f));
    let cut = abs(fract(strip) - 0.5);
    c *= mix(1.0, 0.45, smoothstep(0.36, 0.48, cut) * smoothstep(0.95, 0.5, f) * near);
    o.base = c;
    o.glow = c * (0.16 + 0.05 * sin(t * 2.2 + metres.y * 5.0)) * select(1.0, 0.0, a.state == DEAD);
    return o;
}

// What somebody drew on its muzzle with a felt pen.
fn muzzle(q: vec2<f32>, own: vec3<f32>, w: f32, a: Act) -> Paint {
    var o = plain(own);
    o.face = 1.0;
    let nose = length((vec2<f32>(abs(q.x) - 0.40, q.y - 0.26)) * vec2<f32>(1.0, 0.75)) - 0.13;
    let gone = select(1.0, -1.0, a.state == DEAD);
    let smile = max(abs(q.y + 0.40 - gone * (0.42 * q.x * q.x - 0.10)) - 0.060, abs(q.x) - 0.74);
    let dimple = length(vec2<f32>(abs(q.x) - 0.74, q.y + 0.40 - gone * 0.13)) - 0.10;
    o.base = mix(own, vec3<f32>(0.10, 0.03, 0.16), inside(min(nose, min(smile, dimple)), w));
    o.glow = o.base * 0.16 * select(1.0, 0.0, a.state == DEAD);
    return o;
}

// ---- the Craterpillar's helmets

// Something different inside every helmet of the Craterpillar.
fn visor(face: vec2<f32>, what: i32, w: f32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(INK);
    o.gloss = 0.07;
    o.face = 1.0;
    // +x is ITS right hand; a picture is drawn for whoever is looking in
    let q = select(face, vec2<f32>(-face.x, face.y), what > 0);
    let r = length(q);
    let tt = t + f32(what) * 1.7;
    var base = mix(vec3<f32>(0.020, 0.022, 0.050), vec3<f32>(0.06, 0.08, 0.15), clamp(0.5 - q.y * 0.5, 0.0, 1.0));
    var glow = vec3<f32>(0.0);
    let life = select(1.0, 0.0, a.state == DEAD);
    var ink = vec3<f32>(1.0);
    var shape = 0.0;
    var hole = 0.0;
    switch what {
        case 0: { // two eyes, awake, and what it thinks of you
            let alarm = alarmed(a);
            let e = vec2<f32>(abs(q.x) - 0.37, q.y - 0.10);
            let shut = max(k.eye.x, blink(a, t)) + a.hit * 0.4;
            let lid = e.y - 0.30 + 0.62 * shut - e.x * (k.eye.y + 0.35 * alarm);
            shape = inside(max(length(e * vec2<f32>(1.0, 0.86)) - 0.29, lid), w);
            hole = inside(length(vec2<f32>(q.x - sign(q.x) * 0.37, q.y - 0.06) - gaze(a, t) * 0.14) - k.eye.z * 0.36, w);
            if a.state == STUNNED {
                shape = inside(length(e) - 0.29, w);
                hole = inside(spiral(vec2<f32>(q.x - sign(q.x) * 0.37, q.y - 0.10) * 3.2, t * 0.9) / 3.2, w);
            }
            // a grin that is all teeth once it means it
            let mq = q - vec2<f32>(0.0, -0.48 + 0.22 * q.x * q.x);
            let mouth = max(abs(mq.x) - 0.40, abs(mq.y) - mix(0.035, 0.15, alarm));
            let bite = inside(abs(mq.y) - 0.012, w) + inside(abs(fract(mq.x * 6.0) - 0.5) / 6.0 - 0.008, w);
            shape = max(shape, inside(mouth, w));
            hole = max(hole, clamp(bite, 0.0, 1.0) * inside(mouth, w) * alarm);
            ink = k.white.rgb;
            o.hot = alarm;
        }
        case 1: { // a goldfish
            let x = q.x + 0.38 * sin(tt * 0.9);
            let way = sign(cos(tt * 0.9));
            let f = vec2<f32>(x * way, q.y - 0.08 * sin(tt * 2.3));
            let body = length(f * vec2<f32>(1.0, 1.7)) - 0.36;
            let tail = max(abs(f.y) - (f.x - 0.26) * 0.8, max(f.x - 0.66, 0.26 - f.x));
            shape = inside(min(body, tail), w);
            hole = inside(length(f - vec2<f32>(-0.20, 0.05)) - 0.055, w);
            ink = vec3<f32>(1.0, 0.72, 0.20);
        }
        case 2: { // a cactus, waving
            let f = turned(q + vec2<f32>(0.0, 0.55), 0.10 * sin(tt * 1.6));
            let stem = segment(f, vec2<f32>(0.0, -0.3), vec2<f32>(0.0, 0.85)) - 0.17;
            let arm = min(segment(f, vec2<f32>(0.0, 0.35), vec2<f32>(0.40, 0.42)), segment(f, vec2<f32>(0.40, 0.42), vec2<f32>(0.42, 0.75))) - 0.10;
            let arm2 = min(segment(f, vec2<f32>(0.0, 0.15), vec2<f32>(-0.38, 0.20)), segment(f, vec2<f32>(-0.38, 0.20), vec2<f32>(-0.40, 0.48))) - 0.10;
            shape = inside(min(stem, min(arm, arm2)), w);
            hole = inside(length(vec2<f32>(abs(f.x) - 0.08, f.y - 0.70)) - 0.035, w);
            ink = vec3<f32>(0.42, 0.95, 0.50);
        }
        case 3: { // the grin of whoever was wearing it
            let e = vec2<f32>(abs(q.x) - 0.32, q.y - 0.22);
            let skull = min(length((q - vec2<f32>(0.0, 0.10)) * vec2<f32>(1.0, 1.05)) - 0.66, max(abs(q.x) - 0.36, abs(q.y + 0.48) - 0.26));
            shape = inside(skull, w);
            let bar = max(abs(fract(q.x * 5.0) - 0.5) * 0.2 - 0.02, abs(q.y + 0.52) - 0.16);
            hole = inside(min(min(length(e) - 0.19, length(q - vec2<f32>(0.0, -0.08)) - 0.07), bar), w);
            ink = vec3<f32>(0.90, 0.92, 0.88);
        }
        case 4: { // a night light, still on
            let f = q + vec2<f32>(0.0, 0.18);
            let flick = 1.0 + 0.10 * sin(tt * 9.0) + 0.06 * sin(tt * 23.0);
            let flame = length(vec2<f32>(f.x, max(f.y, f.y * 0.55 / flick))) - 0.30;
            shape = inside(flame, w);
            hole = 0.6 * inside(length(f * vec2<f32>(1.0, 0.8) + vec2<f32>(0.0, 0.10)) - 0.13, w);
            ink = vec3<f32>(0.45, 0.80, 1.0);
        }
        case 5: { // a sock
            let leg = max(abs(q.x + 0.10) - 0.20, abs(q.y - 0.20) - 0.50);
            let toe = segment(q, vec2<f32>(0.0, -0.36), vec2<f32>(0.34, -0.42)) - 0.21;
            shape = inside(min(leg - 0.03, toe), w);
            hole = 0.75 * inside(max(leg, abs(fract(q.y * 3.2) - 0.5) * 0.31 - 0.07), w);
            ink = vec3<f32>(1.0, 0.55, 0.75);
        }
        case 6: { // asleep in there
            let e = vec2<f32>(abs(q.x) - 0.34, q.y - 0.02);
            shape = inside(max(abs(length(e) - 0.20) - 0.05, e.y), w);
            let z = q - vec2<f32>(0.34, 0.40 + 0.10 * sin(tt));
            let zed = min(min(segment(z, vec2(-0.12, 0.13), vec2(0.12, 0.13)), segment(z, vec2(0.12, 0.13), vec2(-0.12, -0.13))), segment(z, vec2(-0.12, -0.13), vec2(0.12, -0.13)));
            shape = max(shape, inside(zed - 0.035, w));
            ink = vec3<f32>(0.70, 0.80, 1.0);
        }
        default: { // only the static answers
            let frame = floor(t * mix(14.0, 4.0, look.flash.w));
            shape = step(0.52, hash(floor(q.x * 7.0) * 3.1 + floor(q.y * 11.0) * 17.3 + frame * 5.7)) * inside(r - 0.86, w);
            ink = vec3<f32>(0.66, 0.74, 0.90);
        }
    }
    shape *= 1.0 - hole;
    if a.state == DEAD {
        shape = inside(cross_mark(q, 0.40, 0.11), w);
        ink = vec3<f32>(0.4);
        o.hot = 0.0;
    }
    o.hot *= shape;
    base = mix(base, ink, shape * 0.9);
    glow = (glow + ink * shape * 0.75 * k.eye.w) * life;
    let spark = inside(length((q - vec2<f32>(-0.45, 0.50)) * vec2<f32>(0.7, 1.4)) - 0.16, w);
    o.base = mix(base, vec3<f32>(1.0), spark * 0.9);
    o.glow = glow;
    return o;
}

// ---- what only a body in pieces has (bosses::rig, horde::figures)

const TELE: i32 = 20;
const BOOTH: i32 = 21;
const DOLL: i32 = 22;
const PRINT: i32 = 23;
const TREAD: i32 = 24;
const OWN: i32 = 25;

fn box_edge(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

// A test picture: squares, and a circle with everything in it that a set needs to see to know that
// it is still a set.
fn test_card(p: vec2<f32>, w: f32) -> vec3<f32> {
    let cell = abs(fract(p * 3.0) - 0.5) / 3.0;
    let grid = inside(0.150 - max(cell.x, cell.y), w);
    var c = mix(vec3<f32>(0.10, 0.13, 0.20), vec3<f32>(0.62, 0.70, 0.80), grid);
    let r = length(p);
    var disc: vec3<f32>;
    if p.y > 0.10 {
        // white, yellow, cyan, green, magenta, red, blue: three switches, counted down
        let n = 7u - u32(clamp(floor((p.x + 0.84) / 1.68 * 7.0), 0.0, 6.0));
        disc = vec3<f32>(f32((n >> 1u) & 1u), f32((n >> 2u) & 1u), f32(n & 1u)) * 0.78 + 0.08;
    } else if p.y > -0.20 {
        let fine = select(4.5, 9.0, p.x > 0.0);
        disc = vec3<f32>(mix(0.04, 0.92, smoothstep(0.5 - w * fine, 0.5 + w * fine, abs(fract(p.x * fine) - 0.5) * 2.0)));
    } else {
        disc = vec3<f32>(clamp(floor((p.x + 0.84) / 1.68 * 6.0), 0.0, 5.0) / 5.0) * 0.92;
    }
    c = mix(c, disc, inside(r - 0.84, w));
    c = mix(c, vec3<f32>(0.95), inside(abs(r - 0.84) - 0.030, w));
    // and the cross in the middle of it, which from a way off is the pupil of an eye
    c = mix(c, vec3<f32>(0.02), inside(r - 0.27, w));
    c = mix(c, vec3<f32>(0.95), inside(abs(r - 0.27) - 0.022, w));
    let cross = min(box_edge(p, vec2<f32>(0.014, 0.17)), box_edge(p, vec2<f32>(0.17, 0.014)));
    return mix(c, vec3<f32>(0.95), inside(cross, w));
}

// Four beats across the screen, three small ones and the one that counts: how near a place is to
// the line, and whether it is on that last one. (Only the beat it is nearest to is looked at. Going
// round all four was a loop that Microsoft's old compiler could not get out of, and then there is
// no horde at all.)
fn heart_line(p: vec2<f32>) -> vec2<f32> {
    let i = clamp(floor((p.x + 0.96) / 0.48), 0.0, 3.0);
    let counts = step(2.5, i);
    let h = mix(0.34, 0.80, counts);
    let q = vec2<f32>(p.x + 0.72 - 0.48 * i, p.y);
    let down = vec2<f32>(-0.07, -0.16);
    let top = vec2<f32>(0.0, h);
    let low = vec2<f32>(0.07, -0.42 * h);
    let beat = min(min(segment(q, vec2<f32>(-0.13, 0.0), down), segment(q, down, top)), min(segment(q, top, low), segment(q, low, vec2<f32>(0.13, 0.0))));
    let between = max(abs(p.y), step(abs(q.x), 0.13) * 9.0);
    return vec2<f32>(min(beat, between), counts * step(beat, between));
}

// A telephone, and it is for you: under nought is on it.
fn telephone(p: vec2<f32>, shake: f32) -> f32 {
    let r = turned(p - vec2<f32>(0.0, 0.34 + abs(shake) * 0.10), shake * 0.22);
    let bow = vec2<f32>(r.x, r.y + 0.42 * r.x * r.x);
    let receiver = min(segment(bow, vec2<f32>(-0.44, 0.06), vec2<f32>(0.44, 0.06)) - 0.105, box_edge(vec2<f32>(abs(bow.x) - 0.50, bow.y + 0.02), vec2<f32>(0.10, 0.09)) - 0.07);
    let b = p + vec2<f32>(0.0, 0.34);
    let body = max(abs(b.x) - mix(0.60, 0.26, smoothstep(-0.30, 0.34, b.y)), abs(b.y) - 0.30) - 0.05;
    let fork = max(abs(abs(p.x) - 0.20) - 0.045, abs(p.y - 0.10) - 0.13);
    let dial = length(b - vec2<f32>(0.0, -0.02)) - 0.17;
    return min(min(receiver, fork), max(body, -max(dial, 0.105 - length(b - vec2<f32>(0.0, -0.02)))));
}

// Where he comes from, as it looks from here.
fn home(p: vec2<f32>, w: f32, t: f32) -> vec3<f32> {
    let r = length(p) / 0.62;
    let star = step(0.985, hash(floor(p.x * 17.0) * 3.1 + floor(p.y * 17.0) * 41.7));
    var c = vec3<f32>(0.010, 0.014, 0.035) + star * 0.75;
    let z = sqrt(max(1.0 - r * r, 0.0));
    let turn = p.x / 0.62 * (1.0 + 0.35 * r * r) + t * 0.05;
    let y = p.y / 0.62;
    let land = sin(turn * 4.1 + 1.6 * sin(y * 3.7 + 0.6)) + 0.8 * sin(y * 5.3 + turn * 2.3 + 2.0);
    let cloud = sin(turn * 6.0 + y * 9.0 + 2.2 * sin(turn * 3.0 - y * 4.0)) * 0.5 + 0.5;
    var ball = mix(vec3<f32>(0.05, 0.26, 0.72), vec3<f32>(0.20, 0.56, 0.26), smoothstep(0.35, 0.60, land));
    ball = mix(ball, vec3<f32>(0.95), smoothstep(0.62, 0.85, cloud));
    ball *= 0.18 + 0.95 * smoothstep(-0.25, 0.75, dot(vec3<f32>(p / 0.62, z), normalize(vec3<f32>(-0.55, 0.45, 0.65))));
    c = mix(c, ball, inside((r - 1.0) * 0.62, w));
    return c + vec3<f32>(0.16, 0.42, 0.95) * exp(-abs(r - 1.0) * 7.0) * 0.55;
}

// The small television that is a face. Its number says what is on, and how well it comes in
// (`bosses::rig::picture`).
fn tele(face: vec2<f32>, w0: f32, a: Act, t: f32) -> Paint {
    var o = plain(INK);
    o.gloss = 0.06;
    o.face = 1.0;
    let calm = look.flash.w;
    let code = u32(round(a.own * 127.0));
    let what = code >> 4u;
    let bad = 1.0 - f32(code & 15u) / 15.0;
    // (+x is ITS right hand; a picture is drawn for whoever is looking in)
    let q = vec2<f32>(-face.x, face.y);
    let glass = inside(box_edge(q, vec2<f32>(0.74)) - 0.20, w0);
    if what == 5u || a.state == DEAD || a.state == BAKED {
        // off: the last of it is a dot in the middle
        o.base = mix(INK, vec3<f32>(0.035, 0.045, 0.050), glass);
        let dot_ = select(0.0, 1.0 - smoothstep(0.02, 0.09, length(q * vec2<f32>(0.6, 1.0))), what == 5u) * (1.0 - bad);
        o.glow = vec3<f32>(0.7, 0.85, 1.0) * dot_;
        return o;
    }
    let w = max(w0, 0.006);
    // what the air does to it: lines that slip, slices that jump, a picture that rolls, snow
    let frame = floor(t * mix(15.0, 3.0, calm));
    let line = floor((q.y + 1.0) * 26.0);
    let slice = floor((q.y + 1.0) * 4.0 + hash(frame) * 3.0);
    let torn = step(1.02 - 0.42 * bad, hash(slice * 7.1 + frame * 1.7));
    var p = q / 0.94;
    p.x += (hash(line * 3.7 + frame * 11.3) - 0.5) * bad * 0.09 + (hash(slice * 2.3 + frame) - 0.5) * torn * 0.7 * bad;
    let roll = fract(t * 0.21) * smoothstep(0.55, 0.85, bad) * f32(what <= 1u);
    p.y = 2.0 * fract((p.y + 1.0) * 0.5 + roll) - 1.0;
    let grain = hash(floor(q.x * 30.0) * 1.7 + line * 57.3 + frame * 13.1);
    let snow = mix(grain, 0.45, calm * 0.6) * mix(0.65, 1.0, hash(line * 0.7 + frame * 3.3));
    var c = vec3<f32>(0.0);
    var hot = 0.0;
    switch what {
        case 0u: { c = test_card(p, w); }
        case 2u: {
            // the pen goes across once in four beats, and what it drew fades behind it
            let at = heart_line(p * vec2<f32>(1.0, 1.15) + vec2<f32>(0.0, 0.10));
            let behind = fract((a.phase * 2.0 - 1.0 - p.x) * 0.5);
            let pen = inside(at.x - 0.045, w * 1.5);
            let glow = exp(-at.x * 9.0) * 0.30;
            let old = mix(1.0, 0.26, smoothstep(0.0, 0.85, behind));
            let grid = inside(0.120 - max(abs(fract(p.x * 4.0) - 0.5), abs(fract(p.y * 4.0) - 0.5)) / 4.0, w);
            c = vec3<f32>(0.010, 0.050, 0.060) + vec3<f32>(0.02, 0.10, 0.11) * grid;
            hot = (pen + glow) * at.y * old;
            c += vec3<f32>(0.45, 1.0, 0.80) * (pen + glow) * old * (1.0 - at.y);
        }
        case 3u: {
            // twice, and a breath, and twice again
            let bell = fract(t * 0.25) * 4.0;
            let rings = step(bell, 1.0) * step(0.18, fract(bell * 2.0)) * (1.0 - 0.7 * calm);
            let on = inside(telephone(p, rings * sin(t * 46.0) * 0.7), w);
            c = mix(vec3<f32>(0.020, 0.045, 0.110), vec3<f32>(1.0, 0.93, 0.78), on);
            // (and what comes off it, for whoever cannot hear)
            let u = vec2<f32>(abs(p.x), p.y - 0.42);
            let arc = min(abs(length(u) - 0.80), abs(length(u) - 0.98)) - 0.028;
            let wide = abs(atan2(u.y, u.x) - 0.25) - 0.36;
            c = mix(c, vec3<f32>(0.75, 0.90, 1.0), inside(max(arc, wide * length(u)), w) * step(bell, 1.0));
        }
        case 4u: { c = home(p, w, t); }
        default: { c = snow * vec3<f32>(0.70, 0.80, 0.95); }
    }
    c = mix(c, snow * vec3<f32>(0.62, 0.72, 0.88), smoothstep(0.10, 1.0, bad) * 0.88);
    hot *= 1.0 - 0.6 * bad;
    // the lines of a tube, for as long as there are pixels for them; dark toward its corners
    let fine = 1.0 - smoothstep(0.012, 0.030, w0);
    let scan = mix(1.0, 0.80 + 0.28 * sin(q.y * 163.0), fine);
    let round = 1.0 - 0.42 * smoothstep(0.55, 1.25, length(q));
    let bar = 1.0 + 0.10 * (1.0 - smoothstep(0.0, 0.16, abs(fract(q.y * 0.5 - t * 0.17) - 0.5))) * (1.0 - calm);
    let spark = inside(box_edge(turned(q - vec2<f32>(-0.52, 0.60), 0.35), vec2<f32>(0.20, 0.035)) - 0.03, w0);
    o.base = mix(INK, c * 0.12, glass);
    o.glow = (c * scan * round * bar * 1.12 + spark * 0.35) * glass;
    o.hot = clamp(hot, 0.0, 1.0) * glass;
    return o;
}

// The inside of a telephone box, through any of its panes. With the light on there is a telephone on
// the wall, and nobody. With the light off there are two eyes.
const ROOM: vec3<f32> = vec3<f32>(0.40, 0.72, 0.40);
fn booth(world: vec3<f32>, to_eye: vec3<f32>, instance: u32, a: Act, k: Kind, t: f32) -> Paint {
    var o = plain(INK);
    o.gloss = 0.05;
    let m = mesh_functions::get_world_from_local(instance);
    let s2 = dot(m[1].xyz, m[1].xyz);
    let to_local = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    let p = to_local * (world - m[3].xyz) / s2;
    var d = -normalize(to_local * to_eye);
    d = select(d, vec3<f32>(1.0e-4), abs(d) < vec3<f32>(1.0e-4));
    let to = (sign(d) * ROOM - p) / d;
    let far = max(min(to.x, min(to.y, to.z)), 0.0);
    let at = p + d * far;
    let on = a.own;
    // (one derivative does for all of it: the box is as far away as it is)
    let w = clamp(length(p - to_local * (view.world_position.xyz - m[3].xyz) / s2) / (view.viewport.w * view.clip_from_view[1][1]) * 2.2, 0.002, 0.2);
    var c = vec3<f32>(0.80, 0.72, 0.56);
    var self_lit = 0.0;
    let lamp_at = vec3<f32>(0.0, ROOM.y, 0.0);
    if far == to.y {
        // a lamp in the ceiling; and a floor somebody has been standing on
        let r = length(at.xz);
        self_lit = select(0.0, inside(r - 0.20, w), d.y > 0.0);
        c = select(vec3<f32>(0.20, 0.17, 0.16) * (1.0 + 0.5 * step(0.5, fract((floor(at.x * 6.0) + floor(at.z * 6.0)) * 0.5))), vec3<f32>(0.86, 0.80, 0.66), d.y > 0.0);
    } else if far == to.z && d.z > 0.0 {
        // the wall behind it: the telephone, black, on a board, and a shelf with the book on it
        let u = vec2<f32>(-at.x, at.y);
        let board = box_edge(u - vec2<f32>(0.0, 0.10), vec2<f32>(0.25, 0.36));
        c = mix(c, vec3<f32>(0.33, 0.18, 0.09), inside(board, w));
        c = mix(c, INK, inside(abs(board) - 0.008, w));
        let apparatus = box_edge(u - vec2<f32>(0.0, 0.04), vec2<f32>(0.13, 0.17)) - 0.02;
        c = mix(c, vec3<f32>(0.045, 0.045, 0.060), inside(apparatus, w));
        let dial = length(u - vec2<f32>(0.0, -0.02));
        c = mix(c, vec3<f32>(0.90, 0.86, 0.74), inside(abs(dial - 0.075) - 0.022, w));
        let hook = u - vec2<f32>(0.0, 0.29);
        let receiver = min(segment(hook, vec2<f32>(-0.15, 0.0), vec2<f32>(0.15, 0.0)) - 0.030, length(vec2<f32>(abs(hook.x) - 0.15, hook.y + 0.035)) - 0.055);
        c = mix(c, vec3<f32>(0.045, 0.045, 0.060), inside(receiver, w));
        c = mix(c, vec3<f32>(0.55, 0.45, 0.30), inside(box_edge(u - vec2<f32>(0.0, -0.30), vec2<f32>(0.34, 0.02)), w));
        c = mix(c, vec3<f32>(0.92, 0.80, 0.24), inside(box_edge(u - vec2<f32>(0.12, -0.25), vec2<f32>(0.11, 0.030)), w));
    } else {
        // more windows: bars, and the dark behind them
        let along = select(at.x, at.z, far == to.x);
        let bars = min(abs(fract(along * 2.5 + 0.25) - 0.5) / 2.5, abs(fract(at.y * 2.6) - 0.5) / 2.6);
        c = mix(vec3<f32>(0.10, 0.13, 0.22), vec3<f32>(0.62, 0.10, 0.10), inside(bars - 0.028, w));
    }
    let away = distance(at, lamp_at);
    let light = on * (0.42 + 0.75 / (0.45 + away * away * 1.6));
    var glow = c * vec3<f32>(1.0, 0.86, 0.60) * light * 0.95 + self_lit * vec3<f32>(1.0, 0.92, 0.72) * 1.7 * on;
    // whoever it is keeps to the middle of it, and looks at you
    let mid = dot(vec3<f32>(0.0, 0.26, 0.0) - p, d);
    let h = p + d * mid;
    let right = normalize(vec3<f32>(-d.z, 0.0, d.x));
    let e = vec2<f32>(dot(h, right), h.y - 0.26);
    let shut = blink(a, t * 1.3);
    let eye = length(vec2<f32>(abs(e.x) - 0.125, e.y / max(1.0 - shut, 0.05))) - mix(0.075, 0.092, a.heat);
    let pupil = length(vec2<f32>(abs(e.x) - 0.115, e.y - 0.004)) - 0.026;
    let there = (1.0 - smoothstep(0.02, 0.20, on)) * f32(a.state == ALIVE);
    let seen = inside(eye, w) * (1.0 - inside(pupil, w)) * there * step(0.0, mid);
    glow += seen * k.white.rgb * 1.15 + exp(-max(eye, 0.0) * 26.0) * there * k.white.rgb * 0.10;
    o.hot = seen * smoothstep(0.15, 0.6, a.heat);
    o.base = mix(vec3<f32>(0.012, 0.014, 0.024), c * 0.35, on);
    o.glow = glow;
    o.face = 1.0;
    return o;
}

// China, painted: shut, a line of lashes; open, rather too much of an eye. `own` is how far open.
fn doll(q: vec2<f32>, inner: f32, w: f32, a: Act, k: Kind) -> Paint {
    var o = plain(k.skin.rgb);
    o.gloss = 0.14;
    o.face = 1.0;
    if a.state == DEAD {
        o.base = mix(k.skin.rgb, INK, inside(cross_mark(q, 0.46, 0.12), w));
        return o;
    }
    let alarm = smoothstep(0.30, 0.55, a.heat);
    // the edge of the lid, from a lash that hangs to an eyebrow that has gone up
    let lid = q.y - mix(-0.40 + 0.42 * q.x * q.x, 0.62 - 0.55 * q.x * q.x, smoothstep(0.0, 1.0, a.own));
    let ball = max(length(q * vec2<f32>(1.0, 0.92)) - 0.78, lid);
    let open = step(0.06, a.own);
    let white = inside(ball, w) * open;
    let at = vec2<f32>(clamp(-a.turn, -1.0, 1.0) * 0.20, -0.02);
    let r = length(q - at);
    let iris = inside(r - 0.42, w) * white;
    let pupil = inside(r - mix(0.23, 0.10, alarm), w) * white;
    var c = mix(k.skin.rgb, vec3<f32>(0.97, 0.96, 0.93), white);
    c = mix(c, vec3<f32>(0.16, 0.42, 0.62) * mix(0.75, 1.25, smoothstep(0.2, -0.4, q.y)), iris);
    c = mix(c, INK, max(pupil, inside(abs(r - 0.42) - 0.03, w) * white));
    let spark = max(inside(length(q - at - vec2<f32>(-0.15, 0.17)) - 0.10, w), inside(length(q - at - vec2<f32>(0.14, -0.16)) - 0.05, w)) * white;
    c = mix(c, vec3<f32>(1.0), spark);
    // the lash line, and the four that stand out from it
    var lash = max(abs(lid) - mix(0.075, 0.095, open), length(q) - 0.88);
    for (var i = 0; i < 4; i++) {
        let x = (0.80 - 0.34 * f32(i)) * select(-1.0, 1.0, inner < 0.0);
        let y = mix(-0.40 + 0.42 * x * x, 0.62 - 0.55 * x * x, smoothstep(0.0, 1.0, a.own));
        let out = vec2<f32>(x * 0.26, mix(-0.24, 0.22, a.own));
        lash = min(lash, segment(q, vec2<f32>(x, y), vec2<f32>(x, y) + out) - 0.045);
    }
    c = mix(c, INK, inside(lash, w));
    o.base = c;
    o.hot = alarm * iris * (1.0 - pupil) * (1.0 - spark);
    o.glow = vec3<f32>(0.9) * white * 0.35 * (1.0 - inside(lash, w)) * (1.0 - pupil);
    return o;
}

// What was printed on him by whoever was expecting somebody: a face, and a word.
fn letter(q: vec2<f32>, which: i32) -> f32 {
    let x = abs(q.x);
    let bars = min(min(abs(q.y - 0.80), abs(q.y)), abs(q.y + 0.80));
    switch which {
        case 1: { return min(segment(vec2(x, q.y), vec2(0.70, 0.80), vec2(0.40, -0.80)), segment(vec2(x, q.y), vec2(0.40, -0.80), vec2(0.0, 0.35))) - 0.17; } // W
        case 2: { return min(segment(q, vec2(-0.50, -0.80), vec2(-0.50, 0.80)), max(bars, max(-0.50 - q.x, q.x - select(0.50, 0.32, abs(q.y) < 0.4)))) - 0.17; } // E
        case 3: { return min(segment(q, vec2(-0.45, -0.80), vec2(-0.45, 0.80)), segment(q, vec2(-0.45, -0.80), vec2(0.52, -0.80))) - 0.17; } // L
        case 4: { // C
            let r = q * vec2<f32>(1.30, 1.0);
            let ring = abs(length(r) - 0.80);
            let ends = min(length(r - vec2(0.55, 0.58)), length(r - vec2(0.55, -0.58)));
            return select(ring, ends, r.x > 0.55 - 0.02 && abs(r.y) < 0.58) - 0.17;
        }
        case 5: { return abs(length(q * vec2<f32>(1.25, 1.0)) - 0.80) - 0.17; } // O
        default: { return min(segment(vec2(x, q.y), vec2(0.62, -0.80), vec2(0.56, 0.80)), segment(vec2(x, q.y), vec2(0.56, 0.80), vec2(0.0, -0.25))) - 0.17; } // M
    }
}

fn print(q: vec2<f32>, what: i32, w: f32, cloth: vec3<f32>, a: Act, k: Kind) -> Paint {
    var o = plain(cloth);
    o.gloss = 0.45;
    if what > 0 {
        let on = inside(letter(q * 1.02, what), w);
        o.base = mix(cloth, k.white.rgb, on);
        o.glow = k.white.rgb * on * 0.22;
        return o;
    }
    o.face = 1.0;
    let mean = smoothstep(0.30, 0.55, a.heat);
    let gasp = a.own * (1.0 - mean);
    let x = abs(q.x);
    // two tall eyes, delighted
    var e = vec2<f32>(x - 0.36, q.y - 0.42);
    let tall = mix(vec2<f32>(0.175, 0.33), vec2<f32>(0.24, 0.24), gasp);
    var eye = (length(e / tall) - 1.0) * tall.x;
    eye = max(eye, q.y - 0.52 - x * mix(9.0, 0.55, mean));
    if a.state == DEAD { eye = cross_mark(e, 0.20, 0.055); }
    let glint = length(e - vec2<f32>(-0.05 * sign(q.x), 0.13)) - 0.075;
    // and the widest smile there is
    let m = q - vec2<f32>(0.0, -0.18);
    let grin = max(length(m * vec2<f32>(1.0, 1.05)) - 0.66, m.y + 0.04 - 0.16 * m.x * m.x);
    let oh = (length(vec2<f32>(m.x, m.y + 0.34) / vec2<f32>(0.24, 0.30)) - 1.0) * 0.24;
    let mouth = mix(grin, oh, step(0.5, gasp));
    let teeth = max(grin + 0.06, -(m.y + 0.30));
    let bite = min(abs(m.y + 0.20), abs(fract(m.x * 3.4 + 0.5) - 0.5) / 3.4) - 0.012;
    var c = cloth;
    c = mix(c, INK, inside(max(eye - 0.045, 0.0) + min(eye, 0.0), w));
    c = mix(c, INK, inside(mouth, w));
    c = mix(c, vec3<f32>(0.80, 0.10, 0.12), inside(max(grin + 0.06, length(m - vec2<f32>(0.0, -0.62)) - 0.30), w) * step(gasp, 0.5));
    c = mix(c, vec3<f32>(0.97, 0.95, 0.90), inside(teeth, w) * step(gasp, 0.5));
    c = mix(c, INK, inside(teeth, w) * inside(bite, w) * mean);
    let white = inside(max(glint, eye), w) * f32(a.state != DEAD);
    o.base = mix(c, vec3<f32>(1.0), white);
    o.glow = vec3<f32>(1.0) * (white + inside(teeth, w) * step(gasp, 0.5)) * 0.25;
    o.hot = mean * inside(eye + 0.02, w) * (1.0 - white);
    return o;
}

// What lightning does to somebody in a cartoon (horde::marks): his lights go out and his bones
// come on. Nobody here has any, so everybody gets the same ones: a spine, ribs hanging off it, and
// one down the middle of whatever is long and round. His face is the negative of itself.
fn bones(was: Paint, p: vec3<f32>, facing: f32, curve: f32, seed: f32, t: f32) -> Paint {
    var o = was;
    o.hot = 0.0;
    // zzt, zzt: in between he is only very surprised. (Twice a shock and one shock a second is as
    // often as anything here may blink at somebody who never opened the settings: three is the line.)
    if fract(t * 6.0 + seed) < 0.30 { return o; }
    let x = abs(p.x);
    let spine = 1.0 - smoothstep(0.040, 0.052, x);
    let ribs = (1.0 - smoothstep(0.27, 0.29, x)) * smoothstep(0.46, 0.52, fract(p.y * 5.0 + x * 1.6)) * smoothstep(-0.34, -0.30, p.y);
    let shaft = smoothstep(0.83, 0.87, facing) * smoothstep(0.05, 0.09, curve);
    let bone = max(max(spine, ribs) * step(0.25, facing), shaft) * (1.0 - was.face);
    let edge = smoothstep(0.52, 0.60, 1.0 - facing) * (1.0 - was.face);
    let seen = clamp(was.base + was.glow, vec3<f32>(0.0), vec3<f32>(1.0));
    let negative = vec3<f32>(1.0) - seen;
    var c = mix(vec3<f32>(0.008, 0.012, 0.050), vec3<f32>(0.20, 0.62, 1.0), edge);
    c = mix(c, vec3<f32>(0.95, 1.0, 1.0), bone);
    c = mix(c, negative * vec3<f32>(0.85, 0.97, 1.0), was.face);
    o.base = vec3<f32>(0.0);
    o.glow = c;
    o.gloss = 1.0;
    return o;
}

// The cold: whatever colour he was goes to ice, and there is snow on whatever faces up.
fn frosted(was: Paint, skyward: f32, facing: f32, height: f32, seed: f32) -> Paint {
    var o = was;
    let grey = sqrt(clamp(dot(was.base, vec3<f32>(0.30, 0.59, 0.11)), 0.0, 1.0));
    let ice = mix(vec3<f32>(0.020, 0.09, 0.32), vec3<f32>(0.26, 0.62, 0.95), clamp(grey * 1.15, 0.0, 1.0));
    let bare = 1.0 - was.face;
    o.base = mix(was.base, ice, 0.30 + 0.52 * bare);
    let ragged = 0.10 * sin(height * 23.0 + seed * 9.0);
    let snow = smoothstep(0.74, 0.80, skyward + ragged) * bare;
    o.base = mix(o.base, vec3<f32>(0.90, 0.95, 1.0), snow);
    o.glow = was.glow * 0.8 + vec3<f32>(0.10, 0.24, 0.36) * smoothstep(0.55, 0.68, 1.0 - facing) * bare;
    o.gloss = mix(0.22, 0.8, snow);
    return o;
}

@fragment
fn fragment(in: Out, @builtin(front_facing) is_front: bool) -> forward_io::FragmentOutput {
    var out: forward_io::FragmentOutput;
    // one derivative for every edge drawn below, taken where every pixel takes it
    let w = clamp(0.75 * max(length(dpdx(in.uv)), length(dpdy(in.uv))), 0.004, 1.2);
    let curve = length(fwidth(in.world_normal));
    if hides_him(in.world_position.xyz, in.hole) { discard; }
    if look.mode.x > 0.5 {
        out.color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    let part = i32(floor((in.uv.x + 2.0) * 0.25));
    let param = i32(floor((in.uv.y + 2.0) * 0.25));
    let q = in.uv - 4.0 * vec2<f32>(f32(part), f32(param));
    var a = decode(in.who.y, in.who.x);
    if in.who.x >= BOSSES {
        // (nobody smaller has an eye so big that you could see it move in steps)
        a = unrounded(a, in.who.x, mesh_functions::get_world_from_local(in.instance_index));
    }
    var k = look.kinds[in.who.x];
    if in.who.x == SHAMBLER {
        // half asleep, or startled to have found you, or cross about it
        let mood = fract(a.seed2 * 5.1 + a.seed) * 3.0;
        k.eye = select(k.eye, select(vec4<f32>(0.02, -0.30, 0.30, k.eye.w), vec4<f32>(0.34, 0.44, 0.38, k.eye.w), mood < 2.0), mood >= 1.0);
    }
    if in.who.x == WINDUP {
        // run down it is asleep, and once it is his it is delighted
        k.eye = select(k.eye, select(vec4<f32>(0.0, -0.40, 0.62, k.eye.w), vec4<f32>(0.86, 0.0, 0.30, 0.15), a.word == 1u), a.word > 0u);
    }
    let t = globals.time;
    let dead = a.state == DEAD || a.state == BAKED;
    let alive = select(1.0, 0.0, dead);

    var v: forward_io::VertexOutput;
    v.position = in.position;
    v.world_position = in.world_position;
    v.world_normal = in.world_normal;
#ifdef VERTEX_UVS_A
    v.uv = vec2<f32>(0.0);
#endif
#ifdef VERTEX_COLORS
    v.color = vec4<f32>(in.color.rgb, 1.0);
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    v.instance_index = in.instance_index;
#endif
    var pbr = pbr_input_from_standard_material(v, is_front);
    // the prepass's normals are smoothed for the ink; light the real ones
    pbr.N = normalize(pbr.world_normal);

    var paint = plain(in.color.rgb);
    // After dark The Static is all but gone (`horde::night_material`). But bad reception cuts
    // both ways, and now and then a band of it comes through.
    var alpha = pbr.material.base_color.a;
    let faint = alpha < 0.99;
    if faint {
        let tick = floor(t * 9.0);
        let seen = step(0.945, hash(tick * 0.71 + a.seed * 61.0)) * step(0.40, hash(floor(in.color.a * 9.0) * 3.7 + tick * 1.3 + a.seed * 17.0));
        alpha *= 1.0 + 3.0 * seen * (1.0 - look.flash.w);
    }
    // a baked corpse keeps the dead face
    var face = a;
    if a.state == BAKED { face.state = DEAD; }

    switch part {
        case EYE: { paint = eye(q, f32(param) - 1.0, w, face, k, t); }
        case LENS: { paint = lens(q, w, face, k, t); }
        case CLOCK: { paint = clock(q, w, face, k, t); }
        case NEST: {
            if param == 0 {
                paint = doll_face(vec2<f32>(-q.x, q.y), in.color.rgb, body_size(mesh_functions::get_world_from_local(in.instance_index)), w, face, k, t);
            } else {
                paint.base = flowers(q, in.color.rgb, w);
                paint.gloss = 0.25;
            }
        }
        case MACHINE: { paint = machine(q, param, in.color.rgb, w, face, k, t); }
        case MAW: { paint = maw(q, in.color.rgb, w, face, t); }
        case GNOME_FACE: { paint = gnome(q, param, in.color.rgb, w, face, k); }
        case SPECS: { paint = specs(q, param, in.color.rgb, in.position.xy, dot(in.world_position.xyz, normalize(in.world_position.xyz)), w, face, k, t); }
        case FRINGE: {
            if param == 0 { paint = fringe(q, w, face, t); } else { paint = muzzle(vec2<f32>(-q.x, q.y), in.color.rgb, w, face); }
        }
        case SNOW: {
            let n = static_snow(in.position.xy, dot(in.world_position.xyz, normalize(in.world_position.xyz)), a, t);
            // it is a picture, not a surface: no sun on it and no shade, a hole cut in the world.
            // Mostly lit, with the dark showing through in flecks, and more of it toward the hem
            let hem = smoothstep(-1.05, 0.05, in.color.a);
            let lit = smoothstep(0.52 - 0.34 * hem, 0.80 - 0.26 * hem, n);
            let turned_away = 1.0 - max(dot(pbr.N, pbr.V), 0.0);
            var c = in.color.rgb * mix(0.16, 1.0, lit) * mix(0.55, 0.92, hem);
            // the edge of it misses: blue on one side, red on the other, like an old set
            let side = dot(pbr.N, view.world_from_view[0].xyz);
            c = mix(c, vec3<f32>(0.10, 0.42, 1.0), smoothstep(0.45, 0.85, turned_away) * smoothstep(0.0, 0.5, side) * 0.7);
            c = mix(c, vec3<f32>(0.95, 0.20, 0.62), smoothstep(0.50, 0.90, turned_away) * smoothstep(0.0, -0.5, side) * 0.6);
            paint.base = vec3<f32>(0.0);
            paint.glow = c * mix(0.45, 1.0, alive);
            paint.gloss = 1.0;
            if param == 1 {
                // the window is the brightest thing about it, so the holes in it are the darkest
                paint.glow = in.color.rgb * mix(0.62, 1.12, lit) * mix(0.45, 1.0, alive);
                paint.face = 1.0;
                let near = rear_back(a.bite) + snap_forward(a.bite);
                if faint {
                    // the one thing you do see at night: two rims and a mouth, and nobody round them
                    let e = length(socket(q, vec2<f32>(0.335, 0.553)));
                    let edge = smoothstep(0.30, 0.85, e) * step(e, 1.0) * near;
                    paint.glow = mix(paint.glow, look.danger.rgb * edge * 1.6, step(e, 1.0));
                    alpha = max(alpha, edge);
                } else {
                    // by day two holes: nothing in them, and no edge to them either, only where
                    // the snow stops, which is never quite the same place on any two lines
                    let line = floor(in.position.y / max(2.0, view.viewport.w / 300.0));
                    let slip = (hash(line * 7.3 + floor(t * mix(9.0, 2.0, look.flash.w)) * 3.1 + a.seed * 53.0) - 0.5) * 0.10;
                    let e = socket(q + vec2<f32>(slip, 0.0), vec2<f32>(0.265, 0.470));
                    let hole = inside(length(e) - 1.0, w * 3.0);
                    paint.glow *= 1.0 - hole;
                    paint.hot = hole * smoothstep(0.62, 0.95, length(e)) * smoothstep(0.30, 0.46, near);
                }
                if face.state != ALIVE {
                    // what is left of the picture, in the shape of what happened to it
                    let e = socket(q, vec2<f32>(0.34, 0.44));
                    let mark = select(inside(spiral(e, t * 0.9), w * 3.0), inside(cross_mark(e, 0.56, 0.17), w * 3.0), face.state == DEAD) * inside(length(e) - 1.0, w * 3.0);
                    paint.glow = mix(paint.glow, vec3<f32>(0.0), inside(length(e) - 1.0, w * 3.0));
                    paint.glow = mix(paint.glow, vec3<f32>(0.70, 0.76, 0.88) * mix(0.5, 1.0, step(0.40, n)), mark);
                    if faint { alpha = max(alpha, mark * 0.8); }
                }
            }
        }
        case HOLE: { // the parameter: 2 a mouth, 0 only a hole
            let near = rear_back(a.bite) + snap_forward(a.bite);
            let edge = smoothstep(select(0.70, 0.30, faint), select(0.95, 0.85, faint), length(q));
            paint.base = vec3<f32>(0.0);
            paint.gloss = 1.0;
            paint.face = 1.0;
            if faint {
                paint.glow = look.danger.rgb * edge * near * 1.6;
                alpha = max(alpha, edge * near);
            } else {
                paint.hot = edge * smoothstep(0.30, 0.46, near);
            }
        }
        case GLASS: { paint = pilot(in.world_position.xyz, pbr.world_normal, pbr.V, in.instance_index, w, face, k, t); }
        case LAMPS: {
            if param == 1 {
                // a level meter: eight bars that dance, and slam to the top when it is angry
                // (for somebody who asked for no flicker it only sways)
                let i = floor(q.x * 4.0 + 8.0);
                let rage = alarmed(a);
                let jump = hash(i + floor(t * 9.0) * (1.0 - look.flash.w));
                let level = max(0.25 + 0.45 * abs(sin(t * (2.0 + 4.0 * hash(i * 3.1)) * mix(1.0, 0.4, look.flash.w) + i * 1.7)) + 0.25 * jump, rage);
                let cell = vec2<f32>(abs(fract(q.x * 4.0) - 0.5) - 0.34, abs(fract((q.y * 0.5 + 0.5) * 3.0) - 0.5) - 0.32);
                let on = step(floor((q.y * 0.5 + 0.5) * 3.0) / 3.0, level * 0.98) * step(max(cell.x, cell.y), 0.0);
                paint.base = mix(vec3<f32>(0.03, 0.03, 0.05), in.color.rgb, on);
                paint.glow = in.color.rgb * on * 0.9 * alive;
                paint.hot = rage * on;
                break;
            }
            // running lights: one in four, chasing round the rim; all of them when it fires
            let i = floor(q.x * 8.0 + 16.0);
            let c = vec2<f32>(fract(q.x * 8.0) - 0.5, q.y * 0.42);
            let bulb = inside(length(c) - 0.30, max(w * 6.0, 0.02));
            let turn = floor(t * 5.0);
            let chase = select(0.18, 1.0, fract((i + turn) * 0.25) < 0.2);
            paint.base = mix(in.color.rgb, k.white.rgb * (0.25 + 0.75 * chase), bulb);
            paint.glow = k.white.rgb * bulb * chase * k.eye.w * alive;
            paint.hot = smoothstep(0.05, 0.4, a.heat) * bulb;
            paint.gloss = 0.3;
        }
        case HOT: {
            // (its own paint goes out before the red comes up, for a brass horn on its way to red is
            // a salmon one)
            paint.hot = smoothstep(0.0, 0.8, max(a.heat, 0.8 * snap_forward(a.bite)));
            paint.base = in.color.rgb * (1.0 - paint.hot);
        }
        case BULB: {
            paint.gloss = 0.1;
            let near = max(smoothstep(0.1, 0.6, a.heat), rear_back(a.bite));
            if param == 1 { // blinks
                paint.base = in.color.rgb * 0.9;
                paint.glow = in.color.rgb * select(0.06, 1.5, fract(t * 0.8 + a.seed) < 0.42) * alive;
                paint.hot = near;
            } else {
                // a light bulb: by day hardly more than glass with a warm wire in it, until it means it
                let facing = max(dot(pbr.N, pbr.V), 0.0);
                let wick = 0.22 + 0.55 * pow(facing, 7.0) + 0.04 * sin(t * 17.0 + a.seed * 40.0);
                paint.base = in.color.rgb * 0.60;
                paint.glow = in.color.rgb * wick * alive;
                if param == 2 {
                    // one big enough to look into: two posts, and the wire strung between them
                    let x = abs(q.x);
                    let post = segment(vec2<f32>(x, q.y), vec2<f32>(0.13, -1.0), vec2<f32>(0.40, -0.10)) - 0.045;
                    let coil = max(abs(q.y + 0.10 - (abs(fract(q.x * 2.5 + 0.5) - 0.5) - 0.25) * 0.75) - 0.085, x - 0.42);
                    let sharp = 1.0 - smoothstep(0.30, 0.95, w * 4.0);
                    let drawn = max(inside(post, w), inside(coil, w)) * sharp;
                    paint.base = mix(vec3<f32>(0.86, 0.48, 0.09), vec3<f32>(0.10, 0.03, 0.015), drawn);
                    paint.glow = in.color.rgb * mix(0.05, 0.26, facing) * alive * (1.0 - drawn);
                    paint.glow = mix(paint.glow, vec3<f32>(1.0, 0.86, 0.55) * alive, inside(coil + 0.05, w) * sharp);
                    // and a window in the side of it
                    let shine = inside(max(abs(q.x + 0.56 + 0.20 * q.y * q.y) - 0.07, abs(q.y - 0.10) - 0.34), w) * sharp;
                    paint.base = mix(paint.base, vec3<f32>(1.0), shine);
                }
                let heart = smoothstep(0.55, 0.95, facing) * near;
                paint.hot = near * (1.0 - heart);
                paint.glow = mix(paint.glow, on_screen(vec3<f32>(0.95, 0.72, 0.42)), heart);
            }
        }
        case SPEAKER: {
            // a paper cone and a dust cap: white of the eye, and pupil
            let r = length(q);
            let near = 1.0 - smoothstep(0.22, 0.65, w);
            let alarm = alarmed(a);
            let white = k.white.rgb;
            var c = white * (0.80 + 0.20 * smoothstep(0.3, 0.9, r));
            var lit = 1.0;
            var spark = 0.0;
            if face.state == DEAD {
                c = mix(vec3<f32>(0.42), INK, inside(cross_mark(q, 0.42, 0.13), w));
                lit = 0.0;
            } else if face.state == STUNNED {
                let x = inside(spiral(q, t * 0.9), w);
                c = mix(white, INK, x);
                lit = 1.0 - x;
            } else {
                let groove = inside(abs(r - 0.70) - 0.022, w) * near;
                let at = gaze(a, t) * 0.24;
                let cap = inside(length(q - at) - k.eye.z, w) * near;
                spark = inside(length(q - at - vec2<f32>(-0.13, 0.15)) - 0.085, w) * near;
                c = mix(mix(c, c * 0.45, groove), INK, cap);
                c = mix(c, vec3<f32>(1.0), spark);
                lit = max(1.0 - cap, spark);
                // and a brow, because a loudspeaker on its own only ever looks surprised
                let lid = lid_line(q, f32(param) - 1.0, max(k.eye.x, blink(a, t)) + a.hit * 0.4 - 0.12 * alarm, k);
                let under = inside(-lid, w);
                let crease = inside(abs(lid) - 0.05, w) * near;
                c = mix(mix(c, k.skin.rgb, under), INK, crease);
                lit *= (1.0 - under) * (1.0 - crease);
            }
            let ring = inside(0.90 - r, w) * near;
            paint.base = mix(c, INK, ring);
            paint.glow = white * lit * (1.0 - ring) * k.eye.w;
            paint.hot = alarm * lit * (1.0 - ring) * (1.0 - spark);
            paint.gloss = 0.7;
            paint.face = 1.0;
        }
        case EDGE: {
            paint.base = in.color.rgb;
            paint.glow = in.color.rgb * (1.15 + 0.15 * sin(t * 3.0 + a.seed * 9.0) + 1.5 * a.hit) * alive;
            paint.gloss = 0.3;
        }
        case VISOR: { paint = visor(q, param, w, face, k, t); }
        case SHINE: {
            paint.gloss = 0.18;
            // param 1: the thread of a drill (q.x round it, q.y along it)
            if param == 1 {
                let turn = fract(q.x * 0.5 + q.y * 2.2);
                let ew = clamp(w * 1.4, 0.03, 0.4);
                let groove = smoothstep(0.60 - ew, 0.60 + ew, turn) * (1.0 - smoothstep(1.0 - ew, 1.0, turn));
                paint.base = in.color.rgb * mix(1.15, 0.22, groove) * mix(1.0, 1.5, smoothstep(0.32, 0.0, abs(turn - 0.28)));
            }
        }
        case TELE: { paint = tele(q, w, face, t); }
        case BOOTH: { paint = booth(in.world_position.xyz, pbr.V, in.instance_index, face, k, t); }
        case DOLL: { paint = doll(q, f32(param) - 1.0, w, face, k); }
        case PRINT: { paint = print(q, param, w, in.color.rgb, face, k); }
        case TREAD: { // links that go round with the ground they cover
            let link = abs(fract(q.x * 7.0 + a.phase * f32(param)) - 0.5);
            let tw = clamp(w * 7.0, 0.02, 0.4);
            paint.base = in.color.rgb * mix(0.35, 1.25, smoothstep(0.16 - tw, 0.16 + tw, link));
        }
        case OWN: { // a lamp as bright as it is told to be: glass, then a warm wire, then light
            let facing = max(dot(pbr.N, pbr.V), 0.0);
            paint.gloss = 0.08;
            paint.base = in.color.rgb * mix(0.22, 0.60, a.own);
            paint.glow = in.color.rgb * a.own * mix(0.75, 1.9, facing * facing) * alive;
            paint.hot = select(0.0, smoothstep(0.02, 0.5, a.own), param == 1);
        }
        default: {}
    }
    if in.who.x == GNOME && a.word > 7u {
        paint = stoned(paint, in.color.a, in.world_position.xyz, f32(a.word >> 3u) / 15.0);
    }

    let hot = clamp(paint.hot, 0.0, 1.0) * alive;
    if hot > 0.0 {
        let cool = (1.0 - hot) * (1.0 - hot);
        paint.base *= cool;
        paint.glow = paint.glow * cool + on_screen(look.danger.rgb) * hot;
    }

    // An elite is its own colour with a light behind it (`EdgeLight`): the last sliver before the
    // edge catches some of that, where a body curves away from you. Not a face, and not a flat
    // side, which is either all edge or none.
    if a.aura > 0u && !dead {
        let aura = look.aura[min(a.aura, 9u)].rgb;
        let thin = part == 0 && param == 1;
        let sliver = select(smoothstep(0.72, 0.96, 1.0 - max(dot(pbr.N, pbr.V), 0.0)) * smoothstep(0.012, 0.05, curve), 0.0, thin);
        // and a line of interference climbs it
        let sweep = fract(t * 0.55 + a.seed);
        let line = (1.0 - smoothstep(0.0, 0.035, abs(in.color.a * 0.62 + 0.42 - sweep * 1.3))) * (1.0 - look.flash.w);
        paint.glow += aura * (sliver * 0.8 + line * 0.25) * (1.0 - paint.face);
    }

    // what he was hit with
    let facing = clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
    let struck = look.mode.z > 0.5 && look.mode.z < 1.5 && !dead;
    if look.mode.z > 1.5 && !dead {
        paint = frosted(paint, dot(pbr.N, normalize(in.world_position.xyz)), facing, in.color.a, a.seed);
    }

    // The flash of a hit: two levels of it, and gone. It is for the body and not for the face,
    // which is what it was hit in; and something the size of a house only winces (a fifth of the
    // light is a third of the way to white, to an eye), because white from hat to wheels for as
    // long as anybody is shooting at it is not a boss but a statue of one. Nor does anybody who
    // asked for fewer flashes get more than that from the crowd.
    let whole = in.who.x < BOSSES && look.flash.w < 0.5;
    // (nor is a man white whose bones are showing)
    let white = select(0.0, select(0.55, 1.0, a.hit > 0.9), a.hit > 0.5 && !struck) * select(0.18, 1.0, whole) * (1.0 - paint.face * select(1.0, 0.7, whole));
    paint.base = mix(paint.base, look.flash.rgb, white);
    paint.glow = mix(paint.glow, look.flash.rgb * select(0.3, 1.4, whole), white);
    if struck {
        let m = mesh_functions::get_world_from_local(in.instance_index);
        let local = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz)) * (in.world_position.xyz - m[3].xyz) / dot(m[1].xyz, m[1].xyz);
        paint = bones(paint, local, facing, curve, a.seed, t);
    }

    pbr.material.base_color = vec4<f32>(paint.base, alpha);
    // (Bevy dims a see-through body's light by its alpha, and then the blending does it again)
    pbr.material.emissive = vec4<f32>(paint.glow / max(alpha, 0.01), 0.0);
    pbr.material.perceptual_roughness = paint.gloss;
    pbr.material.reflectance = vec3<f32>(select(0.35, 0.7, paint.gloss < 0.2) * (1.0 - hot));
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

#endif
#endif
