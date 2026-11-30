//! Waste on the map (`docs/07`, Q69; `docs/10`): what to draw, worked out
//! from the snapshot as plain values, so the rules can be tested without a
//! window, as [`crate::water`]'s are. The drawing itself is `view`'s.

use crate::view::num_f32;
use crate::water::levels;
use lang::Num;
use sim::map::Dir;
use sim::world::{MachineRecord, Model, TileMemory};

/// The resource's name in a store and in the data (`docs/10`).
pub const WASTE: &str = "waste";

/// How many sizes a heap is drawn in, from the least there is to a mound
/// that has levelled off.
pub const HEAP_STEPS: u8 = 16;

/// The waste that lies as a heap of half the full size: two of a bot's
/// loads, at today's data. A heap grows fast with the first of it and
/// ever slower after, since a tile's waste has no limit (`docs/10`).
const HEAP_HALF: f32 = 8.0;

/// Which of its sizes the heap on a tile is drawn in: none for no waste,
/// the smallest for any at all, and each further one for more, levelling
/// off at [`HEAP_STEPS`].
pub fn heap_step(amount: Num) -> u8 {
    if amount <= Num::ZERO {
        return 0;
    }
    let amount = num_f32(amount);
    let full = amount / (amount + HEAP_HALF);
    ((full * f32::from(HEAP_STEPS)).ceil() as u8).clamp(1, HEAP_STEPS)
}

/// A heap as drawn: how far it reaches from its tile's centre, and how
/// high it stands on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heap {
    pub radius: f32,
    pub height: f32,
}

/// The widest a heap lies and the highest it stands: on its tile, and
/// under a bot's lens.
pub const HEAP_RADIUS: f32 = 0.38;
pub const HEAP_HEIGHT: f32 = 0.38;

/// The heap of a size ([`heap_step`]): a small pile for a little, a mound
/// for a lot, and nothing for none.
pub fn heap(step: u8) -> Option<Heap> {
    if step == 0 {
        return None;
    }
    let full = f32::from(step.min(HEAP_STEPS)) / f32::from(HEAP_STEPS);
    Some(Heap {
        radius: 0.12 + (HEAP_RADIUS - 0.12) * full,
        height: 0.05 + (HEAP_HEIGHT - 0.05) * full,
    })
}

/// How many murks dirty water is drawn in, past clean: a few steps, so
/// that the sheet needs a material a step and not one a tile.
pub const MURK_STEPS: u8 = 4;

/// The strength of dirt each murk past the first begins at, in
/// thousandths of a unit of waste to a level of water. The first is any
/// dirt at all.
const MURK_FROM: [u128; 3] = [100, 500, 2000];

/// How murky a tile's water is drawn (`docs/07`, Q69): nothing for clean
/// water, and a step deeper for each strength of dirt it reaches — its
/// `dirt` in grains, `grains` of them to a unit of waste, against the
/// `water` it is in, `parts` of it to a level. So a little dirt in a deep
/// lake is faint, and the same dirt in a puddle is not.
pub fn murk(dirt: u32, water: u32, grains: u32, parts: u32) -> u8 {
    if dirt == 0 || water == 0 {
        return 0;
    }
    let strength = strength(dirt, water, grains, parts);
    1 + MURK_FROM.iter().filter(|from| strength >= **from).count() as u8
}

/// How strong the dirt in a tile's water is, in thousandths of a unit of
/// waste to a level of water, rounded down: what [`murk`] goes by, and
/// the map's `dirt` view ([`crate::views`]). Nothing for dry ground.
pub fn strength(dirt: u32, water: u32, grains: u32, parts: u32) -> u128 {
    if water == 0 {
        return 0;
    }
    u128::from(dirt) * u128::from(parts.max(1)) * 1000
        / (u128::from(grains.max(1)) * u128::from(water))
}

/// The waste in a building's store; none in a bot's record, which has a
/// load and no store.
pub fn stored(r: &MachineRecord) -> Num {
    r.store
        .as_ref()
        .and_then(|s| s.get(WASTE).copied())
        .unwrap_or(Num::ZERO)
}

/// How full of waste a building is drawn: what its store holds against
/// its model's capacity for it, from nothing to one. A model with no
/// store for waste holds none.
pub fn fullness(stored: Num, capacity: Num) -> f32 {
    if capacity <= Num::ZERO {
        return 0.0;
    }
    (num_f32(stored) / num_f32(capacity)).clamp(0.0, 1.0)
}

/// The heap that stands on a landfill's fill: nothing in an empty one,
/// a low pile in one that holds a little, and a mound over its walls in
/// a full one, inside them at its widest.
pub fn mound(full: f32) -> Option<Heap> {
    if full <= 0.0 {
        return None;
    }
    let full = full.min(1.0);
    Some(Heap {
        radius: 0.1 + 0.2 * full,
        height: 0.03 + 0.25 * full,
    })
}

/// A fill that rises from `foot` to `brim` as its building fills: its
/// height and where its middle is, never thinner than a sliver, so that
/// an empty one is still a mesh.
pub fn rise(foot: f32, brim: f32, full: f32) -> (f32, f32) {
    let height = ((brim - foot) * full.clamp(0.0, 1.0)).max(0.004);
    (height, foot + height / 2.0)
}

/// Whether a building's fire is drawn (`docs/10`, The four buildings;
/// `docs/11`): its record's `burning`, which is whether it burned waste
/// in the last power step. Never a bot, which has no such attribute.
pub fn burning(r: &MachineRecord) -> bool {
    r.burning == Some(true)
}

/// Whether a building carries the clogged mark, and the fouled one
/// (`docs/07`, Q69). Never a site, which makes nothing and draws no
/// water, nor a bot, which has neither attribute.
pub fn clogged(r: &MachineRecord) -> bool {
    r.clogged == Some(true) && r.model != Model::Site
}

pub fn fouled(r: &MachineRecord) -> bool {
    r.fouled == Some(true) && r.model != Model::Site
}

/// The marks that stand over a machine while the snapshot says so: the
/// power mark in the middle, the flooded and the dry either side of it
/// (Q62, Q65, Q67), and the clogged and the fouled in a row of their own
/// over those three (Q69), so that all five show at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Power,
    Flooded,
    Dry,
    Clogged,
    Fouled,
}

/// A mark's side, and how far apart two marks' middles stand: a little
/// more, so that neither touches the other.
pub const MARK_SIDE: f32 = 0.42;
pub const MARK_STEP: f32 = 0.46;

impl Mark {
    pub const ALL: [Mark; 5] = [
        Mark::Power,
        Mark::Flooded,
        Mark::Dry,
        Mark::Clogged,
        Mark::Fouled,
    ];

    /// Where the mark's middle is from the power mark's, to the right and
    /// up as the screen has it: every mark faces the camera from one
    /// place over its machine, and its quad is set off from there.
    pub fn offset(self) -> (f32, f32) {
        match self {
            Mark::Power => (0.0, 0.0),
            Mark::Flooded => (MARK_STEP, 0.0),
            Mark::Dry => (-MARK_STEP, 0.0),
            Mark::Clogged => (-MARK_STEP / 2.0, MARK_STEP),
            Mark::Fouled => (MARK_STEP / 2.0, MARK_STEP),
        }
    }
}

/// The side a purifier takes water in from: the one opposite the way it
/// passes it (`docs/10`, The four buildings).
pub fn inlet(pouring: Dir) -> Dir {
    match pouring {
        Dir::N => Dir::S,
        Dir::E => Dir::W,
        Dir::S => Dir::N,
        Dir::W => Dir::E,
    }
}

/// The inspector's lines on a tile's waste (`docs/07`, Q69): the waste
/// lying on it, and the dirt in its water in units of waste, `grains` to
/// the unit. Nothing for a clean tile.
pub fn tile_lines(mem: &TileMemory, grains: u32) -> Vec<String> {
    let mut out = Vec::new();
    if mem.waste > Num::ZERO {
        out.push(format!("waste: {} lying here", mem.waste.to_decimal()));
    }
    if mem.dirt > 0 {
        out.push(format!(
            "dirt: {} in its water",
            levels(u64::from(mem.dirt), grains)
        ));
    }
    out
}

/// The inspector's lines on a machine's waste (`docs/07`, Q69): what its
/// store holds against its model's `capacity` for it, where it has one;
/// that it is clogged, and that it is fouled; the dirt in its tank, in
/// units of waste, where its model has a `tank` and there is any; and
/// which way a purifier passes water. Nothing for a bot, whose waste is
/// in its load.
pub fn machine_lines(
    r: &MachineRecord,
    capacity: Option<Num>,
    tank: Option<u32>,
    grains: u32,
) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(capacity) = capacity {
        out.push(format!(
            "waste {} / {}",
            stored(r).to_decimal(),
            capacity.to_decimal()
        ));
    }
    if clogged(r) {
        out.push("clogged: no room for its waste, stopped".to_string());
    }
    if fouled(r) {
        out.push("fouled: its water is dirty, losing health".to_string());
    }
    if tank.is_some() && r.dirt > 0 {
        out.push(format!(
            "dirt {} in its tank",
            levels(u64::from(r.dirt), grains)
        ));
    }
    if r.model == Model::Purifier {
        out.push(match r.pouring.flatten() {
            Some(dir) => format!(
                "passes water from the {} to the {}",
                inlet(dir).name(),
                dir.name()
            ),
            None => "passes no water".to_string(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::tests::tile;
    use sim::TilePos;
    use std::collections::BTreeMap;

    fn num(text: &str) -> Num {
        Num::parse_num_str(text).unwrap()
    }

    /// A building of `model` holding `waste` in its store.
    fn building(model: Model, waste: &str) -> MachineRecord {
        let mut r = tile(&[], Some((0, model)), TilePos::new(0, 0))
            .building
            .unwrap();
        r.store = Some(BTreeMap::from([
            ("ore".to_string(), Num::ZERO),
            (WASTE.to_string(), num(waste)),
        ]));
        r
    }

    #[test]
    fn a_heap_grows_with_its_waste_and_levels_off() {
        assert_eq!(heap_step(Num::ZERO), 0);
        assert_eq!(heap(0), None, "no waste, no heap");
        // Any waste at all is a pile to see.
        assert_eq!(heap_step(num("0.001")), 1);
        // More waste is never a smaller heap, and a bot's load, a
        // printer's store and a landfill's are each a size of their own.
        let amounts = ["0.001", "0.5", "2", "4", "10", "40", "500", "1000000"];
        let steps: Vec<u8> = amounts.iter().map(|a| heap_step(num(a))).collect();
        assert!(steps.windows(2).all(|w| w[0] <= w[1]), "{steps:?}");
        assert!(steps[3] < steps[4] && steps[4] < steps[5] && steps[5] < steps[6]);
        assert_eq!(steps[3], 6, "a bot's load of four");
        // It levels off: no amount is past the last size.
        assert_eq!(steps[7], HEAP_STEPS);
        // Each size is wider and higher than the last, the least is
        // still seen, and the greatest stays on its tile.
        let sizes: Vec<Heap> = (1..=HEAP_STEPS).map(|s| heap(s).unwrap()).collect();
        assert!(
            sizes
                .windows(2)
                .all(|w| w[0].radius < w[1].radius && w[0].height < w[1].height)
        );
        assert!(sizes[0].radius > 0.1 && sizes[0].height > 0.05);
        let last = sizes[sizes.len() - 1];
        assert!((last.radius - HEAP_RADIUS).abs() < 1e-6);
        assert!((last.height - HEAP_HEIGHT).abs() < 1e-6);
        assert_eq!(heap(200), heap(HEAP_STEPS), "held to the last size");
        // The mound's lumps reach a fifth past its radius at the most.
        const { assert!(HEAP_RADIUS * 1.21 < 0.48) };
    }

    #[test]
    fn dirty_water_is_murkier_the_stronger_its_dirt() {
        // A thousand grains to the unit and a thousand parts to a level.
        let of = |dirt, water| murk(dirt, water, 1000, 1000);
        assert_eq!(of(0, 1500), 0, "clean");
        assert_eq!(of(1, 1500), 1, "any dirt at all is seen");
        assert_eq!(of(99, 1000), 1);
        assert_eq!(of(100, 1000), 2);
        assert_eq!(of(500, 1000), 3);
        assert_eq!(of(2000, 1000), 4);
        assert_eq!(of(u32::MAX, 1), MURK_STEPS, "never past the last");
        // It is the strength that counts: the same dirt in more water is
        // fainter, and in less is stronger.
        assert_eq!(of(500, 5000), 2);
        assert_eq!(of(500, 250), 4);
        assert!((1..=4000).all(|d| of(d, 1000) <= of(d + 1, 1000)));
        // A dry tile has no dirt (`docs/10`); and other scales count the
        // same water and waste the same.
        assert_eq!(of(500, 0), 0);
        assert_eq!(murk(50, 100, 100, 100), 3);
        assert_eq!(murk(7, 9, 0, 0), 3, "no scale is taken as one");
    }

    #[test]
    fn a_keeper_is_drawn_as_full_as_its_store() {
        let landfill = building(Model::Landfill, "125");
        assert_eq!(stored(&landfill), num("125"));
        assert_eq!(fullness(stored(&landfill), num("500")), 0.25);
        assert_eq!(fullness(Num::ZERO, num("40")), 0.0);
        assert_eq!(fullness(num("40"), num("40")), 1.0);
        assert_eq!(fullness(num("41"), num("40")), 1.0, "never over the brim");
        assert_eq!(fullness(num("3"), Num::ZERO), 0.0, "no store for it");
        // A depot's store has no waste in it, and a bot has no store.
        let mut depot = building(Model::Depot, "0");
        depot.store = Some(BTreeMap::from([("ore".to_string(), num("9"))]));
        assert_eq!(stored(&depot), Num::ZERO);
        depot.store = None;
        assert_eq!(stored(&depot), Num::ZERO);
        // The fill rises from the foot to the brim, its middle between.
        let near = |got: (f32, f32), want: (f32, f32)| {
            (got.0 - want.0).abs() < 1e-6 && (got.1 - want.1).abs() < 1e-6
        };
        assert!(near(rise(-0.2, 0.2, 0.0), (0.004, -0.198)), "a sliver");
        assert!(near(rise(-0.2, 0.2, 0.5), (0.2, -0.1)));
        assert!(near(rise(-0.2, 0.2, 1.0), (0.4, 0.0)));
        assert_eq!(rise(-0.2, 0.2, 7.0), rise(-0.2, 0.2, 1.0));
        // A landfill's heap: none while it is empty, and wider and
        // higher the fuller it is, inside its walls when it is full.
        assert_eq!(mound(0.0), None);
        let (some, half, full) = (
            mound(0.01).unwrap(),
            mound(0.5).unwrap(),
            mound(1.0).unwrap(),
        );
        assert!(some.radius < half.radius && half.radius < full.radius);
        assert!(some.height < half.height && half.height < full.height);
        assert_eq!(mound(3.0), mound(1.0));
        assert!(full.radius * 1.21 < 0.38, "inside the tray's walls");
    }

    /// The fire follows the record's `burning` and nothing else: not
    /// what the store holds now, which is what the next power step may
    /// burn and not what the last one did.
    #[test]
    fn an_incinerators_fire_follows_its_records_burning() {
        let mut full = building(Model::Incinerator, "40");
        assert!(!burning(&full), "filled since the last power step");
        full.burning = Some(true);
        assert!(burning(&full));
        let mut empty = building(Model::Incinerator, "0");
        empty.burning = Some(true);
        assert!(burning(&empty), "it burned the last of it this tick");
        empty.burning = Some(false);
        assert!(!burning(&empty));
        // A bot has no such attribute.
        let mut bot = full.clone();
        (bot.model, bot.burning) = (Model::Bot, None);
        assert!(!burning(&bot));
    }

    #[test]
    fn the_clogged_and_the_fouled_marks_are_over_a_building_that_is_so() {
        let mut printer = building(Model::Printer, "10");
        assert!(!clogged(&printer) && !fouled(&printer));
        printer.clogged = Some(true);
        assert!(clogged(&printer) && !fouled(&printer));
        printer.fouled = Some(true);
        assert!(clogged(&printer) && fouled(&printer), "apart, and both");
        let mut site = printer.clone();
        site.model = Model::Site;
        assert!(!clogged(&site) && !fouled(&site));
        let mut bot = printer.clone();
        (bot.model, bot.clogged, bot.fouled) = (Model::Bot, None, None);
        assert!(!clogged(&bot) && !fouled(&bot));
    }

    #[test]
    fn the_five_marks_show_at_once_and_none_covers_another() {
        for (i, a) in Mark::ALL.iter().enumerate() {
            for b in &Mark::ALL[i + 1..] {
                let ((ax, ay), (bx, by)) = (a.offset(), b.offset());
                assert!(
                    (ax - bx).abs() >= MARK_SIDE || (ay - by).abs() >= MARK_SIDE,
                    "{a:?} over {b:?}"
                );
            }
        }
        // The three that were there stand where they stood.
        assert_eq!(Mark::Power.offset(), (0.0, 0.0));
        assert_eq!(Mark::Flooded.offset(), (0.46, 0.0));
        assert_eq!(Mark::Dry.offset(), (-0.46, 0.0));
        // Q69's two are a row over them, and no wider than they are.
        let widest = |row: f32| {
            Mark::ALL
                .iter()
                .map(|m| m.offset())
                .filter(|(_, y)| *y == row)
                .map(|(x, _)| x.abs())
                .fold(0.0, f32::max)
        };
        assert_eq!(Mark::Clogged.offset().1, Mark::Fouled.offset().1);
        assert!(Mark::Clogged.offset().1 > 0.0);
        assert!(widest(MARK_STEP) < widest(0.0));
    }

    #[test]
    fn the_inspector_says_a_tiles_waste_and_dirt() {
        let mut t = tile(&[], None, TilePos::new(0, 0));
        assert!(tile_lines(&t, 1000).is_empty(), "a clean tile");
        t.waste = num("3.5");
        assert_eq!(tile_lines(&t, 1000), ["waste: 3.5 lying here"]);
        t.waste = Num::ZERO;
        t.dirt = 250;
        assert_eq!(tile_lines(&t, 1000), ["dirt: 0.25 in its water"]);
        t.waste = num("4");
        t.dirt = 1;
        assert_eq!(
            tile_lines(&t, 1000),
            ["waste: 4 lying here", "dirt: 0.001 in its water"]
        );
    }

    #[test]
    fn the_inspector_says_a_machines_waste_and_what_it_has_done_to_it() {
        // A keeper: its store against its capacity, and nothing else.
        let landfill = building(Model::Landfill, "125.5");
        assert_eq!(
            machine_lines(&landfill, Some(num("500")), None, 1000),
            ["waste 125.5 / 500"]
        );
        // A clogged and fouled printer with dirt in its tank.
        let mut printer = building(Model::Printer, "10");
        (printer.clogged, printer.fouled, printer.dirt) = (Some(true), Some(true), 40);
        assert_eq!(
            machine_lines(&printer, Some(num("10")), Some(2000), 1000),
            [
                "waste 10 / 10",
                "clogged: no room for its waste, stopped",
                "fouled: its water is dirty, losing health",
                "dirt 0.04 in its tank"
            ]
        );
        // A model with no store for waste says nothing of one, and a
        // clean tank nothing of dirt.
        let depot = building(Model::Depot, "0");
        assert!(machine_lines(&depot, None, None, 1000).is_empty());
        let mut tank = building(Model::Tank, "0");
        assert!(machine_lines(&tank, None, Some(20_000), 1000).is_empty());
        tank.dirt = 1500;
        assert_eq!(
            machine_lines(&tank, None, Some(20_000), 1000),
            ["dirt 1.5 in its tank"]
        );
        // A purifier says which way it passes water, in and out, or
        // that it is shut — with or without the attribute on its record.
        let mut purifier = building(Model::Purifier, "2");
        assert_eq!(
            machine_lines(&purifier, Some(num("20")), Some(1000), 1000),
            ["waste 2 / 20", "passes no water"]
        );
        purifier.pouring = Some(None);
        assert_eq!(
            machine_lines(&purifier, Some(num("20")), Some(1000), 1000)[1],
            "passes no water"
        );
        purifier.pouring = Some(Some(Dir::E));
        assert_eq!(
            machine_lines(&purifier, Some(num("20")), Some(1000), 1000)[1],
            "passes water from the w to the e"
        );
        for dir in Dir::ALL {
            assert_ne!(inlet(dir), dir);
            assert_eq!(inlet(inlet(dir)), dir, "the inlet is opposite");
        }
        // A site's attributes do not matter, and a bot has none.
        let mut site = printer.clone();
        site.model = Model::Site;
        assert!(machine_lines(&site, None, None, 1000).is_empty());
        let mut bot = printer.clone();
        (bot.model, bot.clogged, bot.fouled, bot.store) = (Model::Bot, None, None, None);
        assert!(machine_lines(&bot, None, None, 1000).is_empty());
    }
}
