//! Views of the map (`docs/07`, Views; Q70): ways of looking at it that
//! tint every tile the team knows by one thing about it, on a ramp of a
//! few steps with a key beside the map. What to draw is worked out here
//! from the team's memory as plain values, so the rules can be tested
//! without a window, as [`crate::waste`]'s are; the drawing itself is
//! `view`'s and the key's is `ui`'s.
//!
//! **A view is one entry of [`VIEWS`]**: its name, how it reads an amount
//! from a tile's memory, how the amounts on the map become the ramp's
//! ends, the ramp's colors, and what the key says. Nothing else in the
//! crate names a view: the switcher, the tools window's row, the tint,
//! the key and the palette's materials all go by the table.

use crate::view::Tuning;
use crate::waste;
use lang::Num;
use sim::TilePos;
use sim::world::{TileMemory, TileState};

/// How many strengths a tint is drawn in: a few, so that the layer needs
/// a material a step and not one a tile, as the water's murk does.
pub const STEPS: u8 = 8;

/// A color as the screen has it, and how solid: red, green, blue and
/// alpha, each from nothing to one.
pub type Rgba = [f32; 4];

/// How the amounts on the map become the ends of a view's ramp. Every
/// amount is in thousandths of the view's unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// From nothing to a fixed amount, whatever the map holds: for a
    /// strength, where one puddle drying out would otherwise set the
    /// scale for every lake.
    Fixed(u64),
    /// From nothing to the most on the map, rounded up to a round
    /// amount, and to no less than `least`: so that the worst there is
    /// stands out however bad it is, and a trace on a clean map still
    /// reads as a trace.
    Most { least: u64 },
    /// From the least on the map to the most: for a thing every tile
    /// has, such as its height.
    Span,
}

/// One view: an entry of [`VIEWS`].
pub struct View {
    /// Its name in the tools window, in the key and in the saved layout.
    pub name: &'static str,
    /// What its amounts are, as the key says after its name.
    pub unit: &'static str,
    /// What a tile holds of it as the team remembers the tile, in
    /// thousandths of the unit, or `None` for a tile that holds none
    /// and is left untinted.
    pub amount: fn(&TileMemory, &Tuning) -> Option<u64>,
    /// How the amounts on the map become the ramp's ends, which may go
    /// by a level in data.
    pub ends: fn(&Tuning) -> Ends,
    /// The ramp's color at its low end, its middle and its high end.
    pub ramp: [Rgba; 3],
    /// An amount the key marks on the ramp, and what it says of it: a
    /// level that matters, such as the one that harms a bot. In
    /// thousandths of the unit.
    pub notch: Option<fn(&Tuning) -> (u64, &'static str)>,
}

/// The views, in the order `V` steps through them after `plain`
/// (`docs/07`, Views).
pub static VIEWS: [View; 5] = [
    // A pale veil to soot: the one ramp with no color in it, so that it
    // is none of the others', thin smog reads as thin and thick as
    // dark. Its top follows the thickest smog on the map and is never
    // under twice the level that harms a bot, so that the notch at that
    // level is always on the ramp, at its middle or below, and one
    // plume, some two and a third times that level at its heart, runs
    // the whole of it.
    View {
        name: "smog",
        unit: "on a tile",
        amount: smog,
        ends: |tuning| Ends::Most {
            least: harm(tuning).saturating_mul(2),
        },
        ramp: [
            [0.93, 0.93, 0.88, 0.6],
            [0.52, 0.5, 0.47, 0.84],
            [0.09, 0.08, 0.08, 0.95],
        ],
        notch: Some(|tuning| (harm(tuning), "harms a bot at")),
    },
    // Pale shallows by way of a teal to a deep blue: lighter than the
    // water sheet at one end, darker at the other and greener between,
    // so that no depth is the sheet's own color and it reads on a lake
    // and on damp ground alike.
    View {
        name: "water",
        unit: "levels deep",
        amount: water,
        ends: |_| Ends::Most { least: 1000 },
        ramp: [
            [0.85, 1.0, 0.95, 0.62],
            [0.0, 0.68, 0.85, 0.82],
            [0.02, 0.1, 0.6, 0.94],
        ],
        notch: None,
    },
    // A warning's yellow to a dark red, which no water is and no ground.
    View {
        name: "dirt",
        unit: "waste to a level of water",
        amount: dirt,
        ends: |_| Ends::Fixed(2000),
        ramp: [
            [1.0, 0.95, 0.2, 0.75],
            [1.0, 0.45, 0.05, 0.86],
            [0.62, 0.0, 0.05, 0.95],
        ],
        notch: None,
    },
    // Pink to a deep purple: far from the heap's own mustard, from the
    // grass and from the dirt view's reds.
    View {
        name: "waste",
        unit: "lying on a tile",
        amount: lying,
        ends: |_| Ends::Most { least: 4000 },
        ramp: [
            [1.0, 0.7, 0.95, 0.75],
            [0.92, 0.15, 0.8, 0.86],
            [0.45, 0.0, 0.55, 0.95],
        ],
        notch: None,
    },
    // Dark earth in the hollows to a pale sand on the heights: the one
    // ramp that covers every tile, so it runs from dark to light and
    // not from faint to strong.
    View {
        name: "height",
        unit: "levels",
        amount: height,
        ends: |_| Ends::Span,
        ramp: [
            [0.05, 0.03, 0.08, 0.88],
            [0.72, 0.38, 0.1, 0.85],
            [1.0, 0.98, 0.85, 0.9],
        ],
        notch: None,
    },
];

/// `amount` of `per` to the unit, in thousandths of the unit, rounded up:
/// any at all is at least one, so that a trace is still tinted.
fn thousandths(amount: u128, per: u128) -> u64 {
    let n = amount.saturating_mul(1000).div_ceil(per.max(1));
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The smog on the tile (`docs/11`): a whole number, on rock as on
/// ground.
fn smog(mem: &TileMemory, _: &Tuning) -> Option<u64> {
    (mem.smog > 0).then(|| u64::from(mem.smog) * 1000)
}

/// The smog from which a bot standing in it is harmed (`docs/11`).
fn harm(tuning: &Tuning) -> u64 {
    u64::from(tuning.smog_harm) * 1000
}

/// How deep the tile's water stands, in levels.
fn water(mem: &TileMemory, tuning: &Tuning) -> Option<u64> {
    (mem.water > 0).then(|| thousandths(u128::from(mem.water), u128::from(tuning.parts)))
}

/// The dirt in the tile's water against the water holding it, in units
/// of waste to a level of water: what the murk goes by
/// ([`waste::strength`]).
fn dirt(mem: &TileMemory, tuning: &Tuning) -> Option<u64> {
    (mem.dirt > 0 && mem.water > 0).then(|| {
        let strength = waste::strength(mem.dirt, mem.water, tuning.grains, tuning.parts);
        u64::try_from(strength).unwrap_or(u64::MAX).max(1)
    })
}

/// The waste lying on the tile, in units of waste.
fn lying(mem: &TileMemory, _: &Tuning) -> Option<u64> {
    (mem.waste > Num::ZERO).then(|| {
        thousandths(
            mem.waste.raw().unsigned_abs(),
            Num::ONE.raw().unsigned_abs(),
        )
    })
}

/// The tile's height in levels: every tile has one, so every known tile
/// is tinted.
fn height(mem: &TileMemory, _: &Tuning) -> Option<u64> {
    Some(u64::from(mem.height.level()) * 1000)
}

/// The name of the view that tints nothing, where a match starts.
pub const PLAIN: &str = "plain";

/// The view in use: `plain`, or one of [`VIEWS`]. The renderer's own
/// state (`docs/07`): no part of the match, and it sends no command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown(Option<usize>);

impl Shown {
    pub const PLAIN: Shown = Shown(None);

    /// Every view in the order `V` steps through them, `plain` first.
    pub fn all() -> impl Iterator<Item = Shown> {
        std::iter::once(Shown::PLAIN).chain((0..VIEWS.len()).map(|i| Shown(Some(i))))
    }

    /// The view `V` steps to from this one: the next of the table, and
    /// `plain` again after the last.
    pub fn next(self) -> Shown {
        let next = self.0.map_or(0, |i| i + 1);
        Shown((next < VIEWS.len()).then_some(next))
    }

    /// The view of a name, as the layout keeps it; `plain` for a name no
    /// view has, such as one a later version added.
    pub fn named(name: &str) -> Shown {
        Shown(VIEWS.iter().position(|v| v.name == name))
    }

    pub fn name(self) -> &'static str {
        self.view().map_or(PLAIN, |v| v.name)
    }

    /// The table's entry, or `None` for `plain`.
    pub fn view(self) -> Option<&'static View> {
        self.0.and_then(|i| VIEWS.get(i))
    }

    /// Where the entry is in the table, which the palette's materials go
    /// by.
    pub fn index(self) -> Option<usize> {
        self.0.filter(|i| *i < VIEWS.len())
    }
}

/// A round amount no less than `n`: one, one and a half, two, three,
/// four, five, six or eight of a power of ten. The top of a ramp that
/// follows the map, so that neither the key nor every tile's step
/// changes with each part of water that moves.
pub fn round_up(n: u64) -> u64 {
    let mut scale: u64 = 1;
    loop {
        for tenths in [10, 15, 20, 30, 40, 50, 60, 80] {
            let round = tenths * scale / 10;
            if round >= n {
                return round;
            }
        }
        if scale > u64::MAX / 1000 {
            return n;
        }
        scale *= 10;
    }
}

/// The ends of a ramp for the amounts the map holds: its low end and its
/// high, in thousandths of the view's unit.
pub fn ends(ends: Ends, amounts: impl IntoIterator<Item = u64>) -> (u64, u64) {
    let mut span: Option<(u64, u64)> = None;
    for a in amounts {
        span = Some(span.map_or((a, a), |(low, high)| (low.min(a), high.max(a))));
    }
    match ends {
        Ends::Fixed(top) => (0, top),
        Ends::Most { least } => (0, round_up(span.map_or(0, |s| s.1).max(least))),
        Ends::Span => span.unwrap_or((0, 0)),
    }
}

/// Which step of the ramp an amount is drawn in, from the first to
/// [`STEPS`]: the first for the low end and for any amount at all, the
/// last for the high end and for whatever is past it.
pub fn step(amount: u64, (low, high): (u64, u64)) -> u8 {
    if high <= low {
        return 1;
    }
    let over = u128::from(amount.clamp(low, high) - low);
    let step = (over * u128::from(STEPS)).div_ceil(u128::from(high - low));
    (step as u8).clamp(1, STEPS)
}

/// A tile's tint: the step of the ramp it is drawn in, and whether the
/// team only remembers the tile, which is drawn dimmed as a remembered
/// tile is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    pub step: u8,
    pub remembered: bool,
}

/// How many meshes the tint layer needs ([`Tint::quad`]).
pub const QUADS: usize = 2 * STEPS as usize;

impl Tint {
    /// Which of the layer's [`QUADS`] meshes the tint is drawn with: one
    /// for each step, and another for each step remembered. Two tints
    /// can cover each other on the screen, where a tile stands above
    /// another, and two see-through meshes that do must not share a mesh
    /// unless they share a material too (`crates/render/CLAUDE.md`). So
    /// a mesh is shared only by tints of one step and one state, which
    /// are one material and blend the same in either order.
    pub fn quad(self) -> usize {
        let step = usize::from(self.step.clamp(1, STEPS)) - 1;
        step + if self.remembered {
            usize::from(STEPS)
        } else {
            0
        }
    }
}

/// A view of the map as the team knows it: the ramp's ends, and the tint
/// of every tile that has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub ends: (u64, u64),
    pub tints: Vec<(TilePos, Tint)>,
}

/// Read a view off the team's memory (`docs/07`, Views). A tile the team
/// has never seen has no tint and no say in the ramp's ends; a tile that
/// holds none of the thing has no tint; a remembered tile is tinted by
/// what the team last saw there.
pub fn read<'a>(
    view: &View,
    tiles: impl IntoIterator<Item = (TilePos, &'a TileMemory)>,
    tuning: &Tuning,
) -> Reading {
    let held: Vec<(TilePos, u64, bool)> = tiles
        .into_iter()
        .filter(|(_, mem)| mem.state != TileState::Unknown)
        .filter_map(|(p, mem)| {
            (view.amount)(mem, tuning).map(|a| (p, a, mem.state == TileState::Remembered))
        })
        .collect();
    let ends = ends((view.ends)(tuning), held.iter().map(|h| h.1));
    let tints = held
        .into_iter()
        .map(|(p, amount, remembered)| {
            let step = step(amount, ends);
            (p, Tint { step, remembered })
        })
        .collect();
    Reading { ends, tints }
}

/// The ramp's color at a step, from its low end at the first to its high
/// end at the last, by way of its middle.
pub fn color(view: &View, step: u8) -> Rgba {
    let at = f32::from(step.clamp(1, STEPS) - 1) / f32::from(STEPS - 1);
    let (from, to, t) = if at < 0.5 {
        (view.ramp[0], view.ramp[1], at * 2.0)
    } else {
        (view.ramp[1], view.ramp[2], at * 2.0 - 1.0)
    };
    std::array::from_fn(|i| from[i] * (1.0 - t) + to[i] * t)
}

/// An amount in thousandths as the inspector writes one: exactly, and
/// with no more places than it needs.
pub fn decimal(thousandths: u64) -> String {
    let (whole, rest) = (thousandths / 1000, thousandths % 1000);
    if rest == 0 {
        return whole.to_string();
    }
    let places = format!("{rest:03}");
    format!("{whole}.{}", places.trim_end_matches('0'))
}

/// The key beside the map (`docs/07`, Views): the view's name and what
/// its amounts are, the amounts at the ramp's two ends, and where on the
/// ramp its notch is, from nothing at the low end to one at the high,
/// with what it marks.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub title: String,
    pub low: String,
    pub high: String,
    pub notch: Option<(f32, String)>,
}

pub fn key(view: &View, (low, high): (u64, u64), tuning: &Tuning) -> Key {
    let notch = view.notch.map(|notch| {
        let (at, label) = notch(tuning);
        let along = if high > low {
            (at.clamp(low, high) - low) as f32 / (high - low) as f32
        } else {
            0.0
        };
        (along, format!("{label} {}", decimal(at)))
    });
    Key {
        title: format!("{} — {}", view.name, view.unit),
        low: decimal(low),
        high: decimal(high),
        notch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `docs/07`, Views: the doc's table has a row for `plain` and for
    /// each entry of [`VIEWS`], and no other. The table is prose kept by
    /// hand between `rows:views` marks, as the sim's are
    /// (`crates/sim/tests/spec_tables.rs`); the renderer checks its own,
    /// since nothing may depend on this crate.
    #[test]
    fn the_docs_table_of_views_has_a_row_for_each() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/07-interface/map.md"
        );
        let text = std::fs::read_to_string(path).expect("docs/07-interface/map.md");
        let body = text
            .split("<!-- rows:views -->")
            .nth(1)
            .and_then(|rest| rest.split("<!-- /rows:views -->").next())
            .expect("docs/07-interface/map.md has the `rows:views` marks");
        let mut has: Vec<&str> = body
            .lines()
            .filter(|l| l.starts_with('|'))
            .skip(2)
            .filter_map(|l| l.split('`').nth(1))
            .collect();
        let mut want: Vec<&str> = std::iter::once("plain")
            .chain(VIEWS.iter().map(|view| view.name))
            .collect();
        has.sort_unstable();
        want.sort_unstable();
        assert_eq!(
            has, want,
            "docs/07-interface/map.md: the table of views has not a row for each view there is"
        );
    }
    use crate::power::tests::tile;
    use sim::map::Height;

    /// The data's tuning, at a thousand parts to a level, a thousand
    /// grains to a unit of waste and smog that harms from sixty,
    /// whatever the data says.
    fn tuning() -> Tuning {
        Tuning {
            parts: 1000,
            grains: 1000,
            smog_harm: 60,
            ..Tuning::load()
        }
    }

    fn num(text: &str) -> Num {
        Num::parse_num_str(text).unwrap()
    }

    fn named(name: &str) -> &'static View {
        Shown::named(name).view().unwrap()
    }

    /// A tile the team sees, at `(x, 0)`, as `set` leaves it.
    fn at(x: i32, set: impl FnOnce(&mut TileMemory)) -> (TilePos, TileMemory) {
        let p = TilePos::new(x, 0);
        let mut mem = tile(&[], None, p);
        set(&mut mem);
        (p, mem)
    }

    fn reading(view: &View, tiles: &[(TilePos, TileMemory)]) -> Reading {
        read(view, tiles.iter().map(|(p, m)| (*p, m)), &tuning())
    }

    /// The tint of the tile at `(x, 0)`, if it has one.
    fn tint_at(r: &Reading, x: i32) -> Option<Tint> {
        r.tints
            .iter()
            .find(|(p, _)| *p == TilePos::new(x, 0))
            .map(|(_, t)| *t)
    }

    #[test]
    fn v_steps_through_the_views_in_the_docs_order_and_wraps() {
        let mut names = Vec::new();
        let mut shown = Shown::default();
        assert_eq!(shown, Shown::PLAIN, "a match starts on plain");
        loop {
            names.push(shown.name());
            shown = shown.next();
            if shown == Shown::PLAIN {
                break;
            }
        }
        // `docs/07`'s table, in its order.
        assert_eq!(names, ["plain", "smog", "water", "dirt", "waste", "height"]);
        // The tools window lists them in the same order.
        let listed: Vec<&str> = Shown::all().map(Shown::name).collect();
        assert_eq!(listed, names);
        // Only plain has no entry, and each entry is its own index.
        assert!(Shown::PLAIN.view().is_none() && Shown::PLAIN.index().is_none());
        for (i, shown) in Shown::all().skip(1).enumerate() {
            assert_eq!(shown.index(), Some(i));
            assert_eq!(shown.view().unwrap().name, VIEWS[i].name);
        }
    }

    #[test]
    fn a_view_is_kept_by_its_name_and_an_unknown_name_is_plain() {
        for shown in Shown::all() {
            assert_eq!(Shown::named(shown.name()), shown);
        }
        assert_eq!(Shown::named(""), Shown::PLAIN);
        assert_eq!(Shown::named("no such view"), Shown::PLAIN);
        // No two views share a name, and none is called plain.
        for (i, a) in VIEWS.iter().enumerate() {
            assert_ne!(a.name, PLAIN);
            assert!(VIEWS[i + 1..].iter().all(|b| b.name != a.name));
        }
    }

    #[test]
    fn an_amount_is_drawn_in_a_step_of_the_ramp() {
        let ends = (0, 8000);
        // Any amount at all is the first step, and each eighth of the
        // way is a step further, its own top included.
        assert_eq!(step(1, ends), 1);
        assert_eq!(step(1000, ends), 1);
        assert_eq!(step(1001, ends), 2);
        assert_eq!(step(4000, ends), 4);
        assert_eq!(step(7001, ends), 8);
        assert_eq!(step(8000, ends), STEPS);
        assert_eq!(step(u64::MAX, ends), STEPS, "never past the last");
        assert!((1..9000).all(|a| step(a, ends) <= step(a + 1, ends)));
        // A ramp that begins above nothing: its low end is the first
        // step and its high end the last, and what is under it or over
        // it is held to them.
        let span = (2000, 5000);
        assert_eq!(step(2000, span), 1);
        assert_eq!(step(3000, span), 3);
        assert_eq!(step(4000, span), 6);
        assert_eq!(step(5000, span), STEPS);
        assert_eq!(step(0, span), 1);
        assert_eq!(step(9000, span), STEPS);
        // A ramp with no length is one step.
        assert_eq!(step(3000, (3000, 3000)), 1);
        assert_eq!(step(3000, (5000, 2000)), 1);
    }

    #[test]
    fn a_ramps_ends_are_fixed_or_follow_the_map() {
        // A fixed top is the same whatever the map holds.
        assert_eq!(ends(Ends::Fixed(2000), []), (0, 2000));
        assert_eq!(ends(Ends::Fixed(2000), [5, 90_000]), (0, 2000));
        // The most on the map, and no less than the least top: a trace
        // on a clean map is far down the ramp.
        let most = Ends::Most { least: 1000 };
        assert_eq!(ends(most, []), (0, 1000));
        assert_eq!(ends(most, [3, 40]), (0, 1000));
        assert_eq!(ends(most, [3, 1000]), (0, 1000));
        // Past that it follows the map, rounded up to a round amount.
        assert_eq!(ends(most, [3, 1001]), (0, 1500));
        assert_eq!(ends(most, [2537, 12]), (0, 3000));
        assert_eq!(ends(most, [470_000]), (0, 500_000));
        // From the least to the most, exactly; nothing for no tiles.
        assert_eq!(ends(Ends::Span, [3000, 1000, 5000]), (1000, 5000));
        assert_eq!(ends(Ends::Span, [4000]), (4000, 4000));
        assert_eq!(ends(Ends::Span, []), (0, 0));
    }

    #[test]
    fn a_round_amount_is_never_less_and_never_twice_as_much() {
        assert_eq!(round_up(0), 1);
        assert_eq!(round_up(1), 1);
        assert_eq!(round_up(7), 8);
        assert_eq!(round_up(9), 10);
        assert_eq!(round_up(11), 15);
        assert_eq!(round_up(1500), 1500);
        assert_eq!(round_up(1501), 2000);
        assert_eq!(round_up(8001), 10_000);
        for n in (1..5000).chain([123_456, 99_999_999]) {
            let round = round_up(n);
            assert!(round >= n && round < n * 2, "{n} to {round}");
        }
        assert_eq!(round_up(u64::MAX), u64::MAX, "and never overflows");
    }

    #[test]
    fn smog_is_tinted_by_how_much_is_on_the_tile_rock_and_ground_alike() {
        let view = named("smog");
        let air = |x, smog| at(x, move |m| m.smog = smog);
        // One plume as the shipped numbers leave it (`docs/11`): its
        // heart, the tiles beside it, its corners, and thinner out.
        let plume = [
            air(0, 137),
            air(1, 108),
            air(2, 67),
            air(3, 45),
            air(4, 31),
            air(5, 9),
            air(6, 0),
        ];
        let r = reading(view, &plume);
        // The thickest on the map, rounded up.
        assert_eq!(r.ends, (0, 150_000));
        let steps: Vec<u8> = (0..6).map(|x| tint_at(&r, x).unwrap().step).collect();
        assert_eq!(steps, [8, 6, 4, 3, 2, 1], "one plume runs the whole ramp");
        assert_eq!(tint_at(&r, 6), None, "clean air is left untinted");
        // Thin smog alone: the top is still twice the level that harms,
        // rounded up as any top is, and it reads as the little it is.
        let r = reading(view, &plume[4..]);
        assert_eq!(r.ends, (0, 150_000));
        assert_eq!(tint_at(&r, 4).unwrap().step, 2);
        assert_eq!(tint_at(&r, 5).unwrap().step, 1);
        // Plumes that meet: the top follows the thickest.
        let r = reading(view, &[air(0, 410), air(1, 137)]);
        assert_eq!(r.ends, (0, 500_000));
        // Rock holds smog as ground does, and is tinted as ground is.
        let mut rock = air(0, 67);
        rock.1.terrain = sim::map::Terrain::Rock;
        let r = reading(view, &[rock, air(1, 67)]);
        assert_eq!(tint_at(&r, 0), tint_at(&r, 1));
        assert!(tint_at(&r, 0).is_some());
    }

    /// The level that harms a bot is marked on the smog view's key, and
    /// is on the ramp whatever the map holds and whatever the data says.
    #[test]
    fn the_smog_views_key_marks_the_level_that_harms_a_bot() {
        let view = named("smog");
        let t = tuning();
        let air = |x, smog| at(x, move |m| m.smog = smog);
        for most in [0, 1, 59, 60, 137, 500, 40_000] {
            let r = reading(view, &[air(0, most)]);
            assert!(r.ends.1 >= 120_000, "never under twice the level");
            let k = key(view, r.ends, &t);
            let (along, label) = k.notch.unwrap();
            assert_eq!(label, "harms a bot at 60");
            assert!(along > 0.0 && along <= 0.5, "{most}: at {along}");
            // The notch is where the ramp's steps say it is: a tile at
            // the level is drawn in the step the notch stands in.
            let step = step(60_000, r.ends);
            let (from, to) = (f32::from(step - 1) / 8.0, f32::from(step) / 8.0);
            assert!(along > from && along <= to, "{most}: step {step}");
        }
        let one = key(view, (0, 150_000), &t);
        assert_eq!(one.title, "smog — on a tile");
        assert_eq!((one.low.as_str(), one.high.as_str()), ("0", "150"));
        assert_eq!(one.notch.unwrap().0, 0.4);
        // Another level in data moves the notch and the least top.
        let strict = Tuning {
            smog_harm: 10,
            ..tuning()
        };
        let r = read(view, [], &strict);
        assert_eq!(r.ends, (0, 20_000));
        assert_eq!(
            key(view, r.ends, &strict).notch.unwrap().1,
            "harms a bot at 10"
        );
    }

    #[test]
    fn water_is_tinted_by_how_deep_it_stands() {
        let view = named("water");
        let tiles = [
            at(0, |_| {}),
            at(1, |m| m.water = 5),
            at(2, |m| m.water = 1250),
            at(3, |m| m.water = 2400),
        ];
        let r = reading(view, &tiles);
        // The deepest known, 2.4 levels, rounded up.
        assert_eq!(r.ends, (0, 3000));
        assert_eq!(tint_at(&r, 0), None, "dry ground is left untinted");
        assert_eq!(tint_at(&r, 1).unwrap().step, 1, "a film is still seen");
        assert_eq!(tint_at(&r, 2).unwrap().step, 4);
        assert_eq!(tint_at(&r, 3).unwrap().step, 7);
        // A map with no more than puddles: the top is a level, and they
        // read as the little they are.
        let r = reading(view, &tiles[..2]);
        assert_eq!(r.ends, (0, 1000));
        assert_eq!(tint_at(&r, 1).unwrap().step, 1);
        // Other parts to a level count the same water the same.
        let coarse = Tuning {
            parts: 100,
            ..tuning()
        };
        let mem = at(0, |m| m.water = 125).1;
        assert_eq!((view.amount)(&mem, &coarse), Some(1250));
    }

    #[test]
    fn dirt_is_tinted_by_its_strength_in_the_water_holding_it() {
        let view = named("dirt");
        let dirty = |x, dirt, water| {
            at(x, move |m| {
                m.dirt = dirt;
                m.water = water;
            })
        };
        let tiles = [
            dirty(0, 0, 1500),
            dirty(1, 1, 1500),
            dirty(2, 500, 1000),
            dirty(3, 500, 250),
            dirty(4, 500, 5000),
            // A drying puddle: all but no water, and a great strength.
            dirty(5, 400, 2),
        ];
        let r = reading(view, &tiles);
        // The top is fixed: the puddle does not set the scale.
        assert_eq!(r.ends, (0, 2000));
        assert_eq!(tint_at(&r, 0), None, "clean water is left untinted");
        assert_eq!(tint_at(&r, 1).unwrap().step, 1, "any dirt at all is seen");
        assert_eq!(tint_at(&r, 2).unwrap().step, 2, "half a unit to a level");
        assert_eq!(tint_at(&r, 3).unwrap().step, STEPS, "the same in a puddle");
        assert_eq!(tint_at(&r, 4).unwrap().step, 1, "and in a deep lake");
        assert_eq!(tint_at(&r, 5).unwrap().step, STEPS);
        // The murk and the view go by one strength.
        let mem = &tiles[2].1;
        assert_eq!((view.amount)(mem, &tuning()), Some(500));
        assert_eq!(waste::strength(mem.dirt, mem.water, 1000, 1000), 500);
        // Dry ground holds no dirt to show.
        assert_eq!((view.amount)(&dirty(0, 9, 0).1, &tuning()), None);
    }

    #[test]
    fn waste_is_tinted_by_the_amount_lying_on_the_tile() {
        let view = named("waste");
        let heap = |x, amount: &'static str| at(x, move |m| m.waste = num(amount));
        // A clean map but for one bot's dump: the top is a bot's load.
        let tiles = [heap(0, "0"), heap(1, "0.0000001"), heap(2, "4")];
        let r = reading(view, &tiles);
        assert_eq!(r.ends, (0, 4000));
        assert_eq!(tint_at(&r, 0), None, "a clean tile is left untinted");
        assert_eq!(tint_at(&r, 1).unwrap().step, 1, "a crumb is still seen");
        assert_eq!(tint_at(&r, 2).unwrap().step, STEPS);
        // A fouled one: the top follows the worst heap, and the dump
        // that was the worst is far down the ramp, and still tinted.
        let tiles = [heap(0, "0"), heap(2, "4"), heap(3, "470"), heap(4, "250.5")];
        let r = reading(view, &tiles);
        assert_eq!(r.ends, (0, 500_000));
        assert_eq!(tint_at(&r, 0), None);
        assert_eq!(tint_at(&r, 2).unwrap().step, 1);
        assert_eq!(tint_at(&r, 3).unwrap().step, STEPS);
        assert_eq!(tint_at(&r, 4).unwrap().step, 5);
        assert_eq!((view.amount)(&tiles[3].1, &tuning()), Some(250_500));
    }

    #[test]
    fn height_tints_every_known_tile_from_the_lowest_known() {
        let view = named("height");
        let high = |x, level| at(x, move |m| m.height = Height::new(level, 9).unwrap());
        let tiles = [high(0, 2), high(1, 3), high(2, 5), high(3, 2)];
        let r = reading(view, &tiles);
        // The lowest height known is the low end, and not nothing.
        assert_eq!(r.ends, (2000, 5000));
        let steps: Vec<u8> = (0..4).map(|x| tint_at(&r, x).unwrap().step).collect();
        assert_eq!(steps, [1, 3, STEPS, 1], "the lowest is tinted too");
        // A flat map is one step, and still tinted.
        let r = reading(view, &[high(0, 4), high(1, 4)]);
        assert_eq!(r.ends, (4000, 4000));
        assert_eq!(r.tints.len(), 2);
        assert!(r.tints.iter().all(|(_, t)| t.step == 1));
    }

    #[test]
    fn a_remembered_tile_is_dimmed_and_an_unknown_one_is_bare() {
        for view in &VIEWS {
            let held = |x, state| {
                at(x, move |m| {
                    m.state = state;
                    m.height = Height::new(3, 9).unwrap();
                    (m.water, m.dirt, m.waste, m.smog) = (800, 300, num("3"), 45);
                })
            };
            let tiles = [
                held(0, TileState::Visible),
                held(1, TileState::Remembered),
                held(2, TileState::Unknown),
            ];
            let r = reading(view, &tiles);
            let (seen, kept) = (tint_at(&r, 0).unwrap(), tint_at(&r, 1).unwrap());
            // What the team last saw, at the step it would be in sight,
            // and dimmed.
            assert!(!seen.remembered && kept.remembered, "{}", view.name);
            assert_eq!(seen.step, kept.step, "{}", view.name);
            assert_ne!(seen.quad(), kept.quad(), "a mesh of its own");
            assert_eq!(tint_at(&r, 2), None, "{}: never seen", view.name);
            assert_eq!(r.tints.len(), 2);
        }
        // A tile never seen has no say in the ramp's ends either.
        let view = named("height");
        let tiles = [
            at(0, |m| m.height = Height::new(4, 9).unwrap()),
            at(1, |m| {
                m.state = TileState::Unknown;
                m.height = Height::new(9, 9).unwrap();
            }),
        ];
        assert_eq!(reading(view, &tiles).ends, (4000, 4000));
        let tiles = [at(0, |m| {
            m.state = TileState::Unknown;
            m.water = 7000;
        })];
        let r = reading(named("water"), &tiles);
        assert_eq!((r.ends, r.tints.len()), ((0, 1000), 0));
    }

    /// The see-through mesh rule (`crates/render/CLAUDE.md`): tints that
    /// differ in step or in being remembered are different materials,
    /// and so are drawn with different meshes.
    #[test]
    fn two_tints_share_a_mesh_only_when_they_are_one_material() {
        let mut quads = std::collections::BTreeSet::new();
        for remembered in [false, true] {
            for step in 1..=STEPS {
                let quad = Tint { step, remembered }.quad();
                assert!(quad < QUADS);
                assert!(quads.insert(quad), "step {step} shares a mesh");
            }
        }
        assert_eq!(quads.len(), QUADS);
        // A step out of range is held to the ramp.
        let past = Tint {
            step: 200,
            remembered: false,
        };
        assert_eq!(past.quad(), usize::from(STEPS) - 1);
    }

    #[test]
    fn a_ramp_runs_from_its_low_color_to_its_high_a_step_at_a_time() {
        for view in &VIEWS {
            assert_eq!(color(view, 1), view.ramp[0], "{}", view.name);
            assert_eq!(color(view, STEPS), view.ramp[2], "{}", view.name);
            assert_eq!(color(view, 99), view.ramp[2], "held to the last");
            // Every step is a color of its own, far enough from the
            // last to tell them apart on the key.
            for s in 1..STEPS {
                let (a, b) = (color(view, s), color(view, s + 1));
                let apart: f32 = (0..4).map(|i| (a[i] - b[i]).abs()).sum();
                assert!(apart > 0.12, "{}: steps {s} and {}", view.name, s + 1);
            }
            // See-through at every step, and never so faint as to be
            // missed.
            for s in 1..=STEPS {
                let alpha = color(view, s)[3];
                assert!((0.45..1.0).contains(&alpha), "{}: {alpha}", view.name);
            }
        }
        // No two views have a ramp that could be taken for the other's:
        // their strongest colors are far apart.
        for (i, a) in VIEWS.iter().enumerate() {
            for b in &VIEWS[i + 1..] {
                let apart: f32 = (0..3).map(|c| (a.ramp[2][c] - b.ramp[2][c]).abs()).sum();
                assert!(apart > 0.4, "{} and {}", a.name, b.name);
            }
        }
    }

    #[test]
    fn the_key_names_the_view_and_the_amounts_at_its_ends() {
        let t = tuning();
        assert_eq!(
            key(named("water"), (0, 2500), &t),
            Key {
                title: "water — levels deep".into(),
                low: "0".into(),
                high: "2.5".into(),
                notch: None,
            }
        );
        let dirt = key(named("dirt"), (0, 2000), &t);
        assert_eq!(dirt.title, "dirt — waste to a level of water");
        assert_eq!((dirt.low.as_str(), dirt.high.as_str()), ("0", "2"));
        let waste = key(named("waste"), (0, 4000), &t);
        assert_eq!(waste.title, "waste — lying on a tile");
        assert_eq!((waste.low.as_str(), waste.high.as_str()), ("0", "4"));
        let height = key(named("height"), (2000, 5000), &t);
        assert_eq!(height.title, "height — levels");
        assert_eq!((height.low.as_str(), height.high.as_str()), ("2", "5"));
        // Amounts as the inspector writes them: exactly, with no more
        // places than they need.
        assert_eq!(decimal(0), "0");
        assert_eq!(decimal(2), "0.002");
        assert_eq!(decimal(250), "0.25");
        assert_eq!(decimal(1250), "1.25");
        assert_eq!(decimal(20_000), "20");
        assert_eq!(decimal(470_100), "470.1");
    }

    /// A view may mark a level on its key, as `smog` does the level that
    /// harms a bot: the key says the level and where on the ramp it is.
    #[test]
    fn the_key_marks_a_views_notch_on_the_ramp() {
        let marked = View {
            name: "marked",
            unit: "units",
            amount: |_, _| None,
            ends: |_| Ends::Most { least: 1000 },
            ramp: VIEWS[0].ramp,
            notch: Some(|tuning| (u64::from(tuning.parts) / 2, "harms a bot at")),
        };
        let t = tuning();
        let k = key(&marked, (0, 2000), &t);
        assert_eq!(k.notch, Some((0.25, "harms a bot at 0.5".to_string())));
        // Held to the ramp where the level is off it.
        let k = key(&marked, (0, 250), &t);
        assert_eq!(k.notch.unwrap().0, 1.0);
        let k = key(&marked, (3000, 3000), &t);
        assert_eq!(k.notch.unwrap().0, 0.0);
    }
}
