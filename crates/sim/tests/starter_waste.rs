//! The starter programs in `data/starter` hauling waste (T55; Q69;
//! `docs/10`), run as the game runs them. A printer that never stops
//! printing fills its store and clogs in its 501st tick; on the default
//! tree it never does: the bots carry its waste to a landfill
//! they built, feed an incinerator with it, or, with nowhere to keep it,
//! dump it in one heap clear of the base. And `nav` takes a bot round
//! waste lying in its way, and across it where there is no way round.
//!
//! The arithmetic lint is relaxed here: this file counts ticks and sums
//! amounts of waste, and a sum that overflowed would be a failed test,
//! not a desync, since nothing here reaches the sim's state but through
//! its API.
#![allow(clippy::arithmetic_side_effects)]

use lang::Num;
use sim::world::{EntityId, Machine, Model};
use sim::{Command, CommandKind, Data, Map, PlanKind, Sim, TeamId, TilePos};
use std::path::Path;

/// 21 by 13, origin at the centre: x in -10..=10, y in -6..=6, the first
/// row the north edge, all of it level ground. Team 0 starts at (-4, 0)
/// with a deposit west of it, at (-5, 0). A row of rock at y = 5 from
/// x = 4 to 9 leaves a passage one tile wide along the north edge. Team
/// 1 starts at (9, -6), walled off by rock with a deposit of its own, so
/// that no starter bot on patrol comes beside its printer.
const MAP: &str = r#"
name = "starter waste"
speed = 10
width = 21
height = 13
terrain = """
.....................
..............######.
.....................
.....................
.....................
.....................
.....o...............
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
start = [-4, 0]
[[team]]
start = [9, -6]
"#;

const T0: TeamId = TeamId(0);
/// Team 0's printer, where the map puts it.
const PRINTER: TilePos = TilePos::new(-4, 0);
/// Two tiles south of the printer, so that the tile between them is
/// beside both: a bot there picks from the one and drops into the other.
const KEEPER: TilePos = TilePos::new(-4, -2);
/// Where `jobs.find_tip` puts the heap on this map: the first of its
/// candidates with two tiles of open ground round it each way. Six east
/// of the printer and three north has the rock of the passage within
/// two tiles, and three east and six north the map's edge; six east and
/// three south is in the open.
const TIP: TilePos = TilePos::new(2, -3);
/// The ticks a match here runs: a printer nobody empties is clogged in
/// its 501st, the tick this file counts as 500.
const TICKS: u64 = 900;

fn num(text: &str) -> Num {
    Num::parse_literal(text).unwrap()
}

/// A match on the tables as shipped but for the bot cap: `cap` bots to a
/// printer. A hundred is more than a printer prints in `TICKS`, so it
/// prints without a pause; none, and it prints nothing.
fn sim(cap: u64) -> Sim {
    let mut data = Data::load().unwrap();
    data.machines.bots_per_printer = cap;
    let map = Map::parse(MAP, &data).unwrap();
    Sim::with_data(map, data)
}

/// Team 0's opening: the starter tree as shipped, or with
/// `robots/bot.py` replaced.
fn opening(bot: Option<&str>) -> Vec<Command> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/starter");
    let mut tree = sim::script::read_tree_files(&root).unwrap();
    if let Some(bot) = bot {
        tree.insert("robots/bot.py".into(), bot.into());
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

/// Team 0's building of `model` on `at`, if it stands.
fn building(sim: &Sim, model: Model, at: TilePos) -> Option<&Machine> {
    mine(sim).find(|m| m.model == model && m.pos == at)
}

fn waste_of(amounts: &std::collections::BTreeMap<String, Num>) -> Num {
    amounts.get("waste").copied().unwrap_or(Num::ZERO)
}

/// The waste lying on a tile.
fn lying(sim: &Sim, p: TilePos) -> Num {
    sim.world.tile(p).unwrap().waste
}

/// Every tile that holds waste, with what it holds.
fn heaps(sim: &Sim) -> Vec<(TilePos, Num)> {
    let w = &sim.world;
    let mut found = Vec::new();
    for y in -6..=6 {
        for x in -10..=10 {
            let p = TilePos::new(x, y);
            if lying(sim, p) > Num::ZERO {
                found.push((p, lying(sim, p)));
            }
        }
    }
    assert_eq!(
        found.len(),
        w.tiles.iter().filter(|t| t.waste > Num::ZERO).count(),
        "the map is 21 by 13"
    );
    found
}

fn sum(amounts: impl Iterator<Item = Num>) -> Num {
    amounts.fold(Num::ZERO, |sum, a| sum.checked_add(a).unwrap())
}

/// All the waste team 0 has to show: in its buildings' stores, in its
/// bots' loads, and lying on the ground. What a composter or an
/// incinerator destroyed is not in it.
fn waste_in_hand(sim: &Sim) -> Num {
    let held = sum(mine(sim).map(|m| waste_of(&m.store).checked_add(waste_of(&m.load)).unwrap()));
    held.checked_add(sum(heaps(sim).into_iter().map(|(_, a)| a)))
        .unwrap()
}

/// What a match showed, tick by tick.
#[derive(Default)]
struct Seen {
    /// The ticks team 0's printer had a print in progress.
    printing: u64,
    /// The most waste its store ever held.
    fullest: Num,
    /// The first tick any building of team 0's was clogged.
    clogged_at: Option<u64>,
    /// Bot-ticks team 0's bots stood on a tile holding waste, and the
    /// most of them any one bot did.
    on_waste: u64,
    longest_on_waste: u64,
    /// The least health any bot of team 0's ever had.
    least_health: Option<Num>,
    /// The ticks an incinerator of team 0's generated.
    burning: u64,
    /// How many bots team 0 had when a building of its first clogged,
    /// and has at the end.
    bots_at_clog: Option<usize>,
    bots: usize,
}

/// Run team 0 on `bot` (the shipped bot if None) for `TICKS`, with
/// `model` planned on `KEEPER` if one is named, and say what was seen.
fn play(sim: &mut Sim, bot: Option<&str>, model: Option<&str>) -> Seen {
    let mut seen = Seen::default();
    let mut stood: std::collections::BTreeMap<EntityId, u64> = Default::default();
    for tick in 0..TICKS {
        let commands = match (tick, model) {
            (0, _) => opening(bot),
            // After the team's first sight: a plan goes on seen ground.
            (2, Some(model)) => vec![plan(sim.world.tick + 1, model, KEEPER)],
            _ => vec![],
        };
        step(sim, &commands);
        for m in mine(sim) {
            if m.model == Model::Bot {
                seen.least_health = Some(seen.least_health.map_or(m.health, |h| h.min(m.health)));
                if lying(sim, m.pos) > Num::ZERO {
                    seen.on_waste += 1;
                    *stood.entry(m.id).or_default() += 1;
                }
                continue;
            }
            if m.clogged && seen.clogged_at.is_none() {
                seen.clogged_at = Some(tick);
                seen.bots_at_clog = Some(mine(sim).filter(|m| m.model == Model::Bot).count());
            }
            if m.model == Model::Printer {
                seen.printing += u64::from(m.printing > 0);
                seen.fullest = seen.fullest.max(waste_of(&m.store));
            }
            if m.model == Model::Incinerator {
                let grid = sim.world.teams[&T0]
                    .grids
                    .iter()
                    .find(|g| Some(g.grid) == m.grid)
                    .expect("an incinerator is on a grid");
                seen.burning += u64::from(grid.generation > Num::ZERO);
            }
        }
    }
    seen.longest_on_waste = stood.values().copied().max().unwrap_or(0);
    seen.bots = mine(sim).filter(|m| m.model == Model::Bot).count();
    seen
}

/// A bot that walks the starter's patrol and does none of its jobs: the
/// starter bot as it was before it hauled waste, on a team with no
/// plans.
const PATROL_ONLY: &str = "\
from jobs import low, recharge_step, patrol_step

leg = me().id % 4
steps = 0
while True:
    if low() and recharge_step(True):
        continue
    leg, steps = patrol_step(leg, steps)
";

/// The waste a printer makes in a match here if it prints in every tick
/// of it: eighteen, in a store that holds ten.
fn a_match_of_waste(sim: &Sim) -> Num {
    let made = sim.world.data.model("printer").print_waste;
    let ticks = Num::from_int(i128::from(TICKS)).unwrap();
    made.checked_mul(ticks).unwrap()
}

/// What the hauling is for: the same match with bots that only patrol.
/// The printer prints without a pause, fills its store of ten at a
/// fiftieth a tick, and is clogged from tick 500 on: it prints no bot
/// after that.
#[test]
fn a_printer_that_never_stops_clogs_when_no_bot_hauls() {
    let mut sim = sim(100);
    let seen = play(&mut sim, Some(PATROL_ONLY), None);
    let at = seen.clogged_at.expect("the printer never clogged");
    eprintln!(
        "with no hauling the printer clogged at tick {at}, with {:?} bots printed; {} at the end",
        seen.bots_at_clog, seen.bots
    );
    assert!((495..=510).contains(&at), "it clogged at tick {at}");
    let printer = building(&sim, Model::Printer, PRINTER).unwrap();
    assert!(printer.clogged, "and it stays clogged");
    assert_eq!(waste_of(&printer.store), printer.store_capacity["waste"]);
    assert_eq!(
        Some(seen.bots),
        seen.bots_at_clog,
        "it printed while clogged"
    );
    assert!(waste_in_hand(&sim) < a_match_of_waste(&sim));
}

/// T55 (a): with a landfill planned, the starter bots build it and carry
/// the printer's waste to it. The printer prints from the first tick to
/// the last and makes more waste than its store holds, and nothing of
/// the team's is ever clogged; the waste is in the landfill, none of it
/// on the ground, and no bot faulted.
#[test]
fn the_starter_bots_build_a_landfill_and_a_printer_that_never_stops_never_clogs() {
    let mut sim = sim(100);
    let seen = play(&mut sim, None, Some("landfill"));
    assert_eq!(seen.clogged_at, None, "a building of the team's clogged");
    let printer = building(&sim, Model::Printer, PRINTER).unwrap();
    let landfill = building(&sim, Model::Landfill, KEEPER).expect("the landfill is built");
    let room = printer.store_capacity["waste"];
    let made = waste_in_hand(&sim);
    eprintln!(
        "printing for {} of {TICKS} ticks, {} bots; {made} of waste made, {} of it in the landfill; the printer held {} at most",
        seen.printing,
        seen.bots,
        waste_of(&landfill.store),
        seen.fullest
    );
    // Waste made in every tick is a print in progress in every tick:
    // nothing here destroys waste, so all of it is still in hand.
    assert_eq!(seen.printing, TICKS, "the printer paused");
    assert_eq!(made, a_match_of_waste(&sim), "the printer paused");
    assert!(
        made > room,
        "it made {made}, which its store of {room} holds"
    );
    assert!(
        seen.fullest < room,
        "its store was full, at {}",
        seen.fullest
    );
    assert!(
        waste_of(&landfill.store) > Num::ZERO,
        "the landfill is empty"
    );
    assert_eq!(heaps(&sim), vec![], "waste was left on the ground");
    assert_eq!(seen.on_waste, 0);
}

/// T55 (b): with nowhere to keep waste the starter bots dump it rather
/// than let the printer clog, all of it in one heap where `find_tip`
/// says: clear of the printer's row and column, with open ground round
/// it. The printer never clogs, and no bot stands on the heap for long:
/// none loses more health than a few ticks on waste cost.
#[test]
fn with_nowhere_to_keep_waste_the_starter_bots_dump_it_in_one_heap_clear_of_the_base() {
    let mut sim = sim(100);
    let damage = sim.world.data.world.waste.damage;
    let health = sim.world.data.model("bot").health;
    let seen = play(&mut sim, None, None);
    assert_eq!(seen.clogged_at, None, "a building of the team's clogged");
    let printer = building(&sim, Model::Printer, PRINTER).unwrap();
    let room = printer.store_capacity["waste"];
    let made = waste_in_hand(&sim);
    let heaps = heaps(&sim);
    eprintln!(
        "printing for {} of {TICKS} ticks, {} bots; {made} of waste made; heaps {heaps:?}; {} bot-ticks on waste, {} the most for one bot; least health {:?}",
        seen.printing, seen.bots, seen.on_waste, seen.longest_on_waste, seen.least_health
    );
    // Waste made in every tick is a print in progress in every tick:
    // nothing here destroys waste, so all of it is still in hand.
    assert_eq!(seen.printing, TICKS, "the printer paused");
    assert_eq!(made, a_match_of_waste(&sim), "the printer paused");
    assert!(
        made > room,
        "it made {made}, which its store of {room} holds"
    );
    assert_eq!(
        heaps.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
        vec![TIP],
        "the waste lies in one heap, on the tip"
    );
    assert!(lying(&sim, TIP) > num("4"), "more than one load is on it");
    // The tip is clear of the base: three tiles or more from the
    // printer's row and from its column, and no building, site or
    // deposit within two tiles of it.
    assert!((TIP.x - PRINTER.x).abs() >= 3 && (TIP.y - PRINTER.y).abs() >= 3);
    for y in TIP.y - 2..=TIP.y + 2 {
        for x in TIP.x - 2..=TIP.x + 2 {
            let p = TilePos::new(x, y);
            let t = sim
                .world
                .tile(p)
                .expect("the tip is two tiles from the map's edge");
            assert!(t.deposit.is_none(), "{p:?}: a deposit beside the tip");
            assert!(
                !sim.world
                    .machines
                    .values()
                    .any(|m| m.pos == p && m.is_building()),
                "{p:?}: a building beside the tip"
            );
        }
    }
    // A bot on waste loses `damage` a tick: none stood on it for long.
    let least = seen.least_health.expect("the team has bots");
    let lost = health.checked_sub(least).unwrap();
    assert!(
        lost <= damage.checked_mul(num("3")).unwrap(),
        "a bot lost {lost} of health"
    );
    assert!(seen.longest_on_waste <= 3);
}

/// T55 (c): an incinerator the starter bots built and feed generates
/// power. It stands apart from every other building, so its grid is its
/// own, and that grid generates in the ticks it burns and in no other.
#[test]
fn an_incinerator_the_starter_bots_feed_generates_power() {
    let mut sim = sim(100);
    let seen = play(&mut sim, None, Some("incinerator"));
    assert_eq!(seen.clogged_at, None, "a building of the team's clogged");
    assert_eq!(seen.printing, TICKS, "the printer paused");
    let incinerator = building(&sim, Model::Incinerator, KEEPER).expect("the incinerator is built");
    assert_eq!(incinerator.grid, Some(incinerator.id), "a grid of its own");
    assert!(
        incinerator
            .program
            .as_ref()
            .is_some_and(|p| p.fault_record.is_none()),
        "it runs the starter's program"
    );
    eprintln!(
        "the incinerator generated for {} ticks; the printer held {} at most; {:?} on the ground",
        seen.burning,
        seen.fullest,
        heaps(&sim)
    );
    // A load of four burns for forty ticks at a tenth a tick.
    assert!(
        seen.burning >= 40,
        "it generated for {} ticks",
        seen.burning
    );
    assert_eq!(heaps(&sim), vec![], "waste was left on the ground");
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

/// Put a bot of team 0's on `from` and walk it to `goal` with
/// `nav.go_to`; every tile it stood on, in order, and its health at the
/// end. No printer prints, so nothing else moves.
fn walk(sim: &mut Sim, from: TilePos, goal: TilePos) -> (Vec<TilePos>, Num) {
    let id = sim.world.place(Model::Bot, T0, from, Some("bot".into()));
    let mut trail = vec![from];
    for tick in 0..300 {
        let commands = if tick == 0 {
            opening(Some(&walker(id, goal)))
        } else {
            vec![]
        };
        step(sim, &commands);
        let at = sim.world.machines[&id].pos;
        if at != *trail.last().unwrap() {
            trail.push(at);
        }
        if at == goal {
            break;
        }
    }
    assert_eq!(
        trail.last(),
        Some(&goal),
        "the bot never arrived: {trail:?}"
    );
    (trail, sim.world.machines[&id].health)
}

/// T55 (d): a bot asked to go somewhere with waste in the straight path
/// goes round it, at the cost of two steps and no health; and where
/// there is no way round — a passage one tile wide — it crosses, which
/// costs it a little health and no more.
#[test]
fn a_starter_bot_goes_round_waste_in_its_path_and_crosses_where_it_must() {
    let at = TilePos::new;
    let mut sim = sim(0);
    let health = sim.world.data.model("bot").health;
    let damage = sim.world.data.world.waste.damage;

    // Open ground: eight tiles east along a row, waste on the fourth.
    let heap = at(0, -4);
    sim.world.tile_mut(heap).unwrap().waste = num("4");
    let (trail, left) = walk(&mut sim, at(-4, -4), at(4, -4));
    eprintln!("round the waste by {trail:?}");
    assert!(!trail.contains(&heap), "it stood on the waste: {trail:?}");
    assert_eq!(left, health, "and it lost no health");
    // Eight steps straight; one aside and one back make ten.
    assert_eq!(trail.len(), 11, "the way round: {trail:?}");

    // The passage along the north edge: rock south of it, the map's
    // edge north. The only way is over the waste.
    let heap = at(6, 6);
    sim.world.tile_mut(heap).unwrap().waste = num("4");
    let (trail, left) = walk(&mut sim, at(4, 6), at(9, 6));
    eprintln!("across the waste by {trail:?}, at {left} health");
    assert!(trail.contains(&heap), "it found a way round: {trail:?}");
    assert_eq!(trail.len(), 6, "straight through: {trail:?}");
    let lost = health.checked_sub(left).unwrap();
    assert!(lost > Num::ZERO, "crossing waste cost it nothing");
    assert!(
        lost <= damage.checked_mul(num("2")).unwrap(),
        "it lost {lost} crossing one tile"
    );
}

/// Run `ticks` ticks of team 0 on the starter tree, with `robots/bot.py`
/// replaced if `bot` is given; `each` sees the world after every tick.
fn run(sim: &mut Sim, bot: Option<&str>, ticks: u64, mut each: impl FnMut(&Sim)) {
    for tick in 0..ticks {
        let commands = if tick == 0 { opening(bot) } else { vec![] };
        step(sim, &commands);
        each(sim);
    }
}

/// A building of team 0's on `at`, by fiat, holding `waste`.
fn stand(sim: &mut Sim, model: Model, at: TilePos, waste: &str) -> EntityId {
    let deployment = model.deployment().map(str::to_string);
    let id = sim.world.place(model, T0, at, deployment);
    set_stored(sim, id, waste);
    id
}

fn set_stored(sim: &mut Sim, id: EntityId, waste: &str) {
    let m = sim.world.machines.get_mut(&id).unwrap();
    m.store.insert("waste".into(), num(waste));
}

/// A bot of team 0's on `at`, by fiat, carrying `waste`.
fn carrier(sim: &mut Sim, at: TilePos, waste: &str) -> EntityId {
    let id = sim.world.place(Model::Bot, T0, at, Some("bot".into()));
    let m = sim.world.machines.get_mut(&id).unwrap();
    m.load.insert("waste".into(), num(waste));
    id
}

fn stored(sim: &Sim, id: EntityId) -> Num {
    waste_of(&sim.world.machines[&id].store)
}

/// `drop("waste")` fills whichever building beside the bot has the most
/// room, a printer too (`docs/10`, Hauling it). A bot carrying waste
/// stands beside the printer and beside a landfill with less room than
/// the printer has: a drop from there would go into the printer. The
/// starter bot walks round to where its drop goes into the landfill,
/// and the printer never gains any.
#[test]
fn a_starter_bot_never_drops_waste_back_into_a_printer() {
    let at = TilePos::new;
    let mut sim = sim(0);
    let printer = building(&sim, Model::Printer, PRINTER).unwrap().id;
    // Under half full, so that it is nobody's job to empty; room for 6.
    set_stored(&mut sim, printer, "4");
    // East of the printer and north of the bot, with room for 1.
    let landfill = stand(&mut sim, Model::Landfill, at(-3, 1), "499");
    let bot = carrier(&mut sim, at(-3, 0), "1");
    assert!(at(-3, 0).is_adjacent(PRINTER) && at(-3, 0).is_adjacent(at(-3, 1)));
    run(&mut sim, None, 60, |sim| {
        assert_eq!(
            stored(sim, printer),
            num("4"),
            "the printer was given waste"
        );
    });
    assert_eq!(stored(&sim, landfill), num("500"), "the landfill has it");
    assert_eq!(waste_of(&sim.world.machines[&bot].load), Num::ZERO);
    assert_eq!(heaps(&sim), vec![], "none was dumped");
}

/// `pick("waste")` takes from whichever building beside the bot has the
/// lowest id (`docs/10`). A printer built after a landfill stands with
/// two of its sides beside that landfill, and the nearer of them is the
/// bot's straight way in: a pick from either would empty the landfill.
/// The starter bot picks from a side where the pick is the printer's,
/// and carries the load to the landfill.
#[test]
fn a_starter_bot_empties_the_printer_and_not_the_landfill_beside_it() {
    let at = TilePos::new;
    let mut sim = sim(0);
    let landfill = stand(&mut sim, Model::Landfill, at(1, 1), "20");
    let printer = stand(&mut sim, Model::Printer, at(0, 2), "8");
    assert!(landfill < printer, "the landfill has the lower id");
    let bot = carrier(&mut sim, at(0, 0), "0");
    let mut least = num("20");
    run(&mut sim, None, 80, |sim| {
        least = least.min(stored(sim, landfill));
    });
    assert_eq!(least, num("20"), "waste was taken out of the landfill");
    assert_eq!(
        stored(&sim, printer),
        num("4"),
        "a load came out of the printer"
    );
    assert_eq!(
        stored(&sim, landfill),
        num("24"),
        "and went into the landfill"
    );
    assert_eq!(waste_of(&sim.world.machines[&bot].load), Num::ZERO);
    assert_eq!(heaps(&sim), vec![], "none was dumped");
}

/// The functions T55 added to the starter library, called by a bot
/// whose program raises if an answer is wrong, as `starter_lib.rs` does
/// for the rest. The bot stands at (-4, -4) with waste north of it, and
/// a heap lies on one of the tiles a tip may be on. It renames itself
/// at the end, so that a program that stopped short is seen.
#[test]
fn the_waste_functions_of_the_library_answer_as_documented() {
    let body = r#"
import act
import geo
import jobs
import nav

def check(what, got, want):
    if got != want:
        raise ValueError(what, got, want)

here = me().pos
check("here", here, (-4, -4))
check("try_dump nothing", act.try_dump("waste", here[0], here[1]), False)
check("waste_step idle", jobs.waste_step(), False)
check("waste_job idle", jobs.waste_job(me(), see()), None)
check("picks_from", jobs.picks_from(here, []), None)
check("drops_into", jobs.drops_into(here, []), None)
printer = [m for m in see() if m.model == "printer"]
check("picks_from empty", jobs.picks_from((-4, -1), printer), None)
check("drops_into room", jobs.drops_into((-4, -1), printer).id, printer[0].id)
check("drops_into apart", jobs.drops_into((-4, -2), printer), None)

spots = jobs.tip_spots((0, 0))
check("tip_spots", [len(spots), len(set(spots))], [64, 64])
check("tip_spots order", [spots[0], spots[1], spots[2], spots[-1]], [(6, 3), (3, 6), (6, -3), (-3, 3)])
check("tip_spots apart", all([abs(p[0]) >= jobs.TIP_NEAR and abs(p[1]) >= jobs.TIP_NEAR for p in spots]), True)
check("open", jobs.open_ground((-1, -3), 2), True)
check("open printer", jobs.open_ground((-4, 0), 0), False)
check("open beside printer", [jobs.open_ground((-4, 1), 0), jobs.open_ground((-4, 1), 1)], [True, False])
check("open deposit", jobs.open_ground((-5, 0), 0), False)
check("open edge", [jobs.open_ground((-4, -6), 0), jobs.open_ground((-4, -5), 2)], [True, False])
check("find_tip heap", jobs.find_tip(), (-1, 3))

check("try_step waste", nav.try_step("n"), False)
check("march waste", nav.march("n"), 0)
check("path round", len(nav.path([(-4, -2)])), 4)
check("path shut", nav.shut["waste"], True)
check("path across", nav.path([(-4, -2)], nav.SEARCH_LIMIT, nav.MARGIN, True), ["n", "n"])
check("path here", [nav.path([here]), nav.shut["waste"]], [[], False])
check("path onto", nav.path([(-4, -3)]), ["n"])
check("skirt aim", nav.skirt(here, (-4, -3), True), False)
check("skirt", [nav.skirt(here, (-4, -2), True), at_(me().pos)], [True, (-3, -4)])
check("try_step foul", [nav.try_step("w"), nav.try_step("n", False, True), at_(me().pos)], [True, True, (-4, -3)])
check("try_step off", nav.try_step("s"), True)
rename("checked")
while True:
    wait(100)
"#
    .replace("at_(", "geo.at(");
    let at = TilePos::new;
    let mut sim = sim(0);
    sim.world.tile_mut(at(-4, -3)).unwrap().waste = num("1");
    sim.world.tile_mut(at(-1, 3)).unwrap().waste = num("1");
    let bot = carrier(&mut sim, at(-4, -4), "0");
    run(&mut sim, Some(&body), 250, |_| {});
    let m = &sim.world.machines[&bot];
    assert_eq!(m.name, "checked", "the checks did not run to the end");
    assert_eq!(m.pos, at(-4, -4));
}

/// A searched route keeps off waste as a step does. A bot in the
/// passage along the north edge is sent to the ground south of the rock:
/// `move_to` paces, so `nav` searches. With waste in the passage's west
/// mouth, the shorter way out, the route goes out by the east; with
/// waste in both mouths there is no way round, and the route crosses
/// the nearer.
#[test]
fn a_searched_route_keeps_off_waste_and_crosses_it_where_it_must() {
    let at = TilePos::new;
    let mut sim = sim(0);
    let health = sim.world.data.model("bot").health;
    let damage = sim.world.data.world.waste.damage;
    let (west, east) = (at(3, 6), at(10, 6));

    sim.world.tile_mut(west).unwrap().waste = num("4");
    let (trail, left) = walk(&mut sim, at(6, 6), at(6, 4));
    eprintln!("out by the east: {trail:?}");
    assert!(trail.contains(&east) && !trail.contains(&west));
    assert_eq!(left, health, "and it lost no health");

    sim.world.tile_mut(east).unwrap().waste = num("4");
    let (trail, left) = walk(&mut sim, at(5, 6), at(5, 4));
    eprintln!("out by the west, across the waste: {trail:?}, at {left} health");
    assert!(trail.contains(&west) && !trail.contains(&east));
    let lost = health.checked_sub(left).unwrap();
    assert!(lost > Num::ZERO, "crossing waste cost it nothing");
    assert!(
        lost <= damage.checked_mul(num("2")).unwrap(),
        "it lost {lost} crossing one tile"
    );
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

/// On the first map, as shipped, both teams' starter bots run for 800
/// ticks with no fault and no printer ever clogged. A printer there
/// prints its ten bots and stops with six of waste in a store of ten;
/// the bots take it out at half, so each printer ends under half full.
#[test]
fn on_the_first_map_no_printer_ever_clogs() {
    let data = Data::load().unwrap();
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/maps/first.toml"),
    )
    .unwrap();
    let mut sim = Sim::new(Map::parse(&text, &data).unwrap());
    let half = data.model("printer").store["waste"]
        .checked_div(num("2"))
        .unwrap();
    for tick in 0..800u64 {
        let commands = if tick == 0 {
            starter(TeamId(0))
                .into_iter()
                .chain(starter(TeamId(1)))
                .collect()
        } else {
            vec![]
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
            assert!(!m.clogged, "tick {tick}: {} is clogged", m.name);
        }
    }
    let mut printers = 0;
    for m in sim.world.machines.values() {
        if m.model == Model::Printer {
            printers += 1;
            let held = waste_of(&m.store);
            eprintln!("team {}'s printer ends holding {held} of waste", m.team.0);
            assert!(held < half, "team {}'s printer holds {held}", m.team.0);
        }
    }
    assert_eq!(printers, 2);
    let lying = sim
        .world
        .tiles
        .iter()
        .filter(|t| t.waste > Num::ZERO)
        .count();
    eprintln!("waste lies on {lying} tiles");
    assert_eq!(lying, 2, "each team dumped its waste in one heap");
}
