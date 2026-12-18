//! Waste (`docs/10`; Q69), but for dirty water, which is T53's: the four
//! models and their rows, the new attributes of a tile and of a machine,
//! where a program reads them and where the state hash does; the waste
//! step, in which a building makes its waste or is clogged and a
//! composter destroys some; a clogged building stopped as a dark one is;
//! `pick`, `drop` and `dump` for waste; waste on the ground, which hurts
//! a bot and bars a build; a building that leaves the world spilling its
//! store; and the incinerator, which generates only while it burns.

use lang::Num;
use sim::world::{DEPLOYMENTS, EntityId, Model, TileState};
use sim::{Command, CommandKind, Data, Map, Sim, TeamId, TilePos, bundle_of};

/// 15 by 9, origin at the centre: x in -7..=7, y in -4..=4, all ground at
/// one height and no water, but for a rock in the north-west corner. The
/// teams start in the south corners with a deposit beside each.
const MAP: &str = r#"
name = "waste"
speed = 10
width = 15
height = 9
terrain = """
#..............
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
    sim_with(|_| {})
}

/// A match on tables edited from the shipped ones.
fn sim_with(edit: impl FnOnce(&mut Data)) -> Sim {
    let mut data = Data::load().unwrap();
    edit(&mut data);
    let map = Map::parse(MAP, &data).unwrap();
    Sim::with_data(map, data)
}

/// The row of `model` in the tables, to edit.
fn row<'a>(data: &'a mut Data, model: &str) -> &'a mut sim::data::ModelData {
    data.machines.models.get_mut(model).unwrap()
}

/// A match in which nothing happens that a test of hauling did not ask
/// for: a cap of no bots, so that no printer prints, makes waste or
/// places a bot on a tile the test uses; and no defence damage and no
/// damage from waste underfoot, so that a bot may stand beside a rival's
/// printer, or on waste, for as long as the test runs.
fn quiet() -> Sim {
    sim_with(|data| {
        data.machines.bots_per_printer = 0;
        row(data, "printer").defence_damage = Num::ZERO;
        data.world.waste.damage = Num::ZERO;
    })
}

fn printer(s: &Sim, team: TeamId) -> EntityId {
    s.world
        .machines
        .values()
        .find(|m| m.team == team && m.model == Model::Printer)
        .unwrap()
        .id
}

fn machine(s: &Sim, id: EntityId) -> &sim::world::Machine {
    &s.world.machines[&id]
}

/// The waste a building's store holds.
fn stored(s: &Sim, id: EntityId) -> Num {
    machine(s, id).store["waste"]
}

fn set_stored(s: &mut Sim, id: EntityId, amount: &str) {
    machine_mut(s, id).store.insert("waste".into(), num(amount));
}

/// The waste a bot carries.
fn carried(s: &Sim, id: EntityId) -> Num {
    machine(s, id).load["waste"]
}

fn set_carried(s: &mut Sim, id: EntityId, amount: &str) {
    machine_mut(s, id).load.insert("waste".into(), num(amount));
}

/// The waste lying on a tile.
fn lying(s: &Sim, p: TilePos) -> Num {
    s.world.tile(p).unwrap().waste
}

fn set_lying(s: &mut Sim, p: TilePos, amount: &str) {
    s.world.tile_mut(p).unwrap().waste = num(amount);
}

/// The waste lying on the whole map.
fn lying_anywhere(s: &Sim) -> Num {
    s.world
        .tiles
        .iter()
        .fold(Num::ZERO, |sum, t| sum.checked_add(t.waste).unwrap())
}

/// A program that calls `call` once and logs `done` or `refused`.
fn once(call: &str) -> String {
    format!(
        "try:\n    {call}\n    log('done')\nexcept ValueError:\n    log('refused')\nwait(1000)\n"
    )
}

/// Deploy `call` to team 0's bots and run long enough for any one action
/// of a bot's to complete; whether `bot` did it or was refused.
fn attempt(s: &mut Sim, bot: EntityId, call: &str) -> bool {
    let lines = run(s, vec![deploy(0, "bot", &once(call))], 5, bot);
    match lines.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["done"] => true,
        ["refused"] => false,
        ref other => panic!("{call}: {other:?}"),
    }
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
/// until the next waste step, which sets it afresh on every team's
/// buildings — so one the network step clogged, as here it is by fiat,
/// is clogged for a tick and no longer.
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
    // By fiat, and after a network step, which sets `fouled` afresh and
    // breaks a tank's dirt down (`docs/10`, Dirty water in a network): a
    // program runs before the tick's network step, and reads this.
    let foul = |s: &mut Sim| {
        machine_mut(s, depot).dirt = 500;
        machine_mut(s, depot).fouled = true;
    };
    let bot_program = "m = me()\nlog(m.dirt, m.load['waste'])\ntry:\n    log(m.clogged)\nexcept AttributeError:\n    log('no clogged')\ntry:\n    log(m.fouled)\nexcept AttributeError:\n    log('no fouled')\nt = tile(-7, -3)\nlog(t.state, t.waste, t.dirt)\nlog(tile(0, 3))\nwait(1000)\n";
    let depot_program =
        "m = me()\nlog(m.clogged, m.fouled, m.dirt, m.store['waste'])\nwait(1000)\n";
    // A tick first, so that the team has seen what it sees.
    s.step(&[], &[]);
    foul(&mut s);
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
    foul(&mut s);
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

/// `docs/10`, Making it, and a clogged building: a printer makes
/// `print_waste` into its store in every tick it is printing, and once
/// the store has no room for all of it, it makes none and is clogged —
/// its print held, and no more waste made, until it is emptied.
#[test]
fn a_printing_printer_fills_its_store_and_clogs_when_it_has_no_room() {
    let mut s = sim();
    let p = printer(&s, T0);
    assert_eq!(s.world.data.model("printer").print_waste, num("0.02"));
    // The print begins in tick 1's step 6, before its waste step.
    for expected in ["0.02", "0.04", "0.06", "0.08", "0.1"] {
        s.step(&[], &[]);
        assert_eq!(stored(&s, p), num(expected));
        assert!(machine(&s, p).printing > 0 && !machine(&s, p).clogged);
    }
    // Room for exactly what it makes is room: the store fills to the brim.
    set_stored(&mut s, p, "9.98");
    s.step(&[], &[]);
    assert_eq!(stored(&s, p), num("10"));
    assert!(!machine(&s, p).clogged, "full, and not yet clogged");
    let printing = machine(&s, p).printing;
    // And then there is none: it makes nothing and is clogged. The print
    // counted down in this tick's step 3, before the waste step.
    s.step(&[], &[]);
    assert_eq!(stored(&s, p), num("10"));
    assert!(machine(&s, p).clogged && machine(&s, p).is_stopped());
    let held = machine(&s, p).printing;
    assert_eq!(Some(held), printing.checked_sub(1));
    let bots = s.world.bots_of(T0);
    for _ in 0..40 {
        s.step(&[], &[]);
        let m = machine(&s, p);
        assert!(
            m.clogged && m.powered && m.watered,
            "clogged, not dark or dry"
        );
        assert_eq!((m.printing, stored(&s, p)), (held, num("10")));
    }
    assert_eq!(s.world.bots_of(T0), bots, "a held print places no bot");
    // The rival's printer, with room, has gone on printing.
    let theirs = printer(&s, T1);
    assert!(!machine(&s, theirs).clogged);
    assert!(s.world.bots_of(T1) > bots);
}

/// `docs/10`, Making it: what a building would make is nothing while it
/// is idle — a printer not printing — and nothing while it is dark, dry
/// or flooded, whose work has stopped already; and a building that would
/// make nothing is not clogged, however full its store.
#[test]
fn an_idle_a_dark_a_dry_and_a_flooded_printer_make_nothing() {
    // Idle: a cap of no bots, so it never prints.
    let mut s = sim_with(|data| data.machines.bots_per_printer = 0);
    let p = printer(&s, T0);
    let theirs = printer(&s, T1);
    set_stored(&mut s, theirs, "10");
    for _ in 0..10 {
        s.step(&[], &[]);
        assert_eq!(machine(&s, p).printing, 0);
        assert_eq!(stored(&s, p), Num::ZERO);
        assert!(!machine(&s, p).clogged);
        // A full store clogs nothing that makes nothing.
        assert!(!machine(&s, theirs).clogged);
    }
    // Dark: a printer that generates nothing and has an empty battery,
    // which no shipped printer is. Its print in progress is held.
    let mut s = sim_with(|data| row(data, "printer").generation = Num::ZERO);
    let p = printer(&s, T0);
    let theirs = printer(&s, T1);
    for id in [p, theirs] {
        let m = machine_mut(&mut s, id);
        (m.charge, m.powered, m.printing) = (Num::ZERO, false, 10);
    }
    set_stored(&mut s, theirs, "10");
    for _ in 0..5 {
        s.step(&[], &[]);
        let m = machine(&s, p);
        assert!(m.is_dark() && !m.is_dry() && !m.clogged);
        assert_eq!((m.printing, stored(&s, p)), (10, Num::ZERO));
        assert!(!machine(&s, theirs).clogged, "dark and full is not clogged");
    }
    // Dry: a printer with no well and no water.
    let mut s = sim_with(|data| row(data, "printer").well = 0);
    let p = printer(&s, T0);
    machine_mut(&mut s, p).watered = false;
    machine_mut(&mut s, p).printing = 10;
    for _ in 0..5 {
        s.step(&[], &[]);
        let m = machine(&s, p);
        assert!(m.is_dry() && !m.is_dark() && !m.clogged);
        assert_eq!((m.printing, stored(&s, p)), (10, Num::ZERO));
    }
    // Flooded, as the last water step left it: for the one tick the flag
    // stands, the tile being dry.
    let mut s = sim();
    let p = printer(&s, T0);
    s.step(&[], &[]);
    assert_eq!(stored(&s, p), num("0.02"));
    machine_mut(&mut s, p).flooded = true;
    s.step(&[], &[]);
    assert_eq!(stored(&s, p), num("0.02"), "a flooded printer makes none");
    assert!(!machine(&s, p).clogged);
    // That tick's network step left it dry, as it leaves a flooded
    // building, so the next waste step finds its work stopped still.
    s.step(&[], &[]);
    assert_eq!(stored(&s, p), num("0.02"));
    s.step(&[], &[]);
    assert_eq!(stored(&s, p), num("0.04"));
}

/// `docs/10`, Making it: `waste_rate` is what a building makes whatever
/// it is doing, a printer's `print_waste` on top of it while it prints;
/// and a clogged printer begins no print (`docs/06`, step 6).
#[test]
fn a_clogged_printer_begins_no_print_and_waste_rate_is_made_idle_or_not() {
    let mut s = sim_with(|data| row(data, "printer").waste_rate = num("0.5"));
    let p = printer(&s, T0);
    let theirs = printer(&s, T1);
    // Team 0's is full and clogged from the start; team 1's is empty.
    set_stored(&mut s, p, "10");
    machine_mut(&mut s, p).clogged = true;
    for expected in ["0.52", "1.04", "1.56"] {
        s.step(&[], &[]);
        let m = machine(&s, p);
        assert!(m.clogged && m.printing == 0, "it begins no print");
        assert_eq!(stored(&s, p), num("10"));
        // The other makes both rates while it prints.
        assert!(machine(&s, theirs).printing > 0);
        assert_eq!(stored(&s, theirs), num(expected));
    }
    // Emptied, it makes its idle rate in the next waste step and is
    // unclogged, and begins its print in the power step after that.
    set_stored(&mut s, p, "0");
    s.step(&[], &[]);
    let m = machine(&s, p);
    assert!(!m.clogged && m.printing == 0);
    assert_eq!(stored(&s, p), num("0.5"));
    s.step(&[], &[]);
    assert!(machine(&s, p).printing > 0);
    assert_eq!(stored(&s, p), num("1.02"));
    // Team 1's fills at 0.52 a tick while it prints: after nineteen
    // ticks it holds 9.88, with no room for another, and is clogged.
    for _ in 0..20 {
        s.step(&[], &[]);
    }
    assert!(machine(&s, theirs).clogged);
    assert_eq!(stored(&s, theirs), num("9.88"));
}

/// `docs/10`, Making it: a clogged printer's print in progress holds, and
/// it stays clogged until a bot has taken waste out of it; then it makes
/// its waste again and its print goes on.
#[test]
fn a_clogged_printers_print_is_held_and_resumes_when_a_bot_empties_it() {
    let mut s = sim();
    let p = printer(&s, T0);
    let ticks = s.world.data.model("printer").print_ticks;
    // Full from the start: its first print begins in tick 1's step 6 and
    // the waste step that follows finds no room.
    set_stored(&mut s, p, "10");
    let bot = place(&mut s, Model::Bot, T0, at(-6, -4));
    for _ in 0..5 {
        s.step(&[], &[]);
        let m = machine(&s, p);
        assert!(m.clogged);
        assert_eq!((m.printing, stored(&s, p)), (ticks, num("10")));
    }
    // The bot beside it takes what it can carry. Until the pick
    // completes nothing changes.
    let program = "pick('waste')\nlog('picked')\nwait(1000)\n";
    let mut opening = vec![deploy(0, "bot", program)];
    let mut waited = 0u32;
    while carried(&s, bot) == Num::ZERO {
        let m = machine(&s, p);
        assert!(m.clogged);
        assert_eq!((m.printing, stored(&s, p)), (ticks, num("10")));
        run(&mut s, std::mem::take(&mut opening), 1, bot);
        waited = waited.saturating_add(1);
        assert!(waited <= 5, "the pick never completed");
    }
    assert_eq!(waited, 3, "pick_ticks");
    // The pick landed in step 3; the same tick's waste step found room,
    // so the printer made its waste and is no longer clogged. The print
    // was held through that tick's step 3.
    assert_eq!(carried(&s, bot), num("4"));
    let m = machine(&s, p);
    assert!(!m.clogged && !m.is_stopped());
    assert_eq!((m.printing, stored(&s, p)), (ticks, num("6.02")));
    // And it counts down from the next tick, to a bot.
    s.step(&[], &[]);
    assert_eq!(Some(machine(&s, p).printing), ticks.checked_sub(1));
    assert_eq!(stored(&s, p), num("6.04"));
    let bots = s.world.bots_of(T0);
    for _ in 0..ticks {
        s.step(&[], &[]);
    }
    assert_eq!(Some(s.world.bots_of(T0)), bots.checked_add(1));
}

/// `docs/10`, Making it, and `docs/08`, A dark building: a clogged
/// building is stopped as a dark one is. Its printer deals no defence
/// damage and gives no charge, its program's main flow does not run and
/// it sees nothing; and it still counts for its team's cap and for the
/// team not being out. The same match is played with the printer's store
/// full and with it empty.
#[test]
fn a_clogged_printer_is_stopped_as_a_dark_one_is() {
    let play = |full: bool| {
        let mut s = sim();
        let p = printer(&s, T0);
        // A rival's bot beside the printer, short of charge.
        let rival = place(&mut s, Model::Bot, T1, at(-6, -4));
        machine_mut(&mut s, rival).charge = num("50");
        // A tick in which everything runs: the printer sees its
        // neighbourhood, begins a print, and defends once.
        s.step(&[], &[]);
        assert_eq!(machine(&s, rival).health, num("9"));
        if full {
            set_stored(&mut s, p, "10");
        }
        let ticking = "while True:\n    log('ticks')\n    wait(1)\n";
        let taking = "wait(2)\ntry:\n    recharge()\n    log('recharged')\nexcept ValueError:\n    log('refused')\nwait(1000)\n";
        let all = run_all(
            &mut s,
            vec![deploy(0, "printer", ticking), deploy(1, "bot", taking)],
            5,
        );
        let lines = |id: EntityId| -> Vec<String> {
            all.iter()
                .filter(|(who, _)| *who == id)
                .map(|(_, text)| text.clone())
                .collect()
        };
        let idx = s.world.tile_index(at(-7, -3)).unwrap();
        let m = machine(&s, p);
        (
            m.clogged,
            m.printing,
            machine(&s, rival).health,
            lines(p).len(),
            lines(rival),
            s.world.teams[&T0].memory[idx].state,
            (s.world.bot_cap(T0), s.world.teams[&T0].out, s.ended()),
        )
    };
    let ticks = Data::load().unwrap().model("printer").print_ticks;
    // Empty: it prints, defends every tick, runs every tick, gives its
    // charge and sees.
    let (clogged, printing, health, ran, took, state, standing) = play(false);
    assert!(!clogged);
    assert_eq!(Some(printing), ticks.checked_sub(5));
    assert_eq!(health, num("4"));
    assert_eq!(ran, 5);
    assert_eq!(took, ["recharged"]);
    assert_eq!(state, TileState::Visible);
    assert_eq!(standing, (10, false, None));
    // Full: clogged from tick 2's waste step. It defended in ticks 1 and
    // 2 and its program ran in tick 2, before that; from tick 3 its
    // print is held, it deals nothing, runs nothing, gives nothing and
    // sees nothing. It still stands for its team.
    let (clogged, printing, health, ran, took, state, standing) = play(true);
    assert!(clogged);
    assert_eq!(Some(printing), ticks.checked_sub(1));
    assert_eq!(health, num("8"));
    assert_eq!(ran, 1);
    assert_eq!(took, ["refused"]);
    assert_eq!(state, TileState::Remembered);
    assert_eq!(standing, (10, false, None));
}

/// `docs/10`, Making it: a building whose model has a `purify_rate` is
/// clogged, besides, when its store has no room at all — and only then,
/// and only such a model: a full landfill is not.
#[test]
fn a_purifier_is_clogged_when_its_store_has_no_room_at_all() {
    let mut s = quiet();
    let purifier = place(&mut s, Model::Purifier, T0, at(0, 0));
    let landfill = place(&mut s, Model::Landfill, T0, at(3, 0));
    set_stored(&mut s, landfill, "500");
    s.step(&[], &[]);
    assert!(!machine(&s, purifier).clogged, "empty");
    set_stored(&mut s, purifier, "19.999");
    s.step(&[], &[]);
    assert!(
        !machine(&s, purifier).clogged,
        "a thousandth of room is room"
    );
    set_stored(&mut s, purifier, "20");
    s.step(&[], &[]);
    let m = machine(&s, purifier);
    assert!(m.clogged && m.is_clogged() && m.is_stopped());
    assert_eq!(stored(&s, purifier), num("20"), "it keeps its store");
    assert!(!machine(&s, landfill).clogged, "a full landfill only keeps");
    // Emptied a little, it is clogged no longer.
    set_stored(&mut s, purifier, "16");
    s.step(&[], &[]);
    assert!(!machine(&s, purifier).clogged);
}

/// `docs/10`, Hauling it: `pick("waste")` takes from an adjacent building
/// whose store holds some, any model's and any team's, lower `id` first;
/// then from the bot's own tile; then from the tiles beside it, by lower
/// `x` then `y`. It takes `min(pick_rate, available, free capacity)`,
/// when the action completes.
#[test]
fn a_bot_picks_waste_from_a_building_then_from_its_own_tile_then_beside_it() {
    let mut s = quiet();
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    // The older building is the rival's, and stands east: north is the
    // first of a tile's four sides, so the order is by id and not by side.
    let east = place(&mut s, Model::Landfill, T1, at(1, 0));
    let north = place(&mut s, Model::Landfill, T0, at(0, 1));
    assert!(east < north);
    set_stored(&mut s, east, "6");
    set_stored(&mut s, north, "5");
    let (own, west, south) = (at(0, 0), at(-1, 0), at(0, -1));
    set_lying(&mut s, own, "1.5");
    set_lying(&mut s, west, "3");
    set_lying(&mut s, south, "3");
    // The transfer happens when the action completes, `pick_ticks` on.
    let program = once("pick('waste')");
    let lines = run(&mut s, vec![deploy(0, "bot", &program)], 2, bot);
    assert!(lines.is_empty());
    assert_eq!(machine(&s, bot).busy(), Some("pick"));
    assert_eq!((stored(&s, east), carried(&s, bot)), (num("6"), Num::ZERO));
    run(&mut s, vec![], 1, bot);
    // The pick rate, of the six it holds.
    assert_eq!((stored(&s, east), carried(&s, bot)), (num("2"), num("4")));
    // Main flow goes on in the bot's next slice.
    let lines = run(&mut s, vec![], 1, bot);
    assert_eq!(lines, ["done"]);
    let state = |s: &Sim| {
        [
            stored(s, east),
            stored(s, north),
            lying(s, own),
            lying(s, west),
            lying(s, south),
            carried(s, bot),
        ]
    };
    let n = |texts: [&str; 6]| texts.map(num);
    // What is there, of the older building.
    set_carried(&mut s, bot, "0");
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "5", "1.5", "3", "3", "2"]));
    // Then the other building, though waste lies under the bot.
    set_carried(&mut s, bot, "0");
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "1", "1.5", "3", "3", "4"]));
    set_carried(&mut s, bot, "0");
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "0", "1.5", "3", "3", "1"]));
    // No building holds any: the bot's own tile first.
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "0", "0", "3", "3", "2.5"]));
    // Then the tiles beside it, the lower x first; and the bot's free
    // capacity bounds what it takes.
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "0", "0", "1.5", "3", "4"]));
    // A full bot picks nothing: a `ValueError` before it begins.
    assert!(!attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "0", "0", "1.5", "3", "4"]));
    set_carried(&mut s, bot, "0");
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "0", "0", "0", "3", "1.5"]));
    set_carried(&mut s, bot, "0");
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(state(&s), n(["0", "0", "0", "0", "0", "3"]));
    // And with none anywhere beside it, nothing.
    set_carried(&mut s, bot, "0");
    assert!(!attempt(&mut s, bot, "pick('waste')"));
    // Among tiles of one x, the lower y first; a tile two away is none.
    let mut s = quiet();
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    let order = [at(0, -1), at(0, 1), at(1, 0)];
    for p in order {
        set_lying(&mut s, p, "1");
    }
    set_lying(&mut s, at(-2, 0), "1");
    set_lying(&mut s, at(1, 1), "1");
    for p in order {
        assert_eq!(lying(&s, p), num("1"));
        assert!(attempt(&mut s, bot, "pick('waste')"));
        assert_eq!(lying(&s, p), Num::ZERO, "({}, {})", p.x, p.y);
    }
    assert_eq!(carried(&s, bot), num("3"));
    assert!(!attempt(&mut s, bot, "pick('waste')"));
    assert_eq!(lying_anywhere(&s), num("2"));
}

/// `docs/10`, Hauling it: `drop("waste")` goes into the adjacent building
/// with the most free capacity for it, ties by lower `id`, any model's
/// and any team's — a printer too, which takes no other kind.
#[test]
fn a_bot_drops_waste_into_any_building_with_room_a_rivals_printer_among_them() {
    let mut s = quiet();
    let theirs = printer(&s, T1);
    let bot = place(&mut s, Model::Bot, T0, at(6, -4));
    // Only the rival's printer stands beside it.
    set_carried(&mut s, bot, "4");
    assert!(attempt(&mut s, bot, "drop('waste')"));
    assert_eq!(
        (stored(&s, theirs), carried(&s, bot)),
        (num("4"), Num::ZERO)
    );
    // None carried is a `ValueError`; and a printer takes no ore.
    assert!(!attempt(&mut s, bot, "drop('waste')"));
    machine_mut(&mut s, bot).load.insert("ore".into(), num("5"));
    assert!(!attempt(&mut s, bot, "drop('ore')"));
    // The most free capacity: a landfill beside it, the bot's own team's.
    let landfill = place(&mut s, Model::Landfill, T0, at(6, -3));
    assert!(theirs < landfill);
    let state = |s: &Sim| [stored(s, theirs), stored(s, landfill), carried(s, bot)];
    let n = |texts: [&str; 3]| texts.map(num);
    set_carried(&mut s, bot, "4");
    assert!(attempt(&mut s, bot, "drop('waste')"));
    assert_eq!(state(&s), n(["4", "4", "0"]));
    // A tie, six free in each, goes to the lower id: the printer.
    set_stored(&mut s, landfill, "494");
    set_carried(&mut s, bot, "4");
    assert!(attempt(&mut s, bot, "drop('waste')"));
    assert_eq!(state(&s), n(["8", "494", "0"]));
    // Two free against six: the landfill.
    set_carried(&mut s, bot, "4");
    assert!(attempt(&mut s, bot, "drop('waste')"));
    assert_eq!(state(&s), n(["8", "498", "0"]));
    // Two free in each: the printer, which takes what it has room for.
    set_carried(&mut s, bot, "4");
    assert!(attempt(&mut s, bot, "drop('waste')"));
    assert_eq!(state(&s), n(["10", "498", "2"]));
    assert!(attempt(&mut s, bot, "drop('waste')"));
    assert_eq!(state(&s), n(["10", "500", "0"]));
    // Nothing beside it has room: a `ValueError`, and the load is kept.
    set_carried(&mut s, bot, "4");
    assert!(!attempt(&mut s, bot, "drop('waste')"));
    // A depot and a site have no store for waste; a rival's purifier has.
    let depot = place(&mut s, Model::Depot, T0, at(5, -4));
    assert!(!attempt(&mut s, bot, "drop('waste')"));
    s.world.remove(depot);
    let site = place(&mut s, Model::Site, T0, at(5, -4));
    assert!(!attempt(&mut s, bot, "drop('waste')"));
    s.world.remove(site);
    let purifier = place(&mut s, Model::Purifier, T1, at(5, -4));
    assert!(attempt(&mut s, bot, "drop('waste')"));
    assert_eq!(
        (stored(&s, purifier), carried(&s, bot)),
        (num("4"), Num::ZERO)
    );
    assert_eq!(state(&s), n(["10", "500", "0"]));
}

/// What `call` returned to each of `bots`, which are team 0's (Q75): each
/// is given a program that makes the call once and keeps what it returns,
/// and the match runs the action's `ticks` and the one after, in which
/// main flow goes on. It must be a `num`; and no bot's call may be
/// refused or fault, whatever its action moved.
fn returned(s: &mut Sim, call: &str, ticks: u64, bots: &[EntityId]) -> Vec<Num> {
    let program = format!("got = {call}\nlog('on')\nwait(1000)\n");
    let health: Vec<Num> = bots.iter().map(|id| machine(s, *id).health).collect();
    let lines = run_all(s, vec![deploy(0, "bot", &program)], ticks);
    assert!(lines.is_empty(), "{lines:?}");
    for id in bots {
        assert_eq!(machine(s, *id).busy(), None, "after {ticks} ticks");
    }
    let lines = run_all(s, vec![], 1);
    bots.iter()
        .zip(health)
        .map(|(id, health)| {
            assert!(lines.contains(&(*id, "on".to_string())), "{lines:?}");
            assert_eq!(machine(s, *id).health, health, "a fault costs health");
            match machine(s, *id).program.as_ref().unwrap().global("got") {
                Some(lang::Value::Num(n)) => n,
                other => panic!("`{call}` returned {other:?}, not a num"),
            }
        })
        .collect()
}

/// Q75, for waste: `pick("waste")` returns what the bot took as the
/// action completed — the rate, or the part the source held or the bot
/// had room for, from a building's store and off a tile.
#[test]
fn a_pick_of_waste_returns_the_amount_it_took() {
    let mut s = quiet();
    let ticks = s.world.data.model("bot").pick_ticks;
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    let landfill = place(&mut s, Model::Landfill, T0, at(1, 0));
    set_stored(&mut s, landfill, "6");
    // The pick rate, of the six it holds.
    let got = returned(&mut s, "pick('waste')", ticks, &[bot]);
    assert_eq!(got, [num("4")]);
    assert_eq!(
        (stored(&s, landfill), carried(&s, bot)),
        (num("2"), num("4"))
    );
    // What is there, which is less than the rate.
    set_carried(&mut s, bot, "0");
    let got = returned(&mut s, "pick('waste')", ticks, &[bot]);
    assert_eq!(got, [num("2")]);
    assert_eq!(
        (stored(&s, landfill), carried(&s, bot)),
        (Num::ZERO, num("2"))
    );
    // Off the bot's own tile, a part of a unit.
    set_carried(&mut s, bot, "0");
    set_lying(&mut s, at(0, 0), "1.5");
    let got = returned(&mut s, "pick('waste')", ticks, &[bot]);
    assert_eq!(got, [num("1.5")]);
    assert_eq!(
        (lying(&s, at(0, 0)), carried(&s, bot)),
        (Num::ZERO, num("1.5"))
    );
    // Off a tile beside it, what the bot has room for.
    set_carried(&mut s, bot, "3");
    set_lying(&mut s, at(-1, 0), "3");
    let got = returned(&mut s, "pick('waste')", ticks, &[bot]);
    assert_eq!(got, [num("1")]);
    assert_eq!(
        (lying(&s, at(-1, 0)), carried(&s, bot)),
        (num("2"), num("4"))
    );
}

/// Q75, for waste: two bots begin a pick from one source in one tick,
/// and the completions go by id. The first takes what the source holds
/// and the second nothing: zero is returned, with no fault, and nothing
/// else beside the bot is taken from. From a building's store, and off a
/// tile.
#[test]
fn a_pick_of_waste_returns_nothing_where_the_source_was_emptied_while_it_ran() {
    let mut s = quiet();
    let ticks = s.world.data.model("bot").pick_ticks;
    let first = place(&mut s, Model::Bot, T0, at(-1, 0));
    let second = place(&mut s, Model::Bot, T0, at(0, 1));
    assert!(first < second);
    let landfill = place(&mut s, Model::Landfill, T0, at(0, 0));
    set_stored(&mut s, landfill, "4");
    // Waste beside the second bot alone, on a tile: a building comes
    // before a tile, so it is not what the bot chose.
    set_lying(&mut s, at(1, 1), "3");
    let got = returned(&mut s, "pick('waste')", ticks, &[first, second]);
    assert_eq!(got, [num("4"), Num::ZERO]);
    assert_eq!(
        (carried(&s, first), carried(&s, second)),
        (num("4"), Num::ZERO)
    );
    assert_eq!(
        (stored(&s, landfill), lying(&s, at(1, 1))),
        (Num::ZERO, num("3"))
    );

    // Six in it: the rate to the first, and the two left to the second.
    let mut s = quiet();
    let first = place(&mut s, Model::Bot, T0, at(-1, 0));
    let second = place(&mut s, Model::Bot, T0, at(0, 1));
    let landfill = place(&mut s, Model::Landfill, T0, at(0, 0));
    set_stored(&mut s, landfill, "6");
    let got = returned(&mut s, "pick('waste')", ticks, &[first, second]);
    assert_eq!(got, [num("4"), num("2")]);
    assert_eq!(stored(&s, landfill), Num::ZERO);

    // Off a tile: the first bot stands on the waste, the second beside
    // it, and each has no other waste near.
    let mut s = quiet();
    let first = place(&mut s, Model::Bot, T0, at(0, 0));
    let second = place(&mut s, Model::Bot, T0, at(1, 0));
    set_lying(&mut s, at(0, 0), "3");
    let got = returned(&mut s, "pick('waste')", ticks, &[first, second]);
    assert_eq!(got, [num("3"), Num::ZERO]);
    assert_eq!(
        (carried(&s, first), carried(&s, second), lying(&s, at(0, 0))),
        (num("3"), Num::ZERO, Num::ZERO)
    );
}

/// Q75, for waste: `drop("waste")` returns what the bot put as the
/// action completed — its load, or the part the store had room for.
#[test]
fn a_drop_of_waste_returns_the_amount_it_put() {
    let mut s = quiet();
    let ticks = s.world.data.model("bot").drop_ticks;
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    let landfill = place(&mut s, Model::Landfill, T0, at(1, 0));
    set_carried(&mut s, bot, "4");
    let got = returned(&mut s, "drop('waste')", ticks, &[bot]);
    assert_eq!(got, [num("4")]);
    assert_eq!(
        (stored(&s, landfill), carried(&s, bot)),
        (num("4"), Num::ZERO)
    );
    // Room for one and a half of the four it carries.
    set_stored(&mut s, landfill, "498.5");
    set_carried(&mut s, bot, "4");
    let got = returned(&mut s, "drop('waste')", ticks, &[bot]);
    assert_eq!(got, [num("1.5")]);
    assert_eq!(
        (stored(&s, landfill), carried(&s, bot)),
        (num("500"), num("2.5"))
    );
}

/// Q75, for waste: two bots begin a drop into one building in one tick,
/// and the completions go by id. The first fills it and the second puts
/// nothing: zero is returned, with no fault, the bot keeps its load, and
/// no other building beside it is filled.
#[test]
fn a_drop_of_waste_returns_nothing_where_the_store_was_filled_while_it_ran() {
    let mut s = quiet();
    let ticks = s.world.data.model("bot").drop_ticks;
    let first = place(&mut s, Model::Bot, T0, at(-1, 0));
    let second = place(&mut s, Model::Bot, T0, at(0, 1));
    assert!(first < second);
    // Room for four, and for two in the one beside the second bot alone:
    // the most room is what a drop chooses.
    let landfill = place(&mut s, Model::Landfill, T0, at(0, 0));
    let other = place(&mut s, Model::Landfill, T0, at(1, 1));
    set_stored(&mut s, landfill, "496");
    set_stored(&mut s, other, "498");
    set_carried(&mut s, first, "4");
    set_carried(&mut s, second, "4");
    let got = returned(&mut s, "drop('waste')", ticks, &[first, second]);
    assert_eq!(got, [num("4"), Num::ZERO]);
    assert_eq!(
        (carried(&s, first), carried(&s, second)),
        (Num::ZERO, num("4"))
    );
    assert_eq!(
        (stored(&s, landfill), stored(&s, other)),
        (num("500"), num("498"))
    );

    // Room for five: the first bot's four, and one of the second's.
    let mut s = quiet();
    let first = place(&mut s, Model::Bot, T0, at(-1, 0));
    let second = place(&mut s, Model::Bot, T0, at(0, 1));
    let landfill = place(&mut s, Model::Landfill, T0, at(0, 0));
    set_stored(&mut s, landfill, "495");
    set_carried(&mut s, first, "4");
    set_carried(&mut s, second, "4");
    let got = returned(&mut s, "drop('waste')", ticks, &[first, second]);
    assert_eq!(got, [num("4"), num("1")]);
    assert_eq!(
        (stored(&s, landfill), carried(&s, second)),
        (num("500"), num("3"))
    );
}

/// `docs/10`, Hauling it: a bot may fill a rival's printer until it
/// clogs. The drop lands in step 3, and the waste step of the same tick
/// finds the printing printer with no room.
#[test]
fn a_bot_fills_a_rivals_printer_until_it_clogs() {
    let mut s = sim();
    let theirs = printer(&s, T1);
    let ticks = s.world.data.model("printer").print_ticks;
    let bot = place(&mut s, Model::Bot, T0, at(6, -4));
    set_carried(&mut s, bot, "4");
    set_stored(&mut s, theirs, "8");
    run(
        &mut s,
        vec![deploy(0, "bot", &once("drop('waste')"))],
        1,
        bot,
    );
    assert_eq!(
        (stored(&s, theirs), carried(&s, bot)),
        (num("10"), num("2"))
    );
    assert!(machine(&s, theirs).clogged);
    for _ in 0..5 {
        s.step(&[], &[]);
        assert!(machine(&s, theirs).clogged);
        assert_eq!(machine(&s, theirs).printing, ticks);
    }
    assert_eq!(s.world.bots_of(T1), 0);
}

/// `docs/10`, Hauling it: `dump(kind, x, y)` puts the bot's whole load of
/// waste on an adjacent tile or its own, over `dump_ticks`, the waste
/// landing when it completes, with a charge cost and no sound. A load of
/// none, any kind but waste, and a tile that will not take it — one not
/// beside the bot, off the map, rock, or holding a building or a site —
/// is a `ValueError` before it begins.
#[test]
fn a_bot_dumps_its_load_on_ground_and_is_refused_on_a_building_and_on_rock() {
    let mut s = quiet();
    assert!(sim::host::BUILTINS.contains(&"dump"));
    assert!(s.world.costs.game.contains_key("dump"));
    assert_eq!(s.world.data.machines.charge_cost["dump"], Num::ONE);
    assert_eq!(s.world.data.model("bot").dump_ticks, 2);
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    set_carried(&mut s, bot, "3");
    machine_mut(&mut s, bot).load.insert("ore".into(), num("5"));
    assert_eq!(machine(&s, bot).charge, num("100"));
    // Begun in tick 1, it lands in tick 2's step 3.
    let program = once("dump('waste', 0, 1)");
    let lines = run(&mut s, vec![deploy(0, "bot", &program)], 1, bot);
    assert!(lines.is_empty());
    assert_eq!(machine(&s, bot).busy(), Some("dump"));
    assert_eq!(
        (carried(&s, bot), lying(&s, at(0, 1))),
        (num("3"), Num::ZERO)
    );
    assert!(s.world.sounds_prev.is_empty(), "a dump makes no sound");
    run(&mut s, vec![], 1, bot);
    assert_eq!(
        (carried(&s, bot), lying(&s, at(0, 1))),
        (Num::ZERO, num("3"))
    );
    assert_eq!(machine(&s, bot).load["ore"], num("5"), "waste alone");
    // Its charge cost, less two ticks of the bot's solar.
    assert_eq!(machine(&s, bot).charge, num("99.2"));
    // Main flow goes on in the bot's next slice.
    let lines = run(&mut s, vec![], 1, bot);
    assert_eq!(lines, ["done"]);
    // A load of none is refused, and takes no charge.
    assert!(!attempt(&mut s, bot, "dump('waste', 0, 1)"));
    assert_eq!(machine(&s, bot).charge, num("99.8"));
    // More lands on what lies there.
    set_carried(&mut s, bot, "1.5");
    assert!(attempt(&mut s, bot, "dump('waste', 0, 1)"));
    assert_eq!(lying(&s, at(0, 1)), num("4.5"));
    // The tiles that will not take it.
    set_carried(&mut s, bot, "2");
    place(&mut s, Model::Depot, T0, at(1, 0));
    place(&mut s, Model::Site, T1, at(-1, 0));
    for refused in [
        "dump('waste', 1, 0)",
        "dump('waste', -1, 0)",
        "dump('waste', 0, 2)",
        "dump('waste', 1, 1)",
        "dump('waste', 0, 99)",
        "dump('ore', 0, 1)",
        "dump('earth', 0, 1)",
        "dump('nothing', 0, 1)",
    ] {
        assert!(!attempt(&mut s, bot, refused), "{refused}");
    }
    // Rock, and a tile off the map's edge, from a bot beside both.
    assert_eq!(
        s.world.tile(at(-7, 4)).unwrap().terrain,
        sim::map::Terrain::Rock
    );
    let edge = place(&mut s, Model::Bot, T0, at(-6, 4));
    set_carried(&mut s, edge, "2");
    for refused in ["dump('waste', -7, 4)", "dump('waste', -6, 5)"] {
        assert!(!attempt(&mut s, edge, refused), "{refused}");
    }
    assert_eq!((carried(&s, bot), carried(&s, edge)), (num("2"), num("2")));
    assert_eq!(lying_anywhere(&s), num("4.5"));
    // The bot's own tile takes it, and so does a tile with a deposit or
    // a bot on it: waste blocks nothing.
    assert!(attempt(&mut s, bot, "dump('waste', 0, 0)"));
    assert_eq!(
        (carried(&s, bot), lying(&s, at(0, 0))),
        (Num::ZERO, num("2"))
    );
    let beside = place(&mut s, Model::Bot, T0, at(-5, -4));
    set_carried(&mut s, beside, "1");
    assert!(s.world.tile(at(-6, -4)).unwrap().deposit.is_some());
    assert!(attempt(&mut s, beside, "dump('waste', -6, -4)"));
    assert_eq!(lying(&s, at(-6, -4)), num("1"));
    set_carried(&mut s, edge, "2");
    place(&mut s, Model::Bot, T1, at(-5, 4));
    assert!(attempt(&mut s, edge, "dump('waste', -5, 4)"));
    assert_eq!(lying(&s, at(-5, 4)), num("2"));
    // A site placed on the tile while the dump is under way: the tile no
    // longer takes it, and the bot keeps its load.
    set_carried(&mut s, bot, "2");
    let program = once("dump('waste', 0, -1)");
    run(&mut s, vec![deploy(0, "bot", &program)], 1, bot);
    assert_eq!(machine(&s, bot).busy(), Some("dump"));
    place(&mut s, Model::Site, T1, at(0, -1));
    let lines = run(&mut s, vec![], 2, bot);
    assert_eq!(lines, ["done"]);
    assert_eq!(
        (carried(&s, bot), lying(&s, at(0, -1))),
        (num("2"), Num::ZERO)
    );
    // A call of the wrong shape is a `TypeError`, and a building's call a
    // `ValueError` whatever its shape.
    let mut s = quiet();
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    let depot = place(&mut s, Model::Depot, T0, at(3, 0));
    let shape = "try:\n    dump('waste')\nexcept TypeError:\n    log('wrong shape')\nwait(1000)\n";
    let not_a_bot =
        "try:\n    dump('waste')\nexcept ValueError:\n    log('not a bot')\nwait(1000)\n";
    let all = run_all(
        &mut s,
        vec![deploy(0, "bot", shape), deploy(0, "depot", not_a_bot)],
        2,
    );
    assert_eq!(
        all,
        [
            (bot, "wrong shape".to_string()),
            (depot, "not a bot".to_string())
        ]
    );
}

/// `docs/10`, Waste on the ground: in step 4 of every tick, each bot
/// standing on a tile that holds waste loses `waste.damage`, with that
/// step's other damage; a bot beside it loses none, and a building takes
/// nothing from it.
#[test]
fn a_bot_on_waste_loses_health_each_tick_and_one_beside_it_none() {
    let mut s = sim_with(|data| data.machines.bots_per_printer = 0);
    assert_eq!(s.world.data.world.waste.damage, num("0.2"));
    let on = place(&mut s, Model::Bot, T0, at(0, 0));
    let beside = place(&mut s, Model::Bot, T0, at(1, 0));
    let depot = place(&mut s, Model::Depot, T0, at(3, 0));
    set_lying(&mut s, at(0, 0), "0.001");
    // No rule puts waste under a building; were it there, it takes none.
    set_lying(&mut s, at(3, 0), "5");
    for expected in ["9.8", "9.6", "9.4"] {
        s.step(&[], &[]);
        assert_eq!(machine(&s, on).health, num(expected));
        assert_eq!(machine(&s, beside).health, num("10"));
        assert_eq!(machine(&s, depot).health, num("40"));
    }
    // However little lies there, and none once it is gone.
    set_lying(&mut s, at(0, 0), "0");
    s.step(&[], &[]);
    assert_eq!(machine(&s, on).health, num("9.4"));
    // A bot crossing a tile of waste is hurt in each tick whose step 4
    // finds it standing there, and in no other.
    let mut s = sim_with(|data| data.machines.bots_per_printer = 0);
    let walker = place(&mut s, Model::Bot, T0, at(-3, 2));
    set_lying(&mut s, at(-2, 2), "1");
    let program = "move('e')\nmove('e')\nwait(1000)\n";
    let mut opening = vec![deploy(0, "bot", program)];
    let (mut hurt, mut unhurt) = (0u32, 0u32);
    for _ in 0..8 {
        let before = machine(&s, walker).health;
        run(&mut s, std::mem::take(&mut opening), 1, walker);
        let m = machine(&s, walker);
        let lost = before.checked_sub(m.health).unwrap();
        if lying(&s, m.pos) > Num::ZERO {
            assert_eq!(lost, num("0.2"), "on it at ({}, {})", m.pos.x, m.pos.y);
            hurt = hurt.saturating_add(1);
        } else {
            assert_eq!(lost, Num::ZERO, "off it at ({}, {})", m.pos.x, m.pos.y);
            unhurt = unhurt.saturating_add(1);
        }
    }
    assert_eq!(machine(&s, walker).pos, at(-1, 2), "it crossed");
    assert!(hurt >= 1 && unhurt >= 2, "{hurt} ticks on it, {unhurt} off");
    assert_eq!(lying(&s, at(-2, 2)), num("1"), "it lies where it is");
    // Summed with the step's other damage: a rival printer's defence.
    let mut s = sim();
    let bot = place(&mut s, Model::Bot, T0, at(6, -4));
    set_lying(&mut s, at(6, -4), "1");
    s.step(&[], &[]);
    assert_eq!(machine(&s, bot).health, num("8.8"));
}

/// `docs/10`, Waste on the ground, and `docs/03`: a tile that holds waste
/// is not buildable until it is cleared, which a bot's `pick` does.
#[test]
fn nothing_is_built_on_a_tile_that_holds_waste_until_it_is_cleared() {
    let mut s = quiet();
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    let site_on = |s: &Sim, p: TilePos| {
        s.world
            .machines
            .values()
            .any(|m| m.model == Model::Site && m.pos == p)
    };
    // The tile `build_nearest` would choose: the lower x of the four.
    let west = at(-1, 0);
    assert!(s.world.buildable(west));
    set_lying(&mut s, west, "0.5");
    assert!(!s.world.buildable(west));
    assert!(!attempt(&mut s, bot, "build('depot', -1, 0)"));
    assert!(!site_on(&s, west));
    // `build_nearest` passes it over for the next.
    assert!(attempt(&mut s, bot, "build_nearest('depot')"));
    assert!(!site_on(&s, west) && site_on(&s, at(0, -1)));
    // Cleared by a pick, it is buildable again.
    assert!(attempt(&mut s, bot, "pick('waste')"));
    assert_eq!((lying(&s, west), carried(&s, bot)), (Num::ZERO, num("0.5")));
    assert!(s.world.buildable(west));
    assert!(attempt(&mut s, bot, "build('depot', -1, 0)"));
    assert!(site_on(&s, west));
}

/// `docs/10`, Hauling it: a building that leaves the world —
/// deconstructed, dead, or its team out — spills the waste in its store
/// onto its tile, with what lies there already. A bot's load goes with it.
#[test]
fn a_deconstructed_a_dead_and_an_out_teams_building_spill_their_waste() {
    // Deconstructed, by any team's bot.
    let mut s = quiet();
    let bot = place(&mut s, Model::Bot, T0, at(0, 0));
    let landfill = place(&mut s, Model::Landfill, T1, at(0, 1));
    set_stored(&mut s, landfill, "7");
    let program = once("deconstruct(0, 1)");
    let lines = run(&mut s, vec![deploy(0, "bot", &program)], 9, bot);
    assert!(lines.is_empty());
    assert!(s.world.machines.contains_key(&landfill));
    assert_eq!(lying(&s, at(0, 1)), Num::ZERO, "not before it is gone");
    let lines = run(&mut s, vec![], 2, bot);
    assert_eq!(lines, ["done"]);
    assert!(!s.world.machines.contains_key(&landfill));
    assert_eq!(lying(&s, at(0, 1)), num("7"));
    assert!(!s.world.buildable(at(0, 1)), "and nothing is built on it");
    // Dead: a landfill with a point of health, and a rival's bot beside
    // it that attacks it once.
    let mut s = quiet();
    let landfill = place(&mut s, Model::Landfill, T0, at(1, 0));
    set_stored(&mut s, landfill, "3");
    s.world.set_health(landfill, Num::ONE);
    place(&mut s, Model::Bot, T1, at(2, 0));
    let attack = "attack([m for m in see() if m.model == 'landfill'][0].id)\nwait(1000)\n";
    run_all(&mut s, vec![deploy(1, "bot", attack)], 2);
    assert!(s.world.machines.contains_key(&landfill));
    assert_eq!(lying(&s, at(1, 0)), Num::ZERO);
    run_all(&mut s, vec![], 1);
    assert!(!s.world.machines.contains_key(&landfill), "it died");
    assert_eq!(lying(&s, at(1, 0)), num("3"));
    // Its team out: every building of the team spills, its printer too.
    let mut s = quiet();
    let theirs = printer(&s, T1);
    set_stored(&mut s, theirs, "3");
    let landfill = place(&mut s, Model::Landfill, T1, at(5, 0));
    set_stored(&mut s, landfill, "4");
    let carrier = place(&mut s, Model::Bot, T1, at(3, 3));
    set_carried(&mut s, carrier, "2");
    // And one of the team that stays, which keeps its own.
    let ours = place(&mut s, Model::Landfill, T0, at(-3, 0));
    set_stored(&mut s, ours, "9");
    set_lying(&mut s, at(5, 0), "0.5");
    let resign = Command::new(1, T1, 0, CommandKind::Resign);
    s.step(&[resign], &[]);
    assert!(s.world.teams[&T1].out);
    assert!(s.world.machines.values().all(|m| m.team == T0));
    assert_eq!(lying(&s, at(7, -4)), num("3"));
    assert_eq!(lying(&s, at(5, 0)), num("4.5"));
    assert_eq!(lying(&s, at(3, 3)), Num::ZERO, "a bot's load is lost");
    assert_eq!(lying_anywhere(&s), num("7.5"));
    assert_eq!(stored(&s, ours), num("9"));
}

/// `docs/10`, The four buildings: a composter destroys `compost_rate` of
/// the waste in its store in every waste step, to nothing and no
/// further, unless it is flooded; and a landfill only keeps.
#[test]
fn a_composter_empties_and_a_landfill_keeps() {
    let mut s = quiet();
    assert_eq!(s.world.data.model("composter").compost_rate, num("0.05"));
    let composter = place(&mut s, Model::Composter, T0, at(0, 0));
    let landfill = place(&mut s, Model::Landfill, T0, at(3, 0));
    set_stored(&mut s, composter, "0.12");
    set_stored(&mut s, landfill, "0.12");
    for expected in ["0.07", "0.02", "0", "0"] {
        s.step(&[], &[]);
        assert_eq!(stored(&s, composter), num(expected));
        assert_eq!(stored(&s, landfill), num("0.12"));
        assert!(!machine(&s, composter).clogged);
    }
    // A full one is not clogged: it makes nothing.
    set_stored(&mut s, composter, "40");
    s.step(&[], &[]);
    assert_eq!(stored(&s, composter), num("39.95"));
    assert!(!machine(&s, composter).clogged);
    // Flooded, as the last water step left it, it destroys nothing: for
    // the one tick the flag stands, its tile being dry.
    machine_mut(&mut s, composter).flooded = true;
    s.step(&[], &[]);
    assert_eq!(stored(&s, composter), num("39.95"));
    s.step(&[], &[]);
    assert_eq!(stored(&s, composter), num("39.9"));
    // Nothing in the step moves waste between machines or onto a tile.
    assert_eq!(lying_anywhere(&s), Num::ZERO);
}

/// `docs/10`, The four buildings, and `docs/08`, The power step, Its own
/// first: an incinerator whose store holds at least `burn_rate` burns
/// that much and its `generation` counts; one that holds less burns
/// nothing and generates nothing that tick. It burns whether or not its
/// grid has a use for the power, and a flooded one burns nothing.
#[test]
fn an_incinerator_generates_in_a_tick_it_burns_and_in_no_other() {
    let mut s = quiet();
    let md = s.world.data.model("incinerator").clone();
    assert_eq!((md.burn_rate, md.generation), (num("0.1"), num("4")));
    // Alone: a grid of one, with no use for what it makes.
    let incinerator = place(&mut s, Model::Incinerator, T0, at(0, 0));
    let generated = |s: &Sim| {
        s.world.teams[&T0]
            .grids
            .iter()
            .find(|g| g.grid == incinerator)
            .unwrap()
            .generation
    };
    s.step(&[], &[]);
    assert_eq!(generated(&s), Num::ZERO, "no fuel");
    set_stored(&mut s, incinerator, "0.25");
    for (held, made) in [("0.15", "4"), ("0.05", "4"), ("0.05", "0"), ("0.05", "0")] {
        s.step(&[], &[]);
        assert_eq!(stored(&s, incinerator), num(held));
        assert_eq!(generated(&s), num(made));
    }
    // Exactly `burn_rate` is enough.
    set_stored(&mut s, incinerator, "0.1");
    s.step(&[], &[]);
    assert_eq!(
        (stored(&s, incinerator), generated(&s)),
        (Num::ZERO, num("4"))
    );
    // Flooded, as the last water step left it, it burns nothing.
    set_stored(&mut s, incinerator, "1");
    machine_mut(&mut s, incinerator).flooded = true;
    s.step(&[], &[]);
    assert_eq!(
        (stored(&s, incinerator), generated(&s)),
        (num("1"), Num::ZERO)
    );
    s.step(&[], &[]);
    assert_eq!(
        (stored(&s, incinerator), generated(&s)),
        (num("0.9"), num("4"))
    );
}

/// `docs/10` and `docs/08`: a grid is lit by an incinerator while a bot
/// keeps it in waste, and dark without. The charger here drains three a
/// tick and generates nothing, which no shipped charger does.
#[test]
fn a_grid_is_lit_by_an_incinerator_a_bot_feeds() {
    let mut s = sim_with(|data| {
        data.machines.bots_per_printer = 0;
        let charger = row(data, "charger");
        charger.generation = Num::ZERO;
        charger.drain = num("3");
    });
    let incinerator = place(&mut s, Model::Incinerator, T0, at(0, 0));
    let charger = place(&mut s, Model::Charger, T0, at(1, 0));
    let bot = place(&mut s, Model::Bot, T0, at(0, 1));
    for _ in 0..3 {
        s.step(&[], &[]);
        let m = machine(&s, charger);
        assert!(m.is_dark(), "no fuel, no power");
        assert_eq!(m.charge, Num::ZERO);
        assert_eq!(m.grid, Some(incinerator));
    }
    // The bot drops two ticks' fuel into it: the drop lands in step 3
    // and the incinerator burns in the same tick's power step.
    set_carried(&mut s, bot, "0.2");
    run(
        &mut s,
        vec![deploy(0, "bot", &once("drop('waste')"))],
        1,
        bot,
    );
    assert_eq!(carried(&s, bot), Num::ZERO);
    assert_eq!(stored(&s, incinerator), num("0.1"));
    let m = machine(&s, charger);
    assert!(m.powered, "lit");
    assert_eq!(m.charge, Num::ONE, "four made, three used, one kept");
    s.step(&[], &[]);
    assert_eq!(stored(&s, incinerator), Num::ZERO);
    assert!(machine(&s, charger).powered);
    assert_eq!(machine(&s, charger).charge, num("2"));
    // The fuel is gone: what its battery holds does not cover its need.
    s.step(&[], &[]);
    assert!(machine(&s, charger).is_dark());
    assert_eq!(machine(&s, charger).charge, num("2"));
}

/// `docs/10`, Waste on the ground: every team sees and remembers it as
/// it does a deposit's amount — as it stands while the tile is in sight,
/// and as it last stood after.
#[test]
fn waste_on_the_ground_is_seen_and_remembered() {
    let mut s = quiet();
    // The far corner from team 0's printer, out of its sight.
    let bot = place(&mut s, Model::Bot, T0, at(5, 4));
    let tile = at(6, 4);
    let memory = |s: &Sim| {
        let idx = s.world.tile_index(tile).unwrap();
        let mem = &s.world.teams[&T0].memory[idx];
        (mem.state, mem.waste)
    };
    s.step(&[], &[]);
    assert_eq!(memory(&s), (TileState::Visible, Num::ZERO));
    set_carried(&mut s, bot, "3");
    assert!(attempt(&mut s, bot, "dump('waste', 6, 4)"));
    assert_eq!(memory(&s), (TileState::Visible, num("3")));
    // A program reads it off the tile's record.
    let reading = "log(tile(6, 4).state, tile(6, 4).waste)\nwait(1000)\n";
    let lines = run(&mut s, vec![deploy(0, "bot", reading)], 1, bot);
    assert_eq!(lines, ["visible 3"]);
    // The bot gone, the team remembers what it saw, whatever becomes of
    // the waste after.
    s.world.remove(bot);
    s.step(&[], &[]);
    assert_eq!(memory(&s), (TileState::Remembered, num("3")));
    set_lying(&mut s, tile, "1");
    s.step(&[], &[]);
    assert_eq!(memory(&s), (TileState::Remembered, num("3")));
    let reading = "t = tile(6, 4)\nlog(t.state, t.waste)\nwait(1000)\n";
    let ours = printer(&s, T0);
    let lines = run(&mut s, vec![deploy(0, "printer", reading)], 1, ours);
    assert_eq!(lines, ["remembered 3"]);
    // And sees it afresh when it looks again.
    place(&mut s, Model::Bot, T0, at(5, 4));
    s.step(&[], &[]);
    assert_eq!(memory(&s), (TileState::Visible, num("1")));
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
