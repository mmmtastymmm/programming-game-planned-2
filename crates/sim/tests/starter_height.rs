//! The starter library on ground that has a height and water on it (T47;
//! `docs/03`, Height and Moving; `docs/09`, Wading and flooding): `nav`
//! gets a bot round a cliff without a fall and round water too deep to
//! wade, keeps it at full pace on a level run, and gets a flooded bot out
//! of its hollow; and on the first map both teams' starter bots haul and
//! build for six hundred ticks with no fault and no fall.

use lang::Num;
use sim::map::Height;
use sim::world::{EntityId, Model};
use sim::{Command, CommandKind, Data, Map, PlanKind, Sim, TeamId, TilePos};
use std::path::Path;

/// 17 by 9, origin at the centre: x in -8..=8, y in -4..=4, on ground at
/// 4. The north row is a level run from edge to edge. West of the middle
/// a plateau two levels up, four tiles by three, with cliffs all round
/// but for one ramp of a step at its south-west corner, at (-6, -1). East
/// of the middle a pond two tiles by three and two levels deep, full to
/// its rim. In the north-east a pit two deep at (6, 2) with a ledge one
/// deep east of it, at (7, 2). The teams start in the south corners.
const MAP: &str = r#"
name = "heights"
speed = 10
width = 17
height = 9
ground_water = 20
terrain = """
.................
.................
.................
..........~~.....
..........~~.....
..........~~.....
.................
.................
.o.............o.
"""
heights = """
44444444444444444
44444444444444444
44666644444444234
44666644442244444
44666644442244444
44544444442244444
44444444444444444
44444444444444444
44444444444444444
"""
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-8, -4]
[[team]]
start = [8, -4]
"#;

const PIT: TilePos = TilePos::new(6, 2);
const LEDGE: TilePos = TilePos::new(7, 2);

fn at(x: i32, y: i32) -> TilePos {
    TilePos::new(x, y)
}

/// Team 0's opening: the starter tree with `robots/bot.py` replaced.
fn opening(bot: &str) -> Vec<Command> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/starter");
    let mut tree = sim::script::read_tree_files(&root).unwrap();
    tree.insert("robots/bot.py".into(), bot.into());
    let composed = sim::script::compose(&tree).unwrap();
    (0u32..)
        .zip(composed)
        .map(|(i, (deployment, bundle))| {
            Command::new(0, TeamId(0), i, CommandKind::Deploy { deployment, bundle })
        })
        .collect()
}

/// A program for the bot `id` alone: it runs `body`, then parks. Every
/// other bot the printer prints parks at once, so nothing jostles the one
/// under test. `check` raises on a wrong answer, which faults the bot and
/// fails the run.
fn only(id: EntityId, body: &str) -> String {
    format!(
        "import nav\n\
         from nav import go_to, approach\n\
         from geo import at\n\
         def check(what, got, want):\n    if got != want:\n        raise ValueError(what, got, want)\n\
         if me().id == {}:\n{}\n\
         while True:\n    wait(100)\n",
        id.0,
        body.lines()
            .map(|l| format!("    {l}\n"))
            .collect::<String>()
    )
}

/// What a walk showed, tick by tick.
struct Walk {
    /// The tick the bot first stood on the goal, if it did.
    reached: Option<u64>,
    /// Every tile it stood on, in order, each once per visit.
    trail: Vec<TilePos>,
    /// Its pace as each tick ended.
    pace: Vec<u64>,
    /// The cost units its program spent in each tick.
    spent: Vec<u64>,
    /// The most levels it ever went down in one move.
    fell: u8,
    /// The least health it ever had.
    health: Num,
    /// Whether it was ever flooded, and for how many ticks.
    flooded: bool,
    flooded_ticks: u32,
}

/// A bot of team 0's on `from`, on the `bot` deployment.
fn place(sim: &mut Sim, from: TilePos) -> EntityId {
    sim.world
        .place(Model::Bot, TeamId(0), from, Some("bot".into()))
}

/// Deploy `body` to the bot `id` and run until it has stood on `goal`
/// for a tick, or for `ticks`, failing on any fault of team 0's.
fn walk(sim: &mut Sim, id: EntityId, goal: TilePos, body: &str, ticks: u64) -> Walk {
    let from = sim.world.machines[&id].pos;
    let mut seen = Walk {
        reached: None,
        trail: vec![from],
        pace: Vec::new(),
        spent: Vec::new(),
        fell: 0,
        health: sim.world.machines[&id].health,
        flooded: false,
        flooded_ticks: 0,
    };
    let level = |sim: &Sim, p: TilePos| sim.world.tile(p).unwrap().height.level();
    for tick in 0..ticks {
        let commands = if tick == 0 {
            opening(&only(id, body))
        } else {
            vec![]
        };
        for c in &commands {
            sim.validate(c)
                .unwrap_or_else(|e| panic!("the test's own program is refused: {e}"));
        }
        let report = sim.step(&commands, &[]);
        assert!(
            report.dropped.is_empty(),
            "tick {tick}: {:?}",
            report.dropped
        );
        for m in &sim.snapshot().machines {
            if m.record.team == TeamId(0) {
                assert!(
                    m.fault.is_none(),
                    "tick {tick}: {} faulted: {:?}",
                    m.record.name,
                    m.fault
                );
            }
        }
        let m = &sim.world.machines[&id];
        let was = *seen.trail.last().unwrap();
        if m.pos != was {
            seen.fell = seen
                .fell
                .max(level(sim, was).saturating_sub(level(sim, m.pos)));
            seen.trail.push(m.pos);
        }
        seen.pace.push(m.pace);
        seen.spent.push(m.program.as_ref().map_or(0, |p| p.spent()));
        seen.health = seen.health.min(m.health);
        seen.flooded |= m.flooded;
        seen.flooded_ticks = seen.flooded_ticks.saturating_add(u32::from(m.flooded));
        if m.pos == goal && seen.reached.is_none() {
            seen.reached = Some(tick);
        }
        if seen.reached.is_some_and(|t| tick > t) {
            break;
        }
    }
    seen
}

fn fresh() -> Sim {
    let data = Data::load().unwrap();
    Sim::new(Map::parse(MAP, &data).unwrap())
}

/// Put water on a tile by fiat, out of the ground water so that the total
/// stands, and say the tile is disturbed.
fn pour(s: &mut Sim, tile: TilePos, parts: u32) {
    let w = &mut s.world;
    let idx = w.tile_index(tile).unwrap();
    w.ground_water = w
        .ground_water
        .saturating_add(u64::from(w.tiles[idx].water))
        .saturating_sub(u64::from(parts));
    w.tiles[idx].water = parts;
    w.stir(idx);
}

/// The whole starter tree, as shipped, for `team`.
fn starter(team: TeamId) -> Vec<Command> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/starter");
    let tree = sim::script::read_tree(&root).unwrap();
    (0u32..)
        .zip(tree)
        .map(|(i, (deployment, bundle))| {
            Command::new(0, team, i, CommandKind::Deploy { deployment, bundle })
        })
        .collect()
}

#[test]
fn a_starter_bot_holds_full_pace_on_a_level_run() {
    let mut sim = fresh();
    let max = sim.world.data.model("bot").pace_max;
    // Sixteen moves along the north row: two strides of `go_to`, so the
    // run crosses the place where one call returns and the next begins.
    let body = "while not go_to((8, 4)):\n    pass";
    let id = place(&mut sim, at(-8, 4));
    let seen = walk(&mut sim, id, at(8, 4), body, 40);
    let reached = seen.reached.expect("the bot never reached the far end") as usize;
    let full = seen
        .pace
        .iter()
        .position(|p| *p == max)
        .expect("the bot never reached full pace");
    eprintln!(
        "full pace from tick {full} to the end of the run at tick {reached}; units a tick {:?}",
        &seen.spent[full..=reached]
    );
    // Two moves to gather it: the first from a standstill, the second a
    // tick; and the bot's first slice is spent loading its modules.
    assert!(full <= 4, "full pace only at tick {full}: {:?}", seen.pace);
    assert!(
        seen.pace[full..=reached].iter().all(|p| *p == max),
        "the bot lost its pace on a level run: {:?}",
        seen.pace
    );
    // At full pace a level tile takes a tick: sixteen moves in at most
    // the two that gather pace and fourteen more, and the slice before.
    assert!(reached <= 18, "the run took {reached} ticks");
    // And a step leaves room in the tick's budget.
    let budget = 200;
    assert!(
        seen.spent[full..=reached].iter().all(|u| *u < budget),
        "a step on a clear path spent a whole tick's budget: {:?}",
        seen.spent
    );
}

#[test]
fn a_starter_bot_on_patrol_reaches_full_pace_and_holds_it_for_a_stride() {
    // The shipped bot, with every job it looks for between strides: its
    // patrol walks a stride of steps at a time, and inside one the bot is
    // at full pace.
    let mut sim = fresh();
    let max = sim.world.data.model("bot").pace_max;
    let mut pace: std::collections::BTreeMap<EntityId, Vec<u64>> = Default::default();
    for tick in 0..300u64 {
        let commands = if tick == 0 {
            starter(TeamId(0))
        } else {
            vec![]
        };
        sim.step(&commands, &[]);
        for m in sim.world.machines.values() {
            if m.team == TeamId(0) && m.model == Model::Bot {
                assert!(
                    m.program.as_ref().is_some_and(|p| p.fault_record.is_none()),
                    "tick {tick}: {} faulted",
                    m.name
                );
                pace.entry(m.id).or_default().push(m.pace);
            }
        }
    }
    // The longest run of ticks at full pace any bot had, and the share of
    // all bot-ticks spent at it.
    let mut longest = 0usize;
    let (mut at_full, mut all) = (0usize, 0usize);
    for ticks in pace.values() {
        let mut run = 0usize;
        for p in ticks {
            run = if *p == max { run.saturating_add(1) } else { 0 };
            longest = longest.max(run);
            at_full = at_full.saturating_add(usize::from(*p == max));
            all = all.saturating_add(1);
        }
    }
    eprintln!(
        "{} bots; the longest run at full pace was {longest} ticks; {at_full} of {all} bot-ticks at full pace",
        pace.len()
    );
    // A stride is eight steps, the first two of which gather the pace.
    assert!(
        longest >= 6,
        "no patrolling bot held full pace for a stride: the longest run was {longest} ticks"
    );
}

#[test]
fn nav_looks_at_the_ground_as_documented_and_takes_a_drop_only_when_asked() {
    // The bot stands on the plateau's east edge, at (-3, 1): east of it is
    // a drop of two levels, north of it one more tile of plateau and then
    // the same drop.
    let body = r#"check("standable unknown", nav.standable(None), True)
check("standable pond", nav.standable(tile(2, 0)), False)
check("standable here", nav.standable(tile(-3, 1)), True)
check("escape_step dry", nav.escape_step(), False)
check("can_step drop", nav.can_step("e"), False)
check("can_step level", [nav.can_step("w"), nav.can_step("n")], [True, True])
check("try_step drop", nav.try_step("e"), False)
check("march drop", nav.march("e"), 0)
check("still", at(me().pos), (-3, 1))
check("path boxed", nav.path([(-2, 1)], nav.SEARCH_LIMIT, 0), None)
check("path", len(nav.path([(-2, 1)])), 11)
check("march", nav.march("n"), 1)
check("marched", at(me().pos), (-3, 2))
check("health", me().health, 10)
check("try_step asked", nav.try_step("n", True), True)
log("fell to", at(me().pos), me().health)
"#;
    let mut sim = fresh();
    let bot = sim.world.data.model("bot").clone();
    let id = place(&mut sim, at(-3, 1));
    let seen = walk(&mut sim, id, at(-3, 3), body, 200);
    seen.reached
        .expect("the bot never took the drop it was asked to");
    // The one drop, two levels, asked for by name: a level's fall damage.
    assert_eq!(seen.fell, 2, "the levels it fell");
    assert_eq!(
        seen.health,
        bot.health.checked_sub(bot.fall_damage).unwrap(),
        "its health after the fall"
    );
}

#[test]
fn a_starter_bot_gets_down_from_a_plateau_by_its_ramp_and_never_falls() {
    let mut sim = fresh();
    let full = sim.world.data.model("bot").health;
    // On the plateau's east edge, with the goal three tiles east of it on
    // the low ground: the straight way is over a cliff two levels high.
    let (from, goal) = (at(-3, 1), at(0, 1));
    assert!(sim.world.steps_or_drops(from, at(-2, 1)) && !sim.world.steps(from, at(-2, 1)));
    let body = "while not go_to((0, 1)):\n    pass";
    let id = place(&mut sim, from);
    let seen = walk(&mut sim, id, goal, body, 200);
    let reached = seen.reached.expect("the bot never reached the goal");
    eprintln!(
        "down from the plateau by tick {reached}, by {:?}",
        seen.trail.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>()
    );
    assert!(
        seen.trail.contains(&at(-6, -1)),
        "the bot came down some other way than the ramp"
    );
    assert_eq!(seen.fell, 1, "the most levels the bot went down in a move");
    assert_eq!(seen.health, full, "the bot was hurt");
}

#[test]
fn a_starter_bot_climbs_a_plateau_it_cannot_see_the_top_of() {
    let mut sim = fresh();
    let full = sim.world.data.model("bot").health;
    // The same cliff from below. From its foot the top is hidden, so the
    // route is found through ground the team has not seen.
    let (from, goal) = (at(0, 1), at(-3, 1));
    let body = "while not go_to((-3, 1)):\n    pass";
    let id = place(&mut sim, from);
    let seen = walk(&mut sim, id, goal, body, 300);
    let reached = seen.reached.expect("the bot never reached the goal");
    eprintln!(
        "up the plateau by tick {reached}, by {:?}",
        seen.trail.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>()
    );
    assert!(seen.trail.contains(&at(-6, -1)), "not by the ramp");
    assert!(seen.fell <= 1 && seen.health == full);
}

#[test]
fn a_starter_bot_goes_round_water_too_deep_to_wade() {
    let mut sim = fresh();
    let full = sim.world.data.model("bot").health;
    let wade = sim.world.data.world.water.wade;
    let pond: Vec<TilePos> = (2..=3)
        .flat_map(|x| (-1..=1).map(move |y| at(x, y)))
        .collect();
    for p in &pond {
        assert!(sim.world.tile(*p).unwrap().water > wade, "{p:?} is no pond");
    }
    // West of the pond, with the goal straight across it.
    let (from, goal) = (at(1, 0), at(5, 0));
    let body = "while not go_to((5, 0)):\n    pass";
    let id = place(&mut sim, from);
    let seen = walk(&mut sim, id, goal, body, 200);
    let reached = seen.reached.expect("the bot never reached the goal");
    eprintln!(
        "round the pond by tick {reached}, by {:?}",
        seen.trail.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>()
    );
    assert!(
        seen.trail.iter().all(|p| !pond.contains(p)),
        "the bot stood in the pond"
    );
    assert!(!seen.flooded, "the bot was flooded");
    assert_eq!(seen.health, full, "the bot was hurt");
}

#[test]
fn a_starter_bot_in_a_flooded_hollow_drains_it_and_walks_out() {
    let mut sim = fresh();
    let data = sim.world.data.clone();
    let parts = data.world.water.parts;
    let quarter = parts.checked_div(4).unwrap();
    // A level and a quarter in the pit, a quarter on its ledge, one
    // surface: the bot in the pit is in more than it wades, and the ledge,
    // its one way out, is a step it cannot take while it is flooded.
    let id = place(&mut sim, PIT);
    pour(&mut sim, PIT, parts.saturating_add(quarter));
    pour(&mut sim, LEDGE, quarter);
    let goal = at(4, 2);
    let body = "while not go_to((4, 2)):\n    pass";
    let seen = walk(&mut sim, id, goal, body, 200);
    assert!(seen.flooded, "the bot was never flooded");
    let reached = seen.reached.expect("the bot never got out of the hollow");
    let m = &sim.world.machines[&id];
    eprintln!(
        "out of the flooded pit by tick {reached}, flooded for {} ticks, at {} health with {} earth",
        seen.flooded_ticks,
        seen.health.to_decimal(),
        m.load["earth"].to_decimal()
    );
    // It dug: a wall of the pit is lower than it was, the earth is in its
    // load, and the ledge it left by is as it was.
    let level = |p: TilePos| sim.world.tile(p).unwrap().height.level();
    let dug: u32 = PIT
        .neighbours()
        .iter()
        .map(|p| u32::from(4u8.saturating_sub(level(*p))))
        .sum::<u32>()
        .saturating_sub(1);
    assert!(dug >= 1, "no tile beside the pit was dug");
    assert_eq!(
        m.load["earth"],
        Num::from_int(i128::from(dug)).unwrap(),
        "the earth of its digs"
    );
    assert_eq!(level(LEDGE), 3, "the ledge was dug or filled");
    assert!(seen.trail.contains(&LEDGE), "it left some other way");
    // The flood cost it health, a tick at a time, and nothing else did:
    // it was out of the water well before the flood would have killed it.
    let lost = data
        .world
        .water
        .flood_damage
        .checked_mul(Num::from_int(i128::from(seen.flooded_ticks)).unwrap())
        .unwrap();
    assert_eq!(
        seen.health,
        data.model("bot").health.checked_sub(lost).unwrap(),
        "its health"
    );
    assert!(
        seen.flooded_ticks <= 25,
        "flooded for {} ticks",
        seen.flooded_ticks
    );
    assert!(!m.flooded && seen.fell <= 1);
}

#[test]
fn a_flooded_starter_bot_that_cannot_get_out_waits_and_does_not_fault() {
    // The shipped bot in the pond, which is two levels deep and six tiles
    // wide: a sump cannot drain it. The bot digs what its load holds, and
    // from then on it waits. It never faults, and its waiting is `wait`,
    // not a loop that runs its budget out every tick. The flood kills a
    // bot in fifty ticks, so the run is shorter than that.
    let mut sim = fresh();
    let budget = 200u64;
    let id = place(&mut sim, at(2, 0));
    let (mut digs, mut late) = (0u32, 0u64);
    for tick in 0..45u64 {
        let commands = if tick == 0 {
            starter(TeamId(0))
        } else {
            vec![]
        };
        let was_digging = sim.world.machines[&id].busy() == Some("dig");
        sim.step(&commands, &[]);
        let Some(m) = sim.world.machines.get(&id) else {
            panic!("tick {tick}: the bot died");
        };
        let program = m.program.as_ref().unwrap();
        assert!(
            program.fault_record.is_none(),
            "tick {tick}: {:?}",
            program.fault_record
        );
        assert_eq!(m.pos, at(2, 0), "a flooded bot moved");
        assert!(m.flooded, "tick {tick}: the pond drained");
        digs = digs.saturating_add(u32::from(was_digging && m.busy() != Some("dig")));
        if tick >= 25 {
            late = late.saturating_add(program.spent());
        }
    }
    let m = &sim.world.machines[&id];
    eprintln!(
        "flooded for good: {digs} digs, then {late} units over the last 20 ticks, at {} health",
        m.health.to_decimal()
    );
    assert_eq!(
        m.load["earth"],
        Num::from_int(i128::from(digs)).unwrap(),
        "it dug what it carries"
    );
    assert!(digs >= 1, "the bot never tried to dig its way out");
    assert!(
        late < budget.saturating_mul(15),
        "the bot spent every tick's whole budget waiting: {late} units in 20 ticks"
    );
}

/// The first map, and what a bot of each team may never do on it.
#[test]
fn on_the_first_map_both_teams_haul_build_and_print_with_no_fault_and_no_fall() {
    let data = Data::load().unwrap();
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/maps/first.toml"),
    )
    .unwrap();
    let map = Map::parse(&text, &data).unwrap();
    let starts = [map.teams[0][0], map.teams[1][0]];
    let mut sim = Sim::new(map);
    let step = data.world.height.step;
    // A depot and a panel for each team, the one's the mirror of the
    // other's: two tiles toward the middle of the map from its start, and
    // two tiles along its own edge.
    let plan = |team: usize| -> [(TilePos, &'static str); 2] {
        let s = starts[team];
        let way = if team == 0 { 1 } else { -1 };
        [
            (
                at(s.x.saturating_add(2i32.saturating_mul(way)), s.y),
                "depot",
            ),
            (
                at(s.x, s.y.saturating_sub(2i32.saturating_mul(way))),
                "solar",
            ),
        ]
    };
    let marks = |tick: u64| -> Vec<Command> {
        (0..2usize)
            .flat_map(|team| {
                (0u32..).zip(plan(team)).map(move |(i, (at, model))| {
                    let kind = CommandKind::Mark {
                        at,
                        plan: PlanKind::Building,
                        value: Some(model.into()),
                    };
                    Command::new(tick, TeamId(team as u32), i, kind)
                })
            })
            .collect()
    };
    let level = |sim: &Sim, p: TilePos| sim.world.tile(p).unwrap().height.level();
    let mut before: std::collections::BTreeMap<EntityId, (TilePos, Num)> = Default::default();
    let mut moves = 0u32;
    let mut hurt = 0u32;
    let mut full_pace = [false; 2];
    for tick in 0..600u64 {
        let commands = match tick {
            0 => starter(TeamId(0))
                .into_iter()
                .chain(starter(TeamId(1)))
                .collect(),
            2 => marks(sim.world.tick.saturating_add(1)),
            _ => vec![],
        };
        let report = sim.step(&commands, &[]);
        assert!(
            report.dropped.is_empty(),
            "tick {tick}: dropped {:?}",
            report.dropped
        );
        for m in sim.world.machines.values() {
            assert!(
                m.program.as_ref().is_none_or(|p| p.fault_record.is_none()),
                "tick {tick}: {} faulted: {:?}",
                m.name,
                m.program.as_ref().and_then(|p| p.fault_record.clone())
            );
            if m.model != Model::Bot {
                continue;
            }
            assert!(!m.flooded, "tick {tick}: {} is flooded", m.name);
            let Some((was, health)) = before.insert(m.id, (m.pos, m.health)) else {
                continue;
            };
            if was != m.pos {
                moves = moves.saturating_add(1);
                let down = level(&sim, was).saturating_sub(level(&sim, m.pos));
                assert!(
                    down <= step,
                    "tick {tick}: {} fell {down} levels, from {was:?} to {:?}",
                    m.name,
                    m.pos
                );
            }
            // The one thing that may hurt a bot here is a rival's printer
            // it walks past (`docs/02`, defence): never a fall, the water
            // or a fault.
            if m.health < health {
                hurt = hurt.saturating_add(1);
                let rival = sim.world.machines.values().any(|p| {
                    p.model == Model::Printer
                        && p.team != m.team
                        && (p.pos.is_adjacent(m.pos) || p.pos.is_adjacent(was))
                });
                assert!(
                    rival,
                    "tick {tick}: {} lost health at {:?}, beside no rival printer",
                    m.name, m.pos
                );
            }
            if m.pace == data.model("bot").pace_max {
                full_pace[m.team.0 as usize] = true;
            }
        }
    }
    let w = &sim.world;
    for (team, at_full_pace) in full_pace.into_iter().enumerate() {
        let id = TeamId(team as u32);
        let bots = w
            .machines
            .values()
            .filter(|m| m.team == id && m.model == Model::Bot)
            .count();
        assert!(bots >= 8, "team {team} printed {bots} bots");
        for (at, model) in plan(team) {
            assert!(
                w.machines
                    .values()
                    .any(|m| m.team == id && m.pos == at && m.model.name() == model),
                "team {team}'s {model} at {at:?} was never built"
            );
            assert!(w.plans(id, at).is_none(), "team {team}'s {model} plan");
        }
        assert!(at_full_pace, "no bot of team {team} reached full pace");
    }
    eprintln!("{hurt} bot-ticks beside a rival's printer cost health");
    eprintln!(
        "{moves} moves by {} bots, none of them a fall",
        before.len()
    );
    assert!(moves > 500, "the bots made {moves} moves");
}

/// The first map's ground worth digging: one tile of bank between each
/// lake and a dry gully. Dug down a level, it lets the lake up the gully
/// to the basin beside the team's start, where the water stands a level
/// deep, a depth a bot wades, and runs over nothing: the spring's head is
/// the height of the gully's banks.
#[test]
fn on_the_first_map_a_cut_bank_sends_each_lake_up_its_gully_to_the_basin() {
    let data = Data::load().unwrap();
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/maps/first.toml"),
    )
    .unwrap();
    let mut sim = Sim::new(Map::parse(&text, &data).unwrap());
    let water = data.world.water;
    let mirror = |p: TilePos| at((-1i32).saturating_sub(p.x), (-1i32).saturating_sub(p.y));
    // Team 0's bank, its basin's four tiles, and the same for team 1.
    let bank = at(-11, -5);
    let basin = [at(-12, 1), at(-11, 1), at(-12, 2), at(-11, 2)];
    let held = |sim: &Sim, p: TilePos| sim.world.tile(p).unwrap().water;
    for p in basin.iter().flat_map(|p| [*p, mirror(*p)]) {
        assert_eq!(held(&sim, p), 0, "{p:?} starts dry");
    }
    // At rest until someone digs: the springs stand at their heads.
    let total = sim.world.water_total();
    let ground = sim.world.ground_water;
    for _ in 0..50 {
        sim.step(&[], &[]);
    }
    assert_eq!(
        sim.world.ground_water, ground,
        "a spring ran on a full lake"
    );
    for p in [bank, mirror(bank)] {
        let idx = sim.world.tile_index(p).unwrap();
        let level = sim.world.tiles[idx].height.level();
        assert_eq!(level, 4, "the bank at {p:?}");
        sim.world.set_height(
            idx,
            Height::new(level.saturating_sub(1), data.world.height.max).unwrap(),
        );
    }
    let mut wet_at = [None; 2];
    for tick in 0..600u64 {
        sim.step(&[], &[]);
        assert_eq!(
            sim.world.water_total(),
            total,
            "tick {tick}: water was made or lost"
        );
        for (team, at_tick) in wet_at.iter_mut().enumerate() {
            let all_wet = basin.iter().all(|p| {
                let p = if team == 0 { *p } else { mirror(*p) };
                held(&sim, p) >= water.wet
            });
            if all_wet && at_tick.is_none() {
                *at_tick = Some(tick);
            }
        }
    }
    eprintln!(
        "the basins were wet {:?} ticks after the banks were cut; they hold {:?} and {:?} parts; ground water {} of {}",
        wet_at,
        basin.map(|p| held(&sim, p)),
        basin.map(|p| held(&sim, mirror(p))),
        sim.world.ground_water,
        ground
    );
    let (a, b) = (
        wet_at[0].expect("team 0's basin never got wet"),
        wet_at[1].expect("team 1's basin never got wet"),
    );
    assert!(
        a.abs_diff(b) <= 10,
        "one lake reached its basin long before the other: {a} and {b}"
    );
    assert!(sim.world.ground_water < ground, "the springs never ran");
    for (p, _) in sim.world.map.walk() {
        let t = sim.world.tile(p).unwrap();
        // Every tile a bot could stand on before, it still can; and the
        // water stands only below the plain: in the lakes, the gullies
        // and the basins.
        if t.water >= water.wet {
            assert!(
                t.height.level() < 4,
                "{p:?}, at {}, is wet",
                t.height.level()
            );
        }
        if t.height.level() >= 3 {
            assert!(
                t.water <= water.wade,
                "{p:?} is too deep to wade: {}",
                t.water
            );
        }
    }
    for p in basin.iter().flat_map(|p| [*p, mirror(*p)]) {
        assert!(
            held(&sim, p) >= water.parts.saturating_mul(9).checked_div(10).unwrap(),
            "{p:?} holds {} parts",
            held(&sim, p)
        );
    }
}

/// The Fool (`docs/04`) on the first map's new ground: its script's tiles
/// are relative to its start, and what it does there still happens. It
/// prints its bots, they build both of its planned depots and carry ore
/// into them, and none of them faults, falls or is flooded.
#[test]
fn on_the_first_map_the_fool_still_hauls_and_builds_its_depots() {
    let data = Data::load().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let text = std::fs::read_to_string(root.join("maps/first.toml")).unwrap();
    let map = Map::parse(&text, &data).unwrap();
    let fool = TeamId(1);
    let start = map.teams[1][0];
    let script = sim::script::Script::load(&root.join("opposition/fool")).unwrap();
    let opening = script.resolve(fool, start);
    assert!(
        opening.iter().all(|c| c.tick == 0),
        "the Fool's script is its opening set"
    );
    let depots = [
        at(start.x.saturating_add(1), start.y),
        at(start.x, start.y.saturating_sub(1)),
    ];
    let mut sim = Sim::new(map);
    let step = data.world.height.step;
    let level = |sim: &Sim, p: TilePos| sim.world.tile(p).unwrap().height.level();
    let mut before: std::collections::BTreeMap<EntityId, TilePos> = Default::default();
    for tick in 0..600u64 {
        let commands = if tick == 0 { opening.clone() } else { vec![] };
        let report = sim.step(&commands, &[]);
        assert!(
            report.dropped.is_empty(),
            "tick {tick}: dropped {:?}",
            report.dropped
        );
        for m in sim.world.machines.values().filter(|m| m.team == fool) {
            assert!(
                m.program.as_ref().is_none_or(|p| p.fault_record.is_none()),
                "tick {tick}: {} faulted: {:?}",
                m.name,
                m.program.as_ref().and_then(|p| p.fault_record.clone())
            );
            if m.model != Model::Bot {
                continue;
            }
            assert!(!m.flooded, "tick {tick}: {} is flooded", m.name);
            if let Some(was) = before.insert(m.id, m.pos) {
                let down = level(&sim, was).saturating_sub(level(&sim, m.pos));
                assert!(down <= step, "tick {tick}: {} fell {down} levels", m.name);
            }
        }
    }
    let w = &sim.world;
    let bots = w
        .machines
        .values()
        .filter(|m| m.team == fool && m.model == Model::Bot)
        .count();
    assert!(bots >= 8, "the Fool printed {bots} bots");
    let mut stored = Num::ZERO;
    for p in depots {
        let depot = w
            .machines
            .values()
            .find(|m| m.team == fool && m.model == Model::Depot && m.pos == p)
            .unwrap_or_else(|| panic!("the Fool's depot at {p:?} was never built"));
        assert!(w.plans(fool, p).is_none(), "the plan at {p:?} stands");
        stored = stored.checked_add(depot.store["ore"]).unwrap();
    }
    eprintln!(
        "the Fool: {bots} bots, both depots, {} ore in them",
        stored.to_decimal()
    );
    assert!(stored > Num::ZERO, "the Fool's depots hold no ore");
    for m in w
        .machines
        .values()
        .filter(|m| m.team == fool && m.model == Model::Bot)
    {
        assert_eq!(m.health, data.model("bot").health, "{} was hurt", m.name);
    }
}
