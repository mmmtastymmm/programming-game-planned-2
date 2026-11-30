//! The starter programs in `data/starter` and smog (T58; Q70;
//! `docs/11`), run as the game runs them. A burning incinerator stands
//! in a plume, and a bot on a tile whose smog has reached `smog.harm`
//! loses health every tick. The starter bots build an incinerator and
//! keep it burning, and lose little to it: `nav` takes a bot round the
//! plume and through it only where there is no way round, a bot feeds
//! the incinerator from two tiles off and is three ticks in the smog
//! for it, and a bot that finds itself in smog steps out before it
//! thinks. And with a landfill or a composter that has room, the waste
//! goes there instead.
//!
//! The arithmetic lint is relaxed here: this file counts ticks and
//! bot-ticks and sums amounts of waste, and a sum that overflowed would
//! be a failed test, not a desync, since nothing here reaches the sim's
//! state but through its API.
#![allow(clippy::arithmetic_side_effects)]

use lang::Num;
use sim::world::{EntityId, Machine, Model};
use sim::{Command, CommandKind, Data, Map, PlanKind, Sim, TeamId, TilePos};
use std::collections::BTreeMap;
use std::path::Path;

/// 21 by 13, origin at the centre: x in -10..=10, y in -6..=6, the first
/// row the north edge, all of it level ground. Team 0 starts at (-6, 0)
/// with a deposit three tiles north of it, at (-6, 3), in the open.
///
/// East of the middle two rows of rock, at y = 4 and y = 2 from x = 2 to
/// 9, wall a passage one tile wide along y = 3, open at its west end,
/// its mouth, and shut by rock at its east. Each row has one tile of
/// ground left in it: `GAP` in the north row, where a test stands an
/// incinerator, and `SIDE_DOOR` in the south row, a second way out of
/// the passage. All of it is far enough from the map's edge for a plume
/// to be the size it is in the open.
///
/// Team 1 starts at (9, -6), walled off by rock with a deposit of its
/// own, so that no starter bot on patrol comes beside its printer.
const MAP: &str = r#"
name = "starter smog"
speed = 10
width = 21
height = 13
terrain = """
.....................
.....................
............###.####.
....o..............#.
............##.#####.
.....................
.....................
.....................
.....................
.....................
.....................
.................####
.................#o..
"""
[deposit_default]
cap = 500
regrowth = 1
amount = 500
[[team]]
start = [-6, 0]
[[team]]
start = [9, -6]
"#;

const T0: TeamId = TeamId(0);
/// Team 0's printer, where the map puts it.
const PRINTER: TilePos = TilePos::new(-6, 0);
/// Where the match of `play` plans its incinerator: five tiles east of
/// the printer, in the middle of the team's ground, so that a bot going
/// east from the printer, or west to it to recharge, has the plume in
/// its straight way.
const BURNER: TilePos = TilePos::new(-1, 0);
/// And its landfill, four tiles further east: the straight way to it
/// from the printer is through the incinerator.
const LANDFILL: TilePos = TilePos::new(3, 0);
/// The ground left in the passage's north wall, and in its south.
const GAP: TilePos = TilePos::new(5, 4);
const SIDE_DOOR: TilePos = TilePos::new(4, 2);
/// The passage's mouth, and its shut end.
const MOUTH: TilePos = TilePos::new(2, 3);
const END: TilePos = TilePos::new(8, 3);
/// The ticks a match here runs.
const TICKS: u64 = 900;
/// The ticks an incinerator burns before a test that wants its plume at
/// its full size looks at it (`data/world.toml` says about a hundred).
const SETTLE: u64 = 150;

fn num(text: &str) -> Num {
    Num::parse_literal(text).unwrap()
}

fn at(x: i32, y: i32) -> TilePos {
    TilePos::new(x, y)
}

/// A match on the tables as shipped, with no bot printed: nothing moves
/// that a test did not put there.
fn quiet() -> Sim {
    let mut data = Data::load().unwrap();
    data.machines.bots_per_printer = 0;
    let map = Map::parse(MAP, &data).unwrap();
    Sim::with_data(map, data)
}

/// A match in which one printer makes enough waste to keep an
/// incinerator burning, as four printers would on the tables as
/// shipped: it prints without a pause, a bot every ninety ticks, so the
/// team has a dozen by the end, and makes four fifths of the waste a
/// tick that an incinerator burns.
fn dirty() -> Sim {
    let mut data = Data::load().unwrap();
    data.machines.bots_per_printer = 100;
    let printer = data.machines.models.get_mut("printer").unwrap();
    printer.print_ticks = 90;
    printer.print_waste = num("0.08");
    let map = Map::parse(MAP, &data).unwrap();
    Sim::with_data(map, data)
}

/// The starter library with what it does about smog turned off: the
/// harm level `nav` keeps out of, and the level it clears before a
/// search, set out of reach, and no keeper fed from a door. What is left
/// is the library as it was before it knew of smog, but for the order a
/// load's keeper is chosen in.
fn blind(tree: &mut BTreeMap<String, String>) {
    let mut swap = |file: &str, from: &str, to: &str| {
        let text = tree[file].clone();
        assert!(text.contains(from), "{file} no longer says `{from}`");
        tree.insert(file.into(), text.replace(from, to));
    };
    swap(
        "lib/nav.py",
        "SMOG_HARM: int = 60",
        "SMOG_HARM: int = 1000000",
    );
    swap("lib/nav.py", "THIN: int = 30", "THIN: int = 1000000");
    swap(
        "lib/jobs.py",
        "SMOKY: list[str] = [\"incinerator\"]",
        "SMOKY: list[str] = []",
    );
}

/// Team 0's opening: the starter tree as shipped, or with
/// `robots/bot.py` replaced, and blind to smog if `unaware`.
fn opening(bot: Option<&str>, unaware: bool) -> Vec<Command> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/starter");
    let mut tree = sim::script::read_tree_files(&root).unwrap();
    if let Some(bot) = bot {
        tree.insert("robots/bot.py".into(), bot.into());
    }
    if unaware {
        blind(&mut tree);
    }
    (0u32..)
        .zip(sim::script::compose(&tree).unwrap())
        .map(|(i, (deployment, bundle))| {
            Command::new(0, T0, i, CommandKind::Deploy { deployment, bundle })
        })
        .collect()
}

/// A plan of team 0's to build `model` on `at`, agreed for `tick`.
fn plan(tick: u64, model: &str, at: TilePos) -> Command {
    let kind = CommandKind::Mark {
        at,
        plan: PlanKind::Building,
        value: Some(model.into()),
    };
    Command::new(tick, T0, 0, kind)
}

/// Step one tick; fail on a dropped command or a fault in team 0.
fn step(sim: &mut Sim, commands: &[Command]) {
    let tick = sim.world.tick;
    for c in commands {
        sim.validate(c)
            .unwrap_or_else(|e| panic!("tick {tick}: a command of the test's is refused: {e}"));
    }
    let report = sim.step(commands, &[]);
    assert!(
        report.dropped.is_empty(),
        "tick {tick}: dropped {:?}",
        report.dropped
    );
    for m in &sim.snapshot().machines {
        if m.record.team == T0 {
            assert!(
                m.fault.is_none(),
                "tick {tick}: {} faulted: {:?}",
                m.record.name,
                m.fault
            );
        }
    }
}

fn mine(sim: &Sim) -> impl Iterator<Item = &Machine> {
    sim.world.machines.values().filter(|m| m.team == T0)
}

fn waste_of(amounts: &BTreeMap<String, Num>) -> Num {
    amounts.get("waste").copied().unwrap_or(Num::ZERO)
}

fn stored(sim: &Sim, id: EntityId) -> Num {
    waste_of(&sim.world.machines[&id].store)
}

/// The smog on a tile.
fn smog(sim: &Sim, p: TilePos) -> u32 {
    sim.world.tile(p).unwrap().smog
}

/// Whether a bot standing on `p` is losing health to smog.
fn harmful(sim: &Sim, p: TilePos) -> bool {
    smog(sim, p) >= sim.world.data.world.smog.harm
}

/// How many tiles hold waste.
fn heaps(sim: &Sim) -> usize {
    let w = &sim.world;
    w.tiles.iter().filter(|t| t.waste > Num::ZERO).count()
}

/// A building of team 0's on `at`, by fiat, holding `waste`.
fn stand(sim: &mut Sim, model: Model, at: TilePos, waste: &str) -> EntityId {
    let deployment = model.deployment().map(str::to_string);
    let id = sim.world.place(model, T0, at, deployment);
    let m = sim.world.machines.get_mut(&id).unwrap();
    m.store.insert("waste".into(), num(waste));
    id
}

/// A bot of team 0's on `at`, by fiat, carrying `waste`.
fn carrier(sim: &mut Sim, at: TilePos, waste: &str) -> EntityId {
    let id = sim.world.place(Model::Bot, T0, at, Some("bot".into()));
    let m = sim.world.machines.get_mut(&id).unwrap();
    m.load.insert("waste".into(), num(waste));
    id
}

/// An incinerator of team 0's on `at`, by fiat, with a full store: 400
/// ticks of burning. Run for `SETTLE` ticks, so that its plume has its
/// size. The tiles beside it and at its corners are then harmful.
fn burner(sim: &mut Sim, at: TilePos) -> EntityId {
    let id = stand(sim, Model::Incinerator, at, "40");
    for _ in 0..SETTLE {
        step(sim, &[]);
    }
    assert!(sim.world.machines[&id].burning, "the incinerator went out");
    for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, -1)] {
        let p = TilePos::new(at.x + dx, at.y + dy);
        assert!(harmful(sim, p), "{p:?} holds {} of smog", smog(sim, p));
    }
    id
}

/// What a match showed, tick by tick.
#[derive(Default, Debug)]
struct Seen {
    /// The tick team 0's incinerator stood, and the ticks it burned.
    built_at: Option<u64>,
    burning: u64,
    /// How many loads went into it, the tick of the first, and the tick
    /// the landfill was full.
    loads: u64,
    first_load_at: Option<u64>,
    landfill_full_at: Option<u64>,
    /// Bot-ticks team 0's bots stood on a tile whose smog would harm
    /// them, and the most of them any one bot did.
    in_smog: u64,
    longest_in_smog: u64,
    /// The least health any bot of team 0's ever had.
    least_health: Option<Num>,
    /// The first tick any building of team 0's was clogged.
    clogged_at: Option<u64>,
    /// How many bots team 0 has at the end, and how many it lost.
    bots: usize,
    lost: usize,
}

/// A match of `TICKS` on `dirty` tables: team 0 on the starter tree, or
/// on it blind to smog if `unaware`, with three bots beside its printer
/// from the first tick, an incinerator planned on `BURNER`, and a
/// landfill standing on `LANDFILL` with room for one load and no more.
fn play(unaware: bool) -> Seen {
    let mut sim = dirty();
    let landfill = stand(&mut sim, Model::Landfill, LANDFILL, "496");
    for p in [at(-5, 1), at(-5, -1), at(-4, 0)] {
        carrier(&mut sim, p, "0");
    }
    let mut seen = Seen::default();
    let mut stood: BTreeMap<EntityId, u64> = BTreeMap::new();
    let mut held = Num::ZERO;
    let mut most = 0;
    for tick in 0..TICKS {
        let commands = match tick {
            0 => opening(None, unaware),
            // After the team's first sight: a plan goes on seen ground.
            2 => vec![plan(sim.world.tick + 1, "incinerator", BURNER)],
            _ => vec![],
        };
        step(&mut sim, &commands);
        let mut bots = 0;
        for m in mine(&sim) {
            if m.model == Model::Bot {
                bots += 1;
                seen.least_health = Some(seen.least_health.map_or(m.health, |h| h.min(m.health)));
                if harmful(&sim, m.pos) {
                    seen.in_smog += 1;
                    *stood.entry(m.id).or_default() += 1;
                }
                continue;
            }
            if m.clogged && seen.clogged_at.is_none() {
                seen.clogged_at = Some(tick);
            }
            if m.model == Model::Incinerator {
                assert_eq!(m.pos, BURNER);
                seen.built_at.get_or_insert(tick);
                seen.burning += u64::from(m.burning);
                // It only ever burns what it holds: more is a load.
                let holds = waste_of(&m.store);
                if holds > held {
                    seen.loads += 1;
                    seen.first_load_at.get_or_insert(tick);
                }
                held = holds;
            }
        }
        if stored(&sim, landfill) == num("500") {
            seen.landfill_full_at.get_or_insert(tick);
        }
        most = most.max(bots);
        seen.bots = bots;
    }
    seen.longest_in_smog = stood.values().copied().max().unwrap_or(0);
    seen.lost = most - seen.bots;
    assert_eq!(heaps(&sim), 0, "waste was left on the ground");
    seen
}

/// T58 (a): the starter bots build an incinerator in the middle of their
/// ground and keep it burning for most of the match, and lose little to
/// its smog. The one load the landfill has room for goes there first.
/// After that every load goes into the incinerator, three ticks in the
/// smog each; and all the bots together stand in harmful smog for fewer
/// than a hundred bot-ticks, no bot for more than thirty, which is three
/// of its ten health.
///
/// The control is the same match on the library blind to smog, which is
/// the library as it was: the incinerator burns as long, and the bots
/// stand in its smog several times as long, the worst of them for half
/// its health and more.
#[test]
fn the_starter_bots_keep_an_incinerator_burning_and_lose_little_to_its_smog() {
    let data = Data::load().unwrap();
    let health = data.model("bot").health;
    let damage = data.world.smog.damage;
    let ours = play(false);
    let control = play(true);
    eprintln!("the starter tree: {ours:?}");
    eprintln!("blind to smog:    {control:?}");

    for seen in [&ours, &control] {
        let built = seen.built_at.expect("the incinerator is built");
        assert!(built < 200, "it was built at tick {built}");
        // Most of the match, and nearly all of it from when it was fed.
        assert!(
            seen.burning * 2 > TICKS,
            "it burned for {} of {TICKS} ticks",
            seen.burning
        );
        assert!(seen.loads >= 10, "it was fed {} loads", seen.loads);
        assert_eq!(seen.clogged_at, None, "a building of the team's clogged");
    }
    // The landfill was the first choice while it had room.
    let full = ours.landfill_full_at.expect("the landfill took a load");
    let first = ours.first_load_at.expect("the incinerator took a load");
    assert!(
        full < first,
        "the incinerator was fed at {first} and the landfill full at {full}"
    );

    assert_eq!(ours.lost, 0, "a bot died");
    assert!(
        ours.in_smog <= 100,
        "{} bot-ticks in harmful smog",
        ours.in_smog
    );
    // Feeding is what the smog costs: a few ticks a load, and little
    // besides.
    assert!(
        ours.in_smog <= ours.loads * 6,
        "{} bot-ticks in harmful smog for {} loads",
        ours.in_smog,
        ours.loads
    );
    assert!(
        ours.longest_in_smog <= 30,
        "one bot stood {} ticks in harmful smog",
        ours.longest_in_smog
    );
    // Nothing else in this match hurts a bot: what the least healthy
    // lost, it lost to smog.
    let least = ours.least_health.expect("the team has bots");
    let lost = health.checked_sub(least).unwrap();
    assert!(
        lost <= damage.checked_mul(num("30")).unwrap(),
        "a bot lost {lost} of health"
    );

    // What it would otherwise be.
    assert!(
        control.in_smog >= 150 && control.in_smog >= ours.in_smog * 3,
        "blind to smog, {} bot-ticks in harmful smog; with the starter tree, {}",
        control.in_smog,
        ours.in_smog
    );
    assert!(
        control.longest_in_smog >= ours.longest_in_smog * 2,
        "blind to smog, no bot stood more than {} ticks in it; with the starter tree, {}",
        control.longest_in_smog,
        ours.longest_in_smog
    );
}

/// A program for the bot `id` alone: it walks to `goal` with `go_to` and
/// parks. Every other bot parks at once.
fn walker(id: EntityId, goal: TilePos) -> String {
    format!(
        "from nav import go_to\n\
         if me().id == {}:\n    while not go_to(({}, {})):\n        pass\n\
         while True:\n    wait(100)\n",
        id.0, goal.x, goal.y
    )
}

/// What a walk showed.
struct Walk {
    /// Every tile the bot stood on, in order.
    trail: Vec<TilePos>,
    /// The ticks it stood on a tile whose smog would harm it.
    in_smog: u64,
    /// Its health as it arrived.
    health: Num,
}

/// Put a bot of team 0's on `from` and walk it to `goal` with
/// `nav.go_to`, on the starter library, or on it blind to smog if
/// `unaware`. No printer prints, so nothing else moves.
fn walk(sim: &mut Sim, from: TilePos, goal: TilePos, unaware: bool) -> Walk {
    let id = carrier(sim, from, "0");
    let mut seen = Walk {
        trail: vec![from],
        in_smog: 0,
        health: sim.world.machines[&id].health,
    };
    for tick in 0..300 {
        let commands = if tick == 0 {
            opening(Some(&walker(id, goal)), unaware)
        } else {
            vec![]
        };
        step(sim, &commands);
        let m = &sim.world.machines[&id];
        if m.pos != *seen.trail.last().unwrap() {
            seen.trail.push(m.pos);
        }
        seen.in_smog += u64::from(harmful(sim, m.pos));
        seen.health = m.health;
        if m.pos == goal {
            break;
        }
    }
    assert_eq!(
        seen.trail.last(),
        Some(&goal),
        "the bot never arrived: {:?}",
        seen.trail
    );
    seen
}

/// T58 (b), the first half: a bot sent across open ground with a burning
/// incinerator in its straight path goes round the plume. It never
/// stands on a tile beside the incinerator or at a corner of it, and it
/// loses no health. The same walk on the library blind to smog goes
/// round the building and no further, through the plume.
#[test]
fn a_starter_bot_goes_round_a_plume_in_its_path() {
    let (from, goal, fire) = (at(-5, -3), at(5, -3), at(0, -3));
    let near = |p: &TilePos| (p.x - fire.x).abs() <= 1 && (p.y - fire.y).abs() <= 1;

    let mut sim = quiet();
    let health = sim.world.data.model("bot").health;
    burner(&mut sim, fire);
    let seen = walk(&mut sim, from, goal, false);
    eprintln!("round the plume by {:?}", seen.trail);
    assert!(
        !seen.trail.iter().any(near),
        "it stood in the plume: {:?}",
        seen.trail
    );
    assert_eq!(seen.in_smog, 0);
    assert_eq!(seen.health, health, "it lost health");
    // Ten steps straight; round a plume three tiles wide is four more.
    assert!(seen.trail.len() <= 17, "a long way round: {:?}", seen.trail);

    let mut sim = quiet();
    burner(&mut sim, fire);
    let seen = walk(&mut sim, from, goal, true);
    eprintln!(
        "blind to smog, by {:?}: {} ticks in it, at {} health",
        seen.trail, seen.in_smog, seen.health
    );
    assert!(
        seen.trail.iter().any(near),
        "the control kept out of the plume: {:?}",
        seen.trail
    );
    assert!(seen.in_smog >= 3 && seen.health < health);
}

/// T58 (b), the second half: where the only way is through the plume, a
/// bot goes through. The incinerator stands in the gap of the passage's
/// north wall, so the three tiles of the passage beside it are harmful,
/// and a bot at the passage's shut end has no other way out. It walks
/// straight through to the mouth, and loses a little health and no more.
#[test]
fn a_starter_bot_goes_through_a_plume_where_there_is_no_way_round() {
    let mut sim = quiet();
    let health = sim.world.data.model("bot").health;
    let damage = sim.world.data.world.smog.damage;
    burner(&mut sim, GAP);
    for x in 4..=6 {
        assert!(harmful(&sim, at(x, 3)), "({x}, 3) is not harmful");
    }
    assert!(!harmful(&sim, END) && !harmful(&sim, MOUTH));
    let seen = walk(&mut sim, END, MOUTH, false);
    eprintln!(
        "through the plume by {:?}: {} ticks in it, at {} health",
        seen.trail, seen.in_smog, seen.health
    );
    assert_eq!(seen.trail.len(), 7, "straight through: {:?}", seen.trail);
    assert!(seen.trail.iter().all(|p| p.y == 3));
    let lost = health.checked_sub(seen.health).unwrap();
    assert!(lost > Num::ZERO, "crossing the plume cost it nothing");
    // Three harmful tiles, and two ticks on each: looking for a way
    // round, and finding none, costs the bot its pace.
    assert!(
        lost <= damage.checked_mul(num("8")).unwrap(),
        "it lost {lost} crossing the plume"
    );
}

/// A route keeps out of smog as a step does. A bot in the passage's
/// mouth is sent to the ground south of the wall, where `move_to`
/// cannot take it: it paces, and `nav` looks for a route. The short way
/// is out by the mouth, which is in the plume of an incinerator west of
/// it; the bot goes out by the side door instead, two steps longer, and
/// loses no health. Blind to smog it takes the short way.
#[test]
fn a_route_keeps_out_of_smog() {
    let (fire, from, goal) = (at(0, 3), MOUTH, at(2, 1));
    let short = at(1, 3);
    for unaware in [false, true] {
        let mut sim = quiet();
        let health = sim.world.data.model("bot").health;
        burner(&mut sim, fire);
        assert!(harmful(&sim, short), "the way out by the mouth is clean");
        assert!(!harmful(&sim, from) && !harmful(&sim, goal));
        let seen = walk(&mut sim, from, goal, unaware);
        eprintln!(
            "blind {unaware}: {:?}: {} ticks in smog, at {} health",
            seen.trail, seen.in_smog, seen.health
        );
        if unaware {
            assert!(seen.trail.contains(&short) && !seen.trail.contains(&SIDE_DOOR));
            assert!(seen.health < health, "the control lost no health");
        } else {
            assert!(seen.trail.contains(&SIDE_DOOR) && !seen.trail.contains(&short));
            assert_eq!(seen.in_smog, 0);
            assert_eq!(seen.health, health, "it lost health");
        }
    }
}

/// And a searched route crosses smog where there is no way round. A bot
/// at the passage's shut end is sent to the ground south of the wall,
/// with the incinerator in the gap of the north wall: every way out is
/// through the plume. `nav` searches, finds no clean route, and takes
/// the shortest there is, out by the side door.
#[test]
fn a_searched_route_crosses_smog_where_it_must() {
    let mut sim = quiet();
    let health = sim.world.data.model("bot").health;
    let damage = sim.world.data.world.smog.damage;
    burner(&mut sim, GAP);
    let corner = at(4, 3);
    assert!(harmful(&sim, corner) && !harmful(&sim, END));
    let seen = walk(&mut sim, END, at(8, 1), false);
    eprintln!(
        "out by the side door, through the plume: {:?}: {} ticks in it, at {} health",
        seen.trail, seen.in_smog, seen.health
    );
    assert!(seen.trail.contains(&SIDE_DOOR) && seen.trail.contains(&corner));
    let lost = health.checked_sub(seen.health).unwrap();
    assert!(lost > Num::ZERO, "crossing the plume cost it nothing");
    assert!(
        lost <= damage.checked_mul(num("8")).unwrap(),
        "it lost {lost} crossing the plume"
    );
}

/// What a run of `haul` showed.
struct Hauled {
    /// The most waste the incinerator ever held, and whether it burned.
    burner_most: Num,
    burned: bool,
    /// The most the other keeper ever held.
    other_most: Num,
    /// The ticks the bot stood on a tile whose smog would harm it.
    in_smog: u64,
}

/// A bot of team 0's two tiles west of an incinerator, carrying a load
/// of four, with `other` six tiles off and holding `held`: 120 ticks on
/// the starter tree. The incinerator is much the nearer.
fn haul(other: Model, held: &str) -> Hauled {
    let mut sim = quiet();
    let burner = stand(&mut sim, Model::Incinerator, at(2, -2), "0");
    let keeper = stand(&mut sim, other, at(-4, -4), held);
    let bot = carrier(&mut sim, at(0, -2), "4");
    let mut seen = Hauled {
        burner_most: Num::ZERO,
        burned: false,
        other_most: num(held),
        in_smog: 0,
    };
    for tick in 0..120 {
        let commands = if tick == 0 {
            opening(None, false)
        } else {
            vec![]
        };
        step(&mut sim, &commands);
        seen.burner_most = seen.burner_most.max(stored(&sim, burner));
        seen.burned |= sim.world.machines[&burner].burning;
        seen.other_most = seen.other_most.max(stored(&sim, keeper));
        seen.in_smog += u64::from(harmful(&sim, sim.world.machines[&bot].pos));
    }
    assert_eq!(
        waste_of(&sim.world.machines[&bot].load),
        Num::ZERO,
        "the bot still carries its load"
    );
    assert_eq!(heaps(&sim), 0, "waste was dumped");
    seen
}

/// T58 (c): with a landfill and an incinerator both in reach and both
/// with room, the load goes to the landfill, though the incinerator is
/// two tiles off and the landfill six; and so with a composter. With
/// the landfill full, the load goes to the incinerator, which burns it.
/// The bot that fed it is back out before the smog is thick: it loses
/// nothing.
#[test]
fn waste_goes_to_a_landfill_or_a_composter_before_an_incinerator() {
    let seen = haul(Model::Landfill, "0");
    assert_eq!(seen.other_most, num("4"), "the landfill has the load");
    assert_eq!(seen.burner_most, Num::ZERO, "the incinerator was fed");
    assert!(!seen.burned);
    assert_eq!(seen.in_smog, 0);

    // A composter destroys what it holds, a little every tick.
    let seen = haul(Model::Composter, "0");
    assert!(
        seen.other_most > num("3.9"),
        "the composter held {} at most",
        seen.other_most
    );
    assert_eq!(seen.burner_most, Num::ZERO, "the incinerator was fed");
    assert!(!seen.burned);

    let seen = haul(Model::Landfill, "500");
    assert_eq!(seen.other_most, num("500"), "a full landfill took more");
    assert!(
        seen.burner_most > num("3.5"),
        "the incinerator held {} at most",
        seen.burner_most
    );
    assert!(seen.burned, "it never burned");
    assert_eq!(seen.in_smog, 0, "the bot that fed it stood in its smog");
}

/// The functions T58 added to the starter library, and what it changed
/// in the old ones, called by a bot whose program raises if an answer is
/// wrong, as `starter_lib.rs` does for the rest. The bot stands two
/// tiles west of a burning incinerator, at its west door, where the air
/// is clean; the tile east of it is beside the incinerator and harmful.
/// It renames itself at the end, so that a program that stopped short
/// is seen. The harm level the library names is the one in the tables.
#[test]
fn the_smog_functions_of_the_library_answer_as_documented() {
    let body = r#"
import geo
import jobs
import nav

def check(what, got, want):
    if got != want:
        raise ValueError(what, got, want)

here = me().pos
check("here", here, (-2, -3))
check("harm", nav.SMOG_HARM, @harm@)
check("thin", nav.THIN < nav.SMOG_HARM, True)
check("smoggy door", nav.smoggy(here), False)
check("smoggy spot", nav.smoggy((-1, -3)), True)
check("smoggy corner", nav.smoggy((-1, -2)), True)
check("smoggy beyond", [nav.smoggy((-1, -1)), nav.smoggy((3, -3))], [False, False])
check("smoggy unknown", nav.smoggy((500, 500)), False)
check("clear_step clean", nav.clear_step(), False)

check("try_step smog", nav.try_step("e"), False)
check("march smog", nav.march("e"), 0)
check("path round", len(nav.path([(2, -3)])), 8)
check("path shut", nav.shut["waste"], True)
check("path through", len(nav.path([(2, -3)], nav.SEARCH_LIMIT, nav.MARGIN, True)), 6)
check("path onto", nav.path([(-1, -3)]), ["e"])
check("skirt aim", nav.skirt(here, (-1, -3), False), False)
check("skirt", [nav.skirt(here, (2, -3), False), at_(me().pos)], [True, (-2, -2)])
check("skirt back", [nav.try_step("s"), at_(me().pos)], [True, (-2, -3)])

check("choices", jobs.CHOICES, [["landfill", "composter"], ["incinerator"]])
check("smoky", [m in jobs.KEEPERS for m in jobs.SMOKY], [True])
doors = [(-2, -3), (2, -3), (0, -1), (0, -5)]
check("free_doors", jobs.free_doors(doors, me(), see()), doors)

check("try_step foul", [nav.try_step("e", False, True), at_(me().pos)], [True, (-1, -3)])
check("smoggy here", nav.smoggy(me().pos), True)
check("back_off", [jobs.back_off((0, -3)), at_(me().pos)], [True, (-2, -3)])
check("in again", nav.try_step("e", False, True), True)
check("clear_step", [nav.clear_step(), at_(me().pos)], [True, (-2, -3)])
check("clear_step thin", [nav.clear_step(nav.THIN), nav.smoggy(me().pos)], [True, False])
check("thin air", tile(me().pos[0], me().pos[1]).smog < nav.THIN, True)
rename("checked")
while True:
    wait(100)
"#
    .replace("at_(", "geo.at(");
    let mut sim = quiet();
    let harm = sim.world.data.world.smog.harm;
    let body = body.replace("@harm@", &harm.to_string());
    burner(&mut sim, at(0, -3));
    let health = sim.world.data.model("bot").health;
    let bot = carrier(&mut sim, at(-2, -3), "0");
    for tick in 0..200 {
        let commands = if tick == 0 {
            opening(Some(&body), false)
        } else {
            vec![]
        };
        step(&mut sim, &commands);
    }
    let m = &sim.world.machines[&bot];
    assert_eq!(m.name, "checked", "the checks did not run to the end");
    assert!(m.health < health, "it stood beside the incinerator");
}

/// A bot of the starter tree's that finds itself in a plume is out of it
/// before it looks for work. It stands beside a burning incinerator as
/// its program starts, and the team has a depot planned across the map:
/// finding the ore for it is a long look. The bot steps out first, as
/// soon as its program has loaded. Blind to smog, it does its looking
/// where it stands.
#[test]
fn a_starter_bot_steps_out_of_smog_before_it_looks_for_work() {
    let stay = |unaware: bool| -> u64 {
        let mut sim = quiet();
        burner(&mut sim, at(0, -3));
        let bot = carrier(&mut sim, at(-1, -3), "0");
        let mut in_smog = 0;
        for tick in 0..60 {
            let commands = match tick {
                0 => {
                    let mut all = opening(None, unaware);
                    all.push(plan(0, "depot", at(-8, 5)));
                    all
                }
                _ => vec![],
            };
            step(&mut sim, &commands);
            in_smog += u64::from(harmful(&sim, sim.world.machines[&bot].pos));
        }
        in_smog
    };
    let (ours, control) = (stay(false), stay(true));
    eprintln!("{ours} ticks in the smog; blind to it, {control}");
    // Loading its modules takes the first few ticks, and a step two.
    assert!(ours <= 8, "it stood {ours} ticks in the smog");
    assert!(control >= ours * 2, "the control stood {control} ticks");
}

/// The map is as the tests here take it to be: the printer and the
/// deposit, and the passage with its walls, its two gaps, its mouth and
/// its shut end.
#[test]
fn the_map_is_as_the_tests_take_it_to_be() {
    let sim = quiet();
    let open = |x, y| sim.world.passable(at(x, y));
    let printer = mine(&sim).find(|m| m.model == Model::Printer).unwrap();
    assert_eq!(printer.pos, PRINTER);
    assert!(sim.world.tile(at(-6, 3)).unwrap().deposit.is_some());
    for x in 2..=9 {
        assert_eq!(open(x, 4), at(x, 4) == GAP, "({x}, 4)");
        assert_eq!(open(x, 2), at(x, 2) == SIDE_DOOR, "({x}, 2)");
        assert_eq!(open(x, 3), x != 9, "({x}, 3)");
    }
    assert!(open(1, 3) && open(1, 2) && open(1, 4) && open(10, 3));
    assert_eq!((MOUTH.y, END.y), (3, 3));
}
