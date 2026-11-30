//! The records a program reads (`docs/02`, A machine's attributes; Senses):
//! machine records, tile records and sounds as language values.

use crate::command::TeamId;
use crate::map::TilePos;
use crate::world::{
    GridFigures, MachineRecord, NetworkFigures, Sound, TileMemory, TileState, World,
};
use lang::Num;
use lang::value::{DictObj, ListObj, Record, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub fn int(i: i128) -> Value {
    Value::Num(Num::from_int(i).unwrap_or(Num::ZERO))
}

pub fn pos_value(p: TilePos) -> Value {
    Value::tuple(vec![int(i128::from(p.x)), int(i128::from(p.y))])
}

pub fn opt_str(s: Option<&str>) -> Value {
    match s {
        Some(s) => Value::str(s),
        None => Value::None,
    }
}

/// A `dict` of resource kind to amount, as a host object.
pub fn amounts(world: &mut World, m: &BTreeMap<String, Num>) -> Value {
    let items: Vec<(Value, Value)> = m
        .iter()
        .map(|(k, v)| (Value::str(k), Value::Num(*v)))
        .collect();
    Value::Dict(Rc::new(DictObj {
        id: world.host_object_id(),
        items: RefCell::new(items),
    }))
}

pub fn list(world: &mut World, items: Vec<Value>) -> Value {
    Value::List(Rc::new(ListObj {
        id: world.host_object_id(),
        items: RefCell::new(items),
    }))
}

/// An amount of water in levels, a `num`, however finely the sim counts
/// it (`docs/09`): `parts` at `per_level` to a level.
pub fn levels(parts: u64, per_level: u32) -> Value {
    let (amount, per) = (
        Num::from_int(i128::from(parts)),
        Num::from_int(i128::from(per_level)),
    );
    match (amount, per) {
        (Ok(a), Ok(p)) => a.checked_div(p).map_or(Value::None, Value::Num),
        _ => Value::None,
    }
}

/// An amount of dirt in units of waste, a `num`, however finely the sim
/// counts it (`docs/10`, Dirty water): `grains` at `per_unit` to a unit
/// of waste, which is `waste.grains` in data.
pub fn waste_units(grains: u64, per_unit: u32) -> Value {
    levels(grains, per_unit)
}

fn record(type_name: &str, fields: Vec<(&str, Value)>) -> Value {
    Value::Record(Rc::new(Record {
        type_name: type_name.to_string(),
        fields: fields
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    }))
}

pub fn machine_record(world: &mut World, r: &MachineRecord) -> Value {
    let load = r.load.as_ref().map(|l| amounts(world, l));
    let store = r.store.as_ref().map(|s| amounts(world, s));
    let mut fields = vec![
        ("id", int(i128::from(r.id.0))),
        ("name", Value::str(&r.name)),
        ("kind", Value::str(r.kind)),
        ("model", Value::str(r.model.name())),
        ("team", int(i128::from(r.team.0))),
        // Its model's name (Q42); `None` for a site.
        ("deployment", opt_str(r.deployment.as_deref())),
        ("pos", pos_value(r.pos)),
        ("health", Value::Num(r.health)),
        ("busy", opt_str(r.busy)),
    ];
    if let Some(l) = load {
        fields.push(("load", l));
    }
    if let Some(c) = &r.color {
        fields.push(("color", opt_str(c.as_deref())));
    }
    if let Some(s) = store {
        fields.push(("store", s));
    }
    fields.push(("progress", int(i128::from(r.progress))));
    if let Some(t) = r.printing {
        fields.push(("printing", int(i128::from(t))));
    }
    // Power (`docs/08`): the charge held and the battery's capacity on
    // every machine, `flat` on a bot, `powered` and `grid` on a building.
    let battery = world.data.model(r.model.name()).battery;
    fields.push(("charge", Value::Num(r.charge)));
    fields.push(("battery", Value::Num(battery)));
    if let Some(flat) = r.flat {
        fields.push(("flat", Value::Bool(flat)));
    }
    if let Some(powered) = r.powered {
        fields.push(("powered", Value::Bool(powered)));
    }
    if let Some(grid) = r.grid {
        fields.push((
            "grid",
            match grid {
                Some(id) => int(i128::from(id.0)),
                None => Value::None,
            },
        ));
    }
    // A bot's pace (`docs/03`, Moving).
    if let Some(pace) = r.pace {
        fields.push(("pace", int(i128::from(pace))));
    }
    fields.push(("flooded", Value::Bool(r.flooded)));
    // The water network (`docs/09`): what its tank holds and the most it
    // can, in levels, on every machine; `watered` and `network` on a
    // building; `pouring` on a spout, and on a purifier (`docs/10`).
    let per_level = world.data.world.water.parts;
    let tank = world.data.model(r.model.name()).tank;
    fields.push(("water", levels(u64::from(r.water), per_level)));
    fields.push(("tank", levels(u64::from(tank), per_level)));
    if let Some(watered) = r.watered {
        fields.push(("watered", Value::Bool(watered)));
    }
    if let Some(network) = r.network {
        fields.push((
            "network",
            match network {
                Some(id) => int(i128::from(id.0)),
                None => Value::None,
            },
        ));
    }
    if let Some(pouring) = r.pouring {
        fields.push(("pouring", opt_str(pouring.map(|d| d.name()))));
    }
    // Waste (`docs/10`, What a program reads): `clogged` and `fouled` on
    // a building, and the dirt in its tank's water, in units of waste,
    // on every machine.
    if let Some(clogged) = r.clogged {
        fields.push(("clogged", Value::Bool(clogged)));
    }
    if let Some(fouled) = r.fouled {
        fields.push(("fouled", Value::Bool(fouled)));
    }
    let per_unit = world.data.world.waste.grains;
    fields.push(("dirt", waste_units(u64::from(r.dirt), per_unit)));
    // Whether a building burned waste in the last power step (`docs/11`,
    // What a program reads).
    if let Some(burning) = r.burning {
        fields.push(("burning", Value::Bool(burning)));
    }
    record("machine", fields)
}

/// One water network's figures, as `water()` returns them (`docs/09`,
/// What a program reads): every amount in levels.
pub fn water_record(f: &NetworkFigures, per_level: u32) -> Value {
    record(
        "water",
        vec![
            ("network", int(i128::from(f.network.0))),
            ("supply", levels(f.supply, per_level)),
            ("drain", levels(f.drain, per_level)),
            ("stored", levels(f.stored, per_level)),
            ("capacity", levels(f.capacity, per_level)),
        ],
    )
}

/// One grid's figures, as `power()` returns them (`docs/02`, Senses).
pub fn power_record(g: &GridFigures) -> Value {
    record(
        "power",
        vec![
            ("grid", int(i128::from(g.grid.0))),
            ("generation", Value::Num(g.generation)),
            ("drain", Value::Num(g.drain)),
            ("stored", Value::Num(g.stored)),
            ("capacity", Value::Num(g.capacity)),
        ],
    )
}

pub fn sound_record(s: &Sound) -> Value {
    record(
        "sound",
        vec![
            ("cause", Value::str(&s.cause)),
            ("pos", pos_value(s.pos)),
            ("loudness", int(i128::from(s.loudness))),
            ("tick", int(i128::from(s.tick))),
        ],
    )
}

/// A tile's record for `team`, or `None` for an unknown tile.
pub fn tile_record(world: &mut World, team: TeamId, p: TilePos) -> Value {
    let Some(idx) = world.tile_index(p) else {
        return Value::None;
    };
    let mem: TileMemory = world.teams[&team].memory[idx].clone();
    if mem.state == TileState::Unknown {
        return Value::None;
    }
    // The height as the team knows it: the tile's now, or as last seen.
    let (height, water, spring, sink) = if mem.state == TileState::Visible {
        let t = &world.tiles[idx];
        (t.height, t.water, t.spring, t.sink)
    } else {
        (mem.height, mem.water, mem.spring, mem.sink)
    };
    // The waste lying on it and the dirt in its water (Q69; `docs/10`),
    // as the team sees them or last saw them.
    let (waste, dirt) = if mem.state == TileState::Visible {
        let t = &world.tiles[idx];
        (t.waste, t.dirt)
    } else {
        (mem.waste, mem.dirt)
    };
    // Its smog, a whole number, the same way (Q70; `docs/11`).
    let smog = if mem.state == TileState::Visible {
        world.tiles[idx].smog
    } else {
        mem.smog
    };
    let per_unit = world.data.world.waste.grains;
    // Water is read in levels, a `num`, however finely the sim counts it.
    let per_level = world.data.world.water.parts;
    let in_levels = move |parts: u32| -> Value { levels(u64::from(parts), per_level) };
    let rate = |r: Option<u32>| r.map_or(Value::None, in_levels);
    let (terrain, deposit, paint, overlay, wires, pipes, building, seen_at) =
        if mem.state == TileState::Visible {
            // The world now.
            let tile = world.tiles[idx].clone();
            let building = world
                .machines
                .values()
                .find(|m| m.pos == p && m.is_building())
                .map(MachineRecord::of);
            (
                tile.terrain,
                tile.deposit.as_ref().map(|d| d.amount.clone()),
                tile.paint.clone(),
                tile.overlay.clone(),
                tile.wires.clone(),
                tile.pipes.clone(),
                building,
                world.tick,
            )
        } else {
            (
                mem.terrain,
                mem.deposit.clone(),
                mem.paint.clone(),
                mem.overlay.clone(),
                mem.wires.clone(),
                mem.pipes.clone(),
                mem.building.clone(),
                mem.seen_at,
            )
        };
    let state = match mem.state {
        TileState::Unknown => "unknown",
        TileState::Visible => "visible",
        TileState::Remembered => "remembered",
    };
    let deposit_v = match &deposit {
        Some(d) => amounts(world, d),
        None => Value::None,
    };
    let building_v = match &building {
        Some(b) => machine_record(world, b),
        None => Value::None,
    };
    // The teams with a wire on it, as sorted team numbers (Q62).
    let wires_v = {
        let teams: Vec<Value> = wires.iter().map(|t| int(i128::from(t.0))).collect();
        list(world, teams)
    };
    // And those with a pipe on it (Q67).
    let pipes_v = {
        let teams: Vec<Value> = pipes.iter().map(|t| int(i128::from(t.0))).collect();
        list(world, teams)
    };
    let plans = world.plans(team, p).cloned().unwrap_or_default();
    let plan_value = |pl: &Option<crate::world::Plan>| match pl {
        Some(crate::world::Plan::Set(v)) => Value::str(v),
        Some(crate::world::Plan::Clear) | None => Value::None,
    };
    let plans_v = {
        let items = vec![
            (Value::str("paint"), plan_value(&plans.paint)),
            (Value::str("overlay"), plan_value(&plans.overlay)),
            (Value::str("building"), plan_value(&plans.building)),
            // A wire plan to lay one reads `True`, to clear one `None`.
            (
                Value::str("wire"),
                match &plans.wire {
                    Some(crate::world::Plan::Set(_)) => Value::Bool(true),
                    _ => Value::None,
                },
            ),
            // A ground plan reads the height it asks for (Q65).
            (
                Value::str("ground"),
                match &plans.ground {
                    Some(crate::world::Plan::Set(v)) => v.parse::<i128>().map_or(Value::None, int),
                    _ => Value::None,
                },
            ),
            // A pipe plan reads as a wire plan does (Q67).
            (
                Value::str("pipe"),
                match &plans.pipe {
                    Some(crate::world::Plan::Set(_)) => Value::Bool(true),
                    _ => Value::None,
                },
            ),
        ];
        Value::Dict(Rc::new(DictObj {
            id: world.host_object_id(),
            items: RefCell::new(items),
        }))
    };
    record(
        "tile",
        vec![
            ("x", int(i128::from(p.x))),
            ("y", int(i128::from(p.y))),
            ("state", Value::str(state)),
            ("terrain", Value::str(terrain.name())),
            ("height", int(i128::from(height.level()))),
            ("water", in_levels(water)),
            ("spring", rate(spring)),
            ("sink", rate(sink)),
            ("deposit", deposit_v),
            ("building", building_v),
            ("seen_at", int(i128::from(seen_at))),
            ("paint", opt_str(paint.as_deref())),
            ("overlay", opt_str(overlay.as_deref())),
            ("wires", wires_v),
            ("pipes", pipes_v),
            // Dirt is read in units of waste, as water is in levels.
            ("waste", Value::Num(waste)),
            ("dirt", waste_units(u64::from(dirt), per_unit)),
            ("smog", int(i128::from(smog))),
            ("plans", plans_v),
        ],
    )
}
