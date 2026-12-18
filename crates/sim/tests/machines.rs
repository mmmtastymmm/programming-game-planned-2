//! The machine rules of `docs/02` through `docs/05`, one scenario each, on
//! a small map: what the golden replay pins as a whole, isolated so a
//! change names the rule it broke.

use lang::Num;
use sim::world::{Effect, MachineRecord, Model, PickSource, TileMemory, TileState};
use sim::{Command, CommandKind, Data, EntityId, Map, PlanKind, Sim, TeamId, TilePos, bundle_of};
use std::collections::BTreeSet;

/// 9 by 7, origin at the centre: x in -4..=4, y in -3..=3. Team 0 starts
/// at (-3, 0) with a deposit north of it at (-3, 1); rock at (-1, 2) and
/// (0, 2); team 1 starts at (3, 0) with a deposit at (1, -1).
const MAP: &str = r#"
name = "test"
speed = 10
width = 9
height = 7
terrain = """
.........
...##....
.o.......
.........
.....o...
.........
.........
"""
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-3, 0]
[[team]]
start = [3, 0]
"#;

fn sim() -> Sim {
    let data = Data::load().unwrap();
    Sim::new(Map::parse(MAP, &data).unwrap())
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

/// Step with the opening set, then `n - 1` empty ticks.
fn run(sim: &mut Sim, opening: Vec<Command>, n: u64) {
    let mut cmds = opening;
    for (i, c) in cmds.iter_mut().enumerate() {
        c.seq = i as u32;
    }
    sim.step(&cmds, &[]);
    for _ in 1..n {
        sim.step(&[], &[]);
    }
}

fn bots(sim: &Sim, team: u32) -> Vec<(TilePos, Num)> {
    sim.world
        .machines
        .values()
        .filter(|m| m.team == TeamId(team) && m.model == Model::Bot)
        .map(|m| (m.pos, m.health))
        .collect()
}

fn printer_of(sim: &Sim, team: u32) -> &sim::world::Machine {
    sim.world
        .machines
        .values()
        .find(|m| m.model == Model::Printer && m.team == TeamId(team))
        .expect("a printer")
}

/// Q42: printing is the printers' own rule. Begun in tick 1's print step,
/// a print of 30 ticks completes in step 3 of tick 31; printers keep
/// printing until the team is at its cap.
#[test]
fn a_printer_prints_by_itself_one_bot_per_print_time_up_to_the_cap() {
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", "wait(1000)\n")], 30);
    assert!(bots(&s, 0).is_empty(), "a bot before the print time");
    assert_eq!(printer_of(&s, 0).printing, 1);
    run(&mut s, vec![], 1);
    assert_eq!(bots(&s, 0).len(), 1, "no bot after the print time");
    assert_eq!(
        bots(&s, 0)[0].0,
        TilePos::new(-3, 1),
        "the first free adjacent tile is north"
    );
    let bot = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Bot && m.team == TeamId(0))
        .unwrap();
    assert_eq!(bot.deployment.as_deref(), Some("bot"));
    assert_eq!(bot.name, format!("bot{}", bot.id.0));
    // The next print began in the same tick's print step.
    assert_eq!(printer_of(&s, 0).printing, 30);
    run(&mut s, vec![], 29);
    assert_eq!(bots(&s, 0).len(), 1, "a second bot before its print time");
    run(&mut s, vec![], 1);
    assert_eq!(bots(&s, 0).len(), 2, "the second bot, east");
    assert_eq!(s.world.bot_cap(TeamId(0)), 10);
    // A third print is in flight. Fill the cap by fiat, away from the
    // printer: the print in flight completes, the bots above the cap are
    // kept, and no further print begins.
    assert_eq!(printer_of(&s, 0).printing, 30);
    for x in -4..=3 {
        s.world.place(
            Model::Bot,
            TeamId(0),
            TilePos::new(x, -3),
            Some("bot".into()),
        );
    }
    assert_eq!(bots(&s, 0).len(), 10);
    run(&mut s, vec![], 30);
    assert_eq!(
        bots(&s, 0).len(),
        11,
        "the print begun under the cap completes; bots above it are kept"
    );
    assert_eq!(printer_of(&s, 0).printing, 0, "a print began at the cap");
    run(&mut s, vec![], 40);
    assert_eq!(bots(&s, 0).len(), 11);
    // Team 1 deployed nothing: its printer prints all the same, and its
    // bots run the empty program.
    assert!(!bots(&s, 1).is_empty());
}

/// Q42: printers take turns — the ready printer with the least id past
/// the team's print turn, wrapping to the least.
#[test]
fn the_rosters_are_each_teams_machines_as_a_scan_for_each_team_finds_them() {
    // T41: one pass over the machines, for the steps that go team by
    // team and for the hash. Run until bots exist and a print is in
    // flight, then compare with a scan of every machine for each team.
    let mut s = sim();
    run(&mut s, vec![], 45);
    let w = &s.world;
    let rosters = w.rosters();
    assert_eq!(
        rosters.keys().copied().collect::<Vec<_>>(),
        w.teams.keys().copied().collect::<Vec<_>>()
    );
    for (team, r) in &rosters {
        let own: Vec<_> = w
            .machines
            .values()
            .filter(|m| m.team == *team)
            .map(|m| m.id)
            .collect();
        assert_eq!(r.machines, own, "in id order");
        assert_eq!(r.printers, w.printers_of(*team));
        assert_eq!(r.bots, w.bots_of(*team));
        assert_eq!(w.cap_of(r.printers), w.bot_cap(*team));
        let printing = w
            .machines
            .values()
            .filter(|m| m.team == *team && m.model == Model::Printer && m.printing > 0)
            .count();
        assert_eq!(r.printing, printing);
        assert!(r.bots > 0 && r.printing > 0, "the case is not empty");
    }
    // A team with no machine has no entry.
    let mut s = sim();
    s.world.remove_team(TeamId(1));
    assert!(!s.world.rosters().contains_key(&TeamId(1)));
}

#[test]
fn printers_take_turns_by_entity_id() {
    let mut s = sim();
    // Team 0: printer 1 from the map, printer 3 by fiat; team 1's is 2.
    let p1 = printer_of(&s, 0).id;
    let p3 = s.world.place(
        Model::Printer,
        TeamId(0),
        TilePos::new(0, 0),
        Some("printer".into()),
    );
    assert!(p3 > p1);
    // Nineteen bots by fiat: a cap of twenty leaves a shortfall of one.
    let mut fiat = Vec::new();
    for y in [-3, -2] {
        for x in -4..=4 {
            fiat.push(s.world.place(
                Model::Bot,
                TeamId(0),
                TilePos::new(x, y),
                Some("bot".into()),
            ));
        }
    }
    fiat.push(s.world.place(
        Model::Bot,
        TeamId(0),
        TilePos::new(4, -1),
        Some("bot".into()),
    ));
    assert_eq!(bots(&s, 0).len(), 19);
    let printing = |s: &Sim, id| s.world.machines[&id].printing;
    let turn = |s: &Sim| s.world.teams[&TeamId(0)].print_turn;
    run(&mut s, vec![deploy(0, "bot", "wait(1000)\n")], 1);
    assert_eq!((printing(&s, p1), printing(&s, p3)), (30, 0));
    assert_eq!(turn(&s), p1, "the first print goes to the least id");
    s.world.remove(fiat[0]);
    run(&mut s, vec![], 1);
    assert_eq!(printing(&s, p3), 30, "the next turn is the next id");
    assert_eq!(turn(&s), p3);
    s.world.remove(fiat[1]);
    run(&mut s, vec![], 1);
    assert_eq!(turn(&s), p3, "no printer was ready, so the turn stays");
    // Tick 31: printer 1's print lands, and it is the only one ready for
    // the bot still short — past the greatest id, the turn wraps to it.
    // Tick 32: printer 3's lands, and the team is at its cap.
    run(&mut s, vec![], 28);
    assert_eq!(bots(&s, 0).len(), 18);
    assert_eq!(turn(&s), p1, "past the greatest id the turn wraps");
    assert_eq!(printing(&s, p1), 30);
    run(&mut s, vec![], 1);
    assert_eq!(bots(&s, 0).len(), 19);
    assert_eq!((printing(&s, p1), printing(&s, p3)), (29, 0));
    assert_eq!(turn(&s), p1, "at the cap, no print began");
}

#[test]
fn a_move_takes_its_ticks_and_a_tile_holds_one_machine() {
    let mut s = sim();
    run(
        &mut s,
        vec![deploy(0, "bot", "move('e')\nwait(1000)\n")],
        31,
    );
    assert_eq!(bots(&s, 0)[0].0, TilePos::new(-3, 1));
    // Tick 32: the bot's first slice begins the move (2 ticks): it lands in
    // step 3 of tick 33.
    run(&mut s, vec![], 1);
    assert_eq!(bots(&s, 0)[0].0, TilePos::new(-3, 1));
    assert!(
        s.world.occupied(TilePos::new(-2, 1)),
        "a moving bot occupies its target too"
    );
    run(&mut s, vec![], 1);
    assert_eq!(bots(&s, 0)[0].0, TilePos::new(-2, 1));
    // The second bot is printed north again, moves east, and stops short
    // of the first: it must not share the tile.
    run(&mut s, vec![], 60);
    let mut positions: Vec<TilePos> = bots(&s, 0).iter().map(|b| b.0).collect();
    positions.sort();
    positions.dedup();
    assert_eq!(positions.len(), bots(&s, 0).len(), "two bots on one tile");
}

#[test]
fn ore_is_picked_dropped_into_a_site_and_the_site_becomes_a_depot() {
    let program = "move('e')\nwhile True:\n    while me().load['ore'] < 10:\n        try:\n            pick('ore')\n        except ValueError:\n            wait(1)\n    try:\n        build('depot', -2, 2)\n    except ValueError:\n        pass\n    try:\n        drop('ore')\n    except ValueError:\n        wait(1)\n";
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", program)], 39);
    // Printed tick 31; moves east 32–33; picks 34–36 and 37–39.
    let bot = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Bot && m.team == TeamId(0))
        .expect("a bot");
    assert_eq!(bot.pos, TilePos::new(-2, 1));
    assert_eq!(
        bot.load["ore"],
        Num::from_int(10).unwrap(),
        "two picks of five"
    );
    let deposit = s
        .world
        .tile(TilePos::new(-3, 1))
        .unwrap()
        .deposit
        .as_ref()
        .unwrap();
    assert!(
        deposit.amount["ore"] < Num::from_int(50).unwrap(),
        "the deposit did not shrink"
    );
    // Tick 41: the site is placed (a build takes no ticks) and the drop
    // begins; it lands the same tick.
    run(&mut s, vec![], 3);
    let site = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Site)
        .expect("a site");
    assert_eq!(
        (site.pos, site.team, site.becomes),
        (TilePos::new(-2, 2), TeamId(0), Some(Model::Depot))
    );
    assert_eq!(
        site.store_capacity["ore"],
        Num::from_int(40).unwrap(),
        "a depot's price does not rise"
    );
    assert!(
        site.store["ore"] >= Num::from_int(10).unwrap(),
        "the first drop did not land"
    );
    // Four loads fill the site; construction then runs its 20 ticks. On
    // the tick the depot appears its store is empty; the bots keep hauling
    // into it afterwards.
    let mut appeared_at = None;
    for _ in 0..200 {
        s.step(&[], &[]);
        if let Some(depot) = s.world.machines.values().find(|m| m.model == Model::Depot) {
            assert_eq!(depot.pos, TilePos::new(-2, 2));
            assert_eq!(depot.deployment.as_deref(), Some("depot"));
            assert_eq!(
                depot.store["ore"],
                Num::ZERO,
                "a new building's store is empty"
            );
            assert!(!s.world.machines.values().any(|m| m.model == Model::Site));
            appeared_at = Some(s.world.tick);
            break;
        }
    }
    let appeared_at = appeared_at.expect("the site became a depot");
    assert!(
        appeared_at > 60 && appeared_at < 160,
        "at tick {appeared_at}"
    );
    run(&mut s, vec![], 30);
    let depot = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Depot)
        .unwrap();
    assert!(
        depot.store["ore"] > Num::ZERO,
        "the bots stopped hauling into the depot"
    );
}

/// The deposit beside team 0's start, and the tile east of it, where a
/// bot placed by fiat has room for a depot north, east and south of it.
const DEPOSIT: TilePos = TilePos::new(-3, 1);
const BESIDE_DEPOSIT: TilePos = TilePos::new(-2, 1);

fn int(n: i128) -> Num {
    Num::from_int(n).unwrap()
}

/// A bot of team 0 placed by fiat.
fn bot_at(s: &mut Sim, p: TilePos) -> EntityId {
    s.world.place(Model::Bot, TeamId(0), p, Some("bot".into()))
}

/// A depot of team 0 placed by fiat at `(x, y)`, holding `amount` of
/// `kind`.
fn depot_holding(s: &mut Sim, x: i32, y: i32, kind: &str, amount: i128) -> EntityId {
    depot_of(s, 0, x, y, kind, amount)
}

/// A depot of `team` placed by fiat at `(x, y)`, holding `amount` of
/// `kind`.
fn depot_of(s: &mut Sim, team: u32, x: i32, y: i32, kind: &str, amount: i128) -> EntityId {
    let id = s.world.place(
        Model::Depot,
        TeamId(team),
        TilePos::new(x, y),
        Some("depot".into()),
    );
    s.world
        .machines
        .get_mut(&id)
        .unwrap()
        .store
        .insert(kind.into(), int(amount));
    id
}

/// Mine the deposit out for good: no ore, and none growing back.
fn mine_out(s: &mut Sim) {
    let d = s.world.tile_mut(DEPOSIT).unwrap().deposit.as_mut().unwrap();
    d.amount.insert("ore".into(), Num::ZERO);
    d.regrowth.insert("ore".into(), Num::ZERO);
}

fn ore_in_deposit(s: &Sim) -> Num {
    s.world
        .tile(DEPOSIT)
        .unwrap()
        .deposit
        .as_ref()
        .unwrap()
        .amount["ore"]
}

/// What `pick(kind)` did for the bot `id` in the tick it was called in,
/// the first after this: the source its action takes from, or `None`
/// where the call was a `ValueError` before any action began — which is
/// checked here, with the sound a `pick` makes as it begins.
fn pick_begun(s: &mut Sim, id: EntityId, kind: &str) -> Option<PickSource> {
    let program = format!(
        "try:\n    pick('{kind}')\n    log('picked')\nexcept ValueError:\n    log('refused')\nwait(1000)\n"
    );
    run(s, vec![deploy(0, "bot", &program)], 1);
    let m = &s.world.machines[&id];
    let lines: Vec<&str> = m.log.iter().map(|l| l.text.as_str()).collect();
    let heard = s
        .world
        .sounds_prev
        .iter()
        .filter(|snd| snd.cause == "pick")
        .map(|snd| snd.pos)
        .collect::<Vec<_>>();
    match m.action.as_ref().map(|a| (a.name, a.effect.clone())) {
        Some(("pick", Effect::Pick { kind: k, from })) => {
            assert_eq!(k, kind);
            assert!(lines.is_empty(), "{lines:?}");
            assert_eq!(heard, [m.pos], "a pick sounds as it begins");
            Some(from)
        }
        // Refused in the tick it was called in, and main flow went on to
        // its `wait`: no pick was begun, and none was heard.
        Some(("wait", Effect::Wait)) => {
            assert_eq!(lines, ["refused"]);
            assert!(heard.is_empty(), "a refused pick made a sound");
            None
        }
        other => panic!("{other:?} {lines:?}"),
    }
}

/// The load of `kind` the bot `id` has once a pick begun in the last tick
/// has completed, `pick_ticks` after it began.
fn load_after_pick(s: &mut Sim, id: EntityId, kind: &str) -> Num {
    assert_eq!(s.world.data.model("bot").pick_ticks, 3);
    run(s, vec![], 2);
    assert!(s.world.machines[&id].action.is_none(), "still picking");
    s.world.machines[&id].load[kind]
}

/// Q72: a deposit that holds none of the kind is passed over, so a
/// mined-out deposit does not stand between a bot and a stocked depot.
#[test]
fn a_pick_beside_an_empty_deposit_takes_from_a_stocked_depot() {
    let mut s = sim();
    mine_out(&mut s);
    let bot = bot_at(&mut s, BESIDE_DEPOSIT);
    let depot = depot_holding(&mut s, -2, 2, "ore", 7);
    assert_eq!(
        pick_begun(&mut s, bot, "ore"),
        Some(PickSource::Depot(depot))
    );
    assert_eq!(load_after_pick(&mut s, bot, "ore"), int(5), "the pick rate");
    assert_eq!(s.world.machines[&depot].store["ore"], int(2));
    assert_eq!(ore_in_deposit(&s), Num::ZERO);
}

/// Q72: a depot that holds none is passed over too, so the older of two
/// depots being empty does not keep a bot from the younger.
#[test]
fn a_pick_beside_an_empty_depot_of_lower_id_takes_from_a_stocked_one() {
    let mut s = sim();
    // No deposit is beside (0, 0).
    let bot = bot_at(&mut s, TilePos::new(0, 0));
    let empty = depot_holding(&mut s, 0, 1, "ore", 0);
    let stocked = depot_holding(&mut s, 1, 0, "ore", 3);
    let also = depot_holding(&mut s, -1, 0, "ore", 9);
    assert!(empty < stocked && stocked < also);
    // Of the two that hold some, the lower id; and what it holds, which
    // is less than the pick rate.
    assert_eq!(
        pick_begun(&mut s, bot, "ore"),
        Some(PickSource::Depot(stocked))
    );
    assert_eq!(load_after_pick(&mut s, bot, "ore"), int(3));
    let stored = |id| s.world.machines[&id].store["ore"];
    assert_eq!(
        (stored(empty), stored(stocked), stored(also)),
        (Num::ZERO, Num::ZERO, int(9))
    );
}

/// Q72: deposits still come before depots, so a bot beside both mines
/// before it draws down the team's store.
#[test]
fn a_pick_beside_a_stocked_deposit_and_a_stocked_depot_takes_from_the_deposit() {
    let mut s = sim();
    let bot = bot_at(&mut s, BESIDE_DEPOSIT);
    let depot = depot_holding(&mut s, -2, 2, "ore", 7);
    let before = ore_in_deposit(&s);
    assert_eq!(
        pick_begun(&mut s, bot, "ore"),
        Some(PickSource::Deposit(DEPOSIT))
    );
    assert_eq!(load_after_pick(&mut s, bot, "ore"), int(5));
    assert_eq!(s.world.machines[&depot].store["ore"], int(7));
    assert!(ore_in_deposit(&s) < before, "the deposit did not shrink");
}

/// Q72: with no source that holds any, the call is a `ValueError` before
/// it begins — no action, no sound, nothing moved.
#[test]
fn a_pick_with_nothing_stocked_beside_it_is_refused_before_it_begins() {
    let mut s = sim();
    mine_out(&mut s);
    let bot = bot_at(&mut s, BESIDE_DEPOSIT);
    let north = depot_holding(&mut s, -2, 2, "ore", 0);
    let east = depot_holding(&mut s, -1, 1, "ore", 0);
    // A stocked depot two tiles off is not beside it.
    let far = depot_holding(&mut s, -2, -1, "ore", 7);
    assert_eq!(pick_begun(&mut s, bot, "ore"), None);
    run(&mut s, vec![], 3);
    assert_eq!(s.world.machines[&bot].load["ore"], Num::ZERO);
    let stored = |id| s.world.machines[&id].store["ore"];
    assert_eq!(
        (stored(north), stored(east), stored(far)),
        (Num::ZERO, Num::ZERO, int(7))
    );
    assert_eq!(ore_in_deposit(&s), Num::ZERO);
}

/// Q72: a bot with no free capacity for the kind is refused before the
/// pick begins, whatever beside it holds some.
#[test]
fn a_pick_by_a_full_bot_is_refused_before_it_begins() {
    let mut s = sim();
    let bot = bot_at(&mut s, BESIDE_DEPOSIT);
    let depot = depot_holding(&mut s, -2, 2, "ore", 7);
    let cap = s.world.data.model("bot").capacity["ore"];
    s.world
        .machines
        .get_mut(&bot)
        .unwrap()
        .load
        .insert("ore".into(), cap);
    let before = ore_in_deposit(&s);
    assert_eq!(pick_begun(&mut s, bot, "ore"), None);
    assert_eq!(s.world.machines[&bot].load["ore"], cap);
    assert_eq!(s.world.machines[&depot].store["ore"], int(7));
    assert_eq!(ore_in_deposit(&s), before, "at its cap, it grew by nothing");
}

/// Q72 and Q65: no deposit holds earth, so a deposit beside the bot is
/// passed over for it, and so is a depot that holds only ore; the earth
/// comes from the depot that holds some.
#[test]
fn a_pick_of_earth_takes_from_a_depot_that_holds_some() {
    let mut s = sim();
    let bot = bot_at(&mut s, BESIDE_DEPOSIT);
    let ore_only = depot_holding(&mut s, -2, 2, "ore", 7);
    let earthy = depot_holding(&mut s, -1, 1, "earth", 3);
    assert!(ore_only < earthy);
    assert_eq!(
        pick_begun(&mut s, bot, "earth"),
        Some(PickSource::Depot(earthy))
    );
    assert_eq!(load_after_pick(&mut s, bot, "earth"), int(3));
    assert_eq!(s.world.machines[&earthy].store["earth"], Num::ZERO);
    assert_eq!(s.world.machines[&ore_only].store["ore"], int(7));
    assert_eq!(s.world.machines[&bot].load["ore"], Num::ZERO);
}

/// A tile with no deposit beside it, and none beside the tiles west and
/// north of it: where a depot stands for two bots to work at once, one
/// from the west of it and one from the north.
const SHARED: TilePos = TilePos::new(0, 0);
const WEST_OF_SHARED: TilePos = TilePos::new(-1, 0);
const NORTH_OF_SHARED: TilePos = TilePos::new(0, 1);
/// Beside the tile north of [`SHARED`], and not beside the tile west.
const ASIDE: TilePos = TilePos::new(1, 1);

fn carry(s: &mut Sim, id: EntityId, kind: &str, amount: i128) {
    s.world
        .machines
        .get_mut(&id)
        .unwrap()
        .load
        .insert(kind.into(), int(amount));
}

fn carried(s: &Sim, id: EntityId, kind: &str) -> Num {
    s.world.machines[&id].load[kind]
}

fn held(s: &Sim, id: EntityId, kind: &str) -> Num {
    s.world.machines[&id].store[kind]
}

/// What `call` returned to each of `bots`, which are team 0's (Q75).
///
/// Every bot of the team is given a program that makes the call once and
/// keeps what it returns. The call begins an action in the first tick,
/// which completes `ticks` on, the action's own; and main flow goes on in
/// the slice after, whatever the action moved. So this fails if a bot's
/// call was refused, if its action took any other time, or if it
/// faulted; and if what the call returned is not a `num`.
fn returned(s: &mut Sim, call: &str, ticks: u64, bots: &[EntityId]) -> Vec<Num> {
    let name = call.split('(').next().unwrap();
    let health: Vec<Num> = bots.iter().map(|id| s.world.machines[id].health).collect();
    let program = format!("got = {call}\nlog('on')\nwait(1000)\n");
    let lines = |s: &Sim, id: &EntityId| -> Vec<String> {
        let log = &s.world.machines[id].log;
        log.iter().map(|l| l.text.clone()).collect()
    };
    run(s, vec![deploy(0, "bot", &program)], 1);
    let heard = s.world.sounds_prev.iter().filter(|snd| snd.cause == name);
    assert_eq!(heard.count(), bots.len(), "a `{name}` sounds as it begins");
    // In progress until the last of its ticks.
    for tick in 2..=ticks {
        for id in bots {
            let busy = s.world.machines[id].busy();
            assert_eq!(busy, Some(name), "before tick {tick}");
        }
        run(s, vec![], 1);
    }
    for id in bots {
        let m = &s.world.machines[id];
        assert!(m.action.is_none(), "{:?} after {ticks} ticks", m.action);
        assert!(lines(s, id).is_empty(), "{:?}", lines(s, id));
    }
    run(s, vec![], 1);
    bots.iter()
        .zip(health)
        .map(|(id, health)| {
            let m = &s.world.machines[id];
            assert_eq!(lines(s, id), ["on"], "main flow did not go on");
            assert_eq!(m.busy(), Some("wait"));
            assert_eq!(m.health, health, "a fault costs health");
            match m.program.as_ref().expect("a program").global("got") {
                Some(lang::Value::Num(n)) => n,
                other => panic!("`{call}` returned {other:?}, not a num"),
            }
        })
        .collect()
}

fn pick_ticks(s: &Sim) -> u64 {
    s.world.data.model("bot").pick_ticks
}

fn drop_ticks(s: &Sim) -> u64 {
    s.world.data.model("bot").drop_ticks
}

/// Q75: `pick` returns what the bot took as the action completed. With
/// more in the source than the rate and room for it, that is the rate —
/// from a deposit, and from a depot, of ore and of earth.
#[test]
fn a_pick_returns_the_amount_it_took() {
    let mut s = sim();
    let bot = bot_at(&mut s, BESIDE_DEPOSIT);
    let rate = s.world.data.model("bot").pick_rate["ore"];
    assert_eq!(rate, int(5));
    let ticks = pick_ticks(&s);
    assert_eq!(returned(&mut s, "pick('ore')", ticks, &[bot]), [rate]);
    assert_eq!(carried(&s, bot, "ore"), rate);

    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let depot = depot_holding(&mut s, 0, 1, "ore", 7);
    assert_eq!(returned(&mut s, "pick('ore')", ticks, &[bot]), [int(5)]);
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, depot, "ore")),
        (int(5), int(2))
    );

    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let depot = depot_holding(&mut s, 0, 1, "earth", 9);
    assert_eq!(s.world.data.model("bot").pick_rate["earth"], int(4));
    assert_eq!(returned(&mut s, "pick('earth')", ticks, &[bot]), [int(4)]);
    assert_eq!(
        (carried(&s, bot, "earth"), held(&s, depot, "earth")),
        (int(4), int(5))
    );
}

/// Q75: a source that holds less than the rate gives what it holds, and
/// a bot with less room than the rate takes what it has room for; the
/// call returns that part.
#[test]
fn a_pick_returns_the_part_the_source_held_or_the_bot_had_room_for() {
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let depot = depot_holding(&mut s, 0, 1, "ore", 3);
    let ticks = pick_ticks(&s);
    assert_eq!(returned(&mut s, "pick('ore')", ticks, &[bot]), [int(3)]);
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, depot, "ore")),
        (int(3), Num::ZERO)
    );

    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let depot = depot_holding(&mut s, 0, 1, "ore", 7);
    assert_eq!(s.world.data.model("bot").capacity["ore"], int(10));
    carry(&mut s, bot, "ore", 8);
    assert_eq!(returned(&mut s, "pick('ore')", ticks, &[bot]), [int(2)]);
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, depot, "ore")),
        (int(10), int(5))
    );
}

/// Q75: the source is chosen as the action begins and taken from as it
/// completes, of what it then holds. Two bots begin a pick from one depot
/// in one tick; the completions go by id, so the first takes its rate and
/// the second what is left — a part, or nothing. A pick that takes
/// nothing returns zero: it is no fault, its ticks and its sound are
/// spent, and no other source is tried, though a stocked depot stands
/// beside the bot.
#[test]
fn a_pick_returns_nothing_where_the_source_was_emptied_while_it_ran() {
    let mut s = sim();
    let first = bot_at(&mut s, WEST_OF_SHARED);
    let second = bot_at(&mut s, NORTH_OF_SHARED);
    assert!(first < second);
    let depot = depot_holding(&mut s, SHARED.x, SHARED.y, "ore", 5);
    // Beside the second bot alone, and of a higher id: not the one it
    // chose.
    let other = depot_holding(&mut s, ASIDE.x, ASIDE.y, "ore", 9);
    assert!(depot < other);
    let ticks = pick_ticks(&s);
    assert_eq!(
        returned(&mut s, "pick('ore')", ticks, &[first, second]),
        [int(5), Num::ZERO]
    );
    assert_eq!(
        (carried(&s, first, "ore"), carried(&s, second, "ore")),
        (int(5), Num::ZERO)
    );
    assert_eq!(
        (held(&s, depot, "ore"), held(&s, other, "ore")),
        (Num::ZERO, int(9))
    );

    // Seven in it: the rate to the first, and the two left to the second.
    let mut s = sim();
    let first = bot_at(&mut s, WEST_OF_SHARED);
    let second = bot_at(&mut s, NORTH_OF_SHARED);
    let depot = depot_holding(&mut s, SHARED.x, SHARED.y, "ore", 7);
    assert_eq!(
        returned(&mut s, "pick('ore')", ticks, &[first, second]),
        [int(5), int(2)]
    );
    assert_eq!(held(&s, depot, "ore"), Num::ZERO);

    // A deposit mined out under a pick, by fiat, gives nothing either.
    let mut s = sim();
    let bot = bot_at(&mut s, BESIDE_DEPOSIT);
    let program = "got = pick('ore')\nwait(1000)\n";
    run(&mut s, vec![deploy(0, "bot", program)], 1);
    let begun = s.world.machines[&bot].action.as_ref().map(|a| &a.effect);
    assert!(
        matches!(begun, Some(Effect::Pick { from, .. }) if *from == PickSource::Deposit(DEPOSIT)),
        "{begun:?}"
    );
    mine_out(&mut s);
    run(&mut s, vec![], ticks);
    let m = &s.world.machines[&bot];
    assert_eq!(m.busy(), Some("wait"), "main flow did not go on");
    assert_eq!(carried(&s, bot, "ore"), Num::ZERO);
    match m.program.as_ref().unwrap().global("got") {
        Some(lang::Value::Num(n)) => assert_eq!(n, Num::ZERO),
        other => panic!("`pick('ore')` returned {other:?}, not a num"),
    }
}

/// Q75: `drop` returns what the bot put as the action completed: its
/// whole load, where the store has room for it — of ore and of earth.
#[test]
fn a_drop_returns_the_amount_it_put() {
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let depot = depot_holding(&mut s, 0, 1, "ore", 0);
    carry(&mut s, bot, "ore", 6);
    let ticks = drop_ticks(&s);
    assert_eq!(returned(&mut s, "drop('ore')", ticks, &[bot]), [int(6)]);
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, depot, "ore")),
        (Num::ZERO, int(6))
    );

    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let depot = depot_holding(&mut s, 0, 1, "earth", 2);
    carry(&mut s, bot, "earth", 3);
    assert_eq!(returned(&mut s, "drop('earth')", ticks, &[bot]), [int(3)]);
    assert_eq!(
        (carried(&s, bot, "earth"), held(&s, depot, "earth")),
        (Num::ZERO, int(5))
    );
}

/// Q75: a store with less room than the load takes what it has room for;
/// the call returns that part, and the bot keeps the rest.
#[test]
fn a_drop_returns_the_part_the_store_had_room_for() {
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    assert_eq!(s.world.data.model("depot").store["ore"], int(500));
    let depot = depot_holding(&mut s, 0, 1, "ore", 497);
    carry(&mut s, bot, "ore", 6);
    let ticks = drop_ticks(&s);
    assert_eq!(returned(&mut s, "drop('ore')", ticks, &[bot]), [int(3)]);
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, depot, "ore")),
        (int(3), int(500))
    );
}

/// Q75: the store is chosen as the action begins and filled as it
/// completes, of the room it then has. Two bots begin a drop into one
/// depot in one tick; the completions go by id, so the first puts its
/// load and the second what there is still room for — a part, or
/// nothing. A drop that puts nothing returns zero: it is no fault, the
/// bot keeps its load, and no other store is tried, though a depot with
/// room stands beside the bot.
#[test]
fn a_drop_returns_nothing_where_the_store_was_filled_while_it_ran() {
    let mut s = sim();
    let first = bot_at(&mut s, WEST_OF_SHARED);
    let second = bot_at(&mut s, NORTH_OF_SHARED);
    assert!(first < second);
    // Room for six, and for four in the one beside the second bot alone:
    // the most room is what a drop chooses.
    let depot = depot_holding(&mut s, SHARED.x, SHARED.y, "ore", 494);
    let other = depot_holding(&mut s, ASIDE.x, ASIDE.y, "ore", 496);
    carry(&mut s, first, "ore", 6);
    carry(&mut s, second, "ore", 6);
    let ticks = drop_ticks(&s);
    assert_eq!(
        returned(&mut s, "drop('ore')", ticks, &[first, second]),
        [int(6), Num::ZERO]
    );
    assert_eq!(
        (carried(&s, first, "ore"), carried(&s, second, "ore")),
        (Num::ZERO, int(6))
    );
    assert_eq!(
        (held(&s, depot, "ore"), held(&s, other, "ore")),
        (int(500), int(496))
    );

    // Room for eight: the first bot's six, and two of the second's.
    let mut s = sim();
    let first = bot_at(&mut s, WEST_OF_SHARED);
    let second = bot_at(&mut s, NORTH_OF_SHARED);
    let depot = depot_holding(&mut s, SHARED.x, SHARED.y, "ore", 492);
    carry(&mut s, first, "ore", 6);
    carry(&mut s, second, "ore", 6);
    assert_eq!(
        returned(&mut s, "drop('ore')", ticks, &[first, second]),
        [int(6), int(2)]
    );
    assert_eq!(
        (carried(&s, second, "ore"), held(&s, depot, "ore")),
        (int(4), int(500))
    );
}

/// What `drop(kind)` did for the bot `id`, over the tick it was called in
/// and the one after: whether an action began, which lands in the tick
/// it begins in.
fn dropped(s: &mut Sim, id: EntityId, kind: &str) -> bool {
    assert_eq!(drop_ticks(s), 1);
    let program = format!(
        "try:\n    drop('{kind}')\n    log('dropped')\nexcept ValueError:\n    log('refused')\nwait(1000)\n"
    );
    run(s, vec![deploy(0, "bot", &program)], 1);
    let first: Vec<String> = s.world.machines[&id]
        .log
        .iter()
        .map(|l| l.text.clone())
        .collect();
    run(s, vec![], 1);
    let second: Vec<String> = s.world.machines[&id]
        .log
        .iter()
        .map(|l| l.text.clone())
        .collect();
    match (first.as_slice(), second.as_slice()) {
        ([], [line]) if line == "dropped" => true,
        ([line], []) if line == "refused" => false,
        other => panic!("{other:?}"),
    }
}

/// Q74: a depot is a source for `pick` whatever team it is of, chosen
/// with the others beside the bot by the order it always had. A rival's
/// depot, of the lower id, is taken from before the team's own: a depot
/// can be raided.
#[test]
fn a_pick_of_ore_takes_from_a_rivals_depot() {
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    assert_eq!(s.world.machines[&bot].team, TeamId(0));
    let theirs = depot_of(&mut s, 1, 1, 0, "ore", 7);
    let ours = depot_holding(&mut s, 0, 1, "ore", 9);
    assert!(theirs < ours);
    assert_eq!(s.world.machines[&theirs].team, TeamId(1));
    assert_eq!(
        pick_begun(&mut s, bot, "ore"),
        Some(PickSource::Depot(theirs))
    );
    assert_eq!(load_after_pick(&mut s, bot, "ore"), int(5));
    assert_eq!(
        (held(&s, theirs, "ore"), held(&s, ours, "ore")),
        (int(2), int(9))
    );
    // And with no depot beside the bot but the rival's.
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let theirs = depot_of(&mut s, 1, 1, 0, "ore", 7);
    assert_eq!(
        pick_begun(&mut s, bot, "ore"),
        Some(PickSource::Depot(theirs))
    );
    assert_eq!(load_after_pick(&mut s, bot, "ore"), int(5));
    assert_eq!(held(&s, theirs, "ore"), int(2));
}

/// Q74: a depot takes a `drop` whatever team it is of, chosen with the
/// others beside the bot by the room each has. A rival's depot with the
/// more room is filled before the team's own.
#[test]
fn a_drop_of_ore_goes_into_a_rivals_depot() {
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let ours = depot_holding(&mut s, 0, 1, "ore", 100);
    let theirs = depot_of(&mut s, 1, 1, 0, "ore", 20);
    assert!(ours < theirs);
    assert_eq!(s.world.machines[&theirs].team, TeamId(1));
    carry(&mut s, bot, "ore", 6);
    assert!(dropped(&mut s, bot, "ore"));
    assert_eq!(carried(&s, bot, "ore"), Num::ZERO);
    assert_eq!(
        (held(&s, theirs, "ore"), held(&s, ours, "ore")),
        (int(26), int(100))
    );
    // And with no depot beside the bot but the rival's.
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let theirs = depot_of(&mut s, 1, 1, 0, "ore", 20);
    carry(&mut s, bot, "ore", 6);
    assert!(dropped(&mut s, bot, "ore"));
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, theirs, "ore")),
        (Num::ZERO, int(26))
    );
}

/// Q74: a site takes a `drop` whatever team it is of, so a rival's site
/// can be filled, and built for it: the drop that fills it starts its
/// construction, and the depot that comes of it is the rival's.
#[test]
fn a_drop_of_ore_goes_into_a_rivals_site() {
    let mut s = sim();
    let bot = bot_at(&mut s, SHARED);
    let at = TilePos::new(1, 0);
    let site = s.world.place(Model::Site, TeamId(1), at, None);
    let price = s.world.price(TeamId(1), Model::Depot);
    assert_eq!(price["ore"], int(40));
    let m = s.world.machines.get_mut(&site).unwrap();
    m.becomes = Some(Model::Depot);
    m.store_capacity = price;
    m.store.insert("ore".into(), int(24));
    carry(&mut s, bot, "ore", 6);
    assert!(dropped(&mut s, bot, "ore"));
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, site, "ore")),
        (Num::ZERO, int(30))
    );
    assert_eq!(s.world.machines[&site].construction, None);
    // Ten more fill it.
    carry(&mut s, bot, "ore", 10);
    assert!(dropped(&mut s, bot, "ore"));
    assert_eq!(
        (carried(&s, bot, "ore"), held(&s, site, "ore")),
        (Num::ZERO, int(40))
    );
    assert!(s.world.machines[&site].construction.is_some());
    let ticks = s.world.data.model("depot").build_ticks;
    run(&mut s, vec![], ticks);
    let built = s
        .world
        .machines
        .values()
        .find(|m| m.pos == at)
        .expect("a building where the site stood");
    assert_eq!((built.model, built.team), (Model::Depot, TeamId(1)));
}

/// Q42: a printer's price is `cost + n × cost_step`, `n` the team's
/// printers and other printer sites; a depot's does not rise.
#[test]
fn a_printer_site_costs_more_for_every_printer_the_team_has() {
    let data = Data::load().unwrap();
    let pd = data.model("printer");
    let price = |n: i128| {
        pd.cost["ore"]
            .checked_add(
                pd.cost_step["ore"]
                    .checked_mul(Num::from_int(n).unwrap())
                    .unwrap(),
            )
            .unwrap()
    };
    let mut s = sim();
    assert_eq!(s.world.price(TeamId(0), Model::Printer)["ore"], price(1));
    assert_eq!(
        s.world.price(TeamId(0), Model::Depot)["ore"],
        data.model("depot").cost["ore"]
    );
    // A bot builds a printer site beside it: the starting printer counts,
    // the new site does not.
    run(
        &mut s,
        vec![deploy(0, "bot", "build('printer', -1, -1)\nwait(1000)\n")],
        1,
    );
    s.world.place(
        Model::Bot,
        TeamId(0),
        TilePos::new(-1, 0),
        Some("bot".into()),
    );
    run(&mut s, vec![], 2);
    let site = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Site)
        .expect("a printer site");
    assert_eq!(
        (site.pos, site.becomes),
        (TilePos::new(-1, -1), Some(Model::Printer))
    );
    assert_eq!(site.name, format!("printer{}", site.id.0));
    assert_eq!(site.store_capacity["ore"], price(1));
    // With the site standing, the next one costs one step more; team 1's
    // count is its own.
    assert_eq!(s.world.price(TeamId(0), Model::Printer)["ore"], price(2));
    assert_eq!(s.world.price(TeamId(1), Model::Printer)["ore"], price(1));
}

#[test]
fn a_printer_defends_itself_and_a_bot_at_zero_health_dies() {
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", "wait(1000)\n")], 1);
    // A team-0 bot beside team 1's printer, by fiat.
    let id = s.world.place(
        Model::Bot,
        TeamId(0),
        TilePos::new(2, 0),
        Some("bot".into()),
    );
    run(&mut s, vec![], 9);
    assert_eq!(
        s.world.machines[&id].health,
        Num::ONE,
        "nine ticks of defence"
    );
    run(&mut s, vec![], 1);
    // Tenth hit: health zero, `dying` raised; delivered at its next slice.
    assert_eq!(s.world.machines[&id].health, Num::ZERO);
    run(&mut s, vec![], 2);
    assert!(
        !s.world.machines.contains_key(&id),
        "dying with no hook is death"
    );
}

/// Q42: a team with no printer at the end of a tick is out, whatever
/// printer site it holds; a printer at zero health loses its print.
#[test]
fn losing_the_last_printer_ends_the_match_whatever_sites_remain() {
    let attack = "for m in see():\n    if m.model == 'printer' and m.team != me().team:\n        attack(m.id)\nwait(1000)\n";
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", attack)], 1);
    let printer1 = printer_of(&s, 1).id;
    assert_eq!(s.world.machines[&printer1].printing, 30);
    // Team 1's printer at one health, and a printer site of its own.
    s.world.machines.get_mut(&printer1).unwrap().health = Num::ONE;
    let site = s
        .world
        .place(Model::Site, TeamId(1), TilePos::new(3, -2), None);
    s.world.machines.get_mut(&site).unwrap().becomes = Some(Model::Printer);
    s.world.place(
        Model::Bot,
        TeamId(0),
        TilePos::new(2, 0),
        Some("bot".into()),
    );
    // Tick 2's slice begins the attack (3 ticks): it lands in tick 4.
    run(&mut s, vec![], 3);
    assert_eq!(s.world.machines[&printer1].health, Num::ZERO);
    assert_eq!(
        s.world.machines[&printer1].printing, 0,
        "a printer at zero health keeps its print"
    );
    let mut ended = None;
    for _ in 0..5 {
        let report = s.step(&[], &[]);
        if report.ended.is_some() {
            ended = report.ended;
            break;
        }
    }
    assert_eq!(
        ended,
        Some(Some(TeamId(0))),
        "team 1 has no printer: out, site or no site, and team 0 wins"
    );
    assert!(s.world.teams[&TeamId(1)].out);
    assert!(!s.world.machines.contains_key(&site));
}

/// A printer whose own program faults it to zero health loses its print
/// at once, in the fault's prologue, before step 3 could complete it.
#[test]
fn a_printer_faulted_to_zero_loses_its_print() {
    let mut s = sim();
    // A second printer keeps team 0 in the match; both begin a print in
    // tick 1, due in step 3 of tick 31.
    let p2 = s.world.place(
        Model::Printer,
        TeamId(0),
        TilePos::new(0, 0),
        Some("printer".into()),
    );
    run(
        &mut s,
        vec![deploy(0, "printer", "wait(30)\nx = 1 / 0\n")],
        1,
    );
    let p = printer_of(&s, 0).id;
    assert_ne!(p, p2);
    s.world.machines.get_mut(&p).unwrap().health = Num::ONE;
    run(&mut s, vec![], 29);
    assert_eq!(s.world.machines[&p].printing, 1);
    // Tick 31: the wait ended in tick 30, so the program faults in tick
    // 31's slice, before the print would complete in its step 3.
    run(&mut s, vec![], 1);
    assert!(s.world.machines.get(&p).is_none_or(|m| m.printing == 0));
    assert_eq!(
        bots(&s, 0).len(),
        1,
        "only the healthy printer's print completed"
    );
}

#[test]
fn a_fault_costs_health_and_a_faulting_program_dies_in_time() {
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", "x = 1 / 0\n")], 31);
    let id = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Bot && m.team == TeamId(0))
        .unwrap()
        .id;
    run(&mut s, vec![], 1);
    assert_eq!(
        s.world.machines[&id].health,
        Num::from_int(9).unwrap(),
        "one fault, one health"
    );
    run(&mut s, vec![], 8);
    assert_eq!(s.world.machines[&id].health, Num::ONE);
    run(&mut s, vec![], 3);
    assert!(
        !s.world.machines.contains_key(&id),
        "ten faults, ten health: dead"
    );
}

#[test]
fn a_redeploy_cancels_the_action_and_the_new_program_runs() {
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", "wait(500)\n")], 32);
    let id = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Bot && m.team == TeamId(0))
        .unwrap()
        .id;
    assert_eq!(s.world.machines[&id].busy(), Some("wait"));
    let mut redeploy = deploy(0, "bot", "log('new program')\nmove('e')\nwait(1000)\n");
    redeploy.tick = 33;
    s.step(&[redeploy], &[]);
    let m = &s.world.machines[&id];
    assert_eq!(
        m.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["new program"]
    );
    assert_eq!(
        m.busy(),
        Some("move"),
        "the wait was cancelled and the new program acted"
    );
}

#[test]
fn line_of_sight_vision_and_memory() {
    let mut s = sim();
    run(&mut s, vec![], 1);
    let mem = |s: &Sim, p: TilePos| {
        s.world.teams[&TeamId(0)].memory[s.world.tile_index(p).unwrap()].clone()
    };
    // The printer at (-3, 0) sees 8 tiles around, the rock itself included.
    assert_eq!(mem(&s, TilePos::new(-3, 0)).state, TileState::Visible);
    assert_eq!(
        mem(&s, TilePos::new(-1, 2)).state,
        TileState::Visible,
        "a rock with a clear line is seen"
    );
    // (0, 3) lies behind the rock at (-1, 2) along the ray: unknown.
    assert_eq!(mem(&s, TilePos::new(0, 3)).state, TileState::Unknown);
    // Team 1's printer at (3, 0) is 6 away: within vision 8.
    assert_eq!(mem(&s, TilePos::new(3, 0)).state, TileState::Visible);
    assert_eq!(
        mem(&s, TilePos::new(3, 0))
            .building
            .as_ref()
            .map(|b| b.model),
        Some(Model::Printer)
    );
    // A visible deposit's amount is the live one; a remembered tile keeps
    // its snapshot and tick.
    assert_eq!(
        mem(&s, TilePos::new(-3, 1)).deposit.as_ref().unwrap()["ore"],
        Num::from_int(50).unwrap()
    );
    let seen_at = mem(&s, TilePos::new(-3, 1)).seen_at;
    assert_eq!(seen_at, 1);
    // Resign team 0: its printer goes, and its memory stays as it was.
    let mut resign = Command::new(2, TeamId(0), 0, CommandKind::Resign);
    resign.tick = 2;
    let report = s.step(&[resign], &[]);
    assert!(s.world.teams[&TeamId(0)].out);
    assert_eq!(report.ended, Some(Some(TeamId(1))));
}

#[test]
fn commands_that_cannot_apply_on_their_tick_are_dropped() {
    let mut s = sim();
    let mark = Command::new(
        1,
        TeamId(0),
        0,
        CommandKind::Mark {
            at: TilePos::new(0, 0),
            plan: PlanKind::Building,
            value: Some("depot".into()),
        },
    );
    let report = s.step(std::slice::from_ref(&mark), &[]);
    assert!(report.dropped.is_empty());
    assert!(s.world.plans(TeamId(0), TilePos::new(0, 0)).is_some());
    // Validation refuses what can never apply.
    let bad = Command::new(1, TeamId(0), 0, CommandKind::SetSpeed(7));
    assert!(s.validate(&bad).is_err());
    let printer_plan = Command::new(
        1,
        TeamId(0),
        0,
        CommandKind::Mark {
            at: TilePos::new(0, 0),
            plan: PlanKind::Building,
            value: Some("printer".into()),
        },
    );
    assert!(
        s.validate(&printer_plan).is_ok(),
        "a printer plan is a plan like any other (Q42)"
    );
    let off = Command::new(
        1,
        TeamId(0),
        0,
        CommandKind::Unmark {
            at: TilePos::new(40, 0),
            plan: PlanKind::Paint,
        },
    );
    assert!(s.validate(&off).is_err());
    // A deploy whose bundle does not load is dropped on its tick (a peer
    // would have refused it at submission).
    let broken = Command::new(
        2,
        TeamId(0),
        0,
        CommandKind::Deploy {
            deployment: "bot".into(),
            bundle: bundle_of("def (:\n"),
        },
    );
    assert!(s.validate(&broken).is_err());
    let report = s.step(&[broken], &[]);
    assert_eq!(report.dropped.len(), 1);
    let _ = mark;
}

/// Q42, Q62, Q67, Q69: a team's deployments are one per model that runs
/// a program — `bot`, `printer`, `depot`, `solar`, `charger`, `pump`,
/// `tank`, `spout`, `incinerator` and `purifier` — and no others; a
/// pylon, an aqueduct, a landfill, a composter and a site run none.
#[test]
fn a_team_has_one_deployment_per_model() {
    let s = sim();
    for good in [
        "bot",
        "printer",
        "depot",
        "solar",
        "charger",
        "pump",
        "tank",
        "spout",
        "incinerator",
        "purifier",
    ] {
        assert!(s.validate(&deploy(0, good, "wait(1)\n")).is_ok());
    }
    for bad in [
        "1",
        "9",
        "red",
        "site",
        "pylon",
        "aqueduct",
        "landfill",
        "composter",
        "",
    ] {
        assert!(
            s.validate(&deploy(0, bad, "wait(1)\n")).is_err(),
            "`{bad}` accepted as a deployment"
        );
    }
    let snap = s.snapshot();
    let team = snap.teams.iter().find(|t| t.id == TeamId(0)).unwrap();
    assert_eq!(
        team.deployments.keys().cloned().collect::<Vec<_>>(),
        [
            "bot",
            "charger",
            "depot",
            "incinerator",
            "printer",
            "pump",
            "purifier",
            "solar",
            "spout",
            "tank"
        ]
    );
}

/// A tile a bot is moving onto is occupied for `build` as for `move`: a
/// site never lands under a bot (docs/02, Occupancy).
#[test]
fn a_build_refuses_a_tile_a_bot_is_moving_onto() {
    let program = "if me().pos[0] == -1:\n    move('e')\nelse:\n    try:\n        build('depot', 0, 0)\n    except ValueError:\n        log('refused')\nwait(1000)\n";
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", program)], 1);
    // The mover has the lower id, so its move begins first in the slice.
    let mover = s.world.place(
        Model::Bot,
        TeamId(0),
        TilePos::new(-1, 0),
        Some("bot".into()),
    );
    let builder = s.world.place(
        Model::Bot,
        TeamId(0),
        TilePos::new(0, -1),
        Some("bot".into()),
    );
    assert!(mover < builder);
    run(&mut s, vec![], 1);
    assert!(
        s.world.machines[&builder]
            .log
            .iter()
            .any(|l| l.text == "refused"),
        "the build was not refused"
    );
    assert!(!s.world.machines.values().any(|m| m.model == Model::Site));
    run(&mut s, vec![], 1);
    assert_eq!(s.world.machines[&mover].pos, TilePos::new(0, 0));
}

/// Tick 0's opening set applies with tick 1, before tick 1's own commands,
/// whatever their sequence numbers (docs/06, The command log).
#[test]
fn the_opening_set_applies_before_tick_ones_commands() {
    let mut s = sim();
    let mut opening = deploy(0, "bot", "wait(1)\n");
    opening.seq = 1;
    let mut newer = deploy(0, "bot", "wait(2)\n");
    newer.tick = 1;
    newer.seq = 0;
    let want = sim::tick::load_bundle(&bundle_of("wait(2)\n"), &s.world.limits)
        .unwrap()
        .version;
    s.step(&[opening, newer], &[]);
    let slot = &s.world.teams[&TeamId(0)].deployments["bot"];
    assert_eq!(slot.bundle.as_ref().map(|b| b.version), Some(want));
}

/// The previous tick's sounds are stored for `hear()`, so they are hashed:
/// two worlds that heard differently do not agree (docs/06).
#[test]
fn the_sounds_hear_reads_are_in_the_hash() {
    let mut s = sim();
    run(&mut s, vec![], 1);
    let before = s.state_hash();
    s.world.sounds_prev.push(sim::world::Sound {
        cause: "move".into(),
        pos: TilePos::new(0, 0),
        loudness: 1,
        tick: 1,
    });
    assert_ne!(s.state_hash(), before);
}

#[test]
fn the_markable_values_are_exactly_what_validation_accepts() {
    let data = Data::load().unwrap();
    let sim = sim();
    let mark = |plan, value: &str| {
        Command::new(
            1,
            TeamId(0),
            0,
            CommandKind::Mark {
                at: TilePos::new(0, 0),
                plan,
                value: Some(value.into()),
            },
        )
    };
    for plan in [
        PlanKind::Building,
        PlanKind::Paint,
        PlanKind::Overlay,
        PlanKind::Wire,
        PlanKind::Pipe,
    ] {
        let values = Sim::markable(&data, plan);
        assert!(!values.is_empty(), "{plan:?} has nothing to mark");
        for v in &values {
            assert!(sim.validate(&mark(plan, v)).is_ok(), "{plan:?} {v}");
        }
    }
    assert_eq!(
        Sim::markable(&data, PlanKind::Building),
        vec![
            "printer",
            "depot",
            "solar",
            "charger",
            "pylon",
            "pump",
            "tank",
            "spout",
            "aqueduct",
            "landfill",
            "composter",
            "incinerator",
            "purifier"
        ]
    );
    // A wire has no kinds: one value, and nothing else is a wire plan.
    assert_eq!(Sim::markable(&data, PlanKind::Wire), vec!["wire"]);
    assert!(sim.validate(&mark(PlanKind::Wire, "red")).is_err());
    // Nor has a pipe (Q67).
    assert_eq!(Sim::markable(&data, PlanKind::Pipe), vec!["pipe"]);
    assert!(sim.validate(&mark(PlanKind::Pipe, "wire")).is_err());
    for refused in ["site", "bot"] {
        assert!(sim.validate(&mark(PlanKind::Building, refused)).is_err());
    }
}

#[test]
fn the_snapshot_carries_each_teams_own_plans_and_no_one_elses() {
    let mut sim = sim();
    // One tick first: paint and overlay go only on ground the team has
    // seen (Q49), and its first sight lands in tick 1.
    sim.step(&[], &[]);
    let at = TilePos::new(0, 0);
    let mark = |team, plan, value: Option<&str>| {
        Command::new(
            2,
            TeamId(team),
            0,
            CommandKind::Mark {
                at,
                plan,
                value: value.map(str::to_string),
            },
        )
    };
    let before = sim.state_hash();
    let empty = sim.snapshot();
    assert!(empty.teams.iter().all(|t| t.plans.is_empty()));
    sim.step(
        &[
            mark(0, PlanKind::Paint, Some("red")),
            mark(0, PlanKind::Overlay, None),
        ],
        &[],
    );
    assert_ne!(sim.state_hash(), before, "a plan is world state");
    let snap = sim.snapshot();
    let mine = &snap.teams.iter().find(|t| t.id == TeamId(0)).unwrap().plans;
    assert_eq!(mine.len(), 1);
    let (p, plans) = &mine[0];
    assert_eq!(*p, at);
    assert_eq!(plans.paint, Some(sim::world::Plan::Set("red".into())));
    assert_eq!(plans.overlay, Some(sim::world::Plan::Clear));
    assert_eq!(plans.building, None);
    let theirs = &snap.teams.iter().find(|t| t.id == TeamId(1)).unwrap().plans;
    assert!(theirs.is_empty(), "plans are private");
}

/// Every log line team 0's bots write over `n` ticks, in order, the
/// opening set applied on the first.
fn bot_logs(s: &mut Sim, opening: Vec<Command>, n: u64) -> Vec<String> {
    let mut out = Vec::new();
    let mut cmds = opening;
    for (i, c) in cmds.iter_mut().enumerate() {
        c.seq = i as u32;
    }
    for t in 0..n {
        s.step(if t == 0 { &cmds } else { &[] }, &[]);
        for m in s.world.machines.values() {
            if m.team == TeamId(0) && m.model == Model::Bot {
                out.extend(m.log.iter().map(|l| l.text.clone()));
            }
        }
    }
    out
}

/// Q43: a printed bot has no color, `set_color` sets it, a sighting carries
/// it, and it survives a fault's restart and a redeploy.
#[test]
fn a_bot_sets_its_color_and_keeps_it_across_a_fault_and_a_redeploy() {
    let mut s = sim();
    let program = "log('start', me().color)\n\
                   if me().color is None:\n    set_color('red')\n\
                   log('seen', [m.color for m in see() if m.id == me().id][0])\n\
                   wait(3)\n\
                   x = 1 / 0\n";
    let logs = bot_logs(&mut s, vec![deploy(0, "bot", program)], 40);
    assert_eq!(
        logs[..3],
        ["start None", "seen red", "start red"],
        "{logs:?}"
    );
    let mut redeploy = deploy(0, "bot", "log('after', me().color)\nwait(1000)\n");
    redeploy.tick = s.world.tick + 1;
    let logs = bot_logs(&mut s, vec![redeploy], 2);
    assert!(logs.contains(&"after red".to_string()), "{logs:?}");
    let bot = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Bot && m.team == TeamId(0))
        .unwrap();
    assert_eq!(bot.color.as_deref(), Some("red"));
}

/// Q43: only a paint color or `None` is accepted, and only by a bot; a
/// building has no `color` attribute.
#[test]
fn set_color_takes_a_paint_color_or_none_and_buildings_have_no_color() {
    let mut s = sim();
    let bot = "for c in ['pink', 3, 'Red', 'red']:\n    try:\n        set_color(c)\n        log('took', c)\n    except ValueError:\n        log('refused', c)\n\
               set_color(None)\nlog('now', me().color)\nwait(1000)\n";
    let printer = "try:\n    me().color\nexcept AttributeError:\n    log('no color')\n\
                   try:\n    set_color('red')\nexcept ValueError:\n    log('refused')\nwait(1000)\n";
    let mut cmds = vec![deploy(0, "bot", bot), deploy(0, "printer", printer)];
    cmds[1].seq = 1;
    s.step(&cmds, &[]);
    let p = printer_of(&s, 0);
    assert_eq!(
        p.log.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["no color", "refused"]
    );
    let logs = bot_logs(&mut s, vec![], 40);
    assert_eq!(
        logs[..5],
        [
            "refused pink",
            "refused 3",
            "refused Red",
            "took red",
            "now None"
        ],
        "{logs:?}"
    );
}

/// Q43: a `dying` bot's hook may still set its color.
#[test]
fn a_dying_bot_may_set_its_color() {
    let mut s = sim();
    // The hook waits so the machine outlives the tick: `death`, raised as
    // the hook ends, removes it and its log with it.
    let program = "def on_dying():\n    set_color('blue')\n    log('dying', me().color)\n    wait(5)\n\
                   x = 1 / 0\n";
    let logs = bot_logs(&mut s, vec![deploy(0, "bot", program)], 60);
    assert!(logs.contains(&"dying blue".to_string()), "{logs:?}");
}

/// Q43: the color is world state, so two worlds alike but for one bot's
/// color do not agree. The worlds run one program, so the bundle's version
/// cannot be what tells them apart.
#[test]
fn a_bots_color_is_in_the_hash() {
    let mut s = sim();
    run(&mut s, vec![deploy(0, "bot", "wait(1000)\n")], 40);
    let id = s
        .world
        .machines
        .values()
        .find(|m| m.model == Model::Bot && m.team == TeamId(0))
        .unwrap()
        .id;
    let before = s.state_hash();
    s.world.machines.get_mut(&id).unwrap().color = Some("red".into());
    let red = s.state_hash();
    assert_ne!(red, before, "None and red");
    s.world.machines.get_mut(&id).unwrap().color = Some("blue".into());
    assert_ne!(s.state_hash(), red, "red and blue");
}

/// Q49: paint and overlay plans go only on ground the team has seen. A
/// mark on rock, on water, or on a tile still unknown to the team is
/// dropped on its tick — unknown checked first, so a refusal says nothing
/// the team could not see — while a building plan may go anywhere.
#[test]
fn paint_and_overlay_plans_go_only_on_ground_the_team_has_seen() {
    let mut s = sim();
    run(&mut s, vec![], 2);
    let team = TeamId(0);
    let state = |s: &Sim, p: TilePos| {
        let idx = s.world.tile_index(p).unwrap();
        s.world.teams[&team].memory[idx].state
    };
    let ground = TilePos::new(-3, -1);
    let rock = TilePos::new(-1, 2);
    assert_ne!(
        state(&s, ground),
        TileState::Unknown,
        "the start's ground is seen"
    );
    assert_ne!(state(&s, rock), TileState::Unknown, "the rock is in sight");
    // A ground tile the team has not seen yet: behind the rock, or past
    // its sight.
    let far = s
        .world
        .map
        .positions()
        .into_iter()
        .find(|p| {
            state(&s, *p) == TileState::Unknown
                && s.world.tile(*p).unwrap().terrain == sim::map::Terrain::Ground
        })
        .expect("some ground is still unknown to team 0");
    for (p, plan) in [
        (ground, PlanKind::Paint),
        (rock, PlanKind::Paint),
        (rock, PlanKind::Overlay),
        (far, PlanKind::Paint),
        (far, PlanKind::Overlay),
        (far, PlanKind::Building),
    ] {
        assert!(
            s.world.may_plan(team, p, plan).is_ok() == (p == ground || plan == PlanKind::Building),
            "{p:?} {plan:?}"
        );
    }
    assert!(
        s.world
            .may_plan(team, far, PlanKind::Paint)
            .unwrap_err()
            .contains("unknown"),
        "an unknown tile is refused as unknown, whatever lies there"
    );
    let tick = s.world.tick + 1;
    let mark = |seq, at, plan, value: &str| {
        Command::new(
            tick,
            team,
            seq,
            CommandKind::Mark {
                at,
                plan,
                value: Some(value.into()),
            },
        )
    };
    let report = s.step(
        &[
            mark(0, ground, PlanKind::Paint, "red"),
            mark(1, rock, PlanKind::Paint, "red"),
            mark(2, rock, PlanKind::Overlay, "a"),
            mark(3, far, PlanKind::Paint, "red"),
            mark(4, far, PlanKind::Building, "depot"),
        ],
        &[],
    );
    let plans = |p| s.world.plans(team, p).cloned().unwrap_or_default();
    assert!(plans(ground).paint.is_some(), "ground in sight takes paint");
    assert!(
        plans(rock).paint.is_none() && plans(rock).overlay.is_none(),
        "rock takes neither"
    );
    assert!(plans(far).paint.is_none(), "an unknown tile takes no paint");
    assert!(
        plans(far).building.is_some(),
        "a building plan may go anywhere"
    );
    assert_eq!(report.dropped.len(), 3, "{:?}", report.dropped);
}

/// 15 by 9 with a wall of rock down the middle and three teams, so a bot
/// walking east loses and regains tiles behind the wall.
const VISION_MAP: &str = r#"
name = "vision"
speed = 10
width = 15
height = 9
terrain = """
...............
.......#.......
.o.....#.....o.
.......#.......
...............
.......#.......
.......#.......
...o...#.......
...............
"""
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-6, 0]
[[team]]
start = [6, 0]
[[team]]
start = [0, -4]
"#;

/// Step 8 as `docs/06` states it and as it was first written: every tile
/// of the map, for one team, from that team's memory before the pass.
fn memory_by_a_walk_of_the_whole_map(
    s: &Sim,
    team: TeamId,
    before: &[TileMemory],
) -> Vec<TileMemory> {
    let w = &s.world;
    let visible = sim::sense::team_visible_tiles(w, team);
    let mut out = before.to_vec();
    for p in w.map.positions() {
        let idx = w.tile_index(p).unwrap();
        if visible.contains(&p) {
            let tile = &w.tiles[idx];
            out[idx] = TileMemory {
                state: TileState::Visible,
                seen_at: w.tick,
                terrain: tile.terrain,
                height: tile.height,
                water: tile.water,
                spring: tile.spring,
                sink: tile.sink,
                head: tile.head,
                sill: tile.sill,
                deposit: tile.deposit.as_ref().map(|d| d.amount.clone()),
                paint: tile.paint.clone(),
                overlay: tile.overlay.clone(),
                wires: tile.wires.clone(),
                pipes: tile.pipes.clone(),
                waste: tile.waste,
                dirt: tile.dirt,
                smog: tile.smog,
                building: w
                    .machines
                    .values()
                    .find(|m| m.is_building() && m.pos == p)
                    .map(MachineRecord::of),
            };
        } else if out[idx].state == TileState::Visible {
            out[idx].state = TileState::Remembered;
        }
    }
    out
}

#[test]
fn the_vision_pass_writes_what_a_walk_of_the_whole_map_writes() {
    let data = Data::load().unwrap();
    let mut s = Sim::new(Map::parse(VISION_MAP, &data).unwrap());
    // A bot a team that walks a loop, so tiles come into view and leave it.
    let walkers: Vec<_> = [(0, -6, 2), (1, 6, -2), (2, 0, -2)]
        .into_iter()
        .map(|(t, x, y)| {
            s.world.place(
                Model::Bot,
                TeamId(t),
                TilePos::new(x, y),
                Some("bot".into()),
            )
        })
        .collect();
    let walk = "while True:\n    for d in ['e', 'e', 'e', 'n', 'n', 'w', 'w', 'w', 's', 's']:\n        try:\n            move(d)\n        except ValueError:\n            wait(1)\n";
    let teams: Vec<TeamId> = s.world.teams.keys().copied().collect();
    let started: Vec<TilePos> = walkers.iter().map(|id| s.world.machines[id].pos).collect();
    let (mut demoted, mut moved) = (0usize, false);
    // A tile beside team 0's printer, in its sight throughout, whose
    // contents change under it and change back: the pass replaces a field
    // of a memory only where it differs (T42), so each kind of field is
    // made to differ, and then to differ again by going back.
    let changing = TilePos::new(-5, 0);
    let changing_idx = s.world.tile_index(changing).unwrap();
    let mut remembered_as: BTreeSet<String> = BTreeSet::new();
    let mut depot = None;
    for tick in 1..=80u64 {
        match tick {
            10 => {
                let tile = s.world.tile_mut(changing).unwrap();
                tile.paint = Some("red".into());
                tile.overlay = Some("a".into());
                s.world.lay_wire(TeamId(1), changing);
            }
            20 => {
                depot =
                    Some(
                        s.world
                            .place(Model::Depot, TeamId(0), changing, Some("depot".into())),
                    );
            }
            30 => {
                let tile = s.world.tile_mut(changing).unwrap();
                tile.paint = Some("blue".into());
                tile.overlay = None;
                s.world.remove_wire(TeamId(1), changing);
                s.world.remove(depot.take().unwrap());
            }
            40 => s.world.tile_mut(changing).unwrap().paint = None,
            _ => {}
        }
        let before: Vec<Vec<TileMemory>> = teams
            .iter()
            .map(|t| s.world.teams[t].memory.clone())
            .collect();
        let mut cmds = Vec::new();
        if tick == 1 {
            cmds = (0..3).map(|t| deploy(t, "bot", walk)).collect();
        }
        if tick == 50 {
            // Team 2 goes out: the pass leaves its memory as it stands.
            let mut resign = Command::new(tick, TeamId(2), 0, CommandKind::Resign);
            resign.tick = tick;
            cmds.push(resign);
        }
        s.step(&cmds, &[]);
        for (team, before) in teams.iter().zip(&before) {
            let t = &s.world.teams[team];
            let expected = if t.out {
                before.clone()
            } else {
                memory_by_a_walk_of_the_whole_map(&s, *team, before)
            };
            assert!(t.memory == expected, "tick {tick}, team {team:?}");
            // What the team holds as known is every tile its memory does
            // not say is unknown (T42), a team that is out included.
            let known: Vec<bool> = t
                .memory
                .iter()
                .map(|m| m.state != TileState::Unknown)
                .collect();
            assert!(t.known == known, "tick {tick}, team {team:?}");
            // What the team holds as seen is what its memory says it sees.
            let visible: Vec<usize> = (0..t.memory.len())
                .filter(|i| t.memory[*i].state == TileState::Visible)
                .collect();
            let mut seen = t.seen.clone();
            seen.sort_unstable();
            assert_eq!(seen, visible, "tick {tick}, team {team:?}");
            demoted += (0..before.len())
                .filter(|i| {
                    before[*i].state == TileState::Visible
                        && t.memory[*i].state == TileState::Remembered
                })
                .count();
        }
        moved |= walkers
            .iter()
            .zip(&started)
            .any(|(id, at)| s.world.machines.get(id).is_some_and(|m| m.pos != *at));
        // The hash reads the index in place of the memory, and a debug
        // build holds the two together as it does.
        let hash = s.state_hash();
        // A fork's copy carries the index with the memory it indexes.
        if tick % 20 == 0 {
            let copy = s.world.copy();
            for team in &teams {
                assert!(copy.teams[team].known == s.world.teams[team].known);
                assert!(copy.teams[team].memory == s.world.teams[team].memory);
            }
            let fork = sim::Fork::open(&s.save(), TeamId(0), false);
            assert_eq!(fork.state_hash(), Some(hash), "tick {tick}");
        }
        let mem = &s.world.teams[&TeamId(0)].memory[changing_idx];
        assert_eq!(mem.state, TileState::Visible, "tick {tick}");
        remembered_as.insert(format!(
            "{:?} {:?} {} {}",
            mem.paint,
            mem.overlay,
            mem.wires.len(),
            mem.building.is_some()
        ));
    }
    // Every content the changing tile was given was remembered in turn.
    assert_eq!(
        remembered_as.into_iter().collect::<Vec<_>>(),
        [
            "None None 0 false",
            "Some(\"blue\") None 0 false",
            "Some(\"red\") Some(\"a\") 1 false",
            "Some(\"red\") Some(\"a\") 1 true",
        ]
    );
    assert!(s.world.teams[&TeamId(2)].out, "the resignation landed");
    assert!(moved, "no walker moved, so the pass was never tested");
    assert!(
        demoted > 0,
        "no tile left view, so demotion was never tested"
    );
}
