//! Dirty water (`docs/10`, Dirty water, Dirty water in a network, and the
//! purifier; Q69), one rule a test: waste dissolving where water reaches
//! it, dirt carried by the flow and by a sink, a film drying to a heap,
//! dirt breaking down; a network lifting dirt with its water, holding it
//! in a tank and pouring it out, a building fouled by it or clogged for
//! want of room; and a purifier, which stands between two networks and
//! strains the dirt out. Waste reaches a tile here by fiat: dumping is a
//! bot's, and another file's.
//!
//! The arithmetic lint is relaxed here: this file counts parts of water
//! and grains of dirt in plain sums, and a sum that overflowed would be a
//! failed test, not a desync, since nothing here reaches the sim's state
//! but through its API.
#![allow(clippy::arithmetic_side_effects)]

use lang::Num;
use lang::num::SCALE;
use sim::data::WasteData;
use sim::map::{Dir, Height};
use sim::world::{EntityId, MachineRecord, Model};
use sim::{Command, CommandKind, Data, Map, Sim, TeamId, TilePos, bundle_of};

/// 15 by 9, origin at the centre: x in -7..=7, y in -4..=4, the first row
/// the north edge, all ground at height 4. The teams start in the south
/// corners with a deposit beside each, and the map begins with a hundred
/// levels of ground water and none standing: a test digs its own pits
/// and fills them from the ground water.
const GROUND: &str = r#"
name = "dirty"
speed = 10
width = 15
height = 9
ground_water = 100
terrain = """
...............
...............
...............
...............
...............
...............
...............
...............
.o...........o.
"""
"#;

const TEAMS: &str = r#"
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-7, -4]
[[team]]
start = [7, -4]
"#;

/// The same ground with a river cut through it: a bed a level deep along
/// y = 2 from x = -6 to x = 6, a spring at its west end whose head is
/// the height of the banks and a sink at its east whose sill is half a
/// level under that. It fills to between the two and runs east, and not
/// a part runs over a bank.
const RIVER_BED: &str = r#"
heights = """
444444444444444
444444444444444
433333333333334
444444444444444
444444444444444
444444444444444
444444444444444
444444444444444
444444444444444
"""
"#;

const RIVER_ENDS: &str = r#"
[[spring]]
at = [-6, 2]
rate = "0.2"
head = 4
[[sink]]
at = [6, 2]
rate = "0.2"
sill = "3.5"
"#;

const T0: TeamId = TeamId(0);
const T1: TeamId = TeamId(1);

/// The grains to a unit of waste these tests count in.
const GRAINS: u32 = 1000;

/// The tables, with a waste table of the lab's own: these tests hold the
/// rules to account grain by grain, and must not move when the shipped
/// numbers are tuned. Dirt does not break down unless a test says so, so
/// that a share is the whole of what changes; and no printer makes waste
/// of its own as it prints, so that every grain and every unit here is
/// one a test put there.
fn lab_data(edit: impl FnOnce(&mut Data)) -> Data {
    let mut data = Data::load().unwrap();
    data.machines
        .models
        .get_mut("printer")
        .expect("a printer")
        .print_waste = Num::ZERO;
    data.world.waste = WasteData {
        grains: GRAINS,
        damage: data.world.waste.damage,
        fouled_damage: num("0.1"),
        decay: 0,
    };
    edit(&mut data);
    data
}

fn sim() -> Sim {
    sim_with(|_| {})
}

/// A match on the lab's tables, edited. An amount of water on a model is
/// in parts, a thousand to a level as shipped.
fn sim_with(edit: impl FnOnce(&mut Data)) -> Sim {
    let data = lab_data(edit);
    let map = Map::parse(&format!("{GROUND}{TEAMS}"), &data).unwrap();
    Sim::with_data(map, data)
}

/// The same, on the map with the river.
fn river_with(edit: impl FnOnce(&mut Data)) -> Sim {
    let data = lab_data(edit);
    let text = format!("{GROUND}{RIVER_BED}{TEAMS}{RIVER_ENDS}");
    let map = Map::parse(&text, &data).unwrap();
    Sim::with_data(map, data)
}

/// The row of `model` in the tables, to edit.
fn row<'a>(data: &'a mut Data, model: &str) -> &'a mut sim::data::ModelData {
    data.machines.models.get_mut(model).unwrap()
}

fn at(x: i32, y: i32) -> TilePos {
    TilePos::new(x, y)
}

fn num(text: &str) -> Num {
    Num::parse_literal(text).unwrap()
}

fn place(s: &mut Sim, model: Model, team: TeamId, p: TilePos) -> EntityId {
    s.world
        .place(model, team, p, model.deployment().map(str::to_string))
}

fn machine(s: &Sim, id: EntityId) -> &sim::world::Machine {
    &s.world.machines[&id]
}

fn machine_mut(s: &mut Sim, id: EntityId) -> &mut sim::world::Machine {
    s.world.machines.get_mut(&id).unwrap()
}

fn idx(s: &Sim, p: TilePos) -> usize {
    s.world.tile_index(p).unwrap()
}

/// Stand the ground of a tile at `level`, by fiat.
fn level(s: &mut Sim, p: TilePos, level: u8) {
    let i = idx(s, p);
    let max = s.world.data.world.height.max;
    s.world.set_height(i, Height::new(level, max).unwrap());
}

/// Put `parts` on a tile by fiat, out of the ground water so the total
/// stands, and say the tile is disturbed.
fn put(s: &mut Sim, p: TilePos, parts: u32) {
    let i = idx(s, p);
    let w = &mut s.world;
    w.ground_water = w.ground_water + u64::from(w.tiles[i].water) - u64::from(parts);
    w.tiles[i].water = parts;
    w.stir(i);
}

/// A pit a level deep holding `parts`: water that stays where it is put.
fn pit(s: &mut Sim, p: TilePos, parts: u32) {
    level(s, p, 3);
    put(s, p, parts);
}

/// Lay `amount` more waste on a tile by fiat, as a bot's `dump` would,
/// and say so.
fn heap(s: &mut Sim, p: TilePos, amount: &str) {
    let i = idx(s, p);
    let t = &mut s.world.tiles[i];
    t.waste = t.waste.checked_add(num(amount)).unwrap();
    s.world.stir(i);
}

/// Stand `grains` of dirt in a tile's water by fiat, and say so.
fn foul(s: &mut Sim, p: TilePos, grains: u32) {
    let i = idx(s, p);
    s.world.tiles[i].dirt = grains;
    s.world.stir(i);
}

/// Put `parts` in a building's tank by fiat, out of the ground water,
/// holding `grains` of dirt.
fn fill(s: &mut Sim, id: EntityId, parts: u32, grains: u32) {
    let w = &mut s.world;
    let m = w.machines.get_mut(&id).unwrap();
    w.ground_water = w.ground_water + u64::from(m.water) - u64::from(parts);
    m.water = parts;
    m.dirt = grains;
}

fn water(s: &Sim, p: TilePos) -> u32 {
    s.world.tile(p).unwrap().water
}

fn dirt(s: &Sim, p: TilePos) -> u32 {
    s.world.tile(p).unwrap().dirt
}

fn waste(s: &Sim, p: TilePos) -> Num {
    s.world.tile(p).unwrap().waste
}

/// What a building's tank holds: its water, and the dirt in it.
fn held(s: &Sim, id: EntityId) -> (u32, u32) {
    (machine(s, id).water, machine(s, id).dirt)
}

/// The waste in a building's store.
fn stored(s: &Sim, id: EntityId) -> Num {
    machine(s, id).store["waste"]
}

fn set_stored(s: &mut Sim, id: EntityId, amount: &str) {
    machine_mut(s, id).store.insert("waste".into(), num(amount));
}

/// The dirt of the world, in grains: in the water on its tiles and in
/// its tanks, each summed by hand.
fn dirt_of(s: &Sim) -> u64 {
    let tiles: u64 = s.world.tiles.iter().map(|t| u64::from(t.dirt)).sum();
    let tanks: u64 = s.world.machines.values().map(|m| u64::from(m.dirt)).sum();
    tiles + tanks
}

/// The waste of the world as the raw count of a `num`: what lies on its
/// tiles, and what its machines hold in a store or a load.
fn waste_of(s: &Sim) -> i128 {
    let tiles: i128 = s.world.tiles.iter().map(|t| t.waste.raw()).sum();
    let held: i128 = s
        .world
        .machines
        .values()
        .map(|m| m.store["waste"].raw() + m.load["waste"].raw())
        .sum();
    tiles + held
}

/// Waste and dirt together, as the raw count of a `num` of waste: what
/// nothing may raise (`docs/10`). A grain is a thousandth of a unit.
fn all_of(s: &Sim) -> i128 {
    waste_of(s) + i128::from(dirt_of(s)) * (SCALE / i128::from(GRAINS))
}

/// The water of the world, tile by tile, with the ground water.
fn waters(s: &Sim) -> (Vec<u32>, u64) {
    (
        s.world.tiles.iter().map(|t| t.water).collect(),
        s.world.ground_water,
    )
}

fn step(s: &mut Sim, ticks: u64) {
    for _ in 0..ticks {
        let report = s.step(&[], &[]);
        assert!(report.dropped.is_empty(), "dropped {:?}", report.dropped);
    }
}

fn deploy(team: u32, deployment: &str, main: &str) -> Command {
    Command::new(
        0,
        TeamId(team),
        0,
        CommandKind::Deploy {
            deployment: deployment.into(),
            bundle: bundle_of(main),
        },
    )
}

/// Step `n` ticks, the first with `opening`, each dated for that tick;
/// the log lines `id` wrote in those ticks, in order.
fn run(s: &mut Sim, opening: Vec<Command>, n: u64, id: EntityId) -> Vec<String> {
    let mut cmds = opening;
    for (i, c) in cmds.iter_mut().enumerate() {
        c.seq = i as u32;
        c.tick = s.world.tick + 1;
    }
    let mut lines = Vec::new();
    for tick in 0..n {
        let report = s.step(if tick == 0 { &cmds } else { &[] }, &[]);
        assert!(report.dropped.is_empty(), "dropped {:?}", report.dropped);
        lines.extend(machine(s, id).log.iter().map(|l| l.text.clone()));
    }
    lines
}

/// A pump on `p` with a panel on `panel`, beside it, to power it.
fn pump(s: &mut Sim, p: TilePos, panel: TilePos) -> EntityId {
    assert!(p.is_adjacent(panel));
    let id = place(s, Model::Pump, T0, p);
    place(s, Model::Solar, T0, panel);
    id
}

// ---------------------------------------------------------- on the ground ---

/// `docs/10`, Dirty water, 1: on a wet tile that holds waste, all of it
/// becomes dirt in that tile's water, a grain for each thousandth of a
/// unit and any less than a grain lost. On dry ground, and on damp, it
/// lies where it is.
#[test]
fn a_heap_dissolves_when_water_reaches_it() {
    let mut s = sim();
    let here = at(0, 0);
    level(&mut s, here, 3);
    heap(&mut s, here, "1.5004");
    step(&mut s, 5);
    assert_eq!((waste(&s, here), dirt(&s, here)), (num("1.5004"), 0));
    // Damp is not wet: a tenth of a level is, and this is a part short.
    let wet = s.world.data.world.water.wet;
    put(&mut s, here, wet - 1);
    step(&mut s, 3);
    assert_eq!((waste(&s, here), dirt(&s, here)), (num("1.5004"), 0));
    assert_eq!(dirt_of(&s), 0);
    // Wet: the heap is gone into the water, fifteen hundred grains of
    // it, and the four tenths of a grain over are lost.
    put(&mut s, here, wet);
    step(&mut s, 1);
    assert_eq!((waste(&s, here), dirt(&s, here)), (Num::ZERO, 1500));
    assert_eq!(water(&s, here), wet, "and the water is what it was");
    step(&mut s, 20);
    assert_eq!(dirt(&s, here), 1500, "nothing breaks it down in the lab");

    // A heap dropped into water that has long stood still dissolves at
    // once: the step that skips still water does not skip the heap.
    let there = at(3, 0);
    pit(&mut s, there, 600);
    step(&mut s, 10);
    heap(&mut s, there, "0.25");
    step(&mut s, 1);
    assert_eq!((waste(&s, there), dirt(&s, there)), (Num::ZERO, 250));
    // And more on top joins what is there.
    heap(&mut s, there, "0.05");
    step(&mut s, 1);
    assert_eq!(dirt(&s, there), 300);
}

/// The same, with the water arriving as water does: a heap in a dry pit
/// below a tile that is flooded by fiat dissolves when the flow has made
/// its tile wet, and not a grain appears from anywhere else.
#[test]
fn a_heap_dissolves_under_a_flood_that_runs_onto_it() {
    let mut s = sim();
    let (above, below) = (at(0, 0), at(1, 0));
    level(&mut s, below, 2);
    heap(&mut s, below, "2");
    step(&mut s, 3);
    assert_eq!(waste(&s, below), num("2"));
    put(&mut s, above, 3000);
    let mut first_dirty = None;
    for tick in 1..=30 {
        step(&mut s, 1);
        let wet = s.world.is_wet(idx(&s, below));
        if waste(&s, below) == Num::ZERO && first_dirty.is_none() {
            first_dirty = Some(tick);
            assert!(wet, "it dissolved on a wet tile");
        }
        assert!(dirt_of(&s) <= 2000, "tick {tick}");
    }
    assert_eq!(first_dirty, Some(2), "the tick after the water came");
    assert!(dirt(&s, below) > 1900, "{}", dirt(&s, below));
}

/// `docs/10`, Dirty water, 2: a gift of `g` parts from a tile that held
/// `w` parts and `d` grains as the pass began carries `d × g / w`
/// grains, rounded down.
#[test]
fn a_gift_carries_its_share_of_the_dirt() {
    let mut s = sim_with(|data| data.world.water.passes = 1);
    // A hundred parts and thirty-three grains on open flat ground: a
    // fifth of the water to each side, and with each fifth a fifth of
    // the dirt rounded down, six grains. The nine left stay.
    put(&mut s, at(0, 0), 100);
    foul(&mut s, at(0, 0), 33);
    step(&mut s, 1);
    assert_eq!((water(&s, at(0, 0)), dirt(&s, at(0, 0))), (20, 9));
    for p in at(0, 0).neighbours() {
        assert_eq!((water(&s, p), dirt(&s, p)), (20, 6), "{p:?}");
    }
    assert_eq!(dirt_of(&s), 33);

    // A tile that gives all it holds and is given none is left no dirt:
    // 260 parts a level above the ground round it are offered away
    // (1000 + 260) / 5 at a time, so 252 go north and the 8 left east,
    // with a hundred grains 96 and 3, and the grain the rounding leaves
    // has no water to be in.
    let mut s = sim_with(|data| data.world.water.passes = 1);
    level(&mut s, at(0, 0), 5);
    put(&mut s, at(0, 0), 260);
    foul(&mut s, at(0, 0), 100);
    step(&mut s, 1);
    assert_eq!((water(&s, at(0, 0)), dirt(&s, at(0, 0))), (0, 0));
    assert_eq!((water(&s, at(0, 1)), dirt(&s, at(0, 1))), (252, 96));
    assert_eq!((water(&s, at(1, 0)), dirt(&s, at(1, 0))), (8, 3));
    assert_eq!(dirt_of(&s), 99);
    assert_eq!(waste_of(&s), 0, "and it is not waste either");
}

/// `docs/10`, Dirty water: waste dumped in a stream runs downstream and
/// thins as it goes. The dirt reaches each tile further down later and
/// in a lower peak, none of it goes upstream, the sink takes it off the
/// map, and the water runs exactly as it would have clean.
#[test]
fn dirt_moves_downstream_and_thins() {
    let mut s = river_with(|_| {});
    step(&mut s, 1500);
    let mut clean = river_with(|_| {});
    step(&mut clean, 1500);
    assert_eq!(waters(&s), waters(&clean));
    heap(&mut s, at(-4, 2), "3");
    let marks = [-2, 1, 4];
    // For each mark, its highest dirt and the tick it stood at.
    let mut peaks = [(0u32, 0u64); 3];
    let mut most = 0;
    for tick in 1..=2500 {
        step(&mut s, 1);
        step(&mut clean, 1);
        for x in -6..=-5 {
            assert_eq!(dirt(&s, at(x, 2)), 0, "tick {tick}: upstream");
        }
        for (peak, x) in peaks.iter_mut().zip(marks) {
            let d = dirt(&s, at(x, 2));
            if d > peak.0 {
                *peak = (d, tick);
            }
        }
        assert!(dirt_of(&s) <= 3000, "tick {tick}");
        most = most.max(dirt_of(&s));
    }
    assert_eq!(most, 3000, "all of the heap dissolved");
    let [near, mid, far] = peaks;
    assert!(near.0 > mid.0 && mid.0 > far.0, "it thins: {peaks:?}");
    assert!(far.0 > 0 && near.1 < mid.1 && mid.1 < far.1, "{peaks:?}");
    // The sink has taken most of it, and no heap was left behind. What
    // is left is too thin to move — a gift's share of under a grain is
    // rounded down to none — and in the lab nothing breaks it down.
    let left = dirt_of(&s);
    assert!(left < 1000, "{left}");
    assert_eq!(waste_of(&s), 0);
    step(&mut s, 200);
    step(&mut clean, 200);
    assert_eq!(dirt_of(&s), left);
    // None of it changed how much water moved, or where.
    assert_eq!(waters(&s), waters(&clean));
}

/// `docs/10`, Dirty water, 4, and what the rules add up to: waste dumped
/// in a lake fouls the lake, and the lake recovers if the dumping stops.
/// Every tile that holds dirt loses `waste.decay` grains a step, last,
/// whether or not its water moved; and dirt does not spread through
/// still water.
#[test]
fn a_lake_is_fouled_and_recovers() {
    let mut s = sim_with(|data| data.world.waste.decay = 2);
    let lake = [at(0, 0), at(1, 0)];
    for p in lake {
        pit(&mut s, p, 1000);
    }
    step(&mut s, 10);
    let still = waters(&s);
    heap(&mut s, lake[0], "0.051");
    // It dissolves and loses its first two grains in the same step.
    step(&mut s, 1);
    assert_eq!((waste(&s, lake[0]), dirt(&s, lake[0])), (Num::ZERO, 49));
    for tick in 1..=24 {
        step(&mut s, 1);
        assert_eq!(dirt(&s, lake[0]), 49 - 2 * tick, "tick {tick}");
        assert_eq!(dirt(&s, lake[1]), 0, "still water carries none");
    }
    // The last grain goes, where two would have: all it has.
    step(&mut s, 1);
    assert_eq!(dirt_of(&s), 0);
    step(&mut s, 10);
    assert_eq!(dirt_of(&s), 0);
    assert_eq!(waste_of(&s), 0);
    assert_eq!(waters(&s), still, "the lake never moved");
    // Dumped in again, it is fouled again.
    heap(&mut s, lake[1], "0.1");
    step(&mut s, 3);
    assert_eq!((dirt(&s, lake[0]), dirt(&s, lake[1])), (0, 94));
}

/// `docs/10`, Dirty water, 3: where thin water dries, its dirt becomes
/// waste on that tile, a thousandth of a unit a grain — all of it, since
/// drying comes before the dirt breaks down.
#[test]
fn a_film_dries_to_a_heap() {
    let mut s = sim_with(|data| data.world.waste.decay = 2);
    let here = at(0, 0);
    let film = s.world.data.world.water.film;
    put(&mut s, here, film);
    foul(&mut s, here, 30);
    step(&mut s, 1);
    assert_eq!(water(&s, here), 0);
    assert_eq!((waste(&s, here), dirt(&s, here)), (num("0.03"), 0));
    // The heap lies there, on dry ground, and joins what was there.
    step(&mut s, 5);
    assert_eq!(waste(&s, here), num("0.03"));
    put(&mut s, here, film);
    foul(&mut s, here, 7);
    step(&mut s, 1);
    assert_eq!(waste(&s, here), num("0.037"));

    // A spill that dries on open ground leaves its waste where the
    // water gave out: all the water is gone, no dirt is left, and what
    // was dumped lies in heaps round where it was spilled.
    let mut s = sim();
    put(&mut s, here, 500);
    heap(&mut s, here, "0.5");
    let before = all_of(&s);
    step(&mut s, 1500);
    let standing: u64 = s.world.tiles.iter().map(|t| u64::from(t.water)).sum();
    assert_eq!((standing, dirt_of(&s)), (0, 0));
    let heaps = s.world.tiles.iter().filter(|t| t.waste > Num::ZERO).count();
    assert!(heaps >= 4, "{heaps} heaps");
    // Nothing was made, and little lost: a grain here and there where a
    // tile gave all the water it held.
    let left = all_of(&s);
    assert!(
        left <= before && left > before * 9 / 10,
        "{left} of {before}"
    );
}

/// `docs/10`, Dirty water, 2: what a sink takes carries its share by the
/// same sum, and that dirt is gone.
#[test]
fn a_sink_takes_its_share() {
    let data = lab_data(|_| {});
    let text = format!("{GROUND}{TEAMS}[[sink]]\nat = [0, 0]\nrate = \"0.05\"\n");
    let mut s = Sim::with_data(Map::parse(&text, &data).unwrap(), data);
    let here = at(0, 0);
    pit(&mut s, here, 1000);
    heap(&mut s, here, "0.333");
    let ground = s.world.ground_water;
    // Fifty parts of a thousand, and 333 × 50 / 1000 grains, sixteen.
    step(&mut s, 1);
    assert_eq!((water(&s, here), dirt(&s, here)), (950, 317));
    // Fifty of 950, and 317 × 50 / 950, sixteen again.
    step(&mut s, 1);
    assert_eq!((water(&s, here), dirt(&s, here)), (900, 301));
    assert_eq!(s.world.ground_water, ground + 100);
    assert_eq!(waste_of(&s), 0, "the dirt is gone, not left as waste");
    // Until the last of the water goes, and all the dirt with it.
    step(&mut s, 30);
    assert_eq!((water(&s, here), dirt(&s, here)), (0, 0));
    assert_eq!((dirt_of(&s), waste_of(&s)), (0, 0));
}

/// A copy of the world carries on as the world does: what the water
/// step keeps of where the waste and the dirt are goes with it, or a
/// fork would part from its match.
#[test]
fn a_copy_of_the_world_keeps_its_dirt_breaking_down() {
    let mut s = sim_with(|data| data.world.waste.decay = 2);
    // Two fouled lakes, long still.
    let (one, other) = (at(0, 0), at(-3, 0));
    for lake in [one, other] {
        pit(&mut s, lake, 1000);
        heap(&mut s, lake, "0.2");
    }
    step(&mut s, 5);
    // A heap waiting on dry ground, and one dropped in the first lake
    // since the last step; the second lake is left as it is.
    heap(&mut s, at(4, 0), "1");
    heap(&mut s, one, "0.1");
    let mut copy = s.world.copy();
    for _ in 0..3 {
        copy.water_step();
        s.world.water_step();
    }
    assert_eq!(dirt(&s, one), 200 - 10 + 100 - 6);
    assert_eq!(dirt(&s, other), 200 - 10 - 6);
    assert_eq!(copy.tiles, s.world.tiles);
}

// --------------------------------------------------------- in a network ---

/// A printer of the lab's: it needs `need` parts a tick, has no well to
/// cover them, and holds `tank` in a tank of its own.
fn thirsty(need: u32, tank: u32) -> impl FnOnce(&mut Data) {
    move |data| {
        let printer = row(data, "printer");
        (printer.water_drain, printer.print_water, printer.well) = (need, 0, 0);
        printer.tank = tank;
    }
}

fn printer(s: &Sim, team: TeamId) -> EntityId {
    s.world
        .machines
        .values()
        .find(|m| m.team == team && m.model == Model::Printer)
        .unwrap()
        .id
}

/// Team 0's printer stands at (-7, -4). A pit beside a pump beside it:
/// the pump is on its grid, which powers it, and on its network. Returns
/// the pit, the pump and the printer.
fn printer_on_a_pit(s: &mut Sim, parts: u32) -> (TilePos, EntityId, EntityId) {
    let lake = at(-6, -3);
    pit(s, lake, parts);
    let lifting = place(s, Model::Pump, T0, at(-7, -3));
    (lake, lifting, printer(s, T0))
}

/// `docs/10`, Dirty water in a network: what a pump lifts from its
/// source carries that tile's share; where a need's draw carries any,
/// the building is fouled and the dirt joins its own store as waste; and
/// a fouled building loses `waste.fouled_damage` in step 4 of every
/// tick, with that step's other damage.
#[test]
fn a_pump_lifts_dirt_and_a_printer_is_fouled_by_it() {
    let mut s = sim_with(thirsty(30, 0));
    let (lake, _, p) = printer_on_a_pit(&mut s, 1000);
    let health = machine(&s, p).health;
    // Clean water first: watered, and not fouled.
    step(&mut s, 2);
    assert_eq!(water(&s, lake), 940);
    assert!(machine(&s, p).watered && !machine(&s, p).fouled);
    // Then 470 grains in the 940 parts. The need's thirty carry fifteen
    // of them, which are in the printer's store as waste, and the water
    // itself went to the ground water, which holds no dirt.
    foul(&mut s, lake, 470);
    let ground = s.world.ground_water;
    step(&mut s, 1);
    assert_eq!((water(&s, lake), dirt(&s, lake)), (910, 455));
    let m = machine(&s, p);
    assert!(m.watered && m.fouled && !m.clogged);
    assert_eq!(stored(&s, p), num("0.015"));
    assert_eq!(s.world.ground_water, ground + 30);
    assert_eq!(m.health, health, "the damage is the next tick's");
    // 455 × 30 / 910 is fifteen again; and step 4 took a tenth.
    step(&mut s, 1);
    assert_eq!(stored(&s, p), num("0.03"));
    let less = |by: &str| health.checked_sub(num(by)).unwrap();
    assert_eq!(machine(&s, p).health, less("0.1"));
    // Met clean again, it is fouled no longer and loses no more, after
    // the tenth for the tick it was last fouled in.
    foul(&mut s, lake, 0);
    step(&mut s, 1);
    assert!(!machine(&s, p).fouled);
    assert_eq!(machine(&s, p).health, less("0.2"));
    step(&mut s, 5);
    assert_eq!(machine(&s, p).health, less("0.2"));
    assert_eq!(stored(&s, p), num("0.03"), "and it keeps the waste");
    // With that step's other damage: fouled again, and then flooded,
    // which a water step sets after the network step has fouled it once
    // more. The next step 4 takes both, the tenth and the flood's.
    assert_eq!(water(&s, lake), 700);
    foul(&mut s, lake, 350);
    step(&mut s, 1);
    assert!(machine(&s, p).fouled);
    pit(&mut s, at(-7, -4), 300);
    step(&mut s, 1);
    let m = machine(&s, p);
    assert!(m.fouled && m.flooded);
    assert_eq!(m.health, less("0.3"));
    let flood = s.world.data.world.water.flood_damage;
    step(&mut s, 1);
    let both = less("0.4").checked_sub(flood).unwrap();
    assert_eq!(machine(&s, p).health, both);
    // A flooded building takes no part in the network step, so it is
    // fouled no longer, and the flood alone costs it.
    assert!(!machine(&s, p).fouled);
    step(&mut s, 1);
    assert_eq!(machine(&s, p).health, both.checked_sub(flood).unwrap());
    // A program reads it as its record has it.
    assert_eq!(MachineRecord::of(machine(&s, p)).fouled, Some(false));
}

/// `docs/10`, Dirty water in a network: in a tank's filling the dirt
/// joins the tank, what is drawn from a tank carries its share, and two
/// pumps on one tile share its dirt as they share its water.
#[test]
fn a_tank_is_filled_with_dirt_and_gives_its_share() {
    let mut s = sim_with(|data| row(data, "pump").pump_rate = 80);
    pit(&mut s, at(0, 0), 120);
    foul(&mut s, at(0, 0), 61);
    pump(&mut s, at(-1, 0), at(-2, 0));
    place(&mut s, Model::Pump, T0, at(0, 1));
    let tank = place(&mut s, Model::Tank, T0, at(-1, 1));
    // The older pump lifts 80 of the 120, with 61 × 80 / 120 grains,
    // forty; the newer the 40 left, with all 21 that are left.
    step(&mut s, 1);
    assert_eq!(held(&s, tank), (120, 61));
    assert_eq!((water(&s, at(0, 0)), dirt(&s, at(0, 0))), (0, 0));
    // A charger that needs 50 a tick, beside the tank, has no store for
    // waste; one that draws clean is watered. Draw the tank down by a
    // spout instead, which takes its share: 61 × 50 / 120, twenty-five.
    let spout = place(&mut s, Model::Spout, T0, at(-1, 2));
    level(&mut s, at(-1, 3), 3);
    machine_mut(&mut s, spout).pouring = Some(Dir::N);
    step(&mut s, 1);
    assert_eq!(held(&s, tank), (70, 36));
    assert_eq!((water(&s, at(-1, 3)), dirt(&s, at(-1, 3))), (50, 25));
    // The last of the water takes the last of the dirt: 36 × 50 / 70 is
    // twenty-five, and then twenty parts with all eleven.
    step(&mut s, 2);
    assert_eq!(held(&s, tank), (0, 0));
    assert_eq!((water(&s, at(-1, 3)), dirt(&s, at(-1, 3))), (120, 61));
}

/// `docs/10`, Dirty water in a network: in a spout's draw, the dirt
/// lands on the tile with the water.
#[test]
fn a_spout_pours_dirty_water_out() {
    let mut s = sim();
    let spout = place(&mut s, Model::Spout, T0, at(0, 0));
    let tank = place(&mut s, Model::Tank, T0, at(-1, 0));
    fill(&mut s, tank, 500, 250);
    level(&mut s, at(1, 0), 3);
    machine_mut(&mut s, spout).pouring = Some(Dir::E);
    let sum = (s.world.water_total(), dirt_of(&s));
    step(&mut s, 1);
    assert_eq!(held(&s, tank), (450, 225));
    assert_eq!((water(&s, at(1, 0)), dirt(&s, at(1, 0))), (50, 25));
    step(&mut s, 3);
    assert_eq!(held(&s, tank), (300, 150));
    assert_eq!((water(&s, at(1, 0)), dirt(&s, at(1, 0))), (200, 100));
    assert_eq!((s.world.water_total(), dirt_of(&s)), sum);
}

/// `docs/10`, Dirty water in a network: dirt in a tank breaks down as on
/// a tile, each tank losing `waste.decay` grains in every network step.
#[test]
fn a_tanks_dirt_decays() {
    let mut s = sim_with(|data| data.world.waste.decay = 2);
    let tank = place(&mut s, Model::Tank, T0, at(0, 0));
    let rivals = place(&mut s, Model::Tank, T1, at(3, 0));
    fill(&mut s, tank, 500, 7);
    fill(&mut s, rivals, 500, 4);
    for left in [5, 3, 1, 0, 0] {
        step(&mut s, 1);
        assert_eq!(held(&s, tank), (500, left));
    }
    assert_eq!(held(&s, rivals), (500, 0), "every team's");
    // In the units a program reads it in.
    fill(&mut s, tank, 500, 250);
    assert_eq!(MachineRecord::of(machine(&s, tank)).dirt, 250);
}

/// `docs/10`, Dirty water in a network: if a building's store has no
/// room for all the dirt its need's draw would carry, the need is not
/// drawn at all — it takes no water, and is clogged, not dry. With room,
/// it draws and is fouled.
#[test]
fn a_printer_with_a_full_store_refuses_dirty_water_and_is_clogged() {
    let mut s = sim_with(thirsty(30, 0));
    let (lake, _, p) = printer_on_a_pit(&mut s, 1000);
    foul(&mut s, lake, 500);
    // The need's thirty parts would carry fifteen grains, and its store
    // of ten has room for ten of them.
    set_stored(&mut s, p, "9.99");
    let before = (waters(&s), s.world.tiles.clone());
    let health = machine(&s, p).health;
    step(&mut s, 3);
    let m = machine(&s, p);
    assert!(m.clogged && m.is_clogged() && m.is_stopped());
    assert!(m.watered && !m.is_dry(), "clogged, not dry");
    assert!(!m.fouled, "it used none of it");
    assert_eq!(stored(&s, p), num("9.99"));
    assert_eq!(m.health, health);
    // Not a part moved, nor a grain.
    assert_eq!((waters(&s), s.world.tiles.clone()), before);
    // A hundredth more room is room for all fifteen: it draws, and is
    // fouled, and is clogged no longer.
    set_stored(&mut s, p, "9.985");
    step(&mut s, 1);
    let m = machine(&s, p);
    assert!(m.watered && m.fouled && !m.clogged);
    assert_eq!(stored(&s, p), num("10"));
    assert_eq!((water(&s, lake), dirt(&s, lake)), (970, 485));
    // And with its store full it is clogged again, and stays so while
    // the water is dirty and nobody empties it.
    step(&mut s, 4);
    assert!(machine(&s, p).clogged && !machine(&s, p).fouled);
    assert_eq!(water(&s, lake), 970);
    // Clean water asks no room of it.
    foul(&mut s, lake, 0);
    step(&mut s, 1);
    assert_eq!(water(&s, lake), 940);
    assert!(machine(&s, p).watered && !machine(&s, p).fouled);
}

/// A building with no store for waste at all has no room for a grain:
/// a spout that needs water is clogged by dirty water, and one the same
/// step's needs left clogged pours nothing, as one they left dry does
/// not (`docs/09`, Pumps, tanks and spouts; `docs/10`, a clogged
/// building is stopped as a dark one is).
#[test]
fn a_spout_clogged_by_its_own_need_pours_nothing() {
    let mut s = sim_with(|data| row(data, "spout").water_drain = 10);
    let spout = place(&mut s, Model::Spout, T0, at(0, 0));
    let tank = place(&mut s, Model::Tank, T0, at(-1, 0));
    fill(&mut s, tank, 500, 250);
    level(&mut s, at(1, 0), 3);
    machine_mut(&mut s, spout).pouring = Some(Dir::E);
    step(&mut s, 3);
    assert!(machine(&s, spout).clogged && machine(&s, spout).watered);
    assert_eq!(held(&s, tank), (500, 250));
    assert_eq!(water(&s, at(1, 0)), 0);
    // Clean, it uses its ten and pours its fifty.
    fill(&mut s, tank, 500, 0);
    step(&mut s, 1);
    assert!(!machine(&s, spout).clogged);
    assert_eq!(held(&s, tank), (440, 0));
    assert_eq!(water(&s, at(1, 0)), 50);
}

/// `docs/10`, Dirty water in a network: a building that leaves the world
/// takes its tank's dirt with it. Its water goes to the ground water,
/// which holds none.
#[test]
fn a_building_that_leaves_the_world_takes_its_tanks_dirt_with_it() {
    let mut s = sim();
    let taken = place(&mut s, Model::Tank, T0, at(0, 0));
    let rivals = place(&mut s, Model::Tank, T1, at(4, 2));
    fill(&mut s, taken, 700, 300);
    fill(&mut s, rivals, 400, 150);
    step(&mut s, 1);
    let (sum, ground) = (s.world.water_total(), s.world.ground_water);
    assert_eq!(dirt_of(&s), 450);
    assert!(s.world.remove(taken).is_some());
    assert_eq!(dirt_of(&s), 150);
    assert_eq!(s.world.ground_water, ground + 700);
    // Its team out.
    s.step(
        &[Command::new(s.world.tick + 1, T1, 0, CommandKind::Resign)],
        &[],
    );
    assert!(!s.world.machines.contains_key(&rivals));
    assert_eq!((dirt_of(&s), waste_of(&s)), (0, 0));
    assert_eq!(s.world.ground_water, ground + 1100);
    assert_eq!(s.world.water_total(), sum);
}

// ----------------------------------------------------------- the purifier ---

/// A fouled lake, a pump on its bank, a purifier beside the pump turned
/// east, and beside that a second printer of the team's, which needs
/// thirty parts a tick. West to east along y = 0: the lake at -3, the
/// pump at -2 with its panel north of it, the purifier at -1, the
/// printer at 0. All four touch, so they are one grid, which the printer
/// powers.
struct Works {
    s: Sim,
    lake: TilePos,
    lifting: EntityId,
    purifier: EntityId,
    printer: EntityId,
}

fn works(edit: impl FnOnce(&mut Data)) -> Works {
    works_built(false, edit)
}

/// The works, with the printer the oldest of them if `printer_first` and
/// the youngest if not. A network's label is its oldest building's id,
/// the networks are served in ascending label and a network's needs
/// oldest first, so this is which side of the purifier is served first,
/// and whether the printer's need is tried before the purifier's.
fn works_built(printer_first: bool, edit: impl FnOnce(&mut Data)) -> Works {
    let mut s = sim_with(|data| {
        thirsty(30, 2000)(data);
        edit(data);
    });
    let lake = at(-3, 0);
    level(&mut s, lake, 1);
    put(&mut s, lake, 3000);
    foul(&mut s, lake, 3000);
    let first = printer_first.then(|| place(&mut s, Model::Printer, T0, at(0, 0)));
    let lifting = pump(&mut s, at(-2, 0), at(-2, 1));
    let purifier = place(&mut s, Model::Purifier, T0, at(-1, 0));
    let printer = first.unwrap_or_else(|| place(&mut s, Model::Printer, T0, at(0, 0)));
    machine_mut(&mut s, purifier).pouring = Some(Dir::E);
    Works {
        s,
        lake,
        lifting,
        purifier,
        printer,
    }
}

/// `docs/10`, The four buildings: a purifier draws from the network its
/// inlet is on, up to its `purify_rate`, every grain of dirt in what it
/// draws joins its store as waste and the water, clean, its tank; and
/// its tank gives to the network its outlet is on. So water reaches what
/// is in front of it only through it, and clean.
#[test]
fn a_printer_behind_a_purifier_drinks_clean_from_a_fouled_lake() {
    let mut w = works(|_| {});
    let health = machine(&w.s, w.printer).health;
    let before = all_of(&w.s);
    // The first tick: fifty parts lifted with their fifty grains, the
    // grains strained into the store and the water into the tank, which
    // gives the printer its thirty in the same step.
    step(&mut w.s, 1);
    assert_eq!((water(&w.s, w.lake), dirt(&w.s, w.lake)), (2950, 2950));
    assert_eq!(held(&w.s, w.purifier), (20, 0));
    assert_eq!(stored(&w.s, w.purifier), num("0.05"));
    let p = machine(&w.s, w.printer);
    assert!(p.watered && !p.fouled);
    assert_eq!(
        held(&w.s, w.printer),
        (0, 0),
        "nothing fills it from behind"
    );
    step(&mut w.s, 19);
    assert_eq!((water(&w.s, w.lake), dirt(&w.s, w.lake)), (2000, 2000));
    assert_eq!(held(&w.s, w.purifier), (400, 0));
    assert_eq!(stored(&w.s, w.purifier), num("1"));
    let p = machine(&w.s, w.printer);
    assert!(p.watered && !p.fouled && !p.clogged);
    assert_eq!((p.health, stored(&w.s, w.printer)), (health, Num::ZERO));
    assert!(!machine(&w.s, w.purifier).clogged);
    // The dirt is all there still, as dirt in the lake or as waste in
    // the purifier.
    assert_eq!(all_of(&w.s), before);

    // Without the purifier — a tank in its place — the same printer
    // drinks from the same lake and is fouled.
    let mut w = works(|_| {});
    assert!(w.s.world.remove(w.purifier).is_some());
    place(&mut w.s, Model::Tank, T0, at(-1, 0));
    step(&mut w.s, 2);
    assert!(machine(&w.s, w.printer).fouled);
}

/// `docs/10`, The four buildings; `docs/09`, Networks: a purifier's own
/// tile is no water conductor — it joins nothing by standing beside it,
/// a pipe under it joins nothing, and no aqueduct's span reaches it — so
/// what is on its inlet and what is on its outlet are two networks
/// unless something else joins them. Its `network` is its outlet's. It
/// is still a conductor of power.
#[test]
fn the_two_sides_of_a_purifier_stay_two_networks() {
    let mut w = works(|_| {});
    assert!(w.s.world.lay_pipe(T0, at(-1, 0)), "pipe under the purifier");
    step(&mut w.s, 1);
    let network = |s: &Sim, id: EntityId| machine(s, id).network;
    assert_eq!(network(&w.s, w.lifting), Some(w.lifting));
    assert_eq!(network(&w.s, w.printer), Some(w.printer));
    assert_eq!(network(&w.s, w.purifier), Some(w.printer), "its outlet's");
    let grid = machine(&w.s, w.lifting).grid;
    assert!(grid.is_some());
    assert_eq!(machine(&w.s, w.purifier).grid, grid, "one grid");
    assert_eq!(machine(&w.s, w.printer).grid, grid);
    // Three networks: the map's printer, the pump's side, the printer's.
    // The purifier's tank is the outlet side's, with the printer's.
    let figures = &w.s.world.teams[&T0].networks;
    assert_eq!(figures.len(), 3);
    let front = figures.iter().find(|f| f.network == w.printer).unwrap();
    assert_eq!((front.capacity, front.stored), (3000, 20));
    let back = figures.iter().find(|f| f.network == w.lifting).unwrap();
    assert_eq!((back.capacity, back.supply), (0, 50));
    // The pipe under it is part of no network.
    let snap = w.s.snapshot();
    let team = snap.teams.iter().find(|t| t.id == T0).unwrap();
    assert_eq!(team.pipes, [(at(-1, 0), false)]);
    // Turned round, its outlet is the pump's side and its inlet the
    // printer's.
    machine_mut(&mut w.s, w.purifier).pouring = Some(Dir::W);
    step(&mut w.s, 1);
    assert_eq!(network(&w.s, w.purifier), Some(w.lifting));
    // Turned to where nothing is, it is on no network.
    machine_mut(&mut w.s, w.purifier).pouring = Some(Dir::S);
    step(&mut w.s, 1);
    assert_eq!(network(&w.s, w.purifier), None);
    assert!(machine(&w.s, w.purifier).watered, "and needs nothing");
    // Something else joins the two sides: pipe round the purifier.
    for p in [at(-2, -1), at(-1, -1), at(0, -1)] {
        assert!(w.s.world.lay_pipe(T0, p));
    }
    machine_mut(&mut w.s, w.purifier).pouring = Some(Dir::E);
    step(&mut w.s, 1);
    assert_eq!(network(&w.s, w.printer), Some(w.lifting));
    assert_eq!(network(&w.s, w.purifier), Some(w.lifting));

    // No aqueduct's span reaches a purifier: one within its span of a
    // tank and of a purifier joins the tank and not the purifier, which
    // has no direction and so is on no network; and the two tanks a
    // purifier stands between, touching both, are two networks.
    let mut s = sim();
    let aqueduct = place(&mut s, Model::Aqueduct, T0, at(0, 0));
    let tank = place(&mut s, Model::Tank, T0, at(2, 0));
    let alone = place(&mut s, Model::Purifier, T0, at(-2, 0));
    let west = place(&mut s, Model::Tank, T0, at(-4, -2));
    let between = place(&mut s, Model::Purifier, T0, at(-3, -2));
    let east = place(&mut s, Model::Tank, T0, at(-2, -2));
    step(&mut s, 1);
    assert_eq!(network(&s, tank), Some(aqueduct));
    assert_eq!(network(&s, alone), None);
    assert_eq!(network(&s, between), None);
    // (0, 0) to (-2, -2) is within the span, so the aqueduct has the
    // east tank; the west one is past it.
    assert_eq!(network(&s, east), Some(aqueduct));
    assert_eq!(network(&s, west), Some(west));
}

/// `docs/10`, The four buildings: if a purifier's store has no room for
/// all the dirt its draw would carry, it draws nothing and is clogged;
/// and a clogged one does neither of its two things, so a purifier
/// nobody empties fills with waste, clogs, and passes nothing.
#[test]
fn a_purifier_fills_with_waste_and_passes_nothing() {
    let mut w = works(|_| {});
    // Fifty parts would carry fifty grains, a twentieth of a unit, and
    // its store of twenty has room for four hundredths.
    set_stored(&mut w.s, w.purifier, "19.96");
    fill(&mut w.s, w.purifier, 500, 0);
    let lake = (water(&w.s, w.lake), dirt(&w.s, w.lake));
    step(&mut w.s, 1);
    let m = machine(&w.s, w.purifier);
    assert!(m.clogged && m.is_stopped());
    assert_eq!(held(&w.s, w.purifier), (500, 0), "it gave none either");
    assert_eq!(stored(&w.s, w.purifier), num("19.96"));
    assert_eq!((water(&w.s, w.lake), dirt(&w.s, w.lake)), lake);
    assert!(!machine(&w.s, w.printer).watered, "the printer is dry");
    step(&mut w.s, 5);
    assert_eq!(held(&w.s, w.purifier), (500, 0));
    assert_eq!((water(&w.s, w.lake), dirt(&w.s, w.lake)), lake);
    // A bot hauls a hundredth away: room for all fifty grains, and it
    // passes water again, to the brim of its store.
    set_stored(&mut w.s, w.purifier, "19.95");
    step(&mut w.s, 1);
    let m = machine(&w.s, w.purifier);
    assert!(!m.clogged);
    assert_eq!(held(&w.s, w.purifier), (520, 0));
    assert_eq!(stored(&w.s, w.purifier), num("20"));
    assert!(machine(&w.s, w.printer).watered);
    // Full, it is clogged again, and stays so.
    step(&mut w.s, 3);
    assert!(machine(&w.s, w.purifier).clogged);
    assert_eq!(stored(&w.s, w.purifier), num("20"));
    assert!(!machine(&w.s, w.printer).watered);
}

/// `docs/10`, The four buildings: a purifier whose `pouring` is `None`,
/// as it is built, does nothing; nor does one that is dark, dry or
/// flooded. And it never draws more than its tank has room for.
#[test]
fn a_purifier_with_no_direction_or_stopped_passes_nothing() {
    // No direction: on no network, and the printer in front of it dry.
    let mut w = works(|_| {});
    machine_mut(&mut w.s, w.purifier).pouring = None;
    fill(&mut w.s, w.purifier, 500, 0);
    step(&mut w.s, 3);
    assert_eq!(machine(&w.s, w.purifier).network, None);
    assert_eq!(held(&w.s, w.purifier), (500, 0));
    assert_eq!(stored(&w.s, w.purifier), Num::ZERO);
    assert_eq!(water(&w.s, w.lake), 3000);
    assert!(!machine(&w.s, w.printer).watered);
    // Given one, it passes.
    machine_mut(&mut w.s, w.purifier).pouring = Some(Dir::E);
    step(&mut w.s, 1);
    assert_eq!(held(&w.s, w.purifier), (520, 0));
    assert!(machine(&w.s, w.printer).watered);

    // Dark: a drain its grid cannot meet.
    let mut w = works(|data| row(data, "purifier").drain = num("1000"));
    fill(&mut w.s, w.purifier, 500, 0);
    step(&mut w.s, 3);
    assert!(machine(&w.s, w.purifier).is_dark());
    assert_eq!(held(&w.s, w.purifier), (500, 0));
    assert_eq!(water(&w.s, w.lake), 3000);
    assert!(!machine(&w.s, w.printer).watered);

    // Flooded: water on its own tile, from the step that put it there.
    let mut w = works(|_| {});
    pit(&mut w.s, at(-1, 0), 300);
    step(&mut w.s, 1);
    assert!(machine(&w.s, w.purifier).flooded);
    let (tank, lake) = (held(&w.s, w.purifier), water(&w.s, w.lake));
    step(&mut w.s, 3);
    assert_eq!(held(&w.s, w.purifier), tank);
    assert_eq!(water(&w.s, w.lake), lake);

    // Dry: a need of its own, and no network at its outlet to meet it.
    let mut w = works(|data| row(data, "purifier").water_drain = 10);
    machine_mut(&mut w.s, w.purifier).pouring = Some(Dir::W);
    assert!(w.s.world.remove(w.printer).is_some());
    machine_mut(&mut w.s, w.purifier).pouring = Some(Dir::S);
    step(&mut w.s, 3);
    assert!(machine(&w.s, w.purifier).is_dry());
    assert_eq!(held(&w.s, w.purifier), (0, 0));
    assert_eq!(water(&w.s, w.lake), 3000);

    // Its tank's room: a tank of a level holding all but twenty parts
    // takes twenty, and then, full, none.
    let mut w = works(|_| {});
    assert!(w.s.world.remove(w.printer).is_some());
    place(&mut w.s, Model::Tank, T0, at(0, 0));
    fill(&mut w.s, w.purifier, 980, 0);
    step(&mut w.s, 1);
    // The tank in front of it has no pump of its own, so nothing drew
    // the purifier's tank down.
    assert_eq!(held(&w.s, w.purifier), (1000, 0));
    assert_eq!((water(&w.s, w.lake), dirt(&w.s, w.lake)), (2980, 2980));
    assert_eq!(stored(&w.s, w.purifier), num("0.02"));
    step(&mut w.s, 3);
    assert_eq!(water(&w.s, w.lake), 2980);
}

/// `docs/10`, The four buildings: in the service of the network its
/// outlet is on, a purifier's tank gives as any tank does, and is never
/// filled from that side. A pump on the printer's side lifts into the
/// printer's tank and not into the purifier's, though the purifier's has
/// room and is the older.
#[test]
fn a_purifiers_tank_is_never_filled_from_its_outlets_side() {
    let mut w = works(|_| {});
    let pond = at(2, 0);
    pit(&mut w.s, pond, 1000);
    foul(&mut w.s, pond, 500);
    pump(&mut w.s, at(1, 0), at(1, 1));
    step(&mut w.s, 1);
    // The purifier drew its fifty from behind. In front, the pump met
    // the printer's need, thirty parts with fifteen grains, and the
    // twenty it could still lift went to the printer's tank with ten.
    assert_eq!(held(&w.s, w.purifier), (50, 0));
    assert_eq!((water(&w.s, pond), dirt(&w.s, pond)), (950, 475));
    assert_eq!(held(&w.s, w.printer), (20, 10));
    assert!(machine(&w.s, w.printer).fouled);
    assert_eq!(machine(&w.s, w.purifier).network, Some(w.printer));
    // With the pond gone, the tanks give, the older first: the
    // purifier's thirty, clean, and the printer is fouled no longer.
    put(&mut w.s, pond, 0);
    step(&mut w.s, 1);
    assert_eq!(held(&w.s, w.purifier), (70, 0));
    assert_eq!(held(&w.s, w.printer), (20, 10));
    assert!(machine(&w.s, w.printer).watered && !machine(&w.s, w.printer).fouled);
}

/// Flood a building and let the water go: a pit under it that holds
/// water through two ticks and is emptied before a third. It stands as
/// the tick after a flood finds it — flooded no longer, by the last
/// water step, and dry still, by the last network step, which found it
/// flooded.
fn flood_and_unflood(s: &mut Sim, id: EntityId) {
    let p = machine(s, id).pos;
    pit(s, p, 300);
    step(s, 2);
    assert!(machine(s, id).flooded && !machine(s, id).watered);
    put(s, p, 0);
    step(s, 1);
    let m = machine(s, id);
    assert!(!m.flooded && !m.watered, "unflooded, and not yet served");
}

/// `docs/09`, The network step, 3 (Q73): a building that is not flooded
/// and has no need is watered before any network is served. So a
/// purifier that has just unflooded passes water in that tick though its
/// inlet's network has the lower label and is served before the one it
/// stands on.
#[test]
fn a_purifier_just_unflooded_passes_water_with_its_inlets_network_served_first() {
    let mut w = works(|_| {});
    flood_and_unflood(&mut w.s, w.purifier);
    assert_eq!(machine(&w.s, w.lifting).network, Some(w.lifting));
    assert_eq!(machine(&w.s, w.purifier).network, Some(w.printer));
    assert!(w.lifting < w.printer, "the inlet's is the lower label");
    let lake = water(&w.s, w.lake);
    let (tank, store) = (held(&w.s, w.purifier).0, stored(&w.s, w.purifier));
    step(&mut w.s, 1);
    // Its fifty parts, strained, and thirty of them on to the printer in
    // the service of the network in front.
    assert_eq!(water(&w.s, w.lake), lake - 50);
    assert_eq!(
        stored(&w.s, w.purifier),
        store.checked_add(num("0.05")).unwrap()
    );
    assert_eq!(held(&w.s, w.purifier), (tank + 50 - 30, 0));
    assert!(machine(&w.s, w.purifier).watered && machine(&w.s, w.printer).watered);
}

/// The same with its outlet's network the lower label: it is served
/// first, and the purifier passes water in the tick it unfloods all the
/// same.
#[test]
fn a_purifier_just_unflooded_passes_water_with_its_outlets_network_served_first() {
    let mut w = works_built(true, |_| {});
    flood_and_unflood(&mut w.s, w.purifier);
    assert_eq!(machine(&w.s, w.lifting).network, Some(w.lifting));
    assert_eq!(machine(&w.s, w.purifier).network, Some(w.printer));
    assert!(w.printer < w.lifting, "the outlet's is the lower label");
    let (lake, store) = (water(&w.s, w.lake), stored(&w.s, w.purifier));
    step(&mut w.s, 1);
    assert_eq!(water(&w.s, w.lake), lake - 50);
    assert_eq!(
        stored(&w.s, w.purifier),
        store.checked_add(num("0.05")).unwrap()
    );
    assert!(machine(&w.s, w.purifier).watered);
}

/// `docs/09`, The network step, 3 (Q73): in the tick a purifier
/// unfloods, its tank gives to a building older than it, whose need is
/// tried before the purifier's own turn in that network's needs pass, as
/// it gives to a younger one.
#[test]
fn a_building_older_than_a_purifier_just_unflooded_draws_from_its_tank() {
    let mut w = works_built(true, |_| {});
    assert!(w.printer < w.purifier, "the printer is the older");
    flood_and_unflood(&mut w.s, w.purifier);
    assert!(
        !machine(&w.s, w.printer).watered,
        "dry while the tank was shut"
    );
    fill(&mut w.s, w.purifier, 500, 0);
    let ground = w.s.world.ground_water;
    step(&mut w.s, 1);
    // The printer's thirty out of the tank, to the ground water; and the
    // purifier's fifty into it from behind.
    assert!(machine(&w.s, w.printer).watered);
    assert_eq!(w.s.world.ground_water, ground + 30);
    assert_eq!(held(&w.s, w.purifier), (500 - 30 + 50, 0));
    assert_eq!(held(&w.s, w.printer), (0, 0));
}

/// `docs/09`, The network step, 3 and 4 (Q73): a building with a need
/// is not watered before the networks are served. Just unflooded, it is
/// watered or dry as its own network's needs pass leaves it, and dry
/// until then to whatever asks first.
#[test]
fn a_building_with_a_need_just_unflooded_waits_on_its_networks_needs() {
    // A printer that needs thirty parts a tick, on a pump on a pit: the
    // tick after the flood its need is tried, and met.
    let mut s = sim_with(thirsty(30, 0));
    let (lake, _, p) = printer_on_a_pit(&mut s, 1000);
    flood_and_unflood(&mut s, p);
    let before = water(&s, lake);
    step(&mut s, 1);
    assert!(machine(&s, p).watered);
    assert_eq!(water(&s, lake), before - 30);
    // With nothing to meet it, it is tried and is dry: being unflooded
    // waters nothing that has a need.
    flood_and_unflood(&mut s, p);
    put(&mut s, lake, 0);
    step(&mut s, 3);
    assert!(!machine(&s, p).flooded && !machine(&s, p).watered);

    // A purifier with a need of its own, its inlet's network served
    // first: that network finds it dry still and it passes nothing, the
    // network it stands on then meets its need from the printer's tank,
    // and it passes water from the next tick.
    let mut w = works(|data| row(data, "purifier").water_drain = 10);
    fill(&mut w.s, w.printer, 1000, 0);
    flood_and_unflood(&mut w.s, w.purifier);
    assert!(w.lifting < w.printer, "the inlet's is the lower label");
    let (lake, tank) = (water(&w.s, w.lake), held(&w.s, w.purifier).0);
    step(&mut w.s, 1);
    assert_eq!(water(&w.s, w.lake), lake, "it waited its turn");
    assert!(machine(&w.s, w.purifier).watered, "and its need was met");
    assert!(
        held(&w.s, w.purifier).0 <= tank,
        "nothing drawn into its tank"
    );
    step(&mut w.s, 1);
    assert_eq!(water(&w.s, w.lake), lake - 50);
}

/// `docs/02`, Actions: `pour(dir)` is a spout's or a purifier's, and a
/// purifier's program sets its `pouring` with it, which its record
/// carries; no other model's.
#[test]
fn a_purifiers_program_sets_the_way_it_passes_water() {
    let mut w = works(|_| {});
    machine_mut(&mut w.s, w.purifier).pouring = None;
    assert_eq!(
        MachineRecord::of(machine(&w.s, w.purifier)).pouring,
        Some(None)
    );
    let turn = "log(me().pouring)\npour('e')\nlog(me().pouring)\nwait(3)\npour(None)\nlog(me().pouring)\ntry:\n    pour('up')\nexcept ValueError:\n    log('no such way')\nwait(1000)\n";
    let lines = run(&mut w.s, vec![deploy(0, "purifier", turn)], 2, w.purifier);
    assert_eq!(lines, ["None", "e"]);
    assert_eq!(machine(&w.s, w.purifier).pouring, Some(Dir::E));
    assert_eq!(
        MachineRecord::of(machine(&w.s, w.purifier)).pouring,
        Some(Some(Dir::E))
    );
    assert!(held(&w.s, w.purifier).0 > 0, "and it passed water");
    let lines = run(&mut w.s, vec![], 4, w.purifier);
    assert_eq!(lines, ["None", "no such way"]);
    assert_eq!(machine(&w.s, w.purifier).pouring, None);
    // A tank's program may not.
    let tank = place(&mut w.s, Model::Tank, T0, at(4, 0));
    let refused = "try:\n    pour('e')\nexcept ValueError:\n    log('not mine')\nwait(1000)\n";
    let lines = run(&mut w.s, vec![deploy(0, "tank", refused)], 2, tank);
    assert_eq!(lines, ["not mine"]);
    assert_eq!(MachineRecord::of(machine(&w.s, tank)).pouring, None);
}

// ------------------------------------------------------- the whole of it ---

/// `docs/10`: no grain of dirt appears except by a heap dissolving. Over
/// a long run with a river, a sink, pumps, tanks, a spout, a purifier
/// and printers that drink, and heaps dumped in the river and on the
/// bank, the waste and the dirt of the world together — on the tiles, in
/// the water, in the tanks and in the stores — never rise but by what
/// was dumped, and fall only as dirt breaks down, a sink takes it, a
/// share is rounded down and less than a grain of a heap is lost.
#[test]
fn the_dirt_of_the_world_never_rises_but_by_dissolving() {
    let mut s = river_with(|data| {
        thirsty(30, 2000)(data);
        data.world.waste.decay = 1;
        data.world.waste.fouled_damage = num("0.01");
    });
    // On the south bank, west to east, each touching the next: a pump at
    // the spring, a printer that drinks what the pumps lift, a spout
    // that pours south onto the plain, a second pump with its panel, a
    // tank, a purifier turned east, and in front of it a second printer
    // and a tank, which have no water but what the purifier passes. The
    // pump below the heaps is the older, so its water is drawn first.
    let lifting = pump(&mut s, at(-3, 1), at(-3, 0));
    place(&mut s, Model::Pump, T0, at(-6, 1));
    let fouler = place(&mut s, Model::Printer, T0, at(-5, 1));
    let spout = place(&mut s, Model::Spout, T0, at(-4, 1));
    let behind = place(&mut s, Model::Tank, T0, at(-2, 1));
    let purifier = place(&mut s, Model::Purifier, T0, at(-1, 1));
    let drinker = place(&mut s, Model::Printer, T0, at(0, 1));
    place(&mut s, Model::Tank, T0, at(1, 1));
    machine_mut(&mut s, purifier).pouring = Some(Dir::E);
    let total = s.world.water_total();
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move |below: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % below
    };
    let mut before = all_of(&s);
    // What the run met: dirt in the river below the pumps; in a tank; a
    // printer fouled; a spout's dirty water on the plain; a heap left by
    // a film that dried there; the purifier's strainings, early and
    // late; the printer behind it watered; and a tick in which the sum
    // fell.
    let mut met = [false; 9];
    for tick in 1..=3000u64 {
        // The spout pours in bursts.
        machine_mut(&mut s, spout).pouring = (tick % 40 < 20).then_some(Dir::S);
        let mut dumped = 0;
        if tick % 25 == 0 {
            // A heap in the river above the second pump, or on the north
            // bank, of no whole number of grains.
            let p = match next(3) {
                0 => at(-5, 2),
                1 => at(-4, 2),
                _ => at(next(13) as i32 - 6, 3),
            };
            let amount = Num::from_raw(next(3 * SCALE as u64) as i128);
            let i = idx(&s, p);
            let t = &mut s.world.tiles[i];
            t.waste = t.waste.checked_add(amount).unwrap();
            s.world.stir(i);
            dumped = amount.raw();
        }
        // The stores are emptied now and then, as a bot would.
        if tick % 500 == 0 {
            for id in [purifier, fouler] {
                dumped -= stored(&s, id).raw();
                set_stored(&mut s, id, "0");
            }
        }
        let strained = stored(&s, purifier);
        step(&mut s, 1);
        let now = all_of(&s);
        assert!(now <= before + dumped, "tick {tick}: {before} to {now}");
        met[8] |= now < before + dumped;
        before = now;
        assert_eq!(s.world.water_total(), total, "tick {tick}");
        // A tile with no water has no dirt.
        for (i, t) in s.world.tiles.iter().enumerate() {
            assert!(t.water > 0 || t.dirt == 0, "tick {tick}: tile {i}");
        }
        assert_eq!(s.world.dirt_total(), dirt_of(&s));
        met[0] |= dirt(&s, at(0, 2)) > 0;
        met[1] |= held(&s, behind).1 > 0;
        met[2] |= machine(&s, fouler).fouled;
        met[3] |= dirt(&s, at(-4, 0)) > 0;
        met[4] |= (-7..=7).any(|x| waste(&s, at(x, -1)) > Num::ZERO);
        met[5] |= tick < 500 && stored(&s, purifier) > strained;
        met[6] |= tick > 2500 && stored(&s, purifier) > strained;
        met[7] |= tick > 2500 && machine(&s, drinker).watered;
        // What is in front of the purifier has only clean water.
        assert_eq!(held(&s, purifier).1, 0, "tick {tick}");
        let d = machine(&s, drinker);
        assert!(!d.fouled && d.dirt == 0, "tick {tick}");
        assert_eq!(stored(&s, drinker), Num::ZERO, "tick {tick}");
    }
    assert_eq!(met, [true; 9]);
    assert!(s.world.machines.contains_key(&lifting));
}

// ------------------------------------------------ with the rest of waste ---

/// The two halves of `docs/10` meeting: waste a bot dumps into water that
/// has long stood still is dirt in that water at the next water step, the
/// dump having disturbed the tile.
#[test]
fn waste_a_bot_dumps_into_still_water_dissolves() {
    let mut s = sim();
    let (pool, bank) = (at(0, 0), at(1, 0));
    pit(&mut s, pool, 500);
    step(&mut s, 30);
    assert_eq!((water(&s, pool), dirt(&s, pool)), (500, 0));
    let bot = place(&mut s, Model::Bot, T0, bank);
    machine_mut(&mut s, bot)
        .load
        .insert("waste".into(), num("2"));
    let main = "dump('waste', 0, 0)\nlog('dumped')\nwhile True:\n    wait(1)\n";
    let lines = run(&mut s, vec![deploy(0, "bot", main)], 8, bot);
    assert_eq!(lines, ["dumped"]);
    assert_eq!(machine(&s, bot).load["waste"], Num::ZERO);
    assert_eq!((waste(&s, pool), dirt(&s, pool)), (Num::ZERO, 2000));
    assert_eq!(water(&s, pool), 500, "and the water is what it was");
}

/// And the purifier's two ways to clog: the waste step finds one whose
/// store has no room at all, whatever it would pass, and it is stopped
/// until a bot has taken waste out of it.
#[test]
fn a_purifier_with_a_full_store_is_clogged_by_the_waste_step() {
    let mut s = sim();
    let id = place(&mut s, Model::Purifier, T0, at(0, 0));
    step(&mut s, 2);
    assert!(!machine(&s, id).clogged);
    let room = s.world.machines[&id].store_capacity["waste"];
    machine_mut(&mut s, id).store.insert("waste".into(), room);
    step(&mut s, 1);
    assert!(machine(&s, id).clogged && machine(&s, id).is_stopped());
    let less = room.checked_sub(num("0.5")).unwrap();
    machine_mut(&mut s, id).store.insert("waste".into(), less);
    step(&mut s, 1);
    assert!(!machine(&s, id).clogged);
}
