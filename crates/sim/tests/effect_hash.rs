//! An action in progress in the state hash (`docs/06`, The state hash;
//! P19): what the action will do is written as a tag for its kind and then
//! its fields, so two worlds alike but for the kind of an effect, or for
//! one field of one, do not agree — and none of it is the text `Debug`
//! prints, which a renamed field would change with no rule changed.
//!
//! Every hash here is the world's whole state hash, read through
//! `Sim::state_hash` as a peer reads it.

use sim::world::{Action, Effect, Model, PickSource, Slot};
use sim::{Command, CommandKind, Data, EntityId, Map, Sim, TeamId, TilePos, bundle_of};
use std::collections::BTreeMap;

/// 9 by 7, origin at the centre. Team 0 starts at (-3, 0) and team 1 at
/// (3, 0), with open ground between them.
const MAP: &str = r#"
name = "test"
speed = 10
width = 9
height = 7
terrain = """
.........
.........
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

const P: TilePos = TilePos { x: 1, y: 2 };
const Q: TilePos = TilePos { x: 2, y: 1 };
const E: EntityId = EntityId(7);
const F: EntityId = EntityId(8);

fn ore() -> String {
    "ore".to_string()
}

/// The kind of effect that follows `e`'s, one value of it, and none after
/// the last: walked from `Effect::Move`, it yields one effect of every
/// kind. The match has no wildcard arm, so a kind that is added does not
/// compile here until it is given its place in the walk — and then
/// `every_kind_of_effect_and_every_field_of_one_is_told_apart` holds it
/// against every other.
///
/// The values share what they can — one tile, one entity, one kind of
/// resource — so that kinds with the same fields (a wire and a pipe on
/// one tile; an attack on a machine and a deconstruction of it) are told
/// apart by their tags alone.
fn kind_after(e: &Effect) -> Option<Effect> {
    Some(match e {
        Effect::Move { .. } => Effect::Pick {
            kind: ore(),
            from: PickSource::Deposit(P),
        },
        Effect::Pick { .. } => Effect::Drop {
            kind: ore(),
            into: E,
        },
        Effect::Drop { .. } => Effect::Build {
            model: Model::Depot,
            at: P,
            remove: None,
        },
        Effect::Build { .. } => Effect::Paint {
            at: P,
            slot: Slot::Paint,
            value: None,
        },
        Effect::Paint { .. } => Effect::Deconstruct { target: E },
        Effect::Deconstruct { .. } => Effect::Attack { target: E },
        Effect::Attack { .. } => Effect::Recharge { from: E },
        Effect::Recharge { .. } => Effect::Wire { at: P },
        Effect::Wire { .. } => Effect::Unwire { at: P },
        Effect::Unwire { .. } => Effect::Pipe { at: P },
        Effect::Pipe { .. } => Effect::Unpipe { at: P },
        Effect::Unpipe { .. } => Effect::Dig { at: P },
        Effect::Dig { .. } => Effect::Fill { at: P },
        Effect::Fill { .. } => Effect::Mine { at: P },
        Effect::Mine { .. } => Effect::Bonk { to: P, target: E },
        Effect::Bonk { .. } => Effect::Dump { kind: ore(), at: P },
        Effect::Dump { .. } => Effect::Wait,
        Effect::Wait => return None,
    })
}

/// One effect of every kind.
fn every_kind() -> Vec<Effect> {
    let mut kinds = vec![Effect::Move { to: P }];
    while let Some(next) = kinds.last().and_then(kind_after) {
        assert!(kinds.len() < 100, "the walk comes back on itself");
        kinds.push(next);
    }
    kinds
}

/// Effects that differ from one of `every_kind`'s, or from one another,
/// in one field: every field of every kind, each kind of a field that has
/// kinds of its own, and a field that may be absent both ways.
fn one_field_apart() -> Vec<Effect> {
    let stone = || "stone".to_string();
    vec![
        // A position: its x, its y, and the two the other way round.
        Effect::Move {
            to: TilePos { x: 2, y: 2 },
        },
        Effect::Move {
            to: TilePos { x: 1, y: 1 },
        },
        Effect::Move { to: Q },
        // A pick: its kind, and every source — two that hold a tile and
        // two that hold an entity, alike but for which they are.
        Effect::Pick {
            kind: stone(),
            from: PickSource::Deposit(P),
        },
        Effect::Pick {
            kind: ore(),
            from: PickSource::Deposit(Q),
        },
        Effect::Pick {
            kind: ore(),
            from: PickSource::Tile(P),
        },
        Effect::Pick {
            kind: ore(),
            from: PickSource::Tile(Q),
        },
        Effect::Pick {
            kind: ore(),
            from: PickSource::Depot(E),
        },
        Effect::Pick {
            kind: ore(),
            from: PickSource::Depot(F),
        },
        Effect::Pick {
            kind: ore(),
            from: PickSource::Store(E),
        },
        Effect::Pick {
            kind: ore(),
            from: PickSource::Store(F),
        },
        Effect::Drop {
            kind: stone(),
            into: E,
        },
        Effect::Drop {
            kind: ore(),
            into: F,
        },
        // A build: its model, its tile, and the building in the way —
        // none, one, another.
        Effect::Build {
            model: Model::Tank,
            at: P,
            remove: None,
        },
        Effect::Build {
            model: Model::Depot,
            at: Q,
            remove: None,
        },
        Effect::Build {
            model: Model::Depot,
            at: P,
            remove: Some(E),
        },
        Effect::Build {
            model: Model::Depot,
            at: P,
            remove: Some(F),
        },
        // A paint: its tile, its slot, and its value — none, the empty
        // string, one, another.
        Effect::Paint {
            at: Q,
            slot: Slot::Paint,
            value: None,
        },
        Effect::Paint {
            at: P,
            slot: Slot::Overlay,
            value: None,
        },
        Effect::Paint {
            at: P,
            slot: Slot::Paint,
            value: Some(String::new()),
        },
        Effect::Paint {
            at: P,
            slot: Slot::Paint,
            value: Some("red".to_string()),
        },
        Effect::Paint {
            at: P,
            slot: Slot::Paint,
            value: Some("blue".to_string()),
        },
        Effect::Paint {
            at: P,
            slot: Slot::Overlay,
            value: Some("red".to_string()),
        },
        Effect::Deconstruct { target: F },
        Effect::Attack { target: F },
        Effect::Recharge { from: F },
        Effect::Wire { at: Q },
        Effect::Unwire { at: Q },
        Effect::Pipe { at: Q },
        Effect::Unpipe { at: Q },
        Effect::Dig { at: Q },
        Effect::Fill { at: Q },
        Effect::Mine { at: Q },
        Effect::Bonk { to: Q, target: E },
        Effect::Bonk { to: P, target: F },
        Effect::Dump {
            kind: stone(),
            at: P,
        },
        Effect::Dump { kind: ore(), at: Q },
    ]
}

/// The world's hash with `effect` in progress on its first machine, under
/// one name and with the same ticks to go whatever the effect: the record
/// of the machine reads those two and nothing else of its action, so two
/// of these differ by what the hash writes of the effect and by nothing
/// else.
fn hash_with(s: &mut Sim, effect: &Effect) -> u64 {
    let m = s.world.machines.values_mut().next().expect("a machine");
    m.action = Some(Action {
        name: "act",
        remaining: 3,
        effect: effect.clone(),
    });
    s.state_hash()
}

#[test]
fn every_kind_of_effect_and_every_field_of_one_is_told_apart() {
    let kinds = every_kind();
    assert_eq!(kinds.last(), Some(&Effect::Wait), "the walk's end");
    let mut effects = kinds;
    effects.extend(one_field_apart());
    let mut s = sim();
    let idle = s.state_hash();
    let mut seen: BTreeMap<u64, &Effect> = BTreeMap::new();
    for e in &effects {
        let hash = hash_with(&mut s, e);
        assert_ne!(hash, idle, "{e:?} hashes as no action at all");
        assert_eq!(hash, hash_with(&mut s, e), "{e:?} hashes two ways");
        if let Some(other) = seen.insert(hash, e) {
            panic!("{other:?} and {e:?} hash alike");
        }
    }
    assert_eq!(seen.len(), effects.len());
}

/// Two worlds a match reached, alike but for where one bot's move in
/// progress will put it, do not agree — and put back, they do, so the
/// field is all that told them apart.
#[test]
fn two_machines_alike_but_for_one_field_of_an_effect_in_progress_hash_apart() {
    let mut s = sim();
    let pace = "while True:\n    move('e')\n    move('w')\n";
    let deploy = Command::new(
        0,
        TeamId(0),
        0,
        CommandKind::Deploy {
            deployment: "bot".into(),
            bundle: bundle_of(pace),
        },
    );
    s.step(&[deploy], &[]);
    // Run until a bot is in a move.
    let mut moving = None;
    for _ in 0..200 {
        moving = s.world.machines.values().find_map(|m| match &m.action {
            Some(Action {
                effect: Effect::Move { to },
                ..
            }) => Some((m.id, *to)),
            _ => None,
        });
        if moving.is_some() {
            break;
        }
        s.step(&[], &[]);
    }
    let (id, to) = moving.expect("a bot in a move");
    let before = s.state_hash();
    let put = |s: &mut Sim, to: TilePos| {
        let action = s.world.machines.get_mut(&id).unwrap().action.as_mut();
        action.unwrap().effect = Effect::Move { to };
        s.state_hash()
    };
    let elsewhere = TilePos { x: to.x, y: 3 };
    assert_ne!(elsewhere, to);
    assert_ne!(put(&mut s, elsewhere), before, "a move to another tile");
    assert_eq!(put(&mut s, to), before, "and to the tile it was to");
}
