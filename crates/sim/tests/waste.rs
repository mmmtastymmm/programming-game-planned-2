//! Waste (`docs/10`; Q69): the foundation the feature is built on, and
//! none of its behaviour yet — the four models and their rows, the new
//! attributes of a tile and of a machine, where a program reads them and
//! where the state hash does, a clogged building being a stopped one, the
//! waste step clearing `clogged` once a tick, and `dump` registered and
//! inert. T52 and T53 add a rule a test as they build the rules.

use lang::Num;
use sim::world::{DEPLOYMENTS, EntityId, Model, TileState};
use sim::{Command, CommandKind, Data, Map, Sim, TeamId, TilePos, bundle_of};

/// 15 by 9, origin at the centre: x in -7..=7, y in -4..=4, all ground at
/// one height and no water. The teams start in the south corners with a
/// deposit beside each.
const MAP: &str = r#"
name = "waste"
speed = 10
width = 15
height = 9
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
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-7, -4]
[[team]]
start = [7, -4]
"#;

const T0: TeamId = TeamId(0);
const T1: TeamId = TeamId(1);

fn sim() -> Sim {
    let data = Data::load().unwrap();
    let map = Map::parse(MAP, &data).unwrap();
    Sim::with_data(map, data)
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

fn machine_mut(s: &mut Sim, id: EntityId) -> &mut sim::world::Machine {
    s.world.machines.get_mut(&id).unwrap()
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
    run_all(s, opening, n)
        .into_iter()
        .filter(|(who, _)| *who == id)
        .map(|(_, text)| text)
        .collect()
}

/// [`run`], for every machine: its lines as `(id, text)`.
fn run_all(s: &mut Sim, opening: Vec<Command>, n: u64) -> Vec<(EntityId, String)> {
    let mut cmds = opening;
    for (seq, c) in (0u32..).zip(cmds.iter_mut()) {
        c.seq = seq;
        c.tick = s.world.tick.saturating_add(1);
    }
    let mut lines = Vec::new();
    for tick in 0..n {
        let report = s.step(if tick == 0 { &cmds } else { &[] }, &[]);
        assert!(report.dropped.is_empty(), "dropped {:?}", report.dropped);
        for m in s.world.machines.values() {
            lines.extend(m.log.iter().map(|l| (m.id, l.text.clone())));
        }
    }
    lines
}

/// `docs/10`, Waste, the resource, and The four buildings: each of the
/// four is placed with the store for waste its row gives, unclogged,
/// unfouled and its tank's water clean; an incinerator and a purifier
/// run a deployment and a landfill and a composter run none; and waste
/// is a kind every load and every store holds.
#[test]
fn the_four_models_are_placed_with_their_stores_and_deployments() {
    let mut s = sim();
    for (model, x, store, deployment) in [
        (Model::Landfill, -4, "500", None),
        (Model::Composter, -2, "40", None),
        (Model::Incinerator, 0, "40", Some("incinerator")),
        (Model::Purifier, 2, "20", Some("purifier")),
    ] {
        assert_eq!(Model::from_name(model.name()), Some(model));
        assert!(model.buildable(), "{}", model.name());
        assert_eq!(model.deployment(), deployment, "{}", model.name());
        assert_eq!(
            deployment.is_some(),
            DEPLOYMENTS.contains(&model.name()),
            "{}",
            model.name()
        );
        let id = place(&mut s, model, T0, at(x, 0));
        let m = &s.world.machines[&id];
        assert_eq!(m.store_capacity["waste"], num(store), "{}", model.name());
        assert_eq!(m.store["waste"], Num::ZERO);
        assert_eq!(m.program.is_some(), deployment.is_some());
        assert_eq!((m.clogged, m.fouled, m.dirt), (false, false, 0));
        assert!(!m.is_clogged() && !m.is_stopped());
    }
    // The four stand after the aqueduct and before the site.
    let names: Vec<&str> = Model::ALL.iter().map(|m| m.name()).collect();
    assert_eq!(
        names[names.len().saturating_sub(6)..],
        [
            "aqueduct",
            "landfill",
            "composter",
            "incinerator",
            "purifier",
            "site"
        ]
    );
    // A printer has a small store for it, a depot none, and a bot carries
    // it as it carries earth.
    let printer = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Printer)
        .unwrap();
    assert_eq!(printer.store_capacity["waste"], num("10"));
    let depot = place(&mut s, Model::Depot, T0, at(4, 0));
    assert_eq!(s.world.machines[&depot].store_capacity["waste"], Num::ZERO);
    let bot = place(&mut s, Model::Bot, T0, at(6, 0));
    assert_eq!(s.world.machines[&bot].load["waste"], Num::ZERO);
    // And a tile holds none of either from a map.
    assert!(
        s.world
            .tiles
            .iter()
            .all(|t| t.waste == Num::ZERO && t.dirt == 0)
    );
}

/// `docs/10`, Making it, and a clogged building: a clogged building is
/// stopped as a dark one is, the three being apart; `clogged` holds
/// until the next waste step, which clears it on every team's buildings.
/// Nothing sets it yet, so here it is set by fiat.
#[test]
fn a_clogged_building_is_stopped_until_the_next_waste_step() {
    let mut s = sim();
    let depot = place(&mut s, Model::Depot, T0, at(0, 0));
    let theirs = place(&mut s, Model::Depot, T1, at(2, 0));
    let bot = place(&mut s, Model::Bot, T0, at(0, 2));
    let site = place(&mut s, Model::Site, T0, at(4, 0));
    for id in [depot, theirs, bot, site] {
        machine_mut(&mut s, id).clogged = true;
    }
    let m = &s.world.machines[&depot];
    assert!(m.powered && m.watered, "neither dark nor dry");
    assert!(m.is_clogged() && m.is_stopped());
    assert!(!m.is_dark() && !m.is_dry());
    // Only a building is ever clogged: not a bot, and not a site.
    assert!(!s.world.machines[&bot].is_clogged());
    assert!(!s.world.machines[&site].is_clogged());
    assert!(!s.world.machines[&bot].is_stopped());
    s.step(&[], &[]);
    for id in [depot, theirs] {
        let m = &s.world.machines[&id];
        assert!(!m.clogged && !m.is_stopped(), "{}", m.name);
    }
}

/// `docs/10`, What a program reads: a tile's `waste`, and its `dirt` in
/// units of waste, as the team sees them and as it last saw them; a
/// machine's load or store with `waste` among the kinds; a building's
/// `clogged` and `fouled`, absent on a bot; and every machine's `dirt`,
/// in units of waste.
#[test]
fn a_program_reads_waste_dirt_clogged_and_fouled() {
    let mut s = sim();
    let depot = place(&mut s, Model::Depot, T0, at(-6, -3));
    let bot = place(&mut s, Model::Bot, T0, at(-5, -4));
    // A tile beside the printer, in its sight, and one far from anything.
    let (near, far) = (at(-7, -3), at(0, 3));
    for p in [near, far] {
        let idx = s.world.tile_index(p).unwrap();
        s.world.tiles[idx].waste = num("1.5");
        s.world.tiles[idx].dirt = 250;
    }
    machine_mut(&mut s, depot).dirt = 500;
    machine_mut(&mut s, depot).fouled = true;
    let bot_program = "m = me()\nlog(m.dirt, m.load['waste'])\ntry:\n    log(m.clogged)\nexcept AttributeError:\n    log('no clogged')\ntry:\n    log(m.fouled)\nexcept AttributeError:\n    log('no fouled')\nt = tile(-7, -3)\nlog(t.state, t.waste, t.dirt)\nlog(tile(0, 3))\nwait(1000)\n";
    let depot_program =
        "m = me()\nlog(m.clogged, m.fouled, m.dirt, m.store['waste'])\nwait(1000)\n";
    // A tick first, so that the team has seen what it sees.
    s.step(&[], &[]);
    let all = run_all(
        &mut s,
        vec![
            deploy(0, "bot", bot_program),
            deploy(0, "depot", depot_program),
        ],
        1,
    );
    let lines = |id: EntityId| -> Vec<&str> {
        all.iter()
            .filter(|(who, _)| *who == id)
            .map(|(_, text)| text.as_str())
            .collect()
    };
    assert_eq!(
        lines(bot),
        ["0 0", "no clogged", "no fouled", "visible 1.5 0.25", "None"]
    );
    assert_eq!(lines(depot), ["False True 0.5 0"]);
    // The vision pass carries both into the team's memory of a tile it
    // sees, and of no other.
    let memory = |s: &Sim, p: TilePos| {
        let idx = s.world.tile_index(p).unwrap();
        s.world.teams[&T0].memory[idx].clone()
    };
    let seen = memory(&s, near);
    assert_eq!(seen.state, TileState::Visible);
    assert_eq!((seen.waste, seen.dirt), (num("1.5"), 250));
    let unseen = memory(&s, far);
    assert_eq!(unseen.state, TileState::Unknown);
    assert_eq!((unseen.waste, unseen.dirt), (Num::ZERO, 0));
    // And the snapshot carries what the memory and the record hold.
    let snap = s.snapshot();
    let team = snap.teams.iter().find(|t| t.id == T0).unwrap();
    let (_, tile) = team.tiles.iter().find(|(p, _)| *p == near).unwrap();
    assert_eq!((tile.waste, tile.dirt), (num("1.5"), 250));
    let record = |id: EntityId| {
        snap.machines
            .iter()
            .find(|m| m.record.id == id)
            .unwrap()
            .record
            .clone()
    };
    let d = record(depot);
    assert_eq!(
        (d.clogged, d.fouled, d.dirt),
        (Some(false), Some(true), 500)
    );
    let b = record(bot);
    assert_eq!((b.clogged, b.fouled, b.dirt), (None, None, 0));
}

/// `docs/10`, Hauling it: `dump` is a game builtin with a cost and a
/// charge cost. Until T52 builds it, a bot's call of it is the
/// `ValueError` its rule gives a load of none, begins no action and puts
/// nothing on the ground; a call of the wrong shape is a `TypeError`, and
/// a building's a `ValueError`.
#[test]
fn dump_is_a_builtin_that_does_nothing_yet() {
    let mut s = sim();
    assert!(sim::host::BUILTINS.contains(&"dump"));
    assert!(s.world.costs.game.contains_key("dump"));
    assert!(s.world.data.machines.charge_cost.contains_key("dump"));
    assert_eq!(s.world.data.model("bot").dump_ticks, 2);
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    machine_mut(&mut s, bot)
        .load
        .insert("waste".into(), num("3"));
    let program = "for args in [('waste', 0, 1), ('waste', 0, 0), ('ore', 0, 1)]:\n    try:\n        dump(args[0], args[1], args[2])\n        log('dumped')\n    except ValueError:\n        log('refused')\ntry:\n    dump('waste')\nexcept TypeError:\n    log('wrong shape')\nwait(1000)\n";
    let lines = run(&mut s, vec![deploy(0, "bot", program)], 2, bot);
    assert_eq!(lines, ["refused", "refused", "refused", "wrong shape"]);
    let m = &s.world.machines[&bot];
    assert_eq!(m.load["waste"], num("3"), "the load stays in the bot");
    assert_eq!(m.busy(), Some("wait"));
    assert!(s.world.tiles.iter().all(|t| t.waste == Num::ZERO));
    // A building's call is refused before its shape is looked at.
    let mut s = sim();
    let depot = place(&mut s, Model::Depot, T0, at(3, 0));
    let program = "try:\n    dump('waste')\nexcept ValueError:\n    log('not a bot')\nwait(1000)\n";
    let lines = run(&mut s, vec![deploy(0, "depot", program)], 2, depot);
    assert_eq!(lines, ["not a bot"]);
}

/// `docs/06`, The state hash: every attribute waste adds is in it. Each
/// is changed by fiat after a tick, alone, so that nothing a step derives
/// from it stands in for it.
#[test]
fn the_state_hash_sees_everything_waste_adds() {
    let after = |change: fn(&mut Sim, EntityId)| {
        let mut s = sim();
        let depot = place(&mut s, Model::Depot, T0, at(0, 0));
        s.step(&[], &[]);
        change(&mut s, depot);
        s.state_hash()
    };
    fn tile(s: &mut Sim) -> &mut sim::world::Tile {
        let idx = s.world.tile_index(at(3, 0)).unwrap();
        &mut s.world.tiles[idx]
    }
    /// A tile the team sees: beside its printer.
    fn memory(s: &mut Sim) -> &mut sim::world::TileMemory {
        let idx = s.world.tile_index(at(-7, -3)).unwrap();
        let mem = &mut s.world.teams.get_mut(&T0).unwrap().memory[idx];
        assert_eq!(mem.state, TileState::Visible);
        mem
    }
    let hashes = [
        after(|_, _| {}),
        // The waste on a tile and the dirt in its water.
        after(|s, _| tile(s).waste = Num::ONE),
        after(|s, _| tile(s).dirt = 1),
        // Each in a team's memory of a tile.
        after(|s, _| memory(s).waste = Num::ONE),
        after(|s, _| memory(s).dirt = 1),
        // A building clogged, and fouled; the dirt in its tank's water.
        after(|s, depot| machine_mut(s, depot).clogged = true),
        after(|s, depot| machine_mut(s, depot).fouled = true),
        after(|s, depot| machine_mut(s, depot).dirt = 1),
        // What a store holds of waste.
        after(|s, depot| {
            machine_mut(s, depot).store.insert("waste".into(), Num::ONE);
        }),
    ];
    for (i, a) in hashes.iter().enumerate() {
        for b in hashes.iter().skip(i.saturating_add(1)) {
            assert_ne!(a, b, "{hashes:x?}");
        }
    }
}
