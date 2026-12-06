//! `build` and the tile it is given (`docs/03`, Terrain, Buildable;
//! `docs/02`, Actions; T60): a spring, a sink and a wet tile are refused
//! at the call, as a deposit and waste are, before the action begins or
//! sounds; and a building a plan would have the bot take down first
//! (Q28) stands unless the site can stand in its place.

use lang::Num;
use sim::world::{EntityId, Model, Plan};
use sim::{Command, CommandKind, Data, Map, Sim, TeamId, TilePos, bundle_of};

/// 9 by 5, origin at the centre: x in -4..=4, y in -2..=2, on ground at
/// 4 and with no water under it, so the spring brings none up. The bot
/// of these tests stands at (0, 0), with a spring west of it, a sink
/// east of it, a hollow one deep north of it and plain ground south of
/// it. The teams start in the south corners with a deposit beside each.
const MAP: &str = r#"
name = "build"
speed = 10
width = 9
height = 5
terrain = """
.........
.........
.........
.........
.o.....o.
"""
heights = """
444444444
444434444
444444444
444444444
444444444
"""
[[spring]]
at = [-1, 0]
rate = "0.05"
[[sink]]
at = [1, 0]
rate = "0.05"
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-4, -2]
[[team]]
start = [4, -2]
"#;

const T0: TeamId = TeamId(0);
const HERE: (i32, i32) = (0, 0);
const SPRING: (i32, i32) = (-1, 0);
const SINK: (i32, i32) = (1, 0);
const HOLLOW: (i32, i32) = (0, 1);
const PLAIN: (i32, i32) = (0, -1);

fn at((x, y): (i32, i32)) -> TilePos {
    TilePos::new(x, y)
}

/// A match in which nothing happens that a test did not ask for: a cap
/// of no bots, so that no printer prints one, and no damage from a
/// flood, so that a building standing in one is not lost to it.
fn sim() -> Sim {
    let mut data = Data::load().unwrap();
    data.machines.bots_per_printer = 0;
    data.world.water.flood_damage = Num::ZERO;
    let map = Map::parse(MAP, &data).unwrap();
    Sim::with_data(map, data)
}

/// Put `parts` on a tile by fiat, out of the ground water so the total
/// stands, and say the tile is disturbed.
fn pour(s: &mut Sim, tile: (i32, i32), parts: u32) {
    let w = &mut s.world;
    let idx = w.tile_index(at(tile)).unwrap();
    w.ground_water = w
        .ground_water
        .saturating_add(u64::from(w.tiles[idx].water))
        .saturating_sub(u64::from(parts));
    w.tiles[idx].water = parts;
    w.stir(idx);
}

/// Make a tile wet: the least water that counts.
fn soak(s: &mut Sim, tile: (i32, i32)) {
    let wet = s.world.data.world.water.wet;
    pour(s, tile, wet);
}

fn is_wet(s: &Sim, tile: (i32, i32)) -> bool {
    s.world.tile(at(tile)).unwrap().water >= s.world.data.world.water.wet
}

fn bot(s: &mut Sim) -> EntityId {
    s.world.place(Model::Bot, T0, at(HERE), Some("bot".into()))
}

fn building_on(s: &Sim, model: Model, tile: (i32, i32)) -> Option<EntityId> {
    s.world
        .machines
        .values()
        .find(|m| m.model == model && m.pos == at(tile))
        .map(|m| m.id)
}

/// The model the site on `tile` is to become, if a site is there.
fn site_on(s: &Sim, tile: (i32, i32)) -> Option<Model> {
    building_on(s, Model::Site, tile).and_then(|id| s.world.machines[&id].becomes)
}

/// Team 0's building plan on `tile`.
fn plan_on(s: &Sim, tile: (i32, i32)) -> Option<Plan> {
    s.world.plans(T0, at(tile)).and_then(|p| p.building.clone())
}

/// A depot of team 0's on `tile`, with the team's plan for a charger
/// there: the tile a `build('charger', ..)` takes the depot down on.
fn planned_depot(s: &mut Sim, tile: (i32, i32)) -> EntityId {
    let depot = s.world.place(Model::Depot, T0, at(tile), None);
    s.world.plans_mut(T0, at(tile)).unwrap().building = Some(Plan::Set("charger".into()));
    depot
}

/// Ticks enough for a bot to take a depot down, and some over.
fn long_enough(s: &Sim) -> u64 {
    s.world
        .data
        .model("depot")
        .deconstruct_ticks
        .saturating_add(3)
}

/// What some ticks of `bot` came to: the lines it logged, whether a
/// `"build"` sounded anywhere, and whether the bot was left in a `build`
/// at the end of any of them.
#[derive(Debug, Default, PartialEq, Eq)]
struct Outcome {
    lines: Vec<String>,
    sounded: bool,
    began: bool,
}

/// What a call refused before it began comes to.
fn refused() -> Outcome {
    Outcome {
        lines: vec!["refused".into()],
        sounded: false,
        began: false,
    }
}

/// Step `ticks` ticks, the first with `call` deployed to team 0's bots
/// if one is given: `call` once, logging `done` or `refused`, and then a
/// long wait.
fn run(s: &mut Sim, bot: EntityId, call: Option<&str>, ticks: u64) -> Outcome {
    let opening: Vec<Command> = call
        .map(|call| {
            let main = format!(
                "try:\n    {call}\n    log('done')\nexcept ValueError:\n    log('refused')\nwait(1000)\n"
            );
            let mut c = Command::new(
                0,
                T0,
                0,
                CommandKind::Deploy {
                    deployment: "bot".into(),
                    bundle: bundle_of(&main),
                },
            );
            c.tick = s.world.tick.saturating_add(1);
            c
        })
        .into_iter()
        .collect();
    let mut out = Outcome::default();
    for tick in 0..ticks {
        let report = s.step(if tick == 0 { &opening } else { &[] }, &[]);
        assert!(report.dropped.is_empty(), "dropped {:?}", report.dropped);
        let m = &s.world.machines[&bot];
        out.lines.extend(m.log.iter().map(|l| l.text.clone()));
        out.began |= m.busy() == Some("build");
        // A tick's sounds are the next tick's to hear.
        out.sounded |= s.world.sounds_prev.iter().any(|x| x.cause == "build");
    }
    out
}

/// The same call on plain ground is taken, and sounds: what the three
/// refusals below are told from.
fn the_plain_tile_is_built_on(s: &mut Sim, bot: EntityId) {
    let out = run(s, bot, Some("build('depot', 0, -1)"), 3);
    assert_eq!(out.lines, ["done"]);
    assert!(out.sounded);
    assert_eq!(site_on(s, PLAIN), Some(Model::Depot));
}

#[test]
fn build_on_a_spring_is_refused_before_it_begins() {
    let mut s = sim();
    let bot = bot(&mut s);
    // A spring and nothing else: ground, dry, bare.
    let tile = s.world.tile(at(SPRING)).unwrap();
    assert!(tile.spring.is_some() && tile.water == 0);
    assert!(!s.world.buildable(at(SPRING)));
    assert_eq!(
        run(&mut s, bot, Some("build('depot', -1, 0)"), 3),
        refused()
    );
    assert_eq!(site_on(&s, SPRING), None);
    assert_eq!(s.world.tile(at(SPRING)).unwrap().water, 0, "still dry");
    the_plain_tile_is_built_on(&mut s, bot);
}

#[test]
fn build_on_a_sink_is_refused_before_it_begins() {
    let mut s = sim();
    let bot = bot(&mut s);
    let tile = s.world.tile(at(SINK)).unwrap();
    assert!(tile.sink.is_some() && tile.water == 0);
    assert!(!s.world.buildable(at(SINK)));
    assert_eq!(run(&mut s, bot, Some("build('depot', 1, 0)"), 3), refused());
    assert_eq!(site_on(&s, SINK), None);
    the_plain_tile_is_built_on(&mut s, bot);
}

#[test]
fn build_on_a_wet_tile_is_refused_before_it_begins() {
    let mut s = sim();
    let bot = bot(&mut s);
    assert!(s.world.buildable(at(HOLLOW)));
    soak(&mut s, HOLLOW);
    assert!(!s.world.buildable(at(HOLLOW)));
    assert_eq!(run(&mut s, bot, Some("build('depot', 0, 1)"), 3), refused());
    assert_eq!(site_on(&s, HOLLOW), None);
    assert!(is_wet(&s, HOLLOW), "wet all the while");
    // The water and not the hollow: damp, the tile is built on.
    let damp = s.world.data.world.water.wet.saturating_sub(1);
    pour(&mut s, HOLLOW, damp);
    let out = run(&mut s, bot, Some("build('depot', 0, 1)"), 3);
    assert_eq!(out.lines, ["done"]);
    assert!(out.sounded);
    assert_eq!(site_on(&s, HOLLOW), Some(Model::Depot));
}

/// `build_nearest` asks the same of a tile as `build` does: of the four
/// tiles beside the bot it passes over the spring, which is the lower
/// `x`, and the wet one, and the sink.
#[test]
fn build_nearest_passes_over_a_spring_a_sink_and_a_wet_tile() {
    let mut s = sim();
    let bot = bot(&mut s);
    soak(&mut s, HOLLOW);
    let out = run(&mut s, bot, Some("build_nearest('depot')"), 3);
    assert_eq!(out.lines, ["done"]);
    assert_eq!(site_on(&s, PLAIN), Some(Model::Depot));
    for tile in [SPRING, SINK, HOLLOW] {
        assert_eq!(site_on(&s, tile), None, "{tile:?}");
    }
}

/// Q28's plan has the bot take the tile's building down first, and the
/// tile must be buildable but for that building: in a flood the call is
/// refused and the building stands, its plan with it.
#[test]
fn a_planned_tile_whose_building_stands_in_a_flood_keeps_its_building() {
    let mut s = sim();
    let bot = bot(&mut s);
    let depot = planned_depot(&mut s, HOLLOW);
    soak(&mut s, HOLLOW);
    let ticks = long_enough(&s);
    let out = run(&mut s, bot, Some("build('charger', 0, 1)"), ticks);
    assert_eq!(out, refused());
    assert!(s.world.machines.contains_key(&depot), "the depot is gone");
    assert_eq!(site_on(&s, HOLLOW), None);
    assert_eq!(plan_on(&s, HOLLOW), Some(Plan::Set("charger".into())));
    assert!(is_wet(&s, HOLLOW), "wet all the while");

    // The water gone, the same call takes the depot down and places the
    // site, as one action of the depot's `deconstruct_ticks`.
    pour(&mut s, HOLLOW, 0);
    let out = run(&mut s, bot, Some("build('charger', 0, 1)"), ticks);
    assert_eq!(out.lines, ["done"]);
    assert!(out.sounded && out.began);
    assert!(!s.world.machines.contains_key(&depot));
    assert_eq!(site_on(&s, HOLLOW), Some(Model::Charger));
    assert_eq!(plan_on(&s, HOLLOW), None, "the site consumes the plan");
}

/// A tile that floods while the action runs ends with nothing placed,
/// and with the building the bot was taking down still standing.
#[test]
fn a_planned_tile_that_floods_while_the_action_runs_keeps_its_building() {
    let mut s = sim();
    let bot = bot(&mut s);
    let depot = planned_depot(&mut s, HOLLOW);
    // Dry at the call: the action begins.
    let out = run(&mut s, bot, Some("build('charger', 0, 1)"), 2);
    assert!(out.lines.is_empty() && out.sounded && out.began);
    assert!(s.world.machines.contains_key(&depot), "not before it ends");
    soak(&mut s, HOLLOW);
    let ticks = long_enough(&s);
    let out = run(&mut s, bot, None, ticks);
    // It ran its length and came to nothing.
    assert_eq!(out.lines, ["done"]);
    assert!(is_wet(&s, HOLLOW), "wet all the while");
    assert!(s.world.machines.contains_key(&depot), "the depot is gone");
    assert_eq!(site_on(&s, HOLLOW), None);
    assert_eq!(plan_on(&s, HOLLOW), Some(Plan::Set("charger".into())));
}

/// A building that leaves the world spills the waste in its store onto
/// its tile (`docs/10`, Hauling it), and a tile that holds waste is not
/// buildable: a building that would spill is not taken down for a site
/// that could not then stand.
#[test]
fn a_planned_tile_whose_building_holds_waste_keeps_its_building() {
    let mut s = sim();
    let bot = bot(&mut s);
    let depot = planned_depot(&mut s, PLAIN);
    let two = Num::parse_literal("2").unwrap();
    let store = |s: &mut Sim, amount: Num| {
        let m = s.world.machines.get_mut(&depot).unwrap();
        m.store.insert("waste".into(), amount);
    };
    store(&mut s, two);
    let ticks = long_enough(&s);
    let out = run(&mut s, bot, Some("build('charger', 0, -1)"), ticks);
    assert_eq!(out, refused());
    assert_eq!(s.world.machines[&depot].store["waste"], two);
    assert_eq!(s.world.tile(at(PLAIN)).unwrap().waste, Num::ZERO);
    assert_eq!(plan_on(&s, PLAIN), Some(Plan::Set("charger".into())));

    // Emptied, it is taken down and the site stands.
    store(&mut s, Num::ZERO);
    let out = run(&mut s, bot, Some("build('charger', 0, -1)"), ticks);
    assert_eq!(out.lines, ["done"]);
    assert!(!s.world.machines.contains_key(&depot));
    assert_eq!(site_on(&s, PLAIN), Some(Model::Charger));
}
