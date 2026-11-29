//! The starter programs in `data/starter` piping water (Q67; `docs/09`,
//! The water network), run as the game runs them: on the default tree a
//! planned pump, panel, pipe and spout get built beside a lake, the spout
//! turns to the hollow the bots dig beside it, and the hollow fills; pipe
//! planned for removal is taken up; and the starter spout's rule alone,
//! on ground stood by fiat. Nothing else runs these programs in CI.

use sim::map::{Dir, Height};
use sim::world::{DEPLOYMENTS, EntityId, Machine, Model};
use sim::{Command, CommandKind, Data, Map, PlanKind, Sim, TeamId, TilePos};
use std::path::Path;

/// 13 by 9, origin at the centre: x in -6..=6, y in -4..=4, the first row
/// the north edge, every tile at height 4 but the lake's. Team 0 starts
/// at (-3, 0) with a deposit at (-3, 2). A lake of four tiles, two levels
/// deep and full to its rim, lies at (3..=4, 2..=3). The tile at (-6, 4)
/// has rock or the map's edge on every side. Team 1 starts at (5, -4),
/// walled off by rock with a deposit of its own, so that no starter bot
/// on patrol comes beside its printer.
const MAP: &str = r#"
name = "starter water"
speed = 10
width = 13
height = 9
terrain = """
.#...........
#........~~..
...o.....~~..
.............
.............
.............
.............
.........####
.........#o..
"""
[deposit_default]
cap = 500
regrowth = 1
amount = 500
[[team]]
start = [-3, 0]
[[team]]
start = [5, -4]
"#;

const T0: TeamId = TeamId(0);
/// A lake tile, and the pump's source: east of the pump.
const LAKE: TilePos = TilePos { x: 3, y: 2 };
const PUMP: TilePos = TilePos { x: 2, y: 2 };
/// North of the pump, touching it: the power the pump drains.
const PANEL: TilePos = TilePos { x: 2, y: 3 };
/// Pipe from the pump south to the spout.
const PIPES: [TilePos; 2] = [TilePos { x: 2, y: 1 }, TilePos { x: 2, y: 0 }];
const SPOUT: TilePos = TilePos { x: 2, y: -1 };
/// East of the spout, planned two levels down.
const HOLLOW: TilePos = TilePos { x: 3, y: -1 };
const HOLLOW_LEVEL: u8 = 2;

fn sim() -> Sim {
    let data = Data::load().unwrap();
    Sim::new(Map::parse(MAP, &data).unwrap())
}

/// Team 0's opening: every deployment of the starter tree, or only those
/// named.
fn opening(only: Option<&[&str]>) -> Vec<Command> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/starter");
    let tree = sim::script::read_tree(&root).unwrap();
    tree.into_iter()
        .filter(|(deployment, _)| only.is_none_or(|o| o.contains(&deployment.as_str())))
        .enumerate()
        .map(|(i, (deployment, bundle))| {
            Command::new(0, T0, i as u32, CommandKind::Deploy { deployment, bundle })
        })
        .collect()
}

/// The player's marks, agreed for `tick`: after the team's first sight,
/// since pipe and ground plans go only on ground it has seen.
fn marks(tick: u64) -> Vec<Command> {
    let level = HOLLOW_LEVEL.to_string();
    let mut all = vec![
        (PUMP, PlanKind::Building, "pump"),
        (PANEL, PlanKind::Building, "solar"),
        (SPOUT, PlanKind::Building, "spout"),
        (HOLLOW, PlanKind::Ground, level.as_str()),
    ];
    all.extend(PIPES.map(|p| (p, PlanKind::Pipe, "pipe")));
    all.into_iter()
        .enumerate()
        .map(|(i, (at, plan, value))| {
            let kind = CommandKind::Mark {
                at,
                plan,
                value: Some(value.into()),
            };
            Command::new(tick, T0, i as u32, kind)
        })
        .collect()
}

/// Team 0's building of `model` on `at`, if it stands.
fn building(sim: &Sim, model: Model, at: TilePos) -> Option<&Machine> {
    sim.world
        .machines
        .values()
        .find(|m| m.team == T0 && m.model == model && m.pos == at)
}

fn water(sim: &Sim, p: TilePos) -> u32 {
    sim.world.tile(p).unwrap().water
}

/// Step one tick; fail on a dropped command or a fault in team 0.
fn step(sim: &mut Sim, commands: &[Command]) {
    let tick = sim.world.tick;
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

/// Stand the ground of a tile at `level`, by fiat.
fn level(sim: &mut Sim, p: TilePos, level: u8) {
    let idx = sim.world.tile_index(p).unwrap();
    let max = sim.world.data.world.height.max;
    sim.world.set_height(idx, Height::new(level, max).unwrap());
}

fn place_spout(sim: &mut Sim, p: TilePos) -> EntityId {
    sim.world
        .place(Model::Spout, T0, p, Some("spout".to_string()))
}

fn pouring(sim: &Sim, id: EntityId) -> Option<Dir> {
    sim.world.machines[&id].pouring
}

/// `docs/09`, Pumps, tanks and spouts: each is a building with a
/// deployment of its own and a program. The starter tree holds a program
/// for every deployment a team has, those three and Q69's incinerator and
/// purifier included.
#[test]
fn the_starter_tree_holds_a_program_for_every_deployment() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/starter");
    let tree = sim::script::read_tree(&root).unwrap();
    let held: Vec<&str> = tree.keys().map(String::as_str).collect();
    let mut wanted: Vec<&str> = DEPLOYMENTS.into_iter().collect();
    wanted.sort_unstable();
    assert_eq!(held, wanted);
}

/// Q67: on the default tree the bots build a planned pump beside the
/// lake, a panel touching it for the power it drains, and a spout, lay
/// the planned pipe that joins pump and spout into one network, and dig
/// the hollow planned beside the spout; the spout turns to the hollow,
/// the lowest ground beside it, and the hollow fills to its rim with
/// water lifted from the lake. Nobody faults, nothing of the team's is
/// flooded on the way, and the water of the match never changes in sum.
#[test]
fn the_starter_bots_build_a_pump_pipe_and_a_spout_and_a_hollow_fills() {
    /// The ticks the match may take; it stops when the hollow is full.
    const TICKS: u64 = 3000;
    /// The hollow's depth in levels, from the height 4 of the ground
    /// round it down to `HOLLOW_LEVEL`.
    const DEPTH: u32 = 2;
    let mut sim = sim();
    let parts = sim.world.data.world.water.parts;
    let wet = sim.world.data.world.water.wet;
    let full = parts.checked_mul(DEPTH).unwrap();
    let total = sim.world.water_total();
    let lake = water(&sim, LAKE);
    assert_eq!(lake, full, "the lake begins full to its rim");
    assert_eq!(water(&sim, HOLLOW), 0);
    let mut full_at = None;
    for tick in 0..TICKS {
        let commands = match tick {
            0 => opening(None),
            2 => marks(sim.world.tick.saturating_add(1)),
            _ => vec![],
        };
        step(&mut sim, &commands);
        assert_eq!(
            sim.world.water_total(),
            total,
            "tick {tick}: the water of the match changed"
        );
        for m in sim.world.machines.values() {
            assert!(
                m.team != T0 || !m.flooded,
                "tick {tick}: {} at {:?} is flooded",
                m.name,
                m.pos
            );
        }
        if water(&sim, HOLLOW) >= full {
            full_at = Some(tick);
            break;
        }
    }
    let w = &sim.world;
    let pump = building(&sim, Model::Pump, PUMP).expect("the pump is built");
    let panel = building(&sim, Model::Solar, PANEL).expect("the panel is built");
    let spout = building(&sim, Model::Spout, SPOUT).expect("the spout is built");
    for p in PIPES {
        assert!(w.has_pipe(T0, p), "{p:?}: the planned pipe is laid");
    }
    for p in [PUMP, PANEL, SPOUT, HOLLOW].into_iter().chain(PIPES) {
        assert!(
            w.plans(T0, p)
                .is_none_or(|pl| pl.building.is_none() && pl.pipe.is_none() && pl.ground.is_none()),
            "{p:?}: its plan is used up"
        );
    }
    assert_eq!(pump.grid, panel.grid, "the panel touches the pump");
    assert!(pump.powered, "and powers it");
    assert!(pump.network.is_some(), "the pump is on a network");
    assert_eq!(pump.network, spout.network, "the pipe joins them");
    assert!(spout.watered && spout.powered);
    assert_eq!(
        spout.pouring,
        Some(Dir::E),
        "the spout pours into the hollow, the lowest ground beside it"
    );
    let hollow = w.tile(HOLLOW).unwrap();
    assert_eq!(hollow.height.level(), HOLLOW_LEVEL, "the hollow is dug");
    assert!(hollow.water >= wet, "the hollow is wet");
    let full_at = full_at.unwrap_or_else(|| {
        panic!(
            "the hollow holds {} of {full} parts after {TICKS} ticks",
            hollow.water
        )
    });
    assert!(water(&sim, LAKE) < lake, "the water came out of the lake");
    eprintln!(
        "the hollow was full at tick {full_at}; the lake stands at {} of {lake}",
        water(&sim, LAKE)
    );
}

/// Q67: on the default tree the bots take up pipe planned for removal,
/// as they do wire, and leave the rest of the team's pipe alone.
#[test]
fn the_starter_bots_take_up_pipe_planned_for_removal() {
    const TICKS: u64 = 1000;
    const GOES: TilePos = TilePos { x: 0, y: -2 };
    const STAYS: TilePos = TilePos { x: 1, y: -2 };
    let mut sim = sim();
    assert!(sim.world.lay_pipe(T0, GOES) && sim.world.lay_pipe(T0, STAYS));
    let mut gone_at = None;
    for tick in 0..TICKS {
        let commands = match tick {
            0 => opening(None),
            2 => vec![Command::new(
                sim.world.tick.saturating_add(1),
                T0,
                0,
                CommandKind::Mark {
                    at: GOES,
                    plan: PlanKind::Pipe,
                    value: None,
                },
            )],
            _ => vec![],
        };
        step(&mut sim, &commands);
        if tick > 2 && !sim.world.has_pipe(T0, GOES) {
            gone_at = Some(tick);
            break;
        }
    }
    let gone_at = gone_at.expect("the pipe planned for removal is taken up");
    eprintln!("the pipe was taken up at tick {gone_at}");
    assert!(sim.world.has_pipe(T0, STAYS), "pipe with no plan stays");
    assert!(
        sim.world.plans(T0, GOES).is_none_or(|pl| pl.pipe.is_none()),
        "the plan to clear is used up"
    );
}

/// The starter spout's rule alone (`data/starter/robots/spout.py`): it
/// pours onto the lowest ground beside it, the first of n, e, s and w
/// among equals; it looks again, so ground dug lower turns it; and with
/// no ground beside it, it shuts. Only the spout's program is deployed,
/// and the ground is stood by fiat.
#[test]
fn the_starter_spout_pours_onto_the_lowest_ground_beside_it() {
    /// Ticks for a spout placed this tick to have run its first look.
    const FIRST: u64 = 3;
    /// More ticks than the starter spout waits between looks (`CHECK`).
    const LOOK: u64 = 25;
    let at = |x, y| TilePos { x, y };
    let mut sim = sim();
    step(&mut sim, &opening(Some(&["spout"])));
    let run = |sim: &mut Sim, ticks: u64| {
        for _ in 0..ticks {
            step(sim, &[]);
        }
    };

    // On level ground every tile beside it is as low: north comes first.
    let flat = place_spout(&mut sim, at(-1, -3));
    // Rock east and south of it and the map's edge north and west.
    let boxed = place_spout(&mut sim, at(-6, 4));
    sim.world.machines.get_mut(&boxed).unwrap().pouring = Some(Dir::S);
    // North a level up, east and south a level down, west level with it.
    let spout = place_spout(&mut sim, at(1, -1));
    level(&mut sim, at(1, 0), 5);
    level(&mut sim, at(2, -1), 3);
    level(&mut sim, at(1, -2), 3);
    run(&mut sim, FIRST);
    assert_eq!(pouring(&sim, flat), Some(Dir::N), "level ground: n first");
    assert_eq!(pouring(&sim, boxed), None, "no ground beside it: shut");
    assert_eq!(
        pouring(&sim, spout),
        Some(Dir::E),
        "east and south are lowest, and east comes first"
    );

    // The south tile is dug a level lower: the spout turns to it.
    level(&mut sim, at(1, -2), 2);
    run(&mut sim, LOOK);
    assert_eq!(pouring(&sim, spout), Some(Dir::S), "south is now lowest");
    // And the west tile lower still.
    level(&mut sim, at(0, -1), 0);
    run(&mut sim, LOOK);
    assert_eq!(pouring(&sim, spout), Some(Dir::W), "west is now lowest");
    // The others have not moved.
    assert_eq!(pouring(&sim, flat), Some(Dir::N));
    assert_eq!(pouring(&sim, boxed), None);
}

/// The starter purifier's rule alone (`data/starter/robots/purifier.py`):
/// it faces away from the team's nearest pump, the first of n, e, s and w
/// among equals, so that what the pump lifts comes in behind it and goes
/// out clean in front; it looks again, so a pump built nearer turns it;
/// and with no pump it passes nothing. Only the purifier's program is
/// deployed, and everything is placed by fiat.
#[test]
fn the_starter_purifier_faces_away_from_the_nearest_pump() {
    const FIRST: u64 = 3;
    const LOOK: u64 = 25;
    let at = |x, y| TilePos { x, y };
    let mut sim = sim();
    step(&mut sim, &opening(Some(&["purifier"])));
    let run = |sim: &mut Sim, ticks: u64| {
        for _ in 0..ticks {
            step(sim, &[]);
        }
    };
    let place = |sim: &mut Sim, model: Model, p: TilePos| {
        let deployment = model.deployment().map(str::to_string);
        sim.world.place(model, TeamId(0), p, deployment)
    };

    // No pump anywhere: it passes nothing, whatever it was set to. A
    // panel beside it keeps it powered, or its program would stop.
    let purifier = place(&mut sim, Model::Purifier, at(1, -1));
    place(&mut sim, Model::Solar, at(1, -2));
    sim.world.machines.get_mut(&purifier).unwrap().pouring = Some(Dir::S);
    run(&mut sim, FIRST);
    assert_eq!(pouring(&sim, purifier), None, "no pump: shut");

    // A pump three tiles west: the front is east, the tile farthest
    // from it.
    place(&mut sim, Model::Pump, at(-2, -1));
    run(&mut sim, LOOK);
    assert_eq!(pouring(&sim, purifier), Some(Dir::E));

    // A nearer pump to the north-east turns it: south and west are as
    // far from that one, and south comes first.
    place(&mut sim, Model::Pump, at(2, 0));
    run(&mut sim, LOOK);
    assert_eq!(pouring(&sim, purifier), Some(Dir::S));
    assert!(sim.world.machines[&purifier].program.is_some());
}
