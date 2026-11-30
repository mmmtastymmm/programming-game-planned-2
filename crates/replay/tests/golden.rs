//! The golden replay (CLAUDE.md; `docs/06`, Testing): `(map, command log)`
//! to a checked-in hash stream. Any behaviour change in `sim` or `lang` —
//! deterministic or not — fails here until the fixture is regenerated on
//! purpose:
//!
//! ```sh
//! UPDATE_GOLDEN=1 cargo test -p replay --test golden
//! ```
//!
//! and the PR explains the hash change. The scenario: the first map, with
//! a sink added beside the spring in its south-west lake, a player team
//! running the bundles under `tests/golden/player/`, and the
//! Fool as the opposition, with a **mid-match redeploy** of the player's
//! `bot` deployment (T7: the hash-affecting path most likely to differ
//! between peers), a speed change, and marks — among them a printer plan
//! the player's bots build, so the rising price, construction and two
//! printers taking turns (Q42) all feed the hash; and, for power (Q62,
//! Q63), a charger, a pylon and a tile of wire that join the two printers
//! and the charger into one grid, and one bot that paces, so that
//! inside the run's 590 ticks a battery falls to low power, the hook runs
//! and the bot recharges; and, for the ground and water (Q65, Q66), a
//! hollow dug beside the lake, a pylon built in it, and a channel cut from
//! the lake that floods the pylon until it dies of it, while the spring
//! and the sink keep the lake's water moving; and, for moving (Q65), the
//! pacing bot first digs a tile and fills the one beside it, falls from
//! the one onto the other, and mines a rock away, and then, pacing at
//! full pace, bonks a bot that has stopped beside its lane; and, for the
//! water network (Q67), a second program for the bots, deployed once the
//! planned printer's site is full, under which they lay wire south from
//! the base, build a tank, a pump beside the flooded hollow and a spout,
//! join the spout to the tank with a tile of wire and of pipe, and dig a
//! hollow that the spout then fills from the lake; and, for waste (Q69),
//! a third program for the bots, deployed once the waterworks' sites are
//! full, under which they build a landfill and an incinerator beside the
//! first printer and a purifier between the tank and the second printer,
//! one bot dumps a little of the second printer's waste in the channel,
//! upstream of the pump, so that the purifier strains the lake's dirt
//! out again, and another carries the rest of that printer's waste into
//! the first until it clogs — which three bots beside it then empty,
//! into the landfill, into the incinerator and onto the ground, where a
//! bot walks through the heap; and, for the air (Q70), that incinerator,
//! fed, burns for the match's last twenty ticks and makes a plume of
//! smog that hurts the bots standing beside it. The alive test asserts on what the match
//! must have done, so a run that did nothing cannot score green.

use lang::Num;
use replay::Replay;
use sim::world::Model;
use sim::{Command, CommandKind, Data, Map, PlanKind, TeamId, TilePos};
use std::path::{Path, PathBuf};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// A raw bundle directory, for the redeploy's second version.
fn bundle(dir: &Path) -> sim::Bundle {
    sim::script::read_bundle(dir).unwrap_or_else(|e| panic!("{e}"))
}

/// The player's tree (Q41), composed: one bundle per robot file.
fn tree(dir: &Path) -> std::collections::BTreeMap<String, sim::Bundle> {
    sim::script::read_tree(dir).unwrap_or_else(|e| panic!("{e}"))
}

/// The fixture's map: the first map, with water that moves. The map has a
/// spring in the far corner of its south-west lake, which brings ground
/// water up to the lake's rim (T47); the fixture adds a sink beside it,
/// which takes the lake down to half a level below, so there is a flow
/// across the lake on every tick of the match, and the channel the
/// scenario cuts from it stays fed. The spring brings up twice what the
/// sink takes, so that the sink still has water to take while the
/// scenario's pump lifts a sink's worth from the hollow (Q67).
///
/// The scenario is timed against this map tick by tick: the ids in
/// `player/robots/bot.py`, `water/main.py` and `waste/main.py`, and the
/// ticks below, were found on it by hand, and what a bot sees changes
/// how long it thinks.
/// A change to the first map's ground is a change to all of them.
fn fixture_map() -> String {
    let mut text = std::fs::read_to_string(data_dir().join("maps/first.toml")).expect("first map");
    assert!(
        text.contains("[[spring]]\nat = [-10, -6]"),
        "the first map has no spring in its south-west lake"
    );
    text.push_str("\n[[sink]]\nat = [-9, -6]\nrate = \"0.05\"\nsill = \"3.5\"\n");
    text
}

/// The hollow the scenario's digger digs first, two tiles north of the
/// lake, and where the pylon the flood takes is built.
const HOLLOW: TilePos = TilePos::new(-10, -3);
/// The channel: the tile between the hollow and the lake, dug last.
const CHANNEL: TilePos = TilePos::new(-10, -4);
/// The ticks the pylon's plan and the channel's are agreed for: after the
/// hollow is dug, at about tick 325, and after the pylon stands in it,
/// five ticks from its plan. A pylon lasts fifty ticks flooded, so the
/// channel is early enough for the run to see it die.
const PYLON_MARK: u64 = 360;
const CHANNEL_MARK: u64 = 385;

/// The ground the scenario's pacing bot works before it paces, east of
/// its lane (`bot.py`'s `CREW`): a tile it digs a level down, the tile
/// east of that, which it fills a level up with the earth and then falls
/// from onto the first, and a rock it mines away.
const DUG: TilePos = TilePos::new(-3, 7);
const FILLED: TilePos = TilePos::new(-2, 7);
const MINED: TilePos = TilePos::new(0, 6);

/// The tick the waterworks program and its plans are agreed for (Q67):
/// two ticks after the planned printer's site is full, at 397, which is
/// when the haulers run out of anything to haul to.
const WATERWORKS: u64 = 399;
/// The waterworks, south of the base beside the flooded hollow: the wire
/// that carries the base's grid down to the tank, the tank, the pump west
/// of it and north of the hollow, the tile east of the tank that takes a
/// wire and a pipe, the spout east of that, and the hollow east of the
/// spout, which `water/main.py` has a bot dig and the spout fills.
const WATER_WIRE: [TilePos; 3] = [
    TilePos::new(-9, 1),
    TilePos::new(-9, 0),
    TilePos::new(-9, -1),
];
const WATER_TANK: TilePos = TilePos::new(-9, -2);
const WATER_PUMP: TilePos = TilePos::new(-10, -2);
const WATER_LINE: TilePos = TilePos::new(-8, -2);
const WATER_SPOUT: TilePos = TilePos::new(-7, -2);
const WATER_HOLLOW: TilePos = TilePos::new(-6, -2);

/// The tick the waste program and its plans are agreed for (Q69): two
/// ticks after the tank's site, the waterworks' last, is full, at 487,
/// which is when the bots next run out of anything to haul to. Nothing
/// the waterworks still do wants a bot: the tank stands at 508, and the
/// spout fills its hollow by itself.
const WASTEWORKS: u64 = 489;
/// The waste works (`waste/main.py`): a landfill north of the tile north
/// of the first printer and an incinerator east of it, so that one bot
/// on that tile, which the deposit is beside too, builds and fills them
/// both; a purifier on the wire between the tank and the second
/// printer, with a tile of pipe north of it, under the second printer's
/// side, and one south of it, under the tank's; and the tile the bot
/// that carries waste into the first printer dumps on, when it has
/// taken it out again.
const LANDFILL: TilePos = TilePos::new(-9, 6);
const INCINERATOR: TilePos = TilePos::new(-8, 5);
const PURIFIER: TilePos = TilePos::new(-9, 0);
const WASTE_PIPE: [TilePos; 2] = [TilePos::new(-9, 1), TilePos::new(-9, -1)];
const HEAP: TilePos = TilePos::new(-11, 4);

/// The canonical golden scenario.
fn golden_replay() -> Replay {
    let map_text = fixture_map();
    let data = Data::load().expect("data");
    let map = Map::parse(&map_text, &data).expect("map");
    let player = TeamId(0);
    let fool = TeamId(1);
    let mut commands = Vec::new();
    // The player's opening set: one deploy per deployment, agreed for tick 0.
    let p = fixture_dir().join("player");
    let composed = tree(&p);
    commands.push(Command::new(
        0,
        player,
        0,
        CommandKind::Deploy {
            deployment: "printer".into(),
            bundle: composed["printer"].clone(),
        },
    ));
    commands.push(Command::new(
        0,
        player,
        1,
        CommandKind::Deploy {
            deployment: "bot".into(),
            bundle: composed["bot"].clone(),
        },
    ));
    // A paint plan and an overlay plan beside the start, for the marks
    // path: agreed for tick 2, since paint and overlay go only on ground
    // the team has seen (Q49), and its first sight lands in tick 1.
    let start = map.teams[0][0];
    commands.push(Command::new(
        2,
        player,
        0,
        CommandKind::Mark {
            at: TilePos::new(start.x, start.y.saturating_add(1)),
            plan: PlanKind::Paint,
            value: Some("red".into()),
        },
    ));
    commands.push(Command::new(
        2,
        player,
        1,
        CommandKind::Mark {
            at: TilePos::new(start.x.saturating_add(1), start.y),
            plan: PlanKind::Overlay,
            value: Some("a".into()),
        },
    ));
    // A printer plan (Q42), which the player's bots haul ore into and
    // build: the rising price, construction and the turn order between two
    // printers all feed the hash.
    commands.push(Command::new(
        0,
        player,
        4,
        CommandKind::Mark {
            at: printer_plan(&map),
            plan: PlanKind::Building,
            value: Some("printer".into()),
        },
    ));
    // Power (Q62): a charger two tiles east of the start, a tile of wire
    // between it and the starting printer, and a pylon whose span reaches
    // the charger and the planned printer, so the three buildings that
    // hold or make charge end as one grid. The wire plan waits for the
    // team's first sight, like paint.
    commands.push(Command::new(
        0,
        player,
        5,
        CommandKind::Mark {
            at: charger_plan(&map),
            plan: PlanKind::Building,
            value: Some("charger".into()),
        },
    ));
    commands.push(Command::new(
        0,
        player,
        6,
        CommandKind::Mark {
            at: pylon_plan(&map),
            plan: PlanKind::Building,
            value: Some("pylon".into()),
        },
    ));
    commands.push(Command::new(
        2,
        player,
        2,
        CommandKind::Mark {
            at: wire_plan(&map),
            plan: PlanKind::Wire,
            value: Some("wire".into()),
        },
    ));
    // The ground and the water (Q65): a hollow a level down, two tiles
    // north of the lake, planned once the team has seen the tile; then a
    // pylon in it; then the tile between it and the lake, which lets the
    // lake in and floods the pylon.
    let down = map
        .tile(HOLLOW)
        .expect("on the map")
        .height
        .level()
        .saturating_sub(1);
    commands.push(Command::new(
        2,
        player,
        3,
        CommandKind::Mark {
            at: HOLLOW,
            plan: PlanKind::Ground,
            value: Some(down.to_string()),
        },
    ));
    commands.push(Command::new(
        PYLON_MARK,
        player,
        0,
        CommandKind::Mark {
            at: HOLLOW,
            plan: PlanKind::Building,
            value: Some("pylon".into()),
        },
    ));
    commands.push(Command::new(
        CHANNEL_MARK,
        player,
        0,
        CommandKind::Mark {
            at: CHANNEL,
            plan: PlanKind::Ground,
            value: Some(down.to_string()),
        },
    ));
    // The water network (Q67): the player's spout has a program from the
    // start, and once the haulers have nothing left to haul to, the
    // `bot` deployment is redeployed with the waterworks program — the
    // same bundle with another `main.py`, so the hooks stay — and the
    // plans it carries out are placed: a line of wire south from the
    // planned printer, a tank at its end with a pump west of it, beside
    // the flooded hollow, and a spout a tile east, joined to the tank by
    // a tile that takes both a wire and a pipe.
    commands.push(Command::new(
        0,
        player,
        7,
        CommandKind::Deploy {
            deployment: "spout".into(),
            bundle: composed["spout"].clone(),
        },
    ));
    // Each later program of the bots is the opening bundle with another
    // `main.py`, so the hooks stay.
    let with_main = |dir: &str| {
        let mut bundle = composed["bot"].clone();
        let path = fixture_dir().join(dir).join("main.py");
        let main = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{dir}/main.py: {e}"));
        for (name, text) in &mut bundle.files {
            if name == "main.py" {
                *text = main.clone();
            }
        }
        bundle
    };
    // A program for `bot` and the plans it carries out, agreed for one
    // tick: the deploy first, then each mark in turn.
    let mut works = |tick: u64, dir: &str, marks: &[(TilePos, PlanKind, &str)]| {
        commands.push(Command::new(
            tick,
            player,
            0,
            CommandKind::Deploy {
                deployment: "bot".into(),
                bundle: with_main(dir),
            },
        ));
        for (seq, (at, plan, value)) in (1u32..).zip(marks) {
            commands.push(Command::new(
                tick,
                player,
                seq,
                CommandKind::Mark {
                    at: *at,
                    plan: *plan,
                    value: Some((*value).into()),
                },
            ));
        }
    };
    works(
        WATERWORKS,
        "water",
        &[
            (WATER_WIRE[0], PlanKind::Wire, "wire"),
            (WATER_WIRE[1], PlanKind::Wire, "wire"),
            (WATER_WIRE[2], PlanKind::Wire, "wire"),
            (WATER_LINE, PlanKind::Wire, "wire"),
            (WATER_LINE, PlanKind::Pipe, "pipe"),
            (WATER_TANK, PlanKind::Building, "tank"),
            (WATER_PUMP, PlanKind::Building, "pump"),
            (WATER_SPOUT, PlanKind::Building, "spout"),
        ],
    );
    // Waste (Q69): once the waterworks' sites are full the `bot`
    // deployment is redeployed again, with the waste program and the
    // plans that one carries out; and the player's purifier is given its
    // program in the same tick, not at the start as its spout was, so
    // that nothing of the match before that tick is other than it was.
    let waste = [
        (LANDFILL, PlanKind::Building, "landfill"),
        (INCINERATOR, PlanKind::Building, "incinerator"),
        (PURIFIER, PlanKind::Building, "purifier"),
        (WASTE_PIPE[0], PlanKind::Pipe, "pipe"),
        (WASTE_PIPE[1], PlanKind::Pipe, "pipe"),
    ];
    works(WASTEWORKS, "waste", &waste);
    commands.push(Command::new(
        WASTEWORKS,
        player,
        u32::try_from(waste.len())
            .expect("a few marks")
            .saturating_add(1),
        CommandKind::Deploy {
            deployment: "purifier".into(),
            bundle: composed["purifier"].clone(),
        },
    ));
    // The Fool's script, tiles relative to its first start.
    let script =
        sim::script::Script::load(&data_dir().join("opposition/fool")).expect("the Fool's script");
    commands.extend(script.resolve(fool, map.teams[1][0]));
    // Mid-match: a speed change, an unmark, and the redeploy of `bot`.
    commands.push(Command::new(40, player, 0, CommandKind::SetSpeed(2)));
    commands.push(Command::new(
        55,
        player,
        0,
        CommandKind::Unmark {
            at: TilePos::new(start.x.saturating_add(1), start.y),
            plan: PlanKind::Overlay,
        },
    ));
    commands.push(Command::new(
        REDEPLOY,
        player,
        0,
        CommandKind::Deploy {
            deployment: "bot".into(),
            bundle: bundle(&fixture_dir().join("red2")),
        },
    ));

    // Built in code, not saved from a match, so it records no version and
    // no final hash (Q60): the stored hash stream is what it is held to.
    Replay {
        map: map_text,
        commands,
        ticks: 590,
        version: None,
        final_hash: None,
        team: None,
    }
}

/// The tick the golden scenario's `bot` redeploy to the guards is agreed
/// for, of its 590: after the pacing bot has run its battery down to the
/// low-power level and recharged, the waterworks stand and pump by
/// themselves, and the waste program has done the last thing it is there
/// for — the first printer clogs at 567, three bots empty it at 570, and
/// the bot that walks through the heap one of them dumps is off it at
/// 577. The print the clog held comes out at 580, under the guards.
const REDEPLOY: u64 = 578;

fn charger_plan(map: &Map) -> TilePos {
    let start = map.teams[0][0];
    TilePos::new(start.x.saturating_add(2), start.y)
}

fn wire_plan(map: &Map) -> TilePos {
    let start = map.teams[0][0];
    TilePos::new(start.x.saturating_add(1), start.y)
}

fn pylon_plan(map: &Map) -> TilePos {
    let start = map.teams[0][0];
    TilePos::new(start.x.saturating_add(2), start.y.saturating_sub(1))
}

/// Where the golden scenario's printer plan goes: two tiles south of the
/// player's start.
fn printer_plan(map: &Map) -> TilePos {
    let start = map.teams[0][0];
    TilePos::new(start.x, start.y.saturating_sub(2))
}

/// The golden scenario stepped tick by tick, as `Replay::execute` steps
/// it, counting what only shows on the way: bot-ticks spent in
/// `on_low_power`, and recharges — a bot's charge jumping, where its own
/// solar adds a tenth a tick.
fn power_seen(replay: &Replay) -> (u32, u32) {
    let data = Data::load().expect("data");
    let mut sim = sim::Sim::new(Map::parse(&replay.map, &data).expect("map"));
    let log = replay.log();
    let five = lang::Num::from_int(5).expect("five");
    let mut before: std::collections::BTreeMap<sim::EntityId, lang::Num> = Default::default();
    let (mut hooks, mut recharges) = (0u32, 0u32);
    for tick in 1..=replay.ticks {
        let mut commands = if tick == 1 {
            log.sets_for(0)
        } else {
            Vec::new()
        };
        commands.extend(log.sets_for(tick));
        sim.step(&commands, &[]);
        for m in sim.world.machines.values() {
            if m.team != TeamId(0) || m.model != Model::Bot {
                continue;
            }
            if let Some(was) = before.insert(m.id, m.charge)
                && m.charge.checked_sub(was).is_ok_and(|gain| gain > five)
            {
                recharges = recharges.saturating_add(1);
            }
            if m.program
                .as_ref()
                .is_some_and(|p| p.mode_name() == "low_power")
            {
                hooks = hooks.saturating_add(1);
            }
        }
    }
    (hooks, recharges)
}

/// What the water did, seen tick by tick.
struct WaterSeen {
    /// Ticks on which the lake's tiles held other water than the tick
    /// before: the lake finding its level.
    lake_moved: u32,
    /// The least and the most the ground water held after a tick.
    ground: (u64, u64),
    /// Whether the water on the tiles and under them ever summed to
    /// anything but what the map began with.
    total_held: bool,
    /// Ticks the pylon in the hollow stood there, and of them the ticks
    /// it was flooded and dark.
    pylon: u32,
    flooded: u32,
    /// Its health when last seen, and whether it was flooded then.
    last: Option<(lang::Num, bool)>,
    /// Ticks the spout ended turned east, and ticks the water in the
    /// hollow it faces rose; and whether it ever rose on any other.
    pouring: u32,
    poured: u32,
    rose_unpoured: bool,
    /// The most the scenario's tank ever held, in parts.
    stored: u32,
}

/// The golden scenario stepped tick by tick for its water: the lake, the
/// ground water, and the pylon in the hollow.
fn water_seen(replay: &Replay) -> WaterSeen {
    let data = Data::load().expect("data");
    let mut sim = sim::Sim::new(Map::parse(&replay.map, &data).expect("map"));
    let log = replay.log();
    let lake: Vec<usize> = [(-10, -6), (-9, -6), (-10, -5), (-9, -5)]
        .into_iter()
        .map(|(x, y)| sim.world.tile_index(TilePos::new(x, y)).expect("lake"))
        .collect();
    let water =
        |sim: &sim::Sim| -> Vec<u32> { lake.iter().map(|i| sim.world.tiles[*i].water).collect() };
    let total = sim.world.water_total();
    let mut before = water(&sim);
    let mut seen = WaterSeen {
        lake_moved: 0,
        ground: (sim.world.ground_water, sim.world.ground_water),
        total_held: true,
        pylon: 0,
        flooded: 0,
        last: None,
        pouring: 0,
        poured: 0,
        rose_unpoured: false,
        stored: 0,
    };
    let hollow = sim.world.tile_index(WATER_HOLLOW).expect("hollow");
    let mut hollow_held = sim.world.tiles[hollow].water;
    for tick in 1..=replay.ticks {
        let mut commands = if tick == 1 {
            log.sets_for(0)
        } else {
            Vec::new()
        };
        commands.extend(log.sets_for(tick));
        sim.step(&commands, &[]);
        let now = water(&sim);
        if now != before {
            seen.lake_moved = seen.lake_moved.saturating_add(1);
        }
        before = now;
        let ground = sim.world.ground_water;
        seen.ground = (seen.ground.0.min(ground), seen.ground.1.max(ground));
        seen.total_held &= sim.world.water_total() == total;
        let pylon = sim
            .world
            .machines
            .values()
            .find(|m| m.model == Model::Pylon && m.pos == HOLLOW);
        if let Some(m) = pylon {
            seen.pylon = seen.pylon.saturating_add(1);
            if m.flooded && !m.powered {
                seen.flooded = seen.flooded.saturating_add(1);
            }
            seen.last = Some((m.health, m.flooded));
        }
        // The spout turns in its slice and the network step pours in the
        // same tick, so a tick the hollow rose in ends with it turned.
        let turned = sim
            .world
            .machines
            .values()
            .any(|m| m.model == Model::Spout && m.pouring == Some(sim::map::Dir::E));
        let rose = sim.world.tiles[hollow].water > hollow_held;
        hollow_held = sim.world.tiles[hollow].water;
        seen.pouring = seen.pouring.saturating_add(u32::from(turned));
        seen.poured = seen.poured.saturating_add(u32::from(rose));
        seen.rose_unpoured |= rose && !turned;
        let stored = sim
            .world
            .machines
            .values()
            .filter(|m| m.model == Model::Tank)
            .map(|m| m.water)
            .max()
            .unwrap_or(0);
        seen.stored = seen.stored.max(stored);
    }
    seen
}

fn tile_at(w: &sim::World, at: TilePos) -> &sim::world::Tile {
    w.tile(at).expect("on the map")
}

/// What moving did (Q65; `docs/03`, Moving), seen tick by tick.
struct MovingSeen {
    /// The most pace a player bot ever had.
    pace: u64,
    /// Each fall: a bot that a tick left on a tile lower than the one it
    /// stood on by more than a step — the levels, and the health it lost
    /// in that tick.
    falls: Vec<(u8, lang::Num)>,
    /// The ticks a bonk was heard beginning.
    bonks: u32,
    /// Each bonk that put a bot a tile onward: the tick, what that bot
    /// was doing, and whether the bonk ended it with nothing done — no
    /// action left, and its load as it was. A bot that left the tile by
    /// a move of its own is none of these: it was in that move as the
    /// tick began, or was heard beginning it in the tick.
    shoved: Vec<(u64, Option<&'static str>, bool)>,
}

/// The golden scenario stepped tick by tick for its moving.
fn moving_seen(replay: &Replay) -> MovingSeen {
    use sim::world::Effect;
    let data = Data::load().expect("data");
    let mut sim = sim::Sim::new(Map::parse(&replay.map, &data).expect("map"));
    let log = replay.log();
    let step = data.world.height.step;
    let mut seen = MovingSeen {
        pace: 0,
        falls: Vec::new(),
        bonks: 0,
        shoved: Vec::new(),
    };
    for tick in 1..=replay.ticks {
        let mut commands = if tick == 1 {
            log.sets_for(0)
        } else {
            Vec::new()
        };
        commands.extend(log.sets_for(tick));
        // Where every bot stood and what it had as the tick began, and
        // the bonks that will complete in it.
        let before: std::collections::BTreeMap<sim::EntityId, (TilePos, lang::Num)> = sim
            .world
            .machines
            .values()
            .filter(|m| m.model == Model::Bot)
            .map(|m| (m.id, (m.pos, m.health)))
            .collect();
        let due: Vec<_> = sim
            .world
            .machines
            .values()
            .filter_map(|m| match m.action.as_ref() {
                Some(a) if a.remaining <= 1 => match a.effect {
                    Effect::Bonk { to, target } => Some((to, target)),
                    _ => None,
                },
                _ => None,
            })
            .filter_map(|(to, target)| {
                let t = sim.world.machines.get(&target)?;
                (t.pos == to && !t.in_move()).then(|| (to, target, t.busy(), t.load.clone()))
            })
            .collect();
        sim.step(&commands, &[]);
        let w = &sim.world;
        let level = |p: TilePos| w.tile(p).expect("on the map").height.level();
        for m in w.machines.values().filter(|m| m.model == Model::Bot) {
            if m.team == TeamId(0) {
                seen.pace = seen.pace.max(m.pace);
            }
            let Some((pos, health)) = before.get(&m.id).copied() else {
                continue;
            };
            let fell = level(pos).saturating_sub(level(m.pos));
            if m.pos != pos && fell > step {
                let lost = health.checked_sub(m.health).expect("health");
                seen.falls.push((fell, lost));
            }
        }
        seen.bonks = seen.bonks.saturating_add(
            w.sounds_prev
                .iter()
                .filter(|snd| snd.cause == "bonk")
                .count() as u32,
        );
        for (to, target, busy, load) in due {
            let Some(t) = w.machines.get(&target) else {
                continue;
            };
            let left = w
                .sounds_prev
                .iter()
                .any(|snd| snd.cause == "move" && snd.pos == to);
            if t.pos != to && !left {
                seen.shoved
                    .push((tick, busy, t.action.is_none() && t.load == load));
            }
        }
    }
    seen
}

/// What the waste did (Q69; `docs/10`), seen tick by tick. An amount of
/// waste a bot gave or took is one a bot beside the place lost or gained
/// in that tick: nothing moves waste but a bot.
struct WasteSeen {
    /// The ticks the first printer ended clogged; whether its store was
    /// then short of room for a tick's waste; the ticks its print had
    /// left as it clogged; the ticks that print stood still, each the
    /// tick after a clogged one; and whether it ever moved in such a
    /// tick.
    clogged: Vec<u64>,
    full: bool,
    stuck: u64,
    held: u64,
    ran: bool,
    /// What each bot beside it took out of it while it was clogged.
    emptied: Vec<Num>,
    /// After the clog: the ticks its print counted down, and the tick a
    /// bot it had been printing came out beside it.
    resumed: u32,
    came_out: Option<u64>,
    /// Each tick the landfill's store rose: the tick, by how much, and
    /// whether a bot beside it gave that.
    kept: Vec<(u64, Num, bool)>,
    /// The same of the incinerator; the ticks it stood and burned
    /// nothing, and the ticks it burned its rate; and whether its
    /// grid's generation was, on every one of them, what the grid's
    /// other buildings make, and the incinerator's more as it burned.
    fed: Vec<(u64, Num, bool)>,
    cold: u32,
    burned: u32,
    generated: bool,
    /// The tick waste first lay on the heap's tile, how much, whether a
    /// bot beside it gave that, and whether the tile was wet.
    heaped: Option<(u64, Num, bool, bool)>,
    /// The tick of each bot-tick that ended on a tile holding waste, and
    /// how many of them cost the bot exactly what waste underfoot takes;
    /// and the bots that stood on such a tile and were later off it.
    stood: Vec<u64>,
    hurt: usize,
    crossed: std::collections::BTreeSet<sim::EntityId>,
    /// Each tick the dirt of the world rose — in the water on the tiles
    /// and in the tanks together: the tick, the grains it rose by, the
    /// grains of waste a bot beside the channel gave in that tick, and
    /// whether the channel held dirt as it ended.
    dissolved: Vec<(u64, u64, Num, bool)>,
    /// The most dirt the channel and the hollow north of it ever held,
    /// in grains.
    channel: u32,
    hollow: u32,
    /// The purifier: the ticks it ended turned north; whether on every
    /// one of them its network was the second printer's and not the
    /// tank's; the ticks its store rose; whether its store or its tank
    /// ever rose in a tick it ended turned nowhere; whether its store
    /// ever rose by more than the dirt the tiles and the tanks lost in
    /// that tick; and whether its tank ever held dirt.
    turned: u32,
    apart: bool,
    strained: u32,
    unturned: bool,
    from_nothing: bool,
    dirty: bool,
}

/// `a - b`, where the scenario never has it overflow.
fn less(a: Num, b: Num) -> Num {
    a.checked_sub(b).expect("in range")
}

/// The golden scenario stepped tick by tick for its waste.
fn waste_seen(replay: &Replay) -> WasteSeen {
    use std::collections::BTreeMap;
    let data = Data::load().expect("data");
    let mut sim = sim::Sim::new(Map::parse(&replay.map, &data).expect("map"));
    let log = replay.log();
    let player = TeamId(0);
    let grains = Num::from_int(i128::from(data.world.waste.grains)).expect("grains");
    let damage = data.world.waste.damage;
    let print_waste = data.model("printer").print_waste;
    let burn = data.model("incinerator").burn_rate;
    let first = sim
        .world
        .machines
        .values()
        .find(|m| m.team == player && m.model == Model::Printer)
        .expect("the map's printer")
        .id;
    let waste = |held: &BTreeMap<String, Num>| held.get("waste").copied().unwrap_or(Num::ZERO);
    let index = |sim: &sim::Sim, at: TilePos| sim.world.tile_index(at).expect("on the map");
    let (heap, channel, hollow) = (index(&sim, HEAP), index(&sim, CHANNEL), index(&sim, HOLLOW));
    // The dirt of the world, but for what a purifier's tank holds, which
    // is asserted to be none.
    let dirt = |w: &sim::World| -> u64 {
        let tiles = w.tiles.iter().map(|t| u64::from(t.dirt));
        let tanks = w
            .machines
            .values()
            .filter(|m| m.model != Model::Purifier)
            .map(|m| u64::from(m.dirt));
        tiles.chain(tanks).fold(0, u64::saturating_add)
    };
    let mut seen = WasteSeen {
        clogged: Vec::new(),
        full: true,
        stuck: 0,
        held: 0,
        ran: false,
        emptied: Vec::new(),
        resumed: 0,
        came_out: None,
        kept: Vec::new(),
        fed: Vec::new(),
        cold: 0,
        burned: 0,
        generated: true,
        heaped: None,
        stood: Vec::new(),
        hurt: 0,
        crossed: Default::default(),
        dissolved: Vec::new(),
        channel: 0,
        hollow: 0,
        turned: 0,
        apart: true,
        strained: 0,
        unturned: false,
        from_nothing: false,
        dirty: false,
    };
    // As the tick before left them: each player bot's tile, load of
    // waste and health; each building's store of waste; the first
    // printer's print and whether it was clogged; the purifier's tank;
    // the heap; and the dirt of the world.
    let mut bots: BTreeMap<sim::EntityId, (TilePos, Num, Num)> = BTreeMap::new();
    let mut stores: BTreeMap<sim::EntityId, Num> = BTreeMap::new();
    let (mut printing, mut was_clogged) = (0u64, false);
    let mut passed = 0u32;
    let mut lying = Num::ZERO;
    let mut dirt_was = dirt(&sim.world);
    let mut on_waste: std::collections::BTreeSet<sim::EntityId> = Default::default();
    for tick in 1..=replay.ticks {
        let mut commands = if tick == 1 {
            log.sets_for(0)
        } else {
            Vec::new()
        };
        commands.extend(log.sets_for(tick));
        sim.step(&commands, &[]);
        let w = &sim.world;
        let now: BTreeMap<sim::EntityId, (TilePos, Num, Num)> = w
            .machines
            .values()
            .filter(|m| m.team == player && m.model == Model::Bot)
            .map(|m| (m.id, (m.pos, waste(&m.load), m.health)))
            .collect();
        // What each bot's load of waste fell by in this tick, and rose
        // by, with where the bot ended it.
        let moved = |gave: bool| -> Vec<(TilePos, Num)> {
            now.iter()
                .filter_map(|(id, (pos, load, _))| {
                    let (_, was, _) = bots.get(id)?;
                    let by = if gave {
                        less(*was, *load)
                    } else {
                        less(*load, *was)
                    };
                    (by > Num::ZERO).then_some((*pos, by))
                })
                .collect()
        };
        let (gave, took) = (moved(true), moved(false));
        let gave_at = |at: TilePos, amount: Num| {
            gave.iter()
                .any(|(pos, by)| (*pos == at || pos.is_adjacent(at)) && *by == amount)
        };
        let store = |id: sim::EntityId| stores.get(&id).copied().unwrap_or(Num::ZERO);

        // The first printer.
        let p = &w.machines[&first];
        let held = waste(&p.store);
        if p.clogged {
            if seen.clogged.is_empty() {
                seen.stuck = p.printing;
            }
            seen.clogged.push(tick);
            seen.full &= less(waste(&p.store_capacity), held) < print_waste;
        }
        if was_clogged {
            if p.printing == printing && printing > 0 {
                seen.held = seen.held.saturating_add(1);
            } else {
                seen.ran = true;
            }
            if held < store(first) {
                seen.emptied.extend(
                    took.iter()
                        .filter(|(pos, _)| pos.is_adjacent(p.pos))
                        .map(|(_, by)| *by),
                );
            }
        } else if !seen.clogged.is_empty() {
            if p.printing.saturating_add(1) == printing {
                seen.resumed = seen.resumed.saturating_add(1);
            }
            let printed = now
                .iter()
                .any(|(id, (pos, ..))| !bots.contains_key(id) && pos.is_adjacent(p.pos));
            if printing == 1 && printed && seen.came_out.is_none() {
                seen.came_out = Some(tick);
            }
        }
        (printing, was_clogged) = (p.printing, p.clogged);

        // The landfill and the incinerator.
        let of = |model: Model| {
            w.machines
                .values()
                .find(|m| m.team == player && m.model == model)
        };
        if let Some(m) = of(Model::Landfill) {
            let (was, held) = (store(m.id), waste(&m.store));
            if held > was {
                let by = less(held, was);
                seen.kept.push((tick, by, gave_at(m.pos, by)));
            }
        }
        if let Some(m) = of(Model::Incinerator) {
            let (was, held) = (store(m.id), waste(&m.store));
            // What it was fed, if anything: what a bot beside it gave
            // that accounts for its store, burning or not.
            let fed = gave.iter().find(|(pos, by)| {
                let with = was.checked_add(*by).expect("in range");
                pos.is_adjacent(m.pos) && (with == held || less(with, burn) == held)
            });
            let with = fed.map_or(was, |(_, by)| was.checked_add(*by).expect("in range"));
            let burning = with > held && less(with, held) == burn;
            if let Some((_, by)) = fed {
                seen.fed.push((tick, *by, true));
            } else if held > was {
                seen.fed.push((tick, less(held, was), false));
            }
            if burning {
                seen.burned = seen.burned.saturating_add(1);
            } else {
                seen.cold = seen.cold.saturating_add(1);
            }
            let others = w
                .machines
                .values()
                .filter(|o| o.team == player && o.is_building() && o.model != Model::Site)
                .filter(|o| o.grid == m.grid && o.id != m.id && !o.flooded)
                .fold(Num::ZERO, |sum, o| {
                    sum.checked_add(data.model(o.model.name()).generation)
                        .expect("in range")
                });
            let own = if burning {
                data.model("incinerator").generation
            } else {
                Num::ZERO
            };
            let figures = w.teams[&player]
                .grids
                .iter()
                .find(|g| Some(g.grid) == m.grid);
            seen.generated &=
                figures.is_some_and(|g| g.generation == others.checked_add(own).expect("in range"));
        }

        // The heap, and bots on waste.
        let on_heap = w.tiles[heap].waste;
        if on_heap > lying && seen.heaped.is_none() {
            let by = less(on_heap, lying);
            seen.heaped = Some((tick, by, gave_at(HEAP, by), w.is_wet(heap)));
        }
        lying = on_heap;
        let mut standing = std::collections::BTreeSet::new();
        for (id, (pos, _, health)) in &now {
            if w.tile(*pos).expect("on the map").waste <= Num::ZERO {
                continue;
            }
            standing.insert(*id);
            seen.stood.push(tick);
            if bots
                .get(id)
                .is_some_and(|(.., was)| less(*was, *health) == damage)
            {
                seen.hurt = seen.hurt.saturating_add(1);
            }
        }
        seen.crossed.extend(
            on_waste
                .iter()
                .filter(|id| now.contains_key(id) && !standing.contains(id)),
        );
        on_waste.extend(standing);

        // Dirt.
        let dirt_now = dirt(w);
        if dirt_now > dirt_was {
            let by = gave
                .iter()
                .filter(|(pos, _)| pos.is_adjacent(CHANNEL))
                .fold(Num::ZERO, |sum, (_, by)| {
                    sum.checked_add(*by).expect("in range")
                });
            seen.dissolved.push((
                tick,
                dirt_now.saturating_sub(dirt_was),
                by.checked_mul(grains).expect("in range"),
                w.tiles[channel].dirt > 0,
            ));
        }
        seen.channel = seen.channel.max(w.tiles[channel].dirt);
        seen.hollow = seen.hollow.max(w.tiles[hollow].dirt);

        // The purifier.
        if let Some(m) = of(Model::Purifier) {
            let (was, held) = (store(m.id), waste(&m.store));
            let rose = held > was;
            if m.pouring == Some(sim::map::Dir::N) {
                seen.turned = seen.turned.saturating_add(1);
                let second = w
                    .machines
                    .values()
                    .find(|o| o.team == player && o.model == Model::Printer && o.id != first);
                let tank = of(Model::Tank);
                seen.apart &= m.network.is_some()
                    && second.is_some_and(|o| o.network == m.network)
                    && tank.is_some_and(|o| o.network.is_some() && o.network != m.network);
            } else if rose || m.water > passed {
                seen.unturned = true;
            }
            if rose {
                seen.strained = seen.strained.saturating_add(1);
                let lost = Num::from_int(i128::from(dirt_was.saturating_sub(dirt_now)));
                let strained = less(held, was).checked_mul(grains).expect("in range");
                seen.from_nothing |= lost.is_ok_and(|lost| strained > lost);
            }
            seen.dirty |= m.dirt > 0;
            passed = m.water;
        }
        dirt_was = dirt_now;

        bots = now;
        stores = w
            .machines
            .values()
            .filter(|m| m.team == player && m.is_building())
            .map(|m| (m.id, waste(&m.store)))
            .collect();
    }
    seen
}

/// What the smog did (Q70; `docs/11`), seen tick by tick.
struct SmogSeen {
    /// The ticks the incinerator ended `burning`.
    burned: Vec<u64>,
    /// The first tick that ended with smog on any tile, and the last.
    first: Option<u64>,
    last: Option<u64>,
    /// The first tick on which the smog of the map was not what a walk
    /// of every tile makes of the tick before's, with the incinerator's
    /// `smog_rate` added to its own tile if it burned and nothing added
    /// anywhere if it did not.
    astray: Option<u64>,
    /// The ticks the incinerator's tile ended holding more smog than
    /// the tick before left on it.
    rose: Vec<u64>,
    /// The most smog the incinerator's tile ever held, and the least of
    /// what the four tiles beside it each held at their most.
    peak: u32,
    beside: u32,
    /// The first tick each of the four tiles beside it held any.
    spread: [Option<u64>; 4],
    /// The most tiles that held smog at once, the most that held
    /// `smog.harm` or more, and the furthest any tile that held smog
    /// was from the incinerator, by rows or by columns.
    tiles: usize,
    harmful: usize,
    reach: i32,
    /// Each bot-tick in smog thick enough to harm, as the tick, the
    /// bot, and the health it lost in that tick: a bot that, in step
    /// 4, stood on a tile the last smog step had left at `smog.harm` or
    /// more.
    stood: Vec<(u64, sim::EntityId, Num)>,
    /// How many of those ended on a tile that held waste.
    on_waste: usize,
    /// The smog left on the map as the match ends.
    left: u64,
}

/// One smog step by a walk of every tile (`docs/11`, The smog step):
/// `made` on its tile, a fifth of each difference to every side that
/// holds less, worked out from one state, and `decay` off every tile.
fn smog_walk(before: &[u32], width: usize, made: Option<(usize, u32)>, decay: u32) -> Vec<u32> {
    let mut from = before.to_vec();
    if let Some((idx, rate)) = made {
        from[idx] = from[idx].saturating_add(rate);
    }
    let rows = from.len().checked_div(width).unwrap_or(0);
    let mut after = from.clone();
    for row in 0..rows {
        for col in 0..width {
            let idx = row.saturating_mul(width).saturating_add(col);
            let mut sides = Vec::new();
            if row.saturating_add(1) < rows {
                sides.push(idx.saturating_add(width));
            }
            if col.saturating_add(1) < width {
                sides.push(idx.saturating_add(1));
            }
            if row > 0 {
                sides.push(idx.saturating_sub(width));
            }
            if col > 0 {
                sides.push(idx.saturating_sub(1));
            }
            for side in sides {
                let gift = from[idx]
                    .saturating_sub(from[side])
                    .checked_div(5)
                    .unwrap_or(0);
                after[idx] = after[idx].saturating_sub(gift);
                after[side] = after[side].saturating_add(gift);
            }
        }
    }
    after.iter().map(|s| s.saturating_sub(decay)).collect()
}

/// The golden scenario stepped tick by tick for its smog.
fn smog_seen(replay: &Replay) -> SmogSeen {
    use std::collections::BTreeMap;
    let data = Data::load().expect("data");
    let mut sim = sim::Sim::new(Map::parse(&replay.map, &data).expect("map"));
    let log = replay.log();
    let player = TeamId(0);
    let smog = data.world.smog;
    let rate = data.model("incinerator").smog_rate;
    let width = sim.world.map.width as usize;
    let at = sim.world.tile_index(INCINERATOR).expect("on the map");
    let sides: Vec<usize> = [(0, 1), (1, 0), (0, -1), (-1, 0)]
        .iter()
        .map(|(dx, dy)| {
            let p = TilePos::new(
                INCINERATOR.x.saturating_add(*dx),
                INCINERATOR.y.saturating_add(*dy),
            );
            sim.world.tile_index(p).expect("on the map")
        })
        .collect();
    let mut seen = SmogSeen {
        burned: Vec::new(),
        first: None,
        last: None,
        astray: None,
        rose: Vec::new(),
        peak: 0,
        beside: 0,
        spread: [None; 4],
        tiles: 0,
        harmful: 0,
        reach: 0,
        stood: Vec::new(),
        on_waste: 0,
        left: 0,
    };
    let mut most_beside = [0u32; 4];
    // As the tick before left them: every tile's smog, and every bot's
    // health, whichever team's.
    let mut was: Vec<u32> = sim.world.tiles.iter().map(|t| t.smog).collect();
    let mut bots: BTreeMap<sim::EntityId, Num> = BTreeMap::new();
    for tick in 1..=replay.ticks {
        let mut commands = if tick == 1 {
            log.sets_for(0)
        } else {
            Vec::new()
        };
        commands.extend(log.sets_for(tick));
        sim.step(&commands, &[]);
        let w = &sim.world;
        let now: Vec<u32> = w.tiles.iter().map(|t| t.smog).collect();
        let burning = w
            .machines
            .values()
            .any(|m| m.team == player && m.model == Model::Incinerator && m.burning);
        // Nothing else burns, on either team.
        assert!(
            w.machines
                .values()
                .all(|m| !m.burning || (m.model == Model::Incinerator && m.pos == INCINERATOR)),
            "something other than the player's incinerator burned at tick {tick}"
        );
        if burning {
            seen.burned.push(tick);
        }
        let walked = smog_walk(&was, width, burning.then_some((at, rate)), smog.decay);
        if walked != now && seen.astray.is_none() {
            seen.astray = Some(tick);
        }
        if now[at] > was[at] {
            seen.rose.push(tick);
        }
        seen.peak = seen.peak.max(now[at]);
        for (i, side) in sides.iter().enumerate() {
            most_beside[i] = most_beside[i].max(now[*side]);
            if now[*side] > 0 && seen.spread[i].is_none() {
                seen.spread[i] = Some(tick);
            }
        }
        let held = now.iter().filter(|s| **s > 0).count();
        if held > 0 {
            seen.first = seen.first.or(Some(tick));
            seen.last = Some(tick);
        }
        seen.tiles = seen.tiles.max(held);
        seen.harmful = seen
            .harmful
            .max(now.iter().filter(|s| **s >= smog.harm).count());
        for p in w.map.positions() {
            let idx = w.tile_index(p).expect("on the map");
            if now[idx] > 0 {
                let far = p.x.abs_diff(INCINERATOR.x).max(p.y.abs_diff(INCINERATOR.y));
                seen.reach = seen.reach.max(i32::try_from(far).expect("on the map"));
            }
        }
        // A bot stands, in step 4, on the tile it ends the tick on:
        // moves land in step 3 and nothing moves a bot after. The smog
        // that step reads is the smog the tick before left.
        let health: BTreeMap<sim::EntityId, Num> = w
            .machines
            .values()
            .filter(|m| m.is_bot())
            .map(|m| (m.id, m.health))
            .collect();
        for m in w.machines.values().filter(|m| m.is_bot()) {
            let idx = w.tile_index(m.pos).expect("on the map");
            let Some(before) = bots.get(&m.id) else {
                continue;
            };
            if was[idx] >= smog.harm {
                seen.stood.push((tick, m.id, less(*before, m.health)));
                if w.tiles[idx].waste > Num::ZERO {
                    seen.on_waste = seen.on_waste.saturating_add(1);
                }
            }
        }
        bots = health;
        was = now;
    }
    seen.beside = most_beside.into_iter().min().unwrap_or(0);
    seen.left = was
        .iter()
        .map(|s| u64::from(*s))
        .fold(0, u64::saturating_add);
    seen
}

fn hashes_to_text(hashes: &[u64]) -> String {
    hashes.iter().map(|h| format!("{h:016x}\n")).collect()
}

#[test]
fn golden_replay_matches_stored_fixture() {
    let dir = fixture_dir();
    let replay_path = dir.join("showcase.replay.ron");
    let hashes_path = dir.join("showcase.hashes.txt");
    let replay = golden_replay();
    let run = replay.execute();
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&replay_path, replay.to_ron()).expect("write replay fixture");
        std::fs::write(&hashes_path, hashes_to_text(&run.hashes)).expect("write hash fixture");
        eprintln!("golden fixtures regenerated — explain the hash change in the PR (CLAUDE.md)");
        return;
    }
    let stored_replay = Replay::from_ron(
        &std::fs::read_to_string(&replay_path).expect("stored replay fixture exists"),
    )
    .expect("stored replay parses");
    assert_eq!(
        stored_replay, replay,
        "the in-code scenario and the stored artifact diverged — regenerate with UPDATE_GOLDEN=1 and explain why in the PR"
    );
    let stored_hashes = std::fs::read_to_string(&hashes_path).expect("stored hashes exist");
    assert_eq!(
        stored_hashes,
        hashes_to_text(&run.hashes),
        "replay hash drift: sim behaviour changed. If intentional, regenerate with UPDATE_GOLDEN=1 and explain the change in the PR (CLAUDE.md)"
    );
}

/// The fixture is only worth its bytes if the match genuinely happened.
#[test]
fn golden_scenario_is_alive() {
    let replay = golden_replay();
    let run = replay.execute();
    assert!(
        run.dropped.is_empty(),
        "commands were dropped: {:?}",
        run.dropped
    );
    // Written out, not read from the scenario: a scenario cut short must
    // fail here, not agree with itself.
    assert_eq!(
        run.hashes.len(),
        590,
        "the match ended early: {:?}",
        run.sim.ended()
    );
    assert!(
        run.hashes.windows(2).all(|w| w[0] != w[1]),
        "two consecutive ticks hashed the same"
    );
    let w = &run.sim.world;
    let bots = |t: u32| {
        w.machines
            .values()
            .filter(|m| m.team == TeamId(t) && m.model == Model::Bot)
            .count()
    };
    assert!(bots(0) >= 2, "the player printed {} bots", bots(0));
    assert!(bots(1) >= 2, "the Fool printed {} bots", bots(1));
    assert!(
        w.machines
            .values()
            .any(|m| m.team == TeamId(1) && matches!(m.model, Model::Depot | Model::Site)),
        "the Fool placed no site"
    );
    assert!(
        w.machines.values().any(|m| m.team == TeamId(0)
            && m.deployment.as_deref() == Some("bot")
            && m.program
                .as_ref()
                .is_some_and(|p| p.global("guard").is_some())),
        "no player bot took the redeploy"
    );
    // The first program wore its job as its color (Q43); the redeploy's
    // program sets none, so a color still worn at the end survived it.
    assert!(
        w.machines
            .values()
            .any(|m| m.team == TeamId(0) && matches!(m.color.as_deref(), Some("orange" | "cyan"))),
        "no player bot wears a job color"
    );
    let ore_moved = w.tiles.iter().any(|t| {
        t.deposit
            .as_ref()
            .is_some_and(|d| d.amount["ore"] < d.cap["ore"])
    }) || w.machines.values().any(|m| {
        m.load.values().any(|v| *v > lang::Num::ZERO)
            || m.store.values().any(|v| *v > lang::Num::ZERO)
    });
    assert!(ore_moved, "no ore was ever picked");
    assert_eq!(w.speed, 2, "the SetSpeed did not land");
    // The bots built the planned printer (by about tick 457), so the
    // player ends with two, and the plan was consumed.
    let printers: Vec<u32> = w
        .machines
        .values()
        .filter(|m| m.team == TeamId(0) && m.model == Model::Printer)
        .map(|m| m.id.0)
        .collect();
    assert_eq!(printers.len(), 2, "the planned printer was never built");
    assert!(w.plans(TeamId(0), printer_plan(&w.map)).is_none());
    // Power (Q62, Q63): the charger and the pylon were built and the wire
    // laid, and with the second printer they are one grid, labelled by
    // its oldest building, the starting printer.
    let player = TeamId(0);
    let of = |model: Model| -> Vec<&sim::world::Machine> {
        w.machines
            .values()
            .filter(|m| m.team == player && m.model == model)
            .collect()
    };
    assert_eq!(
        of(Model::Charger).len(),
        1,
        "the planned charger was never built"
    );
    // The base's pylon alone: the one in the hollow is gone by now.
    assert_eq!(
        of(Model::Pylon).len(),
        1,
        "the planned pylon was never built, or the flooded one outlived the run"
    );
    assert_eq!(of(Model::Pylon)[0].pos, pylon_plan(&w.map));
    assert!(
        of(Model::Pylon)[0].program.is_none(),
        "a pylon runs no program"
    );
    assert!(
        w.has_wire(player, wire_plan(&w.map)),
        "the planned wire was never laid"
    );
    assert!(w.plans(player, wire_plan(&w.map)).is_none());
    let first = printers.iter().min().copied().map(sim::EntityId);
    // Nothing the bots began is left half built: a site is on no grid,
    // and the loop below would say only that.
    let sites: Vec<_> = of(Model::Site)
        .iter()
        .map(|m| (m.becomes.map(Model::name), m.pos))
        .collect();
    assert!(sites.is_empty(), "left as sites: {sites:?}");
    // And every plan the scenario marks for a building, a wire, a pipe
    // or the ground was carried out: the blocks below say what stands
    // where, and this says which plan was left when one was.
    let left: Vec<_> = replay
        .commands
        .iter()
        .filter_map(|c| match &c.kind {
            CommandKind::Mark { at, plan, .. } if c.sender == player => {
                let open = w.plans(player, *at).is_some_and(|p| match plan {
                    PlanKind::Building => p.building.is_some(),
                    PlanKind::Wire => p.wire.is_some(),
                    PlanKind::Pipe => p.pipe.is_some(),
                    PlanKind::Ground => p.ground.is_some(),
                    _ => false,
                });
                open.then_some((plan.name(), *at))
            }
            _ => None,
        })
        .collect();
    assert!(
        left.is_empty(),
        "plans the bots never carried out: {left:?}"
    );
    for m in w
        .machines
        .values()
        .filter(|m| m.team == player && m.is_building())
    {
        assert_eq!(m.grid, first, "{} is on another grid", m.name);
        assert!(m.powered, "{} is dark", m.name);
    }
    assert_eq!(w.teams[&player].grids.len(), 1);
    assert!(
        of(Model::Charger)[0].charge > lang::Num::ZERO,
        "no power ever reached the charger"
    );
    // And what the final state cannot show: bots fell to low power, ran
    // their hook and recharged, before the redeploy.
    let (hooks, recharges) = power_seen(&replay);
    assert!(hooks > 0, "no bot ever ran its low-power hook");
    assert!(recharges > 0, "no bot ever recharged");
    // The ground and the water (Q65, Q66). The hollow and the channel
    // were dug a level down and their plans are done with; the digger
    // holds the earth of both; and the lake stands in them.
    let wet = w.data.world.water.wet;
    let ground = w.data.world.height.default;
    for (name, at) in [("hollow", HOLLOW), ("channel", CHANNEL)] {
        let t = w.tile(at).expect("on the map");
        assert_eq!(
            t.height.level(),
            ground.saturating_sub(1),
            "the {name} was never dug"
        );
        assert!(w.plans(player, at).is_none(), "the {name} is still planned");
        assert!(t.water >= wet, "the lake never reached the {name}");
    }
    let two = lang::Num::from_int(2).expect("two");
    assert!(
        w.machines
            .values()
            .any(|m| m.team == player && m.load.get("earth") == Some(&two)),
        "no bot holds the earth of the two digs"
    );
    let seen = water_seen(&replay);
    // The spring and the sink ran. The lake's water changed while it
    // found its level, at the start and again when the channel opened,
    // and the ground water with it; it settles to a flow that leaves
    // every tile as it was, so what shows a live spring and a live sink
    // at the end is the slope between their tiles, which still water
    // would not hold; and not a part was made or lost.
    assert!(
        seen.lake_moved >= 20,
        "the lake moved on {} ticks",
        seen.lake_moved
    );
    let held = |x, y| w.tile(TilePos::new(x, y)).expect("lake").water;
    assert!(
        held(-10, -6) > held(-9, -6).saturating_add(w.data.world.water.film),
        "no slope from the spring's tile, {}, to the sink's, {}",
        held(-10, -6),
        held(-9, -6)
    );
    assert!(
        seen.ground.0 < seen.ground.1,
        "the ground water never changed"
    );
    assert!(seen.total_held, "the water's total changed");
    // The pylon stood dry in the hollow, then flooded and dark, and died
    // of the flood: its last tick was a flooded one, at the last of its
    // health, and it is gone.
    assert!(
        seen.pylon > seen.flooded && seen.flooded >= 40,
        "the pylon stood {} ticks, {} of them flooded",
        seen.pylon,
        seen.flooded
    );
    let (health, flooded) = seen.last.expect("no pylon ever stood in the hollow");
    let flood = w.data.world.water.flood_damage;
    assert!(
        flooded && health <= flood,
        "the pylon was last seen at {} health",
        health.to_decimal()
    );
    assert!(
        !w.machines.values().any(|m| m.pos == HOLLOW),
        "the flooded pylon is still standing"
    );
    // The water network (Q67; `docs/09`). Under the waterworks program
    // the bots built a tank, a pump and a spout, one of each and where
    // they were planned; laid the wire that carries the base's grid to
    // them — the loop above has found each on the one grid and powered —
    // and the tile of pipe between the tank and the spout; and every
    // plan of it is done with.
    for (model, at) in [
        (Model::Tank, WATER_TANK),
        (Model::Pump, WATER_PUMP),
        (Model::Spout, WATER_SPOUT),
    ] {
        let built = of(model);
        assert_eq!(
            built.len(),
            1,
            "the planned {} was never built",
            model.name()
        );
        assert_eq!(built[0].pos, at);
        assert!(built[0].watered, "{} is dry", built[0].name);
        assert!(w.plans(player, at).is_none());
    }
    for at in WATER_WIRE {
        assert!(w.has_wire(player, at), "no wire at {at:?}");
        assert!(w.plans(player, at).is_none());
    }
    assert!(w.has_wire(player, WATER_LINE) && w.has_pipe(player, WATER_LINE));
    assert!(w.plans(player, WATER_LINE).is_none(), "the line's plans");
    // The three are one water network, labelled by its oldest building,
    // and the pipe is what makes them one: the spout touches neither of
    // the others. Wire joins no network, so no printer is on it.
    let (tank, pump, spout) = (of(Model::Tank)[0], of(Model::Pump)[0], of(Model::Spout)[0]);
    let label = [tank.id, pump.id, spout.id].into_iter().min();
    for m in [tank, pump, spout] {
        assert_eq!(m.network, label, "{} is on another network", m.name);
    }
    assert!(!spout.pos.is_adjacent(tank.pos) && !spout.pos.is_adjacent(pump.pos));
    assert!(
        of(Model::Printer).iter().all(|m| m.network != label),
        "a printer is on the waterworks' network"
    );
    // The pump has the flooded hollow for a source and still lifts, into
    // the tank; nothing on the network needs any.
    let figures = w.teams[&player]
        .networks
        .iter()
        .find(|n| Some(n.network) == label)
        .expect("the waterworks' figures");
    let rows = (w.data.model("pump"), w.data.model("tank"));
    assert_eq!(
        (figures.supply, figures.drain, figures.capacity),
        (u64::from(rows.0.pump_rate), 0, u64::from(rows.1.tank)),
        "the network's supply, drain and capacity"
    );
    assert_eq!(figures.stored, u64::from(tank.water));
    assert!(tank.water > 0, "the pump never filled the tank");
    // The hollow east of the spout was dug a level down, and the spout
    // filled it, to the four fifths of a level its program stops at, and
    // turned itself off. The ground beside the hollow is dry, so nothing
    // but the spout put water in it: it rose on ticks the spout was
    // turned east and on no other, and the water came from the flooded
    // hollow by the lake, four tiles west, none of it across the ground
    // between.
    let hollow = tile_at(w, WATER_HOLLOW);
    assert_eq!(
        hollow.height.level(),
        ground.saturating_sub(1),
        "the spout's hollow was never dug"
    );
    let full = w
        .data
        .world
        .water
        .parts
        .saturating_mul(4)
        .checked_div(5)
        .unwrap_or(0);
    assert!(
        hollow.water >= full,
        "the spout left the hollow at {} parts of {full}",
        hollow.water
    );
    assert_eq!(spout.pouring, None, "the spout is still pouring");
    for beside in WATER_HOLLOW.neighbours() {
        assert!(
            tile_at(w, beside).water < wet,
            "water stands at {beside:?}, beside the hollow"
        );
    }
    assert!(
        seen.poured >= 10 && seen.pouring >= seen.poured && !seen.rose_unpoured,
        "the hollow rose on {} ticks, the spout was turned east on {}, and it rose on another: {}",
        seen.poured,
        seen.pouring,
        seen.rose_unpoured
    );
    assert!(seen.stored >= tank.water);
    // Moving (Q65; `docs/03`). The pacing bot dug a tile a level down
    // and filled the one beside it a level up with that earth, and mined
    // a rock, which is ground now at the height it had.
    let start = Map::parse(&replay.map, &w.data).expect("map");
    let tile = |at: TilePos| w.tile(at).expect("on the map");
    assert_eq!(
        (tile(DUG).height.level(), tile(FILLED).height.level()),
        (ground.saturating_sub(1), ground.saturating_add(1)),
        "the tile was never dug, or the one beside it never filled"
    );
    assert_eq!(
        start.tile(MINED).map(|t| t.terrain),
        Some(sim::map::Terrain::Rock),
        "the scenario mines what was never rock"
    );
    assert_eq!(
        (tile(MINED).terrain, tile(MINED).height),
        (
            sim::map::Terrain::Ground,
            start.tile(MINED).expect("on the map").height
        ),
        "the rock was never mined"
    );
    // And what the final state cannot show. One bot fell, the two levels
    // from the filled tile to the dug one, and lost a level's damage for
    // it in that tick; a bot reached full pace; and before the redeploy
    // one bonk put a bot onward, one that was picking, and ended its pick
    // with nothing picked. The redeploy's guards all walk west. While the
    // run was 540 ticks and the redeploy at 500 they bonked one another
    // on the way; at 578 a guard has some twenty-eight machines of its
    // team to look over for a target, its turn no longer fits in a tick,
    // and so it never keeps its pace and bonks nothing. The two
    // assertions below stand as they were, for any bot a bonk does put
    // onward: its action was ended, and no bot was put onward by a bonk
    // nobody heard begin.
    let moved = moving_seen(&replay);
    let bot = w.data.model("bot");
    assert_eq!(
        moved.falls,
        [(2, bot.fall_damage)],
        "the falls, as (levels, health lost)"
    );
    assert_eq!(moved.pace, bot.pace_max, "no bot ever reached full pace");
    let first: Vec<_> = moved
        .shoved
        .iter()
        .filter(|(tick, ..)| *tick < REDEPLOY)
        .map(|(_, busy, undone)| (*busy, *undone))
        .collect();
    assert_eq!(
        first,
        [(Some("pick"), true)],
        "the bots a bonk put onward before the redeploy, as (what each was doing, whether it ended undone) {:?}",
        moved.shoved
    );
    assert!(
        moved.shoved.iter().all(|(.., undone)| *undone),
        "a bonk put a bot onward and left its action running: {:?}",
        moved.shoved
    );
    assert!(
        moved.bonks as usize >= moved.shoved.len(),
        "{} bonks were heard and {} bots put onward",
        moved.bonks,
        moved.shoved.len()
    );
    // Waste (Q69; `docs/10`). Under the waste program the bots built a
    // landfill, an incinerator and a purifier, one of each and where
    // they were planned, and laid the two tiles of pipe; the loop above
    // has found each on the one grid and powered, and every plan of it
    // is done with.
    for (model, at) in [
        (Model::Landfill, LANDFILL),
        (Model::Incinerator, INCINERATOR),
        (Model::Purifier, PURIFIER),
    ] {
        let built = of(model);
        assert_eq!(
            built.len(),
            1,
            "the planned {} was never built",
            model.name()
        );
        assert_eq!(built[0].pos, at);
        assert!(w.plans(player, at).is_none());
    }
    for at in WASTE_PIPE {
        assert!(w.has_pipe(player, at), "no pipe at {at:?}");
        assert!(w.plans(player, at).is_none());
    }
    let (landfill, incinerator, purifier) = (
        of(Model::Landfill)[0],
        of(Model::Incinerator)[0],
        of(Model::Purifier)[0],
    );
    assert!(landfill.program.is_none(), "a landfill runs no program");
    let held = |m: &sim::world::Machine| m.store.get("waste").copied().unwrap_or(Num::ZERO);
    let sum = |amounts: &[Num]| {
        amounts
            .iter()
            .fold(Num::ZERO, |sum, a| sum.checked_add(*a).expect("in range"))
    };
    let wasted = waste_seen(&replay);
    // The first printer clogged, once, under the waste program: a bot
    // had carried the second printer's waste into it until its store
    // had no room for a tick's more. Its print, which was running,
    // stood still for as long.
    let mut both = of(Model::Printer);
    both.sort_by_key(|m| m.id);
    let (clogger, second) = (both[0], both[1]);
    let capacity = clogger.store_capacity["waste"];
    assert!(
        !wasted.clogged.is_empty(),
        "the first printer never clogged: it ends holding {} of waste, of {}",
        held(clogger).to_decimal(),
        capacity.to_decimal()
    );
    assert!(
        wasted
            .clogged
            .windows(2)
            .all(|t| t[1] == t[0].saturating_add(1))
            && wasted.clogged.iter().all(|t| *t < REDEPLOY),
        "the first printer was clogged on the ticks {:?}: more than once, or for the guards to find",
        wasted.clogged
    );
    assert!(
        wasted.full,
        "the first printer was clogged with room in its store"
    );
    assert!(
        wasted.stuck > 0 && wasted.held == wasted.clogged.len() as u64 && !wasted.ran,
        "a clogged printer's print holds: with {} ticks left it stood still on {} ticks of the {} it was clogged for, and it moved on another: {}",
        wasted.stuck,
        wasted.held,
        wasted.clogged.len(),
        wasted.ran
    );
    // Three bots beside it emptied it, taking between them all it held,
    // and it printed again: its print counted down, and the bot came
    // out as late as the clog had held it.
    assert_eq!(
        (wasted.emptied.len(), sum(&wasted.emptied)),
        (3, capacity),
        "what the bots beside the clogged printer took out of it: {:?}",
        wasted.emptied
    );
    assert!(
        !clogger.clogged && held(clogger) < capacity,
        "the first printer ends clogged"
    );
    assert!(
        wasted.resumed > 0,
        "the emptied printer's print never counted down again"
    );
    assert_eq!(
        wasted.came_out,
        wasted
            .clogged
            .first()
            .map(|t| t.saturating_add(wasted.stuck).saturating_add(wasted.held)),
        "the tick the print the clog held came out as a bot, and the tick it was due with the ticks it was held"
    );
    // One of the three put its load in the landfill, which keeps it.
    let cleared = wasted.clogged.last().copied().unwrap_or(u64::MAX);
    assert_eq!(
        wasted.kept.len(),
        1,
        "the ticks the landfill's store rose, as (tick, by how much, whether a bot beside it gave that): {:?}",
        wasted.kept
    );
    let (tick, by, given) = wasted.kept[0];
    assert!(
        given && tick > cleared && by == held(landfill),
        "the landfill took {} at tick {tick}, from a bot: {given}; the clog ended at {cleared}, and it ends holding {}",
        by.to_decimal(),
        held(landfill).to_decimal()
    );
    // Another fed the incinerator. It had stood cold, generating
    // nothing; fed, it burned its rate a tick and its grid's generation
    // was its own the higher on each tick it did, and on no other.
    let row = w.data.model("incinerator");
    assert_eq!(
        wasted.fed.len(),
        1,
        "the ticks the incinerator was fed, as (tick, how much, whether a bot beside it gave that): {:?}",
        wasted.fed
    );
    let (tick, fed, given) = wasted.fed[0];
    let fed_at = tick;
    assert!(
        given && tick > cleared,
        "the incinerator was fed {} at tick {tick}, by a bot: {given}; the clog ended at {cleared}",
        fed.to_decimal()
    );
    assert!(
        wasted.cold > 0 && wasted.burned >= 10,
        "the incinerator stood cold on {} ticks and burned on {}",
        wasted.cold,
        wasted.burned
    );
    assert!(
        wasted.generated,
        "the incinerator's grid did not generate what its other buildings make, and the incinerator's more on the ticks it burned"
    );
    let burned = Num::from_int(i128::from(wasted.burned))
        .and_then(|ticks| ticks.checked_mul(row.burn_rate))
        .and_then(|burned| burned.checked_add(held(incinerator)))
        .expect("in range");
    assert_eq!(
        burned, fed,
        "what the incinerator burned and what it has left, and what it was fed"
    );
    // And the third, the carrier, dumped its load on the ground, where
    // it lies still: on dry ground it goes nowhere, and nothing is
    // built on it. The bots that stood on it lost what waste underfoot
    // takes on every tick they did, and at least one walked on.
    let (tick, by, given, in_water) = wasted.heaped.expect("no waste was ever dumped on the heap");
    assert!(
        given && !in_water && tick > cleared && tick < REDEPLOY,
        "{} lay on the heap at tick {tick}: dumped by a bot, {given}; on a wet tile, {in_water}; the clog ended at {cleared}",
        by.to_decimal()
    );
    assert_eq!(
        tile_at(w, HEAP).waste,
        by,
        "what lies on the heap, and what was dumped there"
    );
    assert!(!w.buildable(HEAP), "the heap's tile is buildable");
    assert!(
        wasted.stood.first().is_some_and(|t| *t < REDEPLOY),
        "no bot stood on waste under the waste program; the ticks bots ended on a tile holding it: {:?}",
        wasted.stood
    );
    assert_eq!(
        wasted.hurt,
        wasted.stood.len(),
        "the bot-ticks that cost what waste underfoot takes, and the bot-ticks that ended on a tile holding it"
    );
    assert!(
        !wasted.crossed.is_empty(),
        "no bot walked through the heap and off it"
    );
    // The fouled lake. Before any of that a bot dumped a little of the
    // second printer's waste in the channel: it dissolved, all of it and
    // in that tick, but for what broke down in it; nothing made dirt
    // before or since; and the dirt went with the water, north into the
    // hollow, which the pump lifts from.
    assert!(
        !wasted.dissolved.is_empty(),
        "no waste ever dissolved: the dirt of the world never rose, and {} lies in the channel",
        tile_at(w, CHANNEL).waste.to_decimal()
    );
    assert_eq!(
        wasted.dissolved.len(),
        1,
        "the ticks the dirt of the world rose, as (tick, grains, grains a bot beside the channel dumped, whether the channel was then dirty): {:?}",
        wasted.dissolved
    );
    let (tick, rose, dumped, dirty) = wasted.dissolved[0];
    let rose = Num::from_int(i128::from(rose)).expect("in range");
    let nine_tenths = dumped
        .checked_mul(Num::from_int(9).expect("nine"))
        .and_then(|n| n.checked_div(Num::from_int(10).expect("ten")))
        .expect("in range");
    assert!(
        dirty && dumped > Num::ZERO && rose <= dumped && rose >= nine_tenths,
        "at tick {tick} the world's dirt rose by {} grains, a bot beside the channel had dumped {}, and the channel was dirty: {dirty}",
        rose.to_decimal(),
        dumped.to_decimal()
    );
    assert!(tick < cleared, "the lake was fouled after the clog");
    let channel = tile_at(w, CHANNEL);
    assert!(
        channel.water >= wet && channel.waste == Num::ZERO,
        "waste lies in the channel undissolved, or the channel is dry"
    );
    assert!(
        wasted.channel > 0 && wasted.hollow > 0,
        "the most dirt the channel held was {} grains and the hollow north of it {}: it never moved",
        wasted.channel,
        wasted.hollow
    );
    // The purifier. Its program turned it north, and from then on the
    // two sides of it were two networks: the waterworks behind it, and
    // in front the second printer, whose network it is a tank of. It
    // passed water only while it was turned, and the dirt of that water
    // is waste in its store — never more than the tiles and the tanks
    // had just lost, so it came through the pump — and its own tank is
    // clean.
    assert_eq!(
        purifier.pouring,
        Some(sim::map::Dir::N),
        "the purifier's program never turned it"
    );
    assert!(
        wasted.turned > 0 && wasted.apart,
        "the purifier was turned north on {} ticks, and on every one its network was the second printer's and not the tank's: {}",
        wasted.turned,
        wasted.apart
    );
    assert_eq!(purifier.network, second.network, "the purifier's network");
    assert_ne!(purifier.network, label, "one network across the purifier");
    assert_eq!(tank.network, label);
    let front = w.teams[&player]
        .networks
        .iter()
        .find(|n| Some(n.network) == purifier.network)
        .expect("the figures of the network in front of the purifier");
    let rows = (w.data.model("printer"), w.data.model("purifier"));
    assert_eq!(
        (front.supply, front.capacity, front.stored),
        (
            0,
            u64::from(rows.0.tank).saturating_add(u64::from(rows.1.tank)),
            u64::from(purifier.water)
        ),
        "the supply, capacity and stored water of the network in front of the purifier"
    );
    assert!(
        purifier.water > 0 && !wasted.unturned,
        "the purifier holds {} parts of water, and passed water while turned nowhere: {}",
        purifier.water,
        wasted.unturned
    );
    assert!(
        wasted.strained > 0 && held(purifier) > Num::ZERO,
        "the purifier's store rose on {} ticks, and it ends holding {}",
        wasted.strained,
        held(purifier).to_decimal()
    );
    assert!(
        !wasted.from_nothing
            && held(purifier)
                .checked_mul(Num::from_int(i128::from(w.data.world.waste.grains)).expect("grains"))
                .is_ok_and(|strained| strained <= dumped),
        "the purifier strained out more dirt than the water had lost, or than was ever dumped"
    );
    assert!(
        !wasted.dirty && purifier.dirt == 0,
        "the purifier's tank holds dirt"
    );
    // The smog (Q70; `docs/11`). The incinerator, fed, burned on every
    // tick from then to the match's end, and on each its `burning` said
    // so: the ticks it ended burning are the ticks its store fell by
    // its rate.
    let smogged = smog_seen(&replay);
    let smog = w.data.world.smog;
    assert_eq!(
        smogged.burned.len(),
        wasted.burned as usize,
        "the ticks the incinerator ended `burning`, and the ticks its store fell by its rate: {:?}",
        smogged.burned
    );
    let lit = smogged.burned.first().copied().expect("it burned");
    assert!(
        smogged
            .burned
            .windows(2)
            .all(|t| t[1] == t[0].saturating_add(1))
            && lit == fed_at
            && smogged.burned.last() == Some(&replay.ticks)
            && incinerator.burning,
        "the incinerator burned on the ticks {:?}: not from the tick it was fed, {fed_at}, to the match's end",
        smogged.burned
    );
    // No tile held smog before the first tick it burned, and from that
    // tick on some tile did. On every tick of the match the smog of the
    // map is what a walk of every tile makes of the tick before's — a
    // fifth of each difference to every side that holds less, and
    // `decay` off every tile — with the incinerator's `smog_rate` added
    // to its own tile first on the ticks it burned, and nothing added
    // anywhere on any other.
    assert_eq!(
        (smogged.first, smogged.last),
        (Some(lit), Some(replay.ticks)),
        "the first tick that ended with smog on a tile and the last, and the ticks the incinerator first burned and the match ended"
    );
    assert_eq!(
        smogged.astray, None,
        "the first tick the map's smog was not what the incinerator's burning and a walk of every tile make of the tick before's"
    );
    // So it rose on the incinerator's tile on the ticks it burned and
    // only then: from one tick's end to the next on every one of them
    // but the nineteenth, by when the plume is near its size and what
    // the tile gives its sides and loses to the thinning is all it is
    // given; and on no tick it did not burn.
    let level: Vec<u64> = smogged
        .burned
        .iter()
        .copied()
        .filter(|t| !smogged.rose.contains(t))
        .collect();
    assert!(
        smogged.rose.iter().all(|t| smogged.burned.contains(t)),
        "the incinerator's tile ended with more smog than the tick before on the ticks {:?}, and it burned on {:?}",
        smogged.rose,
        smogged.burned
    );
    assert_eq!(
        level,
        [lit.saturating_add(18)],
        "the ticks the incinerator burned and its tile ended with no more smog than before; it rose on {:?}",
        smogged.rose
    );
    // It spread to the four tiles beside it in the tick it was first
    // made, and in twenty ticks of burning the incinerator's tile and
    // those four, and no other, came to hold what harms a bot, in a
    // plume of thinner smog three tiles out that still stands as the
    // match ends.
    assert_eq!(
        smogged.spread,
        [Some(lit); 4],
        "the first tick each tile beside the incinerator held smog, north, east, south and west"
    );
    assert!(
        smogged.peak > smogged.beside && smogged.beside >= smog.harm,
        "the most smog the incinerator's tile held was {}, and the least of the most its four sides held {}; {} harms",
        smogged.peak,
        smogged.beside,
        smog.harm
    );
    assert_eq!(
        (smogged.harmful, smogged.reach),
        (5, 3),
        "the most tiles that held smog enough to harm, and how far from the incinerator smog reached; {} tiles held some",
        smogged.tiles
    );
    assert!(
        smogged.tiles > smogged.harmful
            && smogged.left > 0
            && tile_at(w, INCINERATOR).smog >= smog.harm,
        "at most {} tiles held smog, {} is left as the match ends, and {} on the incinerator's tile",
        smogged.tiles,
        smogged.left,
        tile_at(w, INCINERATOR).smog
    );
    // And it hurt the bots that stood in it. Two bots stood beside the
    // incinerator while the smog there was thick enough to harm, one
    // for three ticks and one from the seventh tick of burning to the
    // end; each of those bot-ticks cost exactly `smog.damage`, and none
    // was on a tile that held waste, so no bot-tick on waste above
    // cost any more than waste takes. No bot died of it.
    let per_bot = smogged.stood.iter().fold(
        std::collections::BTreeMap::<sim::EntityId, usize>::new(),
        |mut ticks, (_, id, _)| {
            let n = ticks.entry(*id).or_default();
            *n = n.saturating_add(1);
            ticks
        },
    );
    let mut bot_ticks: Vec<usize> = per_bot.values().copied().collect();
    bot_ticks.sort_unstable();
    let stood = || -> Vec<(u64, u32, String)> {
        smogged
            .stood
            .iter()
            .map(|(tick, id, lost)| (*tick, id.0, lost.to_decimal()))
            .collect()
    };
    assert_eq!(
        bot_ticks,
        [3, 14],
        "the ticks each bot stood in smog thick enough to harm; as (tick, bot, health lost): {:?}",
        stood()
    );
    assert!(
        smogged
            .stood
            .iter()
            .all(|(at, _, lost)| *lost == smog.damage && *at > lit),
        "a bot-tick in smog thick enough to harm cost other than `smog.damage`, or came before the smog; as (tick, bot, health lost): {:?}",
        stood()
    );
    assert_eq!(
        smogged.on_waste, 0,
        "bot-ticks in smog thick enough to harm that ended on a tile holding waste"
    );
    assert!(
        per_bot.keys().all(|id| w.machines.contains_key(id)),
        "a bot that stood in the smog is gone"
    );
    let remembered = w.teams[&TeamId(0)]
        .memory
        .iter()
        .filter(|m| m.state != sim::world::TileState::Unknown)
        .count();
    assert!(
        remembered > 20,
        "the player's memory holds {remembered} tiles"
    );
}

#[test]
fn golden_replay_round_trips_through_ron() {
    let replay = golden_replay();
    let parsed = Replay::from_ron(&replay.to_ron()).expect("fixture RON parses");
    assert_eq!(replay, parsed);
    assert_eq!(replay.identity(), parsed.identity());
}

/// Child half of the cross-process check; the parent spawns it.
#[test]
#[ignore = "spawned by cross_process_replay_matches"]
fn emit_golden_final_hash() {
    let hashes = golden_replay().run();
    println!(
        "GOLDEN_FINAL_HASH={:016x}",
        hashes.last().expect("nonempty run")
    );
}

/// The lockstep guarantee: a SEPARATE PROCESS reaches the same state.
#[test]
fn cross_process_replay_matches() {
    let exe = std::env::current_exe().expect("test binary path");
    let output = std::process::Command::new(exe)
        .args([
            "--ignored",
            "--exact",
            "emit_golden_final_hash",
            "--nocapture",
        ])
        .env_remove("UPDATE_GOLDEN")
        .output()
        .expect("spawn child test process");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "child process failed: {stdout}");
    let child = stdout
        .lines()
        .find_map(|l| l.strip_prefix("GOLDEN_FINAL_HASH="))
        .unwrap_or_else(|| panic!("no hash line in child output: {stdout}"))
        .to_string();
    let local = format!(
        "{:016x}",
        golden_replay().run().last().expect("nonempty run")
    );
    assert_eq!(child, local, "cross-process desync — determinism violation");
}
