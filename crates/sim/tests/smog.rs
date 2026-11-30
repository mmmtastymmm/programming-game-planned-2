//! Smog (`docs/11`; Q70): what a building that worked puts on its own
//! tile, how it spreads by a fifth of each difference and thins, on
//! every tile whatever its terrain and height; what it costs a bot
//! standing in it; `burning`; what a program reads, a team remembers,
//! the snapshot carries and the hash sees; and the step that skips
//! clean air held to a walk of every tile.
//!
//! The arithmetic lint is relaxed here: this file counts smog in plain
//! sums, and a sum that overflowed would be a failed test, not a desync,
//! since nothing here reaches the sim's state but through its API.
#![allow(clippy::arithmetic_side_effects)]

use lang::Num;
use sim::data::SmogData;
use sim::map::Terrain;
use sim::world::{EntityId, Model, TileState};
use sim::{Command, CommandKind, Data, Map, Sim, TeamId, TilePos, bundle_of};
use std::collections::BTreeSet;

/// The lab's map is 21 by 13, origin at the centre: x in -10..=10, y in
/// -6..=6. The teams start in the south corners with a deposit beside
/// each, so a plume in the middle meets nothing.
const W: i32 = 21;
const H: i32 = 13;
const HALF_W: i32 = W / 2;
const HALF_H: i32 = H / 2;

const T0: TeamId = TeamId(0);
const T1: TeamId = TeamId(1);

/// A map of `width` by `height` with rock on `rocks` and every tile at
/// height 4 but those in `heights`. The teams start in the south
/// corners, a deposit beside each.
fn map_text(width: i32, height: i32, rocks: &[(i32, i32)], heights: &[((i32, i32), u8)]) -> String {
    let (half_w, half_h) = (width / 2, height / 2);
    let mut terrain = String::new();
    let mut levels = String::new();
    // The first row is the north edge.
    for y in (-half_h..=half_h).rev() {
        for x in -half_w..=half_w {
            let deposit = y == -half_h && (x == 1 - half_w || x == half_w - 1);
            terrain.push(if deposit {
                'o'
            } else if rocks.contains(&(x, y)) {
                '#'
            } else {
                '.'
            });
            let level = heights
                .iter()
                .find(|(p, _)| *p == (x, y))
                .map_or(4, |(_, l)| *l);
            levels.push(char::from(b'0' + level));
        }
        terrain.push('\n');
        levels.push('\n');
    }
    format!(
        "name = \"smog\"\nspeed = 10\nwidth = {width}\nheight = {height}\nterrain = \"\"\"\n{terrain}\"\"\"\nheights = \"\"\"\n{levels}\"\"\"\n[deposit_default]\ncap = 50\nregrowth = 1\namount = 50\n[[team]]\nstart = [{}, {}]\n[[team]]\nstart = [{}, {}]\n",
        -half_w, -half_h, half_w, -half_h
    )
}

fn num(text: &str) -> Num {
    Num::parse_literal(text).unwrap()
}

fn at(x: i32, y: i32) -> TilePos {
    TilePos::new(x, y)
}

/// The row of `model` in the tables, to edit.
fn row<'a>(data: &'a mut Data, model: &str) -> &'a mut sim::data::ModelData {
    data.machines.models.get_mut(model).unwrap()
}

/// The lab's incinerator makes this much smog in a tick it burns.
const RATE: u32 = 100;
/// The lab's `smog.decay` and `smog.harm`.
const DECAY: u32 = 1;
const HARM: u32 = 50;

/// The tables, with a smog table of the lab's own: these tests hold the
/// rules to account, smog by smog, and must not move when the shipped
/// numbers are tuned. An incinerator makes a hundred a tick it burns a
/// tenth of a unit; a tile loses one a tick; and fifty harms a bot by
/// half a health. No printer prints or defends, so nothing moves and
/// nothing is hurt that a test did not ask for.
fn lab_data() -> Data {
    let mut data = Data::load().unwrap();
    data.world.smog = SmogData {
        decay: DECAY,
        harm: HARM,
        damage: num("0.5"),
    };
    data.world.waste.damage = num("0.25");
    data.machines.bots_per_printer = 0;
    row(&mut data, "printer").defence_damage = Num::ZERO;
    let incinerator = row(&mut data, "incinerator");
    incinerator.smog_rate = RATE;
    incinerator.burn_rate = num("0.1");
    data
}

struct Lab {
    sim: Sim,
}

impl Lab {
    fn new() -> Lab {
        Lab::with(lab_data(), &[], &[])
    }

    fn with(data: Data, rocks: &[(i32, i32)], heights: &[((i32, i32), u8)]) -> Lab {
        let map = Map::parse(&map_text(W, H, rocks, heights), &data).unwrap();
        Lab {
            sim: Sim::with_data(map, data),
        }
    }

    fn idx(&self, x: i32, y: i32) -> usize {
        self.sim.world.tile_index(at(x, y)).unwrap()
    }

    fn smog(&self, x: i32, y: i32) -> u32 {
        self.sim.world.tiles[self.idx(x, y)].smog
    }

    /// Put smog on a tile by fiat.
    fn put(&mut self, x: i32, y: i32, smog: u32) {
        let idx = self.idx(x, y);
        self.sim.world.set_smog(idx, smog);
    }

    /// Every tile's smog, in the order of the tile vector.
    fn all(&self) -> Vec<u32> {
        self.sim.world.tiles.iter().map(|t| t.smog).collect()
    }

    /// All the smog on the map, by a walk of every tile.
    fn total(&self) -> u64 {
        self.all().iter().map(|s| u64::from(*s)).sum()
    }

    /// The tiles that hold smog.
    fn smoggy(&self) -> BTreeSet<(i32, i32)> {
        let w = &self.sim.world;
        w.map
            .positions()
            .into_iter()
            .filter(|p| w.tile(*p).unwrap().smog > 0)
            .map(|p| (p.x, p.y))
            .collect()
    }

    fn place(&mut self, model: Model, team: TeamId, x: i32, y: i32) -> EntityId {
        self.sim.world.place(
            model,
            team,
            at(x, y),
            model.deployment().map(str::to_string),
        )
    }

    /// An incinerator of team 0's with `fuel` of waste in its store.
    fn incinerator(&mut self, x: i32, y: i32, fuel: &str) -> EntityId {
        let id = self.place(Model::Incinerator, T0, x, y);
        self.fuel(id, fuel);
        id
    }

    fn fuel(&mut self, id: EntityId, fuel: &str) {
        self.machine_mut(id).store.insert("waste".into(), num(fuel));
    }

    fn machine(&self, id: EntityId) -> &sim::world::Machine {
        &self.sim.world.machines[&id]
    }

    fn machine_mut(&mut self, id: EntityId) -> &mut sim::world::Machine {
        self.sim.world.machines.get_mut(&id).unwrap()
    }

    fn step(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.sim.step(&[], &[]);
        }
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
fn run(lab: &mut Lab, opening: Vec<Command>, n: u64, id: EntityId) -> Vec<String> {
    let mut cmds = opening;
    for (seq, c) in (0u32..).zip(cmds.iter_mut()) {
        c.seq = seq;
        c.tick = lab.sim.world.tick + 1;
    }
    let mut lines = Vec::new();
    for tick in 0..n {
        let report = lab.sim.step(if tick == 0 { &cmds } else { &[] }, &[]);
        assert!(report.dropped.is_empty(), "dropped {:?}", report.dropped);
        lines.extend(lab.machine(id).log.iter().map(|l| l.text.clone()));
    }
    lines
}

/// `docs/11`, Smog on a tile: a match is built with none, anywhere, and
/// with nothing burning.
#[test]
fn a_match_is_built_with_no_smog_and_nothing_burning() {
    let mut lab = Lab::new();
    let incinerator = lab.incinerator(0, 0, "0");
    assert_eq!(lab.total(), 0);
    assert!(!lab.sim.world.any_smog());
    assert!(lab.sim.world.machines.values().all(|m| !m.burning));
    lab.step(5);
    assert_eq!(lab.total(), 0, "and none comes of nothing");
    assert!(!lab.machine(incinerator).burning);
}

/// `docs/11`, The smog step, 2: every tile gives each tile beside it
/// that holds less a fifth of the difference, rounded down; and 3:
/// every tile that holds smog loses `decay`, after the spread, or all
/// it holds if that is less.
#[test]
fn a_tile_gives_each_side_that_holds_less_a_fifth_of_the_difference() {
    // A hundred on open ground: a fifth to each side and a fifth kept,
    // and then each of the five loses one.
    let mut lab = Lab::new();
    lab.put(0, 0, 100);
    lab.step(1);
    assert_eq!(lab.smog(0, 0), 19);
    for (x, y) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
        assert_eq!(lab.smog(x, y), 19, "({x}, {y})");
    }
    assert_eq!(lab.total(), 95, "and none anywhere else");

    // Rounded down: nine gives one to each side, not two, and four
    // gives nothing. What it gave is thinned away the same tick.
    let mut lab = Lab::new();
    lab.put(0, 0, 9);
    lab.step(1);
    assert_eq!((lab.smog(0, 0), lab.total()), (4, 4));
    lab.step(1);
    assert_eq!((lab.smog(0, 0), lab.total()), (3, 3), "four gives nothing");

    // Only to a side that holds less, and by the difference: of the
    // four sides of a tile holding 104, one holds nothing, one four,
    // one a hundred and one as much as it. Those two give to their
    // own three clear sides, and the other two, which held nothing or
    // next to it as the spread began, give nothing.
    let mut lab = Lab::new();
    lab.put(0, 0, 104);
    lab.put(0, 1, 0);
    lab.put(1, 0, 4);
    lab.put(0, -1, 100);
    lab.put(-1, 0, 104);
    lab.step(1);
    // It gives 20 north, 20 east, and nothing south (a fifth of four)
    // or west.
    assert_eq!(lab.smog(0, 0), 104 - 20 - 20 - DECAY);
    assert_eq!(
        lab.smog(0, 1),
        20 - DECAY,
        "what it held as the spread began"
    );
    assert_eq!(lab.smog(1, 0), 4 + 20 - DECAY, "four gives nothing");
    assert_eq!(lab.smog(0, -1), 100 - 3 * 20 - DECAY);
    assert_eq!(lab.smog(-1, 0), 104 - 3 * 20 - DECAY);

    // The thinning comes after the spread: five gives one to each side
    // and keeps one, and then all five tiles lose the one they hold.
    // Thinned first it would hold four, and give nothing.
    let mut lab = Lab::new();
    lab.put(0, 0, 5);
    lab.step(1);
    assert_eq!(lab.total(), 0);
    assert!(!lab.sim.world.any_smog());

    // And a tile that holds less than `decay` loses all it holds.
    let mut data = lab_data();
    data.world.smog.decay = 3;
    let mut lab = Lab::with(data, &[], &[]);
    lab.put(0, 0, 2);
    lab.put(3, 0, 3);
    lab.put(6, 0, 4);
    lab.step(1);
    assert_eq!((lab.smog(0, 0), lab.smog(3, 0), lab.smog(6, 0)), (0, 0, 1));
}

/// `docs/11`, The smog step, 2: every gift is worked out from the smog
/// as the spread began, and all are applied together.
#[test]
fn every_gift_is_worked_out_from_the_smog_as_the_spread_began() {
    let mut lab = Lab::new();
    lab.put(0, 0, 100);
    lab.put(1, 0, 50);
    lab.step(1);
    // The one gives 20 to each of three sides and 10 to the other; the
    // other gives 10 to each of its three, a fifth of the fifty it held
    // as the spread began and not of the sixty it holds once given to.
    assert_eq!(lab.smog(0, 0), 100 - 3 * 20 - 10 - DECAY);
    assert_eq!(lab.smog(1, 0), 50 + 10 - 3 * 10 - DECAY);
    assert_eq!((lab.smog(2, 0), lab.smog(1, 1), lab.smog(1, -1)), (9, 9, 9));
    assert_eq!(
        (lab.smog(-1, 0), lab.smog(0, 1), lab.smog(0, -1)),
        (19, 19, 19)
    );

    // In whichever order the two stand: the tile vector runs west to
    // east and south to north, and a mirror image gives the mirror
    // image.
    for (dx, dy) in [(-1, 0), (0, 1), (0, -1)] {
        let mut lab = Lab::new();
        lab.put(0, 0, 100);
        lab.put(dx, dy, 50);
        lab.step(1);
        assert_eq!((lab.smog(0, 0), lab.smog(dx, dy)), (29, 29), "({dx}, {dy})");
        assert_eq!(lab.smog(2 * dx, 2 * dy), 9, "({dx}, {dy})");
        assert_eq!(lab.smog(-dx, -dy), 19, "({dx}, {dy})");
    }
}

/// `docs/11`, Making it, and The smog step, 1: an incinerator adds its
/// `smog_rate` to its own tile in every tick it burns, before the
/// spread, and `burning` says that it did.
#[test]
fn an_incinerator_adds_its_smog_to_its_own_tile_in_a_tick_it_burns() {
    let mut lab = Lab::new();
    let incinerator = lab.incinerator(0, 0, "0.2");
    assert!(!lab.machine(incinerator).burning, "as built");
    lab.step(1);
    assert!(lab.machine(incinerator).burning);
    // A hundred made, then spread: a fifth to each side, a fifth kept.
    assert_eq!(lab.smog(0, 0), 19);
    assert_eq!(lab.smog(1, 0), 19);
    assert_eq!(lab.total(), 95);
    lab.step(1);
    assert!(lab.machine(incinerator).burning);
    // 119 on its tile and 19 beside it: 20 to each side. Each side
    // gives three on to each of its own three.
    assert_eq!(lab.smog(0, 0), 119 - 4 * 20 - DECAY);
    assert_eq!(lab.smog(1, 0), 19 + 20 - 3 * 3 - DECAY);
    assert_eq!(lab.smog(1, 1), 3 + 3 - DECAY, "from two sides");
    assert_eq!(lab.smog(2, 0), 3 - DECAY);
    // The fuel is gone: it burns nothing, and makes nothing.
    let before = lab.total();
    lab.step(1);
    assert!(!lab.machine(incinerator).burning);
    assert!(lab.total() < before);
}

/// T56: a burning incinerator's plume grows to a steady size and no
/// further (`docs/11`, A plume has an edge). In whole numbers the plume
/// does not stand still to the last smog: it comes round to a state it
/// was in before, and from there it repeats.
#[test]
fn a_burning_incinerators_plume_grows_to_a_steady_size_and_no_further() {
    let mut lab = Lab::new();
    // A full store: four hundred ticks of burning.
    let incinerator = lab.incinerator(0, 0, "40");
    let mut states: Vec<Vec<u32>> = vec![lab.all()];
    let mut totals: Vec<u64> = vec![0];
    let mut counts: Vec<u64> = vec![0];
    let mut repeat = None;
    for tick in 1..=390usize {
        lab.step(1);
        assert!(lab.machine(incinerator).burning, "tick {tick}");
        let state = lab.all();
        let total = lab.total();
        let count = state.iter().filter(|s| **s > 0).count() as u64;
        // The spread moves smog and makes none, and nothing leaves the
        // map: all that is lost is what thinned, and every tile that
        // still holds smog lost a whole `decay`.
        let thinned = totals[tick - 1] + u64::from(RATE) - total;
        assert!(thinned >= count * u64::from(DECAY), "tick {tick}");
        // The rules have no east or north in them: the plume is the
        // same in its four quarters, and across its diagonal.
        for (x, y) in lab.smoggy() {
            let here = lab.smog(x, y);
            assert_eq!(lab.smog(-x, y), here, "tick {tick}, ({x}, {y})");
            assert_eq!(lab.smog(x, -y), here, "tick {tick}, ({x}, {y})");
            assert_eq!(lab.smog(y, x), here, "tick {tick}, ({x}, {y})");
            // And it is thickest where it is made.
            assert!(here <= lab.smog(0, 0), "tick {tick}, ({x}, {y})");
            // It never reaches the map's edge, so the edge is no part
            // of its shape.
            assert!(x.abs() < HALF_H && y.abs() < HALF_H, "tick {tick}");
        }
        if repeat.is_none() {
            repeat = states
                .iter()
                .position(|s| *s == state)
                .map(|was| (was, tick));
        }
        states.push(state);
        totals.push(total);
        counts.push(count);
    }
    // It grew.
    assert!(
        totals[1] < totals[10] && totals[10] < totals[50],
        "{totals:?}"
    );
    // And then it came round: the state of some tick is that of an
    // earlier one, and since the step reads nothing but the smog and
    // the burning, everything from the earlier on repeats for as long
    // as it burns.
    let (first, again) = repeat.expect("the plume never settled");
    let period = again - first;
    assert!(first > 50 && period <= 32, "from {first}, every {period}");
    for tick in again..=390 {
        assert_eq!(states[tick], states[tick - period], "tick {tick}");
    }
    // A source of a given rate feeds a plume of a given size and no
    // more: over a turn of it, what thins is what is made, so the tiles
    // that hold smog are no more than `rate / decay` of them, taken
    // over the turn; and not many fewer.
    let turn = &counts[first + 1..=again];
    let held: u64 = turn.iter().sum();
    let made = u64::from(RATE / DECAY) * period as u64;
    assert!(held <= made && held * 10 >= made * 8, "{turn:?}");
    // No tile further than this from the incinerator ever held any.
    let reach = states
        .iter()
        .flat_map(|s| s.iter().enumerate())
        .filter(|(_, smog)| **smog > 0)
        .map(|(idx, _)| {
            let (x, y) = (idx as i32 % W - HALF_W, idx as i32 / W - HALF_H);
            x.abs() + y.abs()
        })
        .max()
        .unwrap();
    assert!((4..=8).contains(&reach), "it reached {reach} tiles");
}

/// The shipped numbers, and the plume `[smog]` in `data/world.toml`
/// says they give: harmful on the incinerator's tile and the ring of
/// eight round it and nowhere else, visible a few tiles further, and
/// gone within a few tiles; quick to form and quick to clear.
#[test]
fn the_shipped_numbers_give_the_plume_the_table_says() {
    let mut data = Data::load().unwrap();
    data.machines.bots_per_printer = 0;
    let harm = data.world.smog.harm;
    let mut lab = Lab::with(data, &[], &[]);
    let incinerator = lab.incinerator(0, 0, "40");
    let ring = |lab: &Lab| -> BTreeSet<(i32, i32)> {
        lab.smoggy()
            .into_iter()
            .filter(|(x, y)| lab.smog(*x, *y) >= harm)
            .collect()
    };
    let block: BTreeSet<(i32, i32)> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |y| (x, y)))
        .collect();
    // Its own tile is harmful after four ticks of burning, and the
    // four tiles beside it after six.
    let mut formed = (0, 0);
    for tick in 1..=300 {
        lab.step(1);
        if formed.0 == 0 && lab.smog(0, 0) >= harm {
            formed.0 = tick;
        }
        if formed.1 == 0 && lab.smog(1, 0) >= harm {
            formed.1 = tick;
        }
        // From a hundred ticks on the plume has its size: harmful on
        // the block of nine and no other tile, some smog as far as
        // four tiles off, and none further.
        if tick >= 100 {
            assert_eq!(ring(&lab), block, "tick {tick}");
            let reach = lab.smoggy().iter().map(|(x, y)| x.abs().max(y.abs())).max();
            assert_eq!(reach, Some(4), "tick {tick}");
            assert!((45..=53).contains(&lab.smoggy().len()), "tick {tick}");
            assert!((135..=139).contains(&lab.smog(0, 0)), "tick {tick}");
            assert!((106..=110).contains(&lab.smog(1, 0)), "tick {tick}");
            assert!((65..=69).contains(&lab.smog(1, 1)), "tick {tick}");
            assert!((43..=47).contains(&lab.smog(2, 0)), "tick {tick}");
        }
    }
    assert_eq!(formed, (4, 6));
    // The burning stops: nothing is harmful after five ticks, and
    // nothing is left after twenty.
    lab.fuel(incinerator, "0");
    lab.step(4);
    assert!(!ring(&lab).is_empty());
    lab.step(1);
    assert!(ring(&lab).is_empty());
    lab.step(14);
    assert!(lab.total() > 0);
    lab.step(1);
    assert_eq!(lab.total(), 0);
}

/// T56: an incinerator with no fuel, and one flooded, make none
/// (`docs/11`, Making it; `docs/10`).
#[test]
fn an_incinerator_with_no_fuel_and_one_flooded_make_none() {
    // No fuel, and less than it burns in a tick.
    for fuel in ["0", "0.09"] {
        let mut lab = Lab::new();
        let incinerator = lab.incinerator(0, 0, fuel);
        lab.step(4);
        assert!(!lab.machine(incinerator).burning, "{fuel}");
        assert_eq!(lab.total(), 0, "{fuel}");
        assert_eq!(lab.machine(incinerator).store["waste"], num(fuel));
    }
    // Flooded, with all the fuel it could want: it stands in a hollow
    // that holds a wet tile's worth of water and more, and the last
    // water step is taken to have found it so.
    let mut lab = Lab::with(lab_data(), &[], &[((0, 0), 3)]);
    let incinerator = lab.incinerator(0, 0, "5");
    let idx = lab.idx(0, 0);
    let wet = lab.sim.world.data.world.water.wet;
    lab.sim.world.tiles[idx].water = wet * 2;
    lab.sim.world.stir(idx);
    lab.machine_mut(incinerator).flooded = true;
    for tick in 0..6 {
        lab.step(1);
        let m = lab.machine(incinerator);
        assert!(m.flooded && !m.burning, "tick {tick}");
        assert_eq!(m.store["waste"], num("5"), "tick {tick}");
        assert_eq!(lab.total(), 0, "tick {tick}");
    }
    // Drained, it burns and makes its smog.
    lab.sim.world.tiles[idx].water = 0;
    lab.sim.world.stir(idx);
    // The power step of the first tick still finds it flooded.
    lab.step(1);
    assert!(!lab.machine(incinerator).burning);
    lab.step(1);
    assert!(lab.machine(incinerator).burning);
    assert_eq!(lab.smog(0, 0), 19);
}

/// `docs/11`, Making it: a building whose model burns worked if it
/// burned in this tick's power step, whatever the water step then did
/// to it. One that the tick's own water step floods has burned, and
/// makes its smog; it burns nothing the tick after.
#[test]
fn an_incinerator_flooded_in_the_tick_it_burned_still_makes_its_smog() {
    let mut lab = Lab::with(lab_data(), &[], &[((0, 0), 3)]);
    let incinerator = lab.incinerator(0, 0, "5");
    let idx = lab.idx(0, 0);
    let wet = lab.sim.world.data.world.water.wet;
    lab.sim.world.tiles[idx].water = wet * 2;
    lab.sim.world.stir(idx);
    lab.step(1);
    let m = lab.machine(incinerator);
    assert!(
        m.flooded && m.burning,
        "burned in step 6, flooded in step 7"
    );
    assert_eq!(lab.smog(0, 0), 19);
    lab.step(1);
    assert!(!lab.machine(incinerator).burning);
    assert_eq!(lab.machine(incinerator).store["waste"], num("4.9"));
}

/// T56: a plume is gone some ticks after its fuel is (`docs/11`, It
/// goes when the source does): with nothing made, the smog on the map
/// only falls, by a `decay` for every tile that holds any, until none
/// is left.
#[test]
fn a_plume_is_gone_some_ticks_after_its_fuel_is() {
    let mut lab = Lab::new();
    // Sixty ticks of fuel.
    let incinerator = lab.incinerator(0, 0, "6");
    lab.step(60);
    assert!(lab.machine(incinerator).burning);
    assert_eq!(lab.machine(incinerator).store["waste"], Num::ZERO);
    let mut total = lab.total();
    assert!(total > 1000 && lab.smog(0, 0) > HARM, "{total}");
    let mut ticks = 0;
    while total > 0 {
        lab.step(1);
        ticks += 1;
        assert!(!lab.machine(incinerator).burning, "tick {ticks}");
        let now = lab.total();
        let held = lab.all().iter().filter(|s| **s > 0).count() as u64;
        // Every tile that still holds some lost one; no tile gained
        // any but by a gift, which is no gain to the map.
        assert!(now < total && total - now >= held, "tick {ticks}");
        total = now;
        assert!(ticks < 200, "the plume never cleared");
    }
    assert!((10..80).contains(&ticks), "it took {ticks} ticks");
    assert!(!lab.sim.world.any_smog());
    // And it stays gone.
    lab.step(10);
    assert_eq!(lab.total(), 0);
}

/// T56: smog crosses rock and a cliff as it crosses ground (`docs/11`,
/// Smog on a tile): terrain and height, water, waste and what stands on
/// a tile make no difference to it.
#[test]
fn smog_crosses_rock_and_a_cliff_as_it_crosses_ground() {
    // A wall of rock east of the incinerator and rock north of it; a
    // cliff five levels up to its west and a pit four down to its
    // south.
    let rocks = [(1, -2), (1, -1), (1, 0), (1, 1), (1, 2), (0, 1), (3, 3)];
    let heights = [
        ((-1, 0), 9),
        ((-1, 1), 9),
        ((-1, -1), 9),
        ((-2, 0), 9),
        ((0, -1), 0),
        ((0, -2), 0),
    ];
    let mut plain = Lab::new();
    let mut rough = Lab::with(lab_data(), &rocks, &heights);
    plain.incinerator(0, 0, "5");
    rough.incinerator(0, 0, "5");
    // And on the rough one: a pond in a hollow, waste lying on a tile,
    // and a depot and a bot standing in the plume.
    let pond = rough.idx(-2, -2);
    rough
        .sim
        .world
        .set_height(pond, sim::map::Height::new(2, 9).unwrap());
    rough.sim.world.tiles[pond].water = 300;
    rough.sim.world.stir(pond);
    rough.sim.world.tile_mut(at(2, -1)).unwrap().waste = num("3");
    rough.place(Model::Depot, T0, 0, 2);
    rough.place(Model::Bot, T1, -1, -1);
    for tick in 0..40 {
        plain.step(1);
        rough.step(1);
        assert_eq!(plain.all(), rough.all(), "tick {tick}");
    }
    // The rock holds it as the ground does.
    for (x, y) in rocks {
        let idx = rough.idx(x, y);
        assert_eq!(rough.sim.world.tiles[idx].terrain, Terrain::Rock);
        assert!(rough.smog(x, y) > 0, "({x}, {y})");
    }
    assert_eq!(rough.smog(1, 0), rough.smog(-1, 0), "rock as the cliff");
    assert_eq!(rough.smog(1, 0), rough.smog(0, -1), "and as the pit");
    assert!(rough.smog(2, 0) > 0, "and beyond the wall");
    // And the smog made no difference to any of them.
    assert!(rough.sim.world.tiles[pond].water >= 296, "the pond stands");
    assert_eq!(rough.sim.world.tile(at(2, -1)).unwrap().waste, num("3"));
}

/// T56: a tile at the map's edge (`docs/11`, The smog step, 2): it has
/// fewer tiles beside it and gives to those, and nothing leaves the
/// map, by an edge or round it to the far side.
#[test]
fn a_tile_at_the_maps_edge_gives_to_the_tiles_it_has() {
    type Sides = &'static [(i32, i32)];
    let cases: [((i32, i32), Sides); 8] = [
        // The four corners: two tiles beside each.
        ((-HALF_W, HALF_H), &[(1, 0), (0, -1)]),
        ((HALF_W, HALF_H), &[(-1, 0), (0, -1)]),
        ((-HALF_W, -HALF_H), &[(1, 0), (0, 1)]),
        ((HALF_W, -HALF_H), &[(-1, 0), (0, 1)]),
        // The four edges: three.
        ((0, HALF_H), &[(-1, 0), (1, 0), (0, -1)]),
        ((0, -HALF_H), &[(-1, 0), (1, 0), (0, 1)]),
        ((-HALF_W, 0), &[(1, 0), (0, 1), (0, -1)]),
        ((HALF_W, 0), &[(-1, 0), (0, 1), (0, -1)]),
    ];
    for ((x, y), sides) in cases {
        let mut lab = Lab::new();
        lab.put(x, y, 100);
        lab.step(1);
        let n = sides.len() as u32;
        assert_eq!(lab.smog(x, y), 100 - 20 * n - DECAY, "({x}, {y})");
        let mut expected: BTreeSet<(i32, i32)> = BTreeSet::from([(x, y)]);
        for (dx, dy) in sides {
            assert_eq!(lab.smog(x + dx, y + dy), 20 - DECAY, "({x}, {y})");
            expected.insert((x + dx, y + dy));
        }
        // Those tiles and no other: none on the far side of the map.
        assert_eq!(lab.smoggy(), expected, "({x}, {y})");
        assert_eq!(lab.total(), u64::from(100 - DECAY * (n + 1)), "({x}, {y})");
    }
    // An incinerator in a corner: all it makes stays on the map, so its
    // plume holds what one in the open does when it has come round, as
    // near as the rounding lets it; it reaches further for the tiles
    // it lacks.
    let mut open = Lab::new();
    let mut corner = Lab::new();
    open.incinerator(0, 0, "40");
    corner.incinerator(-HALF_W, HALF_H, "40");
    open.step(300);
    corner.step(300);
    let (open_total, corner_total) = (open.total(), corner.total());
    assert!(corner_total > open_total, "{corner_total} to {open_total}");
    let (a, b) = (open.smoggy().len(), corner.smoggy().len());
    assert!(
        a.abs_diff(b) <= 12,
        "{a} tiles in the open, {b} in the corner"
    );
    let reach = |lab: &Lab, x0: i32, y0: i32| {
        lab.smoggy()
            .iter()
            .map(|(x, y)| (x - x0).abs() + (y - y0).abs())
            .max()
            .unwrap()
    };
    assert!(reach(&corner, -HALF_W, HALF_H) > reach(&open, 0, 0));
    // The corner's plume is the same across the corner's diagonal.
    for (x, y) in corner.smoggy() {
        let (dx, dy) = (x + HALF_W, HALF_H - y);
        assert_eq!(corner.smog(dy - HALF_W, HALF_H - dx), corner.smog(x, y));
    }
}

/// A map one tile tall: a row, in which a tile has a tile to its east
/// and one to its west and no other. Fifteen wide, x in -7..=7.
fn row_lab() -> Lab {
    let data = lab_data();
    let map = Map::parse(&map_text(15, 1, &[], &[]), &data).unwrap();
    Lab {
        sim: Sim::with_data(map, data),
    }
}

/// T56: a row of tiles only settles (`docs/11`, A fifth cannot swing):
/// a tile gives no more than a fifth of a difference to any one
/// neighbour, so two tiles never trade places — a peak never ends a
/// tick below the tiles beside it, and a slope never tips the other
/// way.
#[test]
fn a_row_of_tiles_only_settles() {
    let row = |lab: &Lab| -> Vec<u32> { (-7..=7).map(|x| lab.smog(x, 0)).collect() };
    // A peak in the middle of the row.
    let mut lab = row_lab();
    lab.put(0, 0, 1000);
    lab.step(1);
    // A fifth to each side, of the two it has.
    assert_eq!(
        (lab.smog(-1, 0), lab.smog(0, 0), lab.smog(1, 0)),
        (199, 599, 199)
    );
    let mut was = row(&lab);
    let mut ticks = 1;
    while lab.total() > 0 {
        lab.step(1);
        ticks += 1;
        let now = row(&lab);
        // It falls away from the peak on both sides, the same on both.
        for x in 0..7 {
            assert!(now[7 + x] >= now[8 + x], "tick {ticks}: {now:?}");
            assert_eq!(now[7 + x], now[7 - x], "tick {ticks}: {now:?}");
        }
        // The peak only falls, and the row's ends only fill while the
        // peak stands above them: nothing goes back and forth.
        assert!(now[7] < was[7], "tick {ticks}: {now:?}");
        let (lost, held) = (
            was.iter().sum::<u32>() - now.iter().sum::<u32>(),
            now.iter().filter(|s| **s > 0).count() as u32,
        );
        assert!(lost >= held && lost <= 15, "tick {ticks}: {now:?}");
        was = now;
        assert!(ticks < 500, "the row never cleared");
    }
    // A slope: the west half thick and the east half clear. It never
    // tips: every tile holds at least what the tile east of it does.
    let mut lab = row_lab();
    for x in -7..=0 {
        lab.put(x, 0, 400);
    }
    let mut was = row(&lab);
    for tick in 0..400 {
        lab.step(1);
        let now = row(&lab);
        assert!(now.windows(2).all(|w| w[0] >= w[1]), "tick {tick}: {now:?}");
        // The west end, the thickest, only falls; nothing east of the
        // slope ever stands above what it gave.
        assert!(now[0] <= was[0], "tick {tick}: {now:?}");
        was = now;
    }
    assert_eq!(lab.total(), 0);
    // And two tiles a little apart do not move at all, but to thin:
    // less than five apart, they exchange nothing.
    let mut lab = row_lab();
    for x in -7..=7 {
        lab.put(x, 0, 40 + 4 * (x.rem_euclid(2) as u32));
    }
    lab.step(3);
    let now = row(&lab);
    for (i, smog) in now.iter().enumerate() {
        assert_eq!(*smog, 37 + 4 * ((i as u32 + 1) % 2), "{now:?}");
    }
}

/// On open ground, where a tile has four sides, a fifth is the most
/// that cannot swing: a lone peak gives a fifth to each side and keeps
/// a fifth, and never ends a tick below the tiles beside it.
#[test]
fn a_peak_on_open_ground_never_ends_below_the_tiles_beside_it() {
    let mut lab = Lab::new();
    lab.put(0, 0, 4000);
    let mut ticks = 0;
    while lab.total() > 0 {
        lab.step(1);
        ticks += 1;
        let peak = lab.smog(0, 0);
        for (x, y) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
            assert!(peak >= lab.smog(x, y), "tick {ticks}");
        }
        assert!(ticks < 500, "it never cleared");
    }
}

/// T56: a bot at the level loses health, one a part under it loses
/// none, and a building none (`docs/11`, What it does). The damage is
/// step 4's, from the smog as the last smog step left it, and joins
/// the tick's other damage.
#[test]
fn a_bot_in_smog_at_the_level_loses_health_and_a_building_none() {
    let mut lab = Lab::new();
    let at_level = lab.place(Model::Bot, T0, -6, 3);
    let under = lab.place(Model::Bot, T0, 0, 3);
    let clear = lab.place(Model::Bot, T0, 6, 3);
    let depot = lab.place(Model::Depot, T0, -6, -2);
    let site = lab.place(Model::Site, T0, 0, -2);
    // And a bot in smog on a tile where waste lies.
    let both = lab.place(Model::Bot, T1, 6, -2);
    lab.sim.world.tile_mut(at(6, -2)).unwrap().waste = Num::ONE;
    let health = |lab: &Lab, id: EntityId| lab.machine(id).health;
    let full = health(&lab, at_level);
    let (depot_full, site_full) = (health(&lab, depot), health(&lab, site));
    lab.put(-6, 3, HARM);
    lab.put(0, 3, HARM - 1);
    lab.put(-6, -2, HARM * 20);
    lab.put(0, -2, HARM * 20);
    lab.put(6, -2, HARM);
    lab.step(1);
    assert_eq!(
        health(&lab, at_level),
        full.checked_sub(num("0.5")).unwrap()
    );
    assert_eq!(health(&lab, under), full, "a part under the level");
    assert_eq!(health(&lab, clear), full);
    assert_eq!(health(&lab, depot), depot_full, "a building takes none");
    assert_eq!(health(&lab, site), site_full, "nor a site");
    assert_eq!(
        health(&lab, both),
        full.checked_sub(num("0.75")).unwrap(),
        "the smog's half and the waste's quarter, in the one step"
    );
    // The smog has spread and thinned below the level: no more is lost.
    assert!(lab.smog(-6, 3) < HARM);
    lab.step(1);
    assert_eq!(
        health(&lab, at_level),
        full.checked_sub(num("0.5")).unwrap()
    );

    // Beside an incinerator that burns: the bot loses half a health in
    // each tick that began with its tile at the level, and in no other.
    let mut lab = Lab::new();
    lab.incinerator(0, 0, "1.5");
    let bot = lab.place(Model::Bot, T0, 1, 0);
    let mut hurt = 0u32;
    let mut expected = lab.machine(bot).health;
    for tick in 0..60 {
        let harmful = lab.smog(1, 0) >= HARM;
        lab.step(1);
        if harmful {
            hurt += 1;
            expected = expected.checked_sub(num("0.5")).unwrap();
        }
        assert_eq!(lab.machine(bot).health, expected, "tick {tick}");
    }
    assert!((8..18).contains(&hurt), "hurt on {hurt} ticks");
    assert!(lab.smog(1, 0) < HARM, "and the plume has thinned");

    // No damage in data is no damage: the level alone does nothing.
    let mut data = lab_data();
    data.world.smog.damage = Num::ZERO;
    let mut lab = Lab::with(data, &[], &[]);
    let bot = lab.place(Model::Bot, T0, 0, 0);
    lab.put(0, 0, HARM * 20);
    lab.step(3);
    assert_eq!(lab.machine(bot).health, full);
}

/// `docs/11`, What it does: smog kills a bot that stays in it, as any
/// damage does.
#[test]
fn a_bot_that_stays_in_thick_smog_dies_of_it() {
    let mut lab = Lab::new();
    lab.incinerator(0, 0, "40");
    let bot = lab.place(Model::Bot, T0, 0, 1);
    let mut lived = 0;
    while lab.sim.world.machines.contains_key(&bot) {
        lab.step(1);
        lived += 1;
        assert!(lived < 100, "it never died");
    }
    // Ten health at half a tick is twenty ticks in the plume, which is
    // at the level beside the incinerator within a few ticks of the
    // first burning.
    assert!((22..=30).contains(&lived), "it lived {lived} ticks");
}

/// `docs/11`, Making it: `burning` is whether a building burned waste
/// in the last power step; it is false on a model that burns none, on
/// a site and on a bot, and it is cleared in the tick the fuel is gone
/// and in a tick the building is flooded.
#[test]
fn burning_is_set_in_the_power_step_and_cleared_in_the_next() {
    let mut lab = Lab::new();
    let incinerator = lab.incinerator(0, 0, "0.3");
    let theirs = lab.place(Model::Incinerator, T1, 4, 0);
    let depot = lab.place(Model::Depot, T0, -4, 0);
    let site = lab.place(Model::Site, T0, -4, 3);
    let bot = lab.place(Model::Bot, T0, 4, 3);
    // By fiat on those that burn nothing: the power step clears it on
    // a building, which a site, on no grid, is not.
    lab.machine_mut(depot).burning = true;
    lab.machine_mut(theirs).burning = true;
    let burning = |lab: &Lab, id: EntityId| lab.machine(id).burning;
    for tick in 0..3 {
        lab.step(1);
        assert!(burning(&lab, incinerator), "tick {tick}");
        assert!(!burning(&lab, theirs), "no fuel");
        assert!(!burning(&lab, depot), "burns nothing");
        assert!(!burning(&lab, site) && !burning(&lab, bot));
    }
    lab.step(1);
    assert!(!burning(&lab, incinerator), "the fuel is gone");
    // Fuel again, and flooded by fiat for the one power step.
    lab.fuel(incinerator, "1");
    lab.step(1);
    assert!(burning(&lab, incinerator));
    lab.machine_mut(incinerator).flooded = true;
    lab.step(1);
    assert!(!burning(&lab, incinerator), "flooded");
    lab.step(1);
    assert!(burning(&lab, incinerator));
    // The record carries it on a building, and not on a bot.
    let record = |lab: &Lab, id: EntityId| sim::world::MachineRecord::of(lab.machine(id)).burning;
    assert_eq!(record(&lab, incinerator), Some(true));
    assert_eq!(record(&lab, depot), Some(false));
    assert_eq!(record(&lab, site), Some(false));
    assert_eq!(record(&lab, bot), None);
}

/// `docs/11`, Making it: any model may be given a `smog_rate`. A
/// building of a model that burns nothing worked unless it is dark,
/// dry, clogged or flooded; a site and a bot make none whatever their
/// rows say; and the makers add theirs in the one step, each to its
/// own tile.
#[test]
fn any_other_building_makes_its_smog_unless_it_is_stopped_or_flooded() {
    let mut data = lab_data();
    for model in ["depot", "pump", "site", "bot"] {
        row(&mut data, model).smog_rate = 30;
    }
    let mut lab = Lab::with(data, &[], &[]);
    let depot = lab.place(Model::Depot, T0, 0, 0);
    // A depot needs no power: it works every tick.
    lab.step(1);
    assert_eq!(lab.smog(0, 0), 30 - 4 * 6 - DECAY);
    assert_eq!(lab.total(), 25);
    lab.step(1);
    assert!(lab.total() > 25);
    // A pump alone has no power for its drain: dark, it makes none. A
    // site and a bot make none.
    let mut lab_dark = {
        let mut data = lab_data();
        for model in ["pump", "site", "bot"] {
            row(&mut data, model).smog_rate = 30;
        }
        Lab::with(data, &[], &[])
    };
    let pump = lab_dark.place(Model::Pump, T0, 0, 0);
    lab_dark.place(Model::Site, T0, 3, 0);
    lab_dark.place(Model::Bot, T0, -3, 0);
    lab_dark.step(3);
    assert!(lab_dark.machine(pump).is_dark());
    assert_eq!(lab_dark.total(), 0);
    // The flags are those this tick's own steps left, the water step
    // the last of them: a depot that the tick's water step floods
    // makes none in that tick.
    let mut data = lab_data();
    row(&mut data, "depot").smog_rate = 30;
    let mut hollow = Lab::with(data, &[], &[((0, 0), 3)]);
    let sunk = hollow.place(Model::Depot, T0, 0, 0);
    let idx = hollow.idx(0, 0);
    hollow.sim.world.tiles[idx].water = hollow.sim.world.data.world.water.wet * 2;
    hollow.sim.world.stir(idx);
    assert!(!hollow.machine(sunk).flooded);
    hollow.step(1);
    assert!(hollow.machine(sunk).flooded);
    assert_eq!(hollow.total(), 0);
    // Each of the four by fiat, on the smog step alone: the depot
    // makes none while it is so, and makes its thirty when it is not.
    let made = |lab: &mut Lab, change: fn(&mut sim::world::Machine)| -> u32 {
        let clear: Vec<usize> = (0..lab.sim.world.tiles.len()).collect();
        for idx in clear {
            lab.sim.world.set_smog(idx, 0);
        }
        let before = lab.machine(depot).clone_flags();
        change(lab.machine_mut(depot));
        lab.sim.world.smog_step();
        let m = lab.machine_mut(depot);
        (m.powered, m.watered, m.clogged, m.flooded) = before;
        lab.smog(0, 0)
    };
    assert_eq!(made(&mut lab, |_| {}), 5);
    assert_eq!(made(&mut lab, |m| m.powered = false), 0, "dark");
    assert_eq!(made(&mut lab, |m| m.watered = false), 0, "dry");
    assert_eq!(made(&mut lab, |m| m.clogged = true), 0, "clogged");
    assert_eq!(made(&mut lab, |m| m.flooded = true), 0, "flooded");
    // `burning` is nothing to a model that burns none.
    assert_eq!(made(&mut lab, |m| m.burning = true), 5);
    assert_eq!(made(&mut lab, |_| {}), 5);
}

/// The four flags the smog step reads of a building that burns nothing.
trait Flags {
    fn clone_flags(&self) -> (bool, bool, bool, bool);
}

impl Flags for sim::world::Machine {
    fn clone_flags(&self) -> (bool, bool, bool, bool) {
        (self.powered, self.watered, self.clogged, self.flooded)
    }
}

/// `docs/11`, The smog step, 1: every maker adds its own before any
/// spreads, each to its own tile, and two plumes that meet add up.
#[test]
fn two_incinerators_side_by_side_each_add_their_own() {
    let mut lab = Lab::new();
    lab.incinerator(0, 0, "1");
    lab.incinerator(1, 0, "1");
    lab.step(1);
    // A hundred on each, and neither gives the other anything: each
    // gives 20 to its three other sides.
    assert_eq!((lab.smog(0, 0), lab.smog(1, 0)), (39, 39));
    assert_eq!((lab.smog(-1, 0), lab.smog(2, 0)), (19, 19));
    assert_eq!(lab.total(), 200 - 8);
}

/// `docs/11`, What a program reads: a tile's `smog`, a whole number,
/// as the team sees it or last saw it; and a building's `burning`,
/// absent on a bot.
#[test]
fn a_program_reads_a_tiles_smog_and_a_buildings_burning() {
    let mut lab = Lab::new();
    // Out of sight of team 0's printer, in the far corner.
    let incinerator = lab.incinerator(6, 4, "0.3");
    let bot = lab.place(Model::Bot, T0, 5, 4);
    lab.step(2);
    let (here, beside) = (lab.smog(6, 4), lab.smog(5, 4));
    assert!(here > beside && beside > 0);
    let bot_program = "m = me()\ntry:\n    log(m.burning)\nexcept AttributeError:\n    log('no burning')\na = tile(6, 4)\nb = tile(5, 4)\nlog(a.state, a.smog, b.smog, a.building.burning)\nlog(tile(3, 4).smog)\nwait(1000)\n";
    let burner_program = "while True:\n    log(me().burning)\n    wait(1)\n";
    let cmds = vec![
        deploy(0, "bot", bot_program),
        deploy(0, "incinerator", burner_program),
    ];
    // Programs run in step 2, before the tick's own smog step: the bot
    // reads the smog as the last tick left it.
    let mut cmds_dated = cmds;
    for (seq, c) in (0u32..).zip(cmds_dated.iter_mut()) {
        c.seq = seq;
        c.tick = lab.sim.world.tick + 1;
    }
    lab.sim.step(&cmds_dated, &[]);
    let lines = |lab: &Lab, id: EntityId| -> Vec<String> {
        lab.machine(id).log.iter().map(|l| l.text.clone()).collect()
    };
    assert_eq!(
        lines(&lab, bot),
        [
            "no burning".to_string(),
            format!("visible {here} {beside} True"),
            "0".to_string()
        ]
    );
    // The incinerator burned in the last power step, and in this
    // tick's, which spent its fuel; it reads as much a tick later.
    assert_eq!(lines(&lab, incinerator), ["True"]);
    lab.step(1);
    assert_eq!(lines(&lab, incinerator), ["True"]);
    lab.step(1);
    assert_eq!(lines(&lab, incinerator), ["False"]);
    // The bot gone, the team remembers the smog it saw and that the
    // incinerator burned, whatever becomes of either.
    let (here, beside) = (lab.smog(6, 4), lab.smog(5, 4));
    lab.sim.world.remove(bot);
    lab.sim.world.remove(incinerator);
    lab.step(3);
    assert!(lab.smog(6, 4) < here);
    let idx = lab.idx(6, 4);
    let mem = &lab.sim.world.teams[&T0].memory[idx];
    assert_eq!((mem.state, mem.smog), (TileState::Remembered, here));
    let reading =
        "a = tile(6, 4)\nlog(a.state, a.smog, tile(5, 4).smog, a.building.burning)\nwait(1000)\n";
    let printer = lab
        .sim
        .world
        .machines
        .values()
        .find(|m| m.team == T0 && m.model == Model::Printer)
        .unwrap()
        .id;
    let lines = run(&mut lab, vec![deploy(0, "printer", reading)], 1, printer);
    assert_eq!(lines, [format!("remembered {here} {beside} False")]);
    // And sees it afresh when it looks again.
    lab.place(Model::Bot, T0, 5, 4);
    lab.step(1);
    let mem = &lab.sim.world.teams[&T0].memory[idx];
    assert_eq!((mem.state, mem.smog), (TileState::Visible, lab.smog(6, 4)));
}

/// `docs/06`, The snapshot: a tile's smog as each team sees it, and a
/// building's `burning`, are in it.
#[test]
fn the_snapshot_carries_smog_and_burning() {
    let mut lab = Lab::new();
    // Beside team 0's printer, in its sight and out of team 1's.
    let incinerator = lab.incinerator(-8, -5, "1");
    lab.step(2);
    let here = lab.smog(-8, -5);
    assert!(here > 0);
    let snapshot = lab.sim.snapshot();
    let seen = |team: usize| {
        let (_, mem) = snapshot.teams[team]
            .tiles
            .iter()
            .find(|(p, _)| *p == at(-8, -5))
            .unwrap();
        (mem.state, mem.smog)
    };
    assert_eq!(seen(0), (TileState::Visible, here));
    assert_eq!(seen(1), (TileState::Unknown, 0));
    let record = |id: EntityId| {
        snapshot
            .machines
            .iter()
            .find(|m| m.record.id == id)
            .unwrap()
            .record
            .burning
    };
    assert_eq!(record(incinerator), Some(true));
    let (_, mem) = snapshot.teams[0]
        .tiles
        .iter()
        .find(|(p, _)| *p == at(-8, -5))
        .unwrap();
    assert_eq!(mem.building.as_ref().unwrap().burning, Some(true));
}

/// `docs/06`, The state hash: a tile's smog, a team's memory of it and
/// a building's `burning` are in it. Each is changed by fiat after a
/// tick, alone, so that nothing a step derives from it stands in for
/// it.
#[test]
fn the_state_hash_sees_smog_and_burning() {
    let after = |change: fn(&mut Lab, EntityId)| {
        let mut lab = Lab::new();
        let depot = lab.place(Model::Depot, T0, 0, 0);
        lab.step(1);
        change(&mut lab, depot);
        lab.sim.state_hash()
    };
    /// A tile the team sees: beside its printer.
    fn memory(lab: &mut Lab) -> &mut sim::world::TileMemory {
        let idx = lab.idx(-HALF_W, 1 - HALF_H);
        let mem = &mut lab.sim.world.teams.get_mut(&T0).unwrap().memory[idx];
        assert_eq!(mem.state, TileState::Visible);
        mem
    }
    let hashes = [
        after(|_, _| {}),
        after(|lab, _| lab.put(3, 0, 1)),
        after(|lab, _| lab.put(3, 0, 2)),
        after(|lab, _| lab.put(4, 0, 1)),
        after(|lab, _| memory(lab).smog = 1),
        after(|lab, depot| lab.machine_mut(depot).burning = true),
    ];
    for (i, a) in hashes.iter().enumerate() {
        for b in hashes.iter().skip(i + 1) {
            assert_ne!(a, b, "{hashes:x?}");
        }
    }
    // And the same match is the same hash, plume and all.
    let play = || {
        let mut lab = Lab::new();
        lab.incinerator(0, 0, "2");
        lab.step(30);
        lab.sim.state_hash()
    };
    assert_eq!(play(), play());
}

/// `docs/06`, Forks: a copy of the world carries its smog, its
/// `burning` and what the step keeps to find the smog by, and goes on
/// as the world does.
#[test]
fn a_copy_of_the_world_carries_its_smog_and_goes_on_as_it_does() {
    let mut lab = Lab::new();
    let incinerator = lab.incinerator(0, 0, "1");
    lab.step(7);
    let mut copy = lab.sim.world.copy();
    assert!(copy.machines[&incinerator].burning);
    let smog = |w: &sim::World| -> Vec<u32> { w.tiles.iter().map(|t| t.smog).collect() };
    assert_eq!(smog(&copy), lab.all());
    assert_eq!(copy.smog_total(), lab.total());
    for step in 0..40 {
        // The fuel aside: the smog step alone, on each.
        copy.smog_step();
        lab.sim.world.smog_step();
        assert_eq!(smog(&copy), lab.all(), "step {step}");
    }
    assert!(lab.total() > 0);
}

/// The whole of the smog step as `docs/11` states it, by a walk of
/// every tile: what the step, which looks only at the tiles that hold
/// smog, must leave.
struct Walk {
    width: i32,
    height: i32,
    /// Row-major from the south-west, as the world's tiles are.
    smog: Vec<u32>,
    /// What the test saw of the rules: gifts onto rock, gifts between
    /// tiles at different heights, gifts from a tile at the map's edge,
    /// tiles thinned to nothing, and tiles that lost a whole `decay`.
    seen: [u64; 5],
}

impl Walk {
    fn of(sim: &Sim) -> Walk {
        Walk {
            width: sim.world.map.width,
            height: sim.world.map.height,
            smog: sim.world.tiles.iter().map(|t| t.smog).collect(),
            seen: [0; 5],
        }
    }

    fn get(&self, x: i32, y: i32) -> Option<u32> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| self.smog[(y * self.width + x) as usize])
    }

    /// One smog step: `made` is what the makers that worked add, each
    /// to its tile.
    fn step(&mut self, made: &[(usize, u32)], decay: u32, sim: &Sim) {
        // 1. The makers add theirs.
        for (idx, rate) in made {
            self.smog[*idx] += rate;
        }
        // 2. Every tile, from the smog as the spread began: what it
        // holds, less a fifth of the difference to every side that
        // holds less, plus a fifth of the difference from every side
        // that holds more.
        let mut after = self.smog.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = (y * self.width + x) as usize;
                let own = self.smog[idx];
                let edge = x == 0 || y == 0 || x == self.width - 1 || y == self.height - 1;
                for (dx, dy) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                    let Some(theirs) = self.get(x + dx, y + dy) else {
                        continue;
                    };
                    if theirs < own {
                        let gift = (own - theirs) / 5;
                        after[idx] -= gift;
                        if gift > 0 {
                            let to = ((y + dy) * self.width + x + dx) as usize;
                            let (from_tile, to_tile) =
                                (&sim.world.tiles[idx], &sim.world.tiles[to]);
                            self.seen[0] += u64::from(to_tile.terrain == Terrain::Rock);
                            self.seen[1] += u64::from(from_tile.height != to_tile.height);
                            self.seen[2] += u64::from(edge);
                        }
                    } else {
                        after[idx] += (theirs - own) / 5;
                    }
                }
            }
        }
        // 3. Every tile loses `decay`, or all it holds.
        for s in &mut after {
            self.seen[3] += u64::from(*s > 0 && *s <= decay);
            self.seen[4] += u64::from(*s > decay);
            *s = s.saturating_sub(decay);
        }
        self.smog = after;
    }
}

/// T56: the step that skips clean air leaves what a walk of every tile
/// leaves, over random ground and random makers switching on and off.
#[test]
fn the_step_leaves_what_a_walk_of_every_tile_leaves() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move |below: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % below
    };
    let mut seen = [0u64; 5];
    // Ticks an incinerator burned; ticks one with fuel did not, for
    // being flooded; ticks one did not for want of fuel; ticks a depot
    // made its own; and ticks in which no tile held smog.
    let mut makers_seen = [0u64; 5];
    for round in 0..12 {
        // Random rock and random heights, everywhere but the row the
        // teams start in.
        let mut rocks = Vec::new();
        let mut heights = Vec::new();
        for y in 1 - HALF_H..=HALF_H {
            for x in -HALF_W..=HALF_W {
                if next(7) == 0 {
                    rocks.push((x, y));
                }
                heights.push(((x, y), next(10) as u8));
            }
        }
        // A decay and a rate of the round's own, and depots that make
        // a little whenever they stand.
        let mut data = lab_data();
        let decay = 1 + next(3) as u32;
        let rate = 40 + next(160) as u32;
        let depot_rate = 5 + next(30) as u32;
        data.world.smog.decay = decay;
        row(&mut data, "incinerator").smog_rate = rate;
        row(&mut data, "depot").smog_rate = depot_rate;
        let burn_rate = data.model("incinerator").burn_rate;
        let mut lab = Lab::with(data, &rocks, &heights);
        let n = lab.sim.world.tiles.len();
        // Incinerators and a depot or two on random tiles, rock or
        // ground, the edge or the middle, no two on one.
        let mut taken: BTreeSet<usize> = lab
            .sim
            .world
            .machines
            .values()
            .map(|m| lab.sim.world.tile_index(m.pos).unwrap())
            .collect();
        let mut free_tile = |next: &mut dyn FnMut(u64) -> u64| loop {
            let idx = next(n as u64) as usize;
            if taken.insert(idx) {
                return idx;
            }
        };
        let pos_of = |idx: usize| at(idx as i32 % W - HALF_W, idx as i32 / W - HALF_H);
        let mut incinerators: Vec<(EntityId, usize)> = Vec::new();
        for _ in 0..3 + next(5) {
            let idx = free_tile(&mut next);
            let p = pos_of(idx);
            let id = lab.place(Model::Incinerator, T0, p.x, p.y);
            incinerators.push((id, idx));
        }
        let mut depots: Vec<(EntityId, usize)> = Vec::new();
        for _ in 0..next(3) {
            let idx = free_tile(&mut next);
            let p = pos_of(idx);
            depots.push((lab.place(Model::Depot, T1, p.x, p.y), idx));
        }
        let mut walk = Walk::of(&lab.sim);
        for tick in 0..250u64 {
            // Now and then an incinerator is given fuel: none, less
            // than a tick's, a tick's, a few ticks', or plenty.
            if next(3) == 0 {
                let (id, _) = incinerators[next(incinerators.len() as u64) as usize];
                let fuel = ["0", "0.05", "0.1", "0.35", "0.8", "3"][next(6) as usize];
                lab.fuel(id, fuel);
            }
            // Now and then one is flooded, for the one power step.
            if next(4) == 0 {
                let (id, _) = incinerators[next(incinerators.len() as u64) as usize];
                lab.machine_mut(id).flooded = true;
            }
            // Now and then a depot is knocked down or built again.
            if next(40) == 0 && !depots.is_empty() {
                let (id, idx) = depots.remove(0);
                lab.sim.world.remove(id);
                let p = pos_of(idx);
                depots.push((lab.place(Model::Depot, T1, p.x, p.y), idx));
            }
            // And now and then smog lands on a tile by fiat, or a tile
            // is cleared.
            if next(10) == 0 {
                let idx = next(n as u64) as usize;
                let smog = [0, 3, 40, 700][next(4) as usize];
                lab.sim.world.set_smog(idx, smog);
                walk.smog[idx] = smog;
            }
            // What will work this tick: an incinerator that the power
            // step finds unflooded and holding a tick's fuel; every
            // depot.
            let mut made: Vec<(usize, u32)> = Vec::new();
            let mut burned: Vec<(EntityId, bool)> = Vec::new();
            for (id, idx) in &incinerators {
                let m = lab.machine(*id);
                let fuelled = m.store["waste"] >= burn_rate;
                let burns = fuelled && !m.flooded;
                makers_seen[0] += u64::from(burns);
                makers_seen[1] += u64::from(fuelled && m.flooded);
                makers_seen[2] += u64::from(!fuelled);
                if burns {
                    made.push((*idx, rate));
                }
                burned.push((*id, burns));
            }
            for (_, idx) in &depots {
                made.push((*idx, depot_rate));
                makers_seen[3] += 1;
            }
            lab.step(1);
            walk.step(&made, decay, &lab.sim);
            for (id, burns) in burned {
                assert_eq!(lab.machine(id).burning, burns, "round {round}, tick {tick}");
            }
            assert_eq!(lab.all(), walk.smog, "round {round}, tick {tick}");
            // What the step keeps to find the smog by is the smog.
            assert_eq!(
                lab.sim.world.smog_total(),
                lab.total(),
                "round {round}, tick {tick}"
            );
            assert_eq!(
                lab.sim.world.any_smog(),
                lab.total() > 0,
                "round {round}, tick {tick}"
            );
            makers_seen[4] += u64::from(lab.total() == 0);
        }
        for (all, this) in seen.iter_mut().zip(walk.seen) {
            *all += this;
        }
    }
    // Each rule was met, and often.
    assert!(seen.iter().all(|times| *times >= 1000), "{seen:?}");
    assert!(
        makers_seen[..4].iter().all(|times| *times >= 100),
        "{makers_seen:?}"
    );
}

/// `docs/11`, The smog step: clean air costs nothing, and smog put on
/// a tile by anything but the step is found by it.
#[test]
fn clean_air_is_not_looked_at_and_smog_by_fiat_is_found() {
    let mut lab = Lab::new();
    lab.step(3);
    assert!(!lab.sim.world.any_smog());
    lab.put(4, 2, 30);
    assert!(lab.sim.world.any_smog());
    assert_eq!(lab.sim.world.smog_total(), 30);
    lab.put(4, 2, 0);
    assert!(!lab.sim.world.any_smog());
    lab.put(4, 2, 30);
    lab.step(1);
    assert_eq!(lab.smog(4, 2), 30 - 4 * 6 - DECAY);
    assert_eq!(lab.sim.world.smog_total(), lab.total());
}

/// `docs/11`, Data: the sim refuses data in which `decay` is nothing;
/// the table's own test is in `data.rs`. Here, that the shipped table
/// has one maker, which burns.
#[test]
fn the_shipped_tables_have_one_maker_and_it_burns() {
    let data = Data::load().unwrap();
    assert!(data.world.smog.decay > 0);
    assert!(data.world.smog.harm > 0 && data.world.smog.damage > Num::ZERO);
    let makers: Vec<&str> = data
        .machines
        .models
        .iter()
        .filter(|(_, m)| m.smog_rate > 0)
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(makers, ["incinerator"]);
    assert!(data.model("incinerator").burn_rate > Num::ZERO);
}
