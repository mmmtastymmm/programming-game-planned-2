//! The tuning tables behind `docs/02` and `docs/03`: `data/machines.toml`,
//! `data/world.toml` and `data/net.toml`, compiled in. Every number is a
//! `num`, read as an integer or as a string holding a `num` literal — a
//! TOML float is refused, since a float never enters `sim` (CLAUDE.md
//! rule 2). Every key is hash-affecting.

use lang::Num;
use std::collections::BTreeMap;

pub const MACHINES_TOML: &str = include_str!("../../../data/machines.toml");
pub const WORLD_TOML: &str = include_str!("../../../data/world.toml");
pub const NET_TOML: &str = include_str!("../../../data/net.toml");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataError {
    pub file: &'static str,
    pub message: String,
}

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

impl std::error::Error for DataError {}

type D<T> = Result<T, DataError>;

/// One model's row in `machines.toml`. A field a model lacks is zero or
/// empty; `docs/02`'s tables say which apply to which.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelData {
    pub vision: i64,
    pub hearing: i64,
    pub health: Num,
    pub death_threshold: Num,
    /// A bot's load capacity per kind.
    pub capacity: BTreeMap<String, Num>,
    /// A building's store capacity per kind.
    pub store: BTreeMap<String, Num>,
    /// A site's base price per kind, and what each building of the model
    /// and other site for one the team already has adds (Q42): its store
    /// capacity is `cost + n × cost_step`.
    pub cost: BTreeMap<String, Num>,
    pub cost_step: BTreeMap<String, Num>,
    pub pick_rate: BTreeMap<String, Num>,
    pub move_ticks: u64,
    pub pick_ticks: u64,
    pub drop_ticks: u64,
    pub attack_ticks: u64,
    pub print_ticks: u64,
    pub build_ticks: u64,
    pub deconstruct_ticks: u64,
    pub paint_ticks: u64,
    pub overlay_ticks: u64,
    pub unpaint_ticks: u64,
    pub unoverlay_ticks: u64,
    pub attack_range: i64,
    pub attack_damage: Num,
    pub defence_damage: Num,
    pub build_reach: i64,
    /// Power (`docs/08`): the battery's capacity, and charge per tick made
    /// and, by a building, used; what a printer uses more while it prints.
    pub battery: Num,
    pub generation: Num,
    pub drain: Num,
    pub print_drain: Num,
    /// The most charge one `recharge` takes from a building of the model.
    pub recharge_rate: Num,
    pub recharge_ticks: u64,
    /// A bot's price for a tile of wire, per kind, and the ticks to lay
    /// and remove one.
    pub wire_cost: BTreeMap<String, Num>,
    pub wire_ticks: u64,
    pub unwire_ticks: u64,
    /// The ticks to dig a tile down a level, to fill one up a level and
    /// to mine a rock away (`docs/03`, Changing the ground).
    pub dig_ticks: u64,
    pub fill_ticks: u64,
    pub mine_ticks: u64,
    /// Moving (`docs/03`, Moving): the most pace a bot gathers, the ticks
    /// a move onto a higher tile adds and one onto a lower tile saves,
    /// the ticks of a bonk, and the health a fall costs for each level
    /// beyond a step.
    pub pace_max: u64,
    pub up_ticks: u64,
    pub down_ticks: u64,
    pub bonk_ticks: u64,
    pub fall_damage: Num,
    /// How far a pylon joins a grid, and an aqueduct a water network, in
    /// tiles by squared distance.
    pub span: i64,
    /// Water (`docs/09`, The water network), each written in levels and
    /// kept in whole parts: the most the model's tank holds; what a
    /// building needs a tick, and a printer more while it prints; the
    /// well that covers so much of the need and moves no water; the most
    /// a pump lifts a tick, and the most a spout pours.
    pub tank: u32,
    pub water_drain: u32,
    pub print_water: u32,
    pub well: u32,
    pub pump_rate: u32,
    pub pour_rate: u32,
    /// A bot's price for a tile of pipe, per kind, and the ticks to lay
    /// and remove one (`docs/09`, Pipes and aqueducts).
    pub pipe_cost: BTreeMap<String, Num>,
    pub pipe_ticks: u64,
    pub unpipe_ticks: u64,
    /// Waste (`docs/10`; Q69), zero where a row says nothing. The ticks
    /// a bot's `dump` takes. The waste a building makes a tick whatever
    /// it is doing, and a printer more while it prints. The waste a
    /// composter destroys a tick, and an incinerator burns.
    pub dump_ticks: u64,
    pub waste_rate: Num,
    pub print_waste: Num,
    pub compost_rate: Num,
    pub burn_rate: Num,
    /// The most water a purifier passes a tick: written in levels and
    /// kept in whole parts, as `pump_rate` is.
    pub purify_rate: u32,
    /// The smog a building of the model makes in a tick it works
    /// (`docs/11`, Making it; Q70): a whole number, zero where a row
    /// says nothing.
    pub smog_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachinesData {
    pub kinds: Vec<String>,
    pub colors: Vec<String>,
    pub bots_per_printer: u64,
    pub name_max: usize,
    pub fault_damage: Num,
    pub models: BTreeMap<String, ModelData>,
    /// Loudness per sound cause.
    pub loudness: BTreeMap<String, i64>,
    /// The share of its battery at or below which a bot takes `low_power`,
    /// and the share a flat bot wakes at (Q62, Q63).
    pub low_power_level: Num,
    pub wake_level: Num,
    /// What a bot's call of each game builtin takes from its battery.
    pub charge_cost: BTreeMap<String, Num>,
}

impl MachinesData {
    /// The charge a bot's `low_power` level and wake level come to.
    pub fn low_power_charge(&self) -> Num {
        self.share_of_battery(self.low_power_level)
    }

    pub fn wake_charge(&self) -> Num {
        self.share_of_battery(self.wake_level)
    }

    fn share_of_battery(&self, share: Num) -> Num {
        self.models
            .get("bot")
            .and_then(|b| b.battery.checked_mul(share).ok())
            .unwrap_or(Num::ZERO)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainData {
    pub passable: bool,
    pub blocks_sight: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldData {
    pub terrain: BTreeMap<String, TerrainData>,
    pub height: HeightData,
    pub water: WaterData,
    pub waste: WasteData,
    pub smog: SmogData,
    /// Per resource kind: the largest cap and regrowth a map may set.
    pub deposit_max: BTreeMap<String, (Num, Num)>,
    pub overlays: Vec<String>,
    pub speed_steps: Vec<u64>,
}

/// `[height]` (`docs/03`, Height; Q65): the levels a tile may stand at,
/// what a map that names none gives, and how far apart a step may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeightData {
    pub max: u8,
    pub default: u8,
    pub lake_depth: u8,
    pub step: u8,
    /// The earth a level of a tile is, dug or filled.
    pub earth_per_level: u8,
}

/// `[water]` (`docs/09`; Q65): how water is counted and what its amounts
/// mean, every one a whole number of parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterData {
    /// Parts to a level of height.
    pub parts: u32,
    /// From this many parts up a tile is wet; below, damp.
    pub wet: u32,
    /// A tile holding this many parts or fewer dries.
    pub film: u32,
    /// The most a bot wades through.
    pub wade: u32,
    /// The most a map may give a spring or a sink, parts a tick.
    pub max_rate: u32,
    /// How many times the flow runs in a tick.
    pub passes: u32,
    /// The health a flooded machine loses a tick.
    pub flood_damage: Num,
    /// A bot that falls onto a tile holding this many parts or more
    /// takes no harm from the fall (`docs/03`, Moving).
    pub cushion: u32,
}

/// `[waste]` (`docs/10`, Data; Q69): how dirt is counted, what waste and
/// dirty water cost a machine, and how fast dirt breaks down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasteData {
    /// Grains of dirt to one unit of waste; never zero.
    pub grains: u32,
    /// The health a bot standing on a tile that holds waste loses a tick.
    pub damage: Num,
    /// The health a fouled building loses a tick.
    pub fouled_damage: Num,
    /// The grains of dirt a tile's water, and a tank's, loses a tick.
    pub decay: u32,
}

/// `[smog]` (`docs/11`, Data; Q70): how fast smog thins, and what it
/// does to a bot standing in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmogData {
    /// The smog every tile that holds any loses a tick; never zero.
    pub decay: u32,
    /// The smog on a tile from which a bot standing on it is harmed.
    pub harm: u32,
    /// The health such a bot loses a tick.
    pub damage: Num,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetData {
    pub delay: u64,
    pub stall_report_ticks: u64,
}

/// Everything the tables hold, loaded once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data {
    pub machines: MachinesData,
    pub world: WorldData,
    pub net: NetData,
}

impl Data {
    pub fn load() -> D<Data> {
        // The world table first: it says how finely water is counted,
        // and the machines' amounts of water are kept in those parts.
        let world = WorldData::parse(WORLD_TOML)?;
        Ok(Data {
            machines: MachinesData::parse_in(MACHINES_TOML, world.water.parts)?,
            world,
            net: NetData::parse(NET_TOML)?,
        })
    }

    pub fn model(&self, name: &str) -> &ModelData {
        self.machines
            .models
            .get(name)
            .unwrap_or_else(|| panic!("model {name} is not in machines.toml"))
    }
}

fn err(file: &'static str, message: impl Into<String>) -> DataError {
    DataError {
        file,
        message: message.into(),
    }
}

fn table(file: &'static str, text: &str) -> D<toml::Table> {
    text.parse::<toml::Table>()
        .map_err(|e| err(file, e.to_string()))
}

fn get<'a>(file: &'static str, t: &'a toml::Table, key: &str) -> D<&'a toml::Value> {
    t.get(key)
        .ok_or_else(|| err(file, format!("missing key `{key}`")))
}

/// A `num` from a TOML value: an integer, or a string holding a literal.
fn num(file: &'static str, key: &str, v: &toml::Value) -> D<Num> {
    match v {
        toml::Value::Integer(i) => {
            Num::from_int(i128::from(*i)).map_err(|_| err(file, format!("`{key}` is out of range")))
        }
        toml::Value::String(s) => {
            Num::parse_literal(s).ok_or_else(|| err(file, format!("`{key}` is not a num literal")))
        }
        toml::Value::Float(_) => Err(err(
            file,
            format!("`{key}` is a float; write a decimal as a string, e.g. \"2.5\""),
        )),
        _ => Err(err(file, format!("`{key}` is not a number"))),
    }
}

fn int(file: &'static str, key: &str, v: &toml::Value) -> D<i64> {
    match v {
        toml::Value::Integer(i) => Ok(*i),
        _ => Err(err(file, format!("`{key}` is not an integer"))),
    }
}

fn uint(file: &'static str, key: &str, v: &toml::Value) -> D<u64> {
    u64::try_from(int(file, key, v)?).map_err(|_| err(file, format!("`{key}` is negative")))
}

fn num_map(file: &'static str, key: &str, v: &toml::Value) -> D<BTreeMap<String, Num>> {
    let t = v
        .as_table()
        .ok_or_else(|| err(file, format!("`{key}` is not a table")))?;
    let mut out = BTreeMap::new();
    for (k, x) in t {
        out.insert(k.clone(), num(file, &format!("{key}.{k}"), x)?);
    }
    Ok(out)
}

fn strings(file: &'static str, key: &str, v: &toml::Value) -> D<Vec<String>> {
    let a = v
        .as_array()
        .ok_or_else(|| err(file, format!("`{key}` is not a list")))?;
    a.iter()
        .map(|x| {
            x.as_str()
                .map(str::to_string)
                .ok_or_else(|| err(file, format!("`{key}` holds a non-string")))
        })
        .collect()
}

impl MachinesData {
    /// The table, with its amounts of water counted as the shipped world
    /// table counts them ([`MachinesData::parse_in`]).
    pub fn parse(text: &str) -> D<MachinesData> {
        MachinesData::parse_in(text, WorldData::parse(WORLD_TOML)?.water.parts)
    }

    /// The table, with every amount of water — written in levels — kept
    /// in whole parts at `parts` to a level (`docs/09`): `water.parts`
    /// of the world table the match runs on.
    pub fn parse_in(text: &str, parts: u32) -> D<MachinesData> {
        const FILE: &str = "data/machines.toml";
        let t = table(FILE, text)?;
        let levels = |key: &str, v: &toml::Value| -> D<u32> {
            let amount = num(FILE, key, v)?;
            Num::from_int(i128::from(parts))
                .and_then(|p| amount.checked_mul(p))
                .ok()
                .and_then(Num::as_integral)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| {
                    err(
                        FILE,
                        format!(
                            "`{key}` is not a whole number of parts, at `water.parts` to a level"
                        ),
                    )
                })
        };
        let resource = get(FILE, &t, "resource")?
            .as_table()
            .ok_or_else(|| err(FILE, "`resource` is not a table"))?;
        let kinds = strings(FILE, "resource.kinds", get(FILE, resource, "kinds")?)?;
        let deployment = get(FILE, &t, "deployment")?
            .as_table()
            .ok_or_else(|| err(FILE, "`deployment` is not a table"))?;
        let colors = strings(FILE, "deployment.colors", get(FILE, deployment, "colors")?)?;
        let bots_per_printer = uint(
            FILE,
            "deployment.bots_per_printer",
            get(FILE, deployment, "bots_per_printer")?,
        )?;
        let name_max = usize::try_from(uint(
            FILE,
            "deployment.name_max",
            get(FILE, deployment, "name_max")?,
        )?)
        .map_err(|_| err(FILE, "name_max"))?;
        let fault_damage = num(
            FILE,
            "deployment.fault_damage",
            get(FILE, deployment, "fault_damage")?,
        )?;
        let models_t = get(FILE, &t, "model")?
            .as_table()
            .ok_or_else(|| err(FILE, "`model` is not a table"))?;
        let mut models = BTreeMap::new();
        for (name, mv) in models_t {
            let m = mv
                .as_table()
                .ok_or_else(|| err(FILE, format!("`model.{name}` is not a table")))?;
            let key = |k: &str| format!("model.{name}.{k}");
            let mut d = ModelData::default();
            for (k, v) in m {
                match k.as_str() {
                    "vision" => d.vision = int(FILE, &key(k), v)?,
                    "hearing" => d.hearing = int(FILE, &key(k), v)?,
                    "health" => d.health = num(FILE, &key(k), v)?,
                    "death_threshold" => d.death_threshold = num(FILE, &key(k), v)?,
                    "capacity" => d.capacity = num_map(FILE, &key(k), v)?,
                    "store" => d.store = num_map(FILE, &key(k), v)?,
                    "cost" => d.cost = num_map(FILE, &key(k), v)?,
                    "cost_step" => d.cost_step = num_map(FILE, &key(k), v)?,
                    "pick_rate" => d.pick_rate = num_map(FILE, &key(k), v)?,
                    "move_ticks" => d.move_ticks = uint(FILE, &key(k), v)?,
                    "pick_ticks" => d.pick_ticks = uint(FILE, &key(k), v)?,
                    "drop_ticks" => d.drop_ticks = uint(FILE, &key(k), v)?,
                    "attack_ticks" => d.attack_ticks = uint(FILE, &key(k), v)?,
                    "print_ticks" => d.print_ticks = uint(FILE, &key(k), v)?,
                    "build_ticks" => d.build_ticks = uint(FILE, &key(k), v)?,
                    "deconstruct_ticks" => d.deconstruct_ticks = uint(FILE, &key(k), v)?,
                    "paint_ticks" => d.paint_ticks = uint(FILE, &key(k), v)?,
                    "overlay_ticks" => d.overlay_ticks = uint(FILE, &key(k), v)?,
                    "unpaint_ticks" => d.unpaint_ticks = uint(FILE, &key(k), v)?,
                    "unoverlay_ticks" => d.unoverlay_ticks = uint(FILE, &key(k), v)?,
                    "attack_range" => d.attack_range = int(FILE, &key(k), v)?,
                    "attack_damage" => d.attack_damage = num(FILE, &key(k), v)?,
                    "defence_damage" => d.defence_damage = num(FILE, &key(k), v)?,
                    "build_reach" => d.build_reach = int(FILE, &key(k), v)?,
                    "battery" => d.battery = num(FILE, &key(k), v)?,
                    "generation" => d.generation = num(FILE, &key(k), v)?,
                    "drain" => d.drain = num(FILE, &key(k), v)?,
                    "print_drain" => d.print_drain = num(FILE, &key(k), v)?,
                    "recharge_rate" => d.recharge_rate = num(FILE, &key(k), v)?,
                    "recharge_ticks" => d.recharge_ticks = uint(FILE, &key(k), v)?,
                    "wire_cost" => d.wire_cost = num_map(FILE, &key(k), v)?,
                    "wire_ticks" => d.wire_ticks = uint(FILE, &key(k), v)?,
                    "unwire_ticks" => d.unwire_ticks = uint(FILE, &key(k), v)?,
                    "dig_ticks" => d.dig_ticks = uint(FILE, &key(k), v)?,
                    "fill_ticks" => d.fill_ticks = uint(FILE, &key(k), v)?,
                    "mine_ticks" => d.mine_ticks = uint(FILE, &key(k), v)?,
                    "pace_max" => d.pace_max = uint(FILE, &key(k), v)?,
                    "up_ticks" => d.up_ticks = uint(FILE, &key(k), v)?,
                    "down_ticks" => d.down_ticks = uint(FILE, &key(k), v)?,
                    "bonk_ticks" => d.bonk_ticks = uint(FILE, &key(k), v)?,
                    "fall_damage" => d.fall_damage = num(FILE, &key(k), v)?,
                    "span" => d.span = int(FILE, &key(k), v)?,
                    "tank" => d.tank = levels(&key(k), v)?,
                    "water_drain" => d.water_drain = levels(&key(k), v)?,
                    "print_water" => d.print_water = levels(&key(k), v)?,
                    "well" => d.well = levels(&key(k), v)?,
                    "pump_rate" => d.pump_rate = levels(&key(k), v)?,
                    "pour_rate" => d.pour_rate = levels(&key(k), v)?,
                    "pipe_cost" => d.pipe_cost = num_map(FILE, &key(k), v)?,
                    "pipe_ticks" => d.pipe_ticks = uint(FILE, &key(k), v)?,
                    "unpipe_ticks" => d.unpipe_ticks = uint(FILE, &key(k), v)?,
                    "dump_ticks" => d.dump_ticks = uint(FILE, &key(k), v)?,
                    "waste_rate" => d.waste_rate = num(FILE, &key(k), v)?,
                    "print_waste" => d.print_waste = num(FILE, &key(k), v)?,
                    "compost_rate" => d.compost_rate = num(FILE, &key(k), v)?,
                    "burn_rate" => d.burn_rate = num(FILE, &key(k), v)?,
                    "purify_rate" => d.purify_rate = levels(&key(k), v)?,
                    "smog_rate" => {
                        d.smog_rate = u32::try_from(uint(FILE, &key(k), v)?)
                            .map_err(|_| err(FILE, format!("`{}` is too large", key(k))))?
                    }
                    other => {
                        return Err(err(
                            FILE,
                            format!(
                                "`model.{name}.{other}` is not a field docs/02, docs/08, docs/09, docs/10 or docs/11 names"
                            ),
                        ));
                    }
                }
            }
            models.insert(name.clone(), d);
        }
        for required in [
            "bot",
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
            "purifier",
            "site",
        ] {
            if !models.contains_key(required) {
                return Err(err(FILE, format!("no `model.{required}`")));
            }
        }
        // Every buildable model has a price of both parts, neither
        // negative (Q42); a missing step would silently price at the base.
        for (name, m) in &models {
            if !m.cost.is_empty() && m.cost_step.is_empty() {
                return Err(err(
                    FILE,
                    format!("`model.{name}` has a `cost` but no `cost_step` (Q42)"),
                ));
            }
            for (part, map) in [("cost", &m.cost), ("cost_step", &m.cost_step)] {
                if let Some((k, _)) = map.iter().find(|(_, v)| **v < Num::ZERO) {
                    return Err(err(FILE, format!("`model.{name}.{part}.{k}` is negative")));
                }
            }
        }
        if models["printer"].print_ticks == 0 {
            return Err(err(FILE, "`model.printer.print_ticks` must be at least 1"));
        }
        let loud_t = get(FILE, &t, "loudness")?
            .as_table()
            .ok_or_else(|| err(FILE, "`loudness` is not a table"))?;
        let mut loudness = BTreeMap::new();
        for (k, v) in loud_t {
            loudness.insert(k.clone(), int(FILE, &format!("loudness.{k}"), v)?);
        }
        let power = get(FILE, &t, "power")?
            .as_table()
            .ok_or_else(|| err(FILE, "`power` is not a table"))?;
        let low_power_level = num(
            FILE,
            "power.low_power_level",
            get(FILE, power, "low_power_level")?,
        )?;
        let wake_level = num(FILE, "power.wake_level", get(FILE, power, "wake_level")?)?;
        let charge_cost = num_map(FILE, "power.cost", get(FILE, power, "cost")?)?;
        let data = MachinesData {
            kinds,
            colors,
            bots_per_printer,
            name_max,
            fault_damage,
            models,
            loudness,
            low_power_level,
            wake_level,
            charge_cost,
        };
        data.check_power()?;
        Ok(data)
    }

    /// The checks `docs/08` lists (Charge and batteries): what makes a
    /// flat bot sure to wake and able then to pay for any one call, and a
    /// printer never dark. Also that no power number is negative, and that
    /// every game builtin has a charge cost and nothing else does.
    fn check_power(&self) -> D<()> {
        const FILE: &str = "data/machines.toml";
        for (name, m) in &self.models {
            for (field, v) in [
                ("battery", m.battery),
                ("generation", m.generation),
                ("drain", m.drain),
                ("print_drain", m.print_drain),
                ("recharge_rate", m.recharge_rate),
                // Waste (`docs/10`): a rate is zero or more.
                ("waste_rate", m.waste_rate),
                ("print_waste", m.print_waste),
                ("compost_rate", m.compost_rate),
                ("burn_rate", m.burn_rate),
            ] {
                if v < Num::ZERO {
                    return Err(err(FILE, format!("`model.{name}.{field}` is negative")));
                }
            }
            if m.span < 0 {
                return Err(err(FILE, format!("`model.{name}.span` is negative")));
            }
            if let Some((k, _)) = m.wire_cost.iter().find(|(_, v)| **v < Num::ZERO) {
                return Err(err(
                    FILE,
                    format!("`model.{name}.wire_cost.{k}` is negative"),
                ));
            }
            if let Some((k, _)) = m.pipe_cost.iter().find(|(_, v)| **v < Num::ZERO) {
                return Err(err(
                    FILE,
                    format!("`model.{name}.pipe_cost.{k}` is negative"),
                ));
            }
        }
        let bot = &self.models["bot"];
        if bot.battery <= Num::ZERO {
            return Err(err(FILE, "`model.bot.battery` must be above zero"));
        }
        if bot.generation <= Num::ZERO {
            return Err(err(
                FILE,
                "`model.bot.generation` must be above zero: a bot's own solar is what wakes it (docs/08)",
            ));
        }
        if self.low_power_level <= Num::ZERO || self.low_power_level >= Num::ONE {
            return Err(err(
                FILE,
                "`power.low_power_level` must be above zero and below one",
            ));
        }
        if self.wake_level <= Num::ZERO || self.wake_level > Num::ONE {
            return Err(err(
                FILE,
                "`power.wake_level` must be above zero and at most one",
            ));
        }
        let wake = self.wake_charge();
        for (name, cost) in &self.charge_cost {
            if *cost < Num::ZERO {
                return Err(err(FILE, format!("`power.cost.{name}` is negative")));
            }
            if *cost > wake {
                return Err(err(
                    FILE,
                    format!(
                        "`power.cost.{name}` is above `wake_level` of the bot's battery: a bot that has woken could not pay for it (docs/08)"
                    ),
                ));
            }
        }
        let builtins: Vec<&str> = crate::host::BUILTINS.to_vec();
        for b in &builtins {
            if !self.charge_cost.contains_key(*b) {
                return Err(err(
                    FILE,
                    format!("no `power.cost.{b}`: every game builtin has a charge cost"),
                ));
            }
        }
        if let Some(extra) = self
            .charge_cost
            .keys()
            .find(|k| !builtins.contains(&k.as_str()))
        {
            return Err(err(
                FILE,
                format!("`power.cost.{extra}` is not a game builtin"),
            ));
        }
        let printer = &self.models["printer"];
        let need = printer
            .drain
            .checked_add(printer.print_drain)
            .unwrap_or(Num::MAX);
        if printer.generation < need {
            return Err(err(
                FILE,
                "`model.printer.generation` is below its `drain` plus its `print_drain`: a printer must never be dark (docs/08)",
            ));
        }
        Ok(())
    }
}

impl WorldData {
    pub fn parse(text: &str) -> D<WorldData> {
        const FILE: &str = "data/world.toml";
        let t = table(FILE, text)?;
        let terrain_t = get(FILE, &t, "terrain")?
            .as_table()
            .ok_or_else(|| err(FILE, "`terrain` is not a table"))?;
        let mut terrain = BTreeMap::new();
        for (name, v) in terrain_t {
            let row = v
                .as_table()
                .ok_or_else(|| err(FILE, format!("`terrain.{name}` is not a table")))?;
            let flag = |k: &str| -> D<bool> {
                get(FILE, row, k)?
                    .as_bool()
                    .ok_or_else(|| err(FILE, format!("`terrain.{name}.{k}` is not a bool")))
            };
            terrain.insert(
                name.clone(),
                TerrainData {
                    passable: flag("passable")?,
                    blocks_sight: flag("blocks_sight")?,
                },
            );
        }
        for required in ["ground", "rock"] {
            if !terrain.contains_key(required) {
                return Err(err(FILE, format!("no `terrain.{required}`")));
            }
        }
        let height_t = get(FILE, &t, "height")?
            .as_table()
            .ok_or_else(|| err(FILE, "`height` is not a table"))?;
        let level = |key: &str| -> D<u8> {
            let name = format!("height.{key}");
            let v = uint(FILE, &name, get(FILE, height_t, key)?)?;
            u8::try_from(v).map_err(|_| err(FILE, format!("`{name}` is above 255")))
        };
        let height = HeightData {
            max: level("max")?,
            default: level("default")?,
            lake_depth: level("lake_depth")?,
            step: level("step")?,
            earth_per_level: level("earth_per_level")?,
        };
        // A map writes a height as one digit; a default no tile could
        // stand at, a lake below the lowest level, and a step of nothing
        // are each a table no map could be read against.
        if height.max > 9 {
            return Err(err(
                FILE,
                "`height.max` is above 9, the most a map's digit holds",
            ));
        }
        if height.default > height.max {
            return Err(err(FILE, "`height.default` is above `height.max`"));
        }
        if height.lake_depth > height.default {
            return Err(err(FILE, "`height.lake_depth` is above `height.default`"));
        }
        if height.step == 0 {
            return Err(err(FILE, "`height.step` is zero"));
        }
        let water_t = get(FILE, &t, "water")?
            .as_table()
            .ok_or_else(|| err(FILE, "`water` is not a table"))?;
        let parts = |key: &str| -> D<u32> {
            let name = format!("water.{key}");
            let v = uint(FILE, &name, get(FILE, water_t, key)?)?;
            u32::try_from(v).map_err(|_| err(FILE, format!("`{name}` is too large")))
        };
        // `wet`, `wade`, `max_rate` and `cushion` are written in levels
        // and kept in parts, each a whole number of them.
        let per_level = parts("parts")?;
        let levels = |key: &str| -> D<u32> {
            let name = format!("water.{key}");
            let amount = num(FILE, &name, get(FILE, water_t, key)?)?;
            Num::from_int(i128::from(per_level))
                .and_then(|p| amount.checked_mul(p))
                .ok()
                .and_then(Num::as_integral)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| {
                    err(
                        FILE,
                        format!(
                            "`{name}` is not a whole number of parts, at `water.parts` to a level"
                        ),
                    )
                })
        };
        let water = WaterData {
            parts: per_level,
            wet: levels("wet")?,
            film: parts("film")?,
            wade: levels("wade")?,
            max_rate: levels("max_rate")?,
            passes: parts("passes")?,
            flood_damage: num(
                FILE,
                "water.flood_damage",
                get(FILE, water_t, "flood_damage")?,
            )?,
            cushion: levels("cushion")?,
        };
        // `docs/09`, Data: water thin enough to dry is never wet, and
        // what a bot wades is water. A level of nothing is no level.
        if water.parts == 0 {
            return Err(err(FILE, "`water.parts` is zero"));
        }
        if water.passes == 0 {
            return Err(err(FILE, "`water.passes` is zero"));
        }
        if water.film >= water.wet {
            return Err(err(FILE, "`water.film` is not below `water.wet`"));
        }
        if water.wet > water.wade {
            return Err(err(FILE, "`water.wet` is above `water.wade`"));
        }
        // `[waste]` (`docs/10`, Data): `grains` and `decay` whole
        // numbers of grains, the two damages nums.
        let waste_t = get(FILE, &t, "waste")?
            .as_table()
            .ok_or_else(|| err(FILE, "`waste` is not a table"))?;
        let grains = |key: &str| -> D<u32> {
            let name = format!("waste.{key}");
            let v = uint(FILE, &name, get(FILE, waste_t, key)?)?;
            u32::try_from(v).map_err(|_| err(FILE, format!("`{name}` is too large")))
        };
        let harm = |key: &str| -> D<Num> {
            let name = format!("waste.{key}");
            let v = num(FILE, &name, get(FILE, waste_t, key)?)?;
            if v < Num::ZERO {
                return Err(err(FILE, format!("`{name}` is negative")));
            }
            Ok(v)
        };
        let waste = WasteData {
            grains: grains("grains")?,
            damage: harm("damage")?,
            fouled_damage: harm("fouled_damage")?,
            decay: grains("decay")?,
        };
        // A unit of waste of no grains is no unit (`docs/10`, Data).
        if waste.grains == 0 {
            return Err(err(FILE, "`waste.grains` is zero"));
        }
        // `[smog]` (`docs/11`, Data): `decay` and `harm` whole numbers
        // of smog, `damage` a num.
        let smog_t = get(FILE, &t, "smog")?
            .as_table()
            .ok_or_else(|| err(FILE, "`smog` is not a table"))?;
        let amount = |key: &str| -> D<u32> {
            let name = format!("smog.{key}");
            let v = uint(FILE, &name, get(FILE, smog_t, key)?)?;
            u32::try_from(v).map_err(|_| err(FILE, format!("`{name}` is too large")))
        };
        let smog = SmogData {
            decay: amount("decay")?,
            harm: amount("harm")?,
            damage: num(FILE, "smog.damage", get(FILE, smog_t, "damage")?)?,
        };
        // Smog that never thins never clears (`docs/11`, Data).
        if smog.decay == 0 {
            return Err(err(FILE, "`smog.decay` is zero"));
        }
        if smog.damage < Num::ZERO {
            return Err(err(FILE, "`smog.damage` is negative"));
        }
        let dep_t = get(FILE, &t, "deposit")?
            .as_table()
            .ok_or_else(|| err(FILE, "`deposit` is not a table"))?;
        let mut deposit_max = BTreeMap::new();
        for (kind, v) in dep_t {
            let row = v
                .as_table()
                .ok_or_else(|| err(FILE, format!("`deposit.{kind}` is not a table")))?;
            let cap = num(FILE, "max_cap", get(FILE, row, "max_cap")?)?;
            let regrowth = num(FILE, "max_regrowth", get(FILE, row, "max_regrowth")?)?;
            deposit_max.insert(kind.clone(), (cap, regrowth));
        }
        let mark = get(FILE, &t, "mark")?
            .as_table()
            .ok_or_else(|| err(FILE, "`mark` is not a table"))?;
        let overlays = strings(FILE, "mark.overlays", get(FILE, mark, "overlays")?)?;
        let speed = get(FILE, &t, "speed")?
            .as_table()
            .ok_or_else(|| err(FILE, "`speed` is not a table"))?;
        let steps_v = get(FILE, speed, "steps")?
            .as_array()
            .ok_or_else(|| err(FILE, "`speed.steps` is not a list"))?;
        let mut speed_steps = Vec::new();
        for s in steps_v {
            speed_steps.push(uint(FILE, "speed.steps", s)?);
        }
        Ok(WorldData {
            terrain,
            height,
            water,
            waste,
            smog,
            deposit_max,
            overlays,
            speed_steps,
        })
    }
}

impl NetData {
    pub fn parse(text: &str) -> D<NetData> {
        const FILE: &str = "data/net.toml";
        let t = table(FILE, text)?;
        Ok(NetData {
            delay: uint(FILE, "delay", get(FILE, &t, "delay")?)?,
            stall_report_ticks: uint(
                FILE,
                "stall_report_ticks",
                get(FILE, &t, "stall_report_ticks")?,
            )?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_tables_load() {
        let d = Data::load().expect("data");
        assert_eq!(d.machines.kinds, ["ore", "earth", "waste"]);
        assert_eq!(d.machines.colors[0], "red");
        assert_eq!(d.model("bot").move_ticks, 2);
        assert_eq!(d.model("bot").pace_max, 2);
        assert_eq!(d.world.water.cushion, 500);
        assert_eq!(d.model("printer").defence_damage, Num::ONE);
        assert!(d.world.terrain["rock"].blocks_sight);
        assert_eq!(d.net.delay, 3);
        assert_eq!(d.world.speed_steps[0], 0);
    }

    #[test]
    fn a_float_is_refused_with_the_fix_named() {
        let text = MACHINES_TOML.replace("fault_damage = 1", "fault_damage = 1.5");
        let e = MachinesData::parse(&text).expect_err("float");
        assert!(e.message.contains("string"), "{e}");
        let text = MACHINES_TOML.replace("fault_damage = 1", "fault_damage = \"1.5\"");
        let d = MachinesData::parse(&text).expect("string literal");
        assert_eq!(d.fault_damage, Num::parse_literal("1.5").unwrap());
    }

    /// Q62, Q63 (`docs/08`, Charge and batteries): the data a flat bot's
    /// waking and a printer's never being dark rest on is checked at load.
    #[test]
    fn power_data_that_could_lock_a_team_is_refused() {
        let swap = |from: &str, to: &str| {
            assert!(
                MACHINES_TOML.contains(from),
                "the shipped table lacks {from:?}"
            );
            MachinesData::parse(&MACHINES_TOML.replace(from, to))
                .expect_err(to)
                .message
        };
        assert!(swap("generation = \"0.1\"", "generation = 0").contains("solar"));
        assert!(swap("battery = 100", "battery = 0").contains("battery"));
        assert!(
            swap("generation = 6\ndrain = 1", "generation = 1\ndrain = 1")
                .contains("never be dark")
        );
        assert!(
            swap("low_power_level = \"0.2\"", "low_power_level = 1").contains("low_power_level")
        );
        assert!(swap("wake_level = \"0.2\"", "wake_level = 0").contains("wake_level"));
        // A call that costs more than a woken bot holds could never be paid.
        assert!(swap("attack = 2", "attack = 21").contains("woken"));
        assert!(swap("attack = 2\n", "").contains("power.cost.attack"));
        assert!(swap("attack = 2", "attack = 2\nteleport = 1").contains("teleport"));
        let d = Data::load().expect("data");
        assert_eq!(d.machines.wake_charge(), Num::from_int(20).unwrap());
        assert_eq!(d.machines.low_power_charge(), Num::from_int(20).unwrap());
    }

    /// Q42: a buildable model needs both parts of its price, neither
    /// negative, and a print takes at least a tick.
    #[test]
    fn a_price_needs_a_step_and_neither_part_negative() {
        let no_step = MACHINES_TOML.replace("cost_step = { ore = 50 }", "");
        let e = MachinesData::parse(&no_step).expect_err("no cost_step");
        assert!(e.message.contains("cost_step"), "{e}");
        let negative =
            MACHINES_TOML.replace("cost_step = { ore = 50 }", "cost_step = { ore = -60 }");
        let e = MachinesData::parse(&negative).expect_err("negative step");
        assert!(e.message.contains("negative"), "{e}");
        let instant = MACHINES_TOML.replace("print_ticks = 30", "print_ticks = 0");
        let e = MachinesData::parse(&instant).expect_err("zero print_ticks");
        assert!(e.message.contains("print_ticks"), "{e}");
    }

    /// Q67 (`docs/09`, The water network): a model's amounts of water are
    /// written in levels and kept in whole parts, and the printer's well
    /// starts at its need, so that nothing is asked of a team's water
    /// until the well is tuned down.
    #[test]
    fn a_models_water_is_kept_in_whole_parts() {
        let d = Data::load().expect("data");
        let printer = d.model("printer");
        assert_eq!(
            (printer.tank, printer.water_drain, printer.print_water),
            (2000, 2, 8)
        );
        assert_eq!(
            printer.well,
            printer.water_drain.saturating_add(printer.print_water)
        );
        assert_eq!(d.model("tank").tank, 20_000);
        assert_eq!(d.model("pump").pump_rate, 50);
        assert_eq!(d.model("spout").pour_rate, 50);
        assert_eq!(d.model("aqueduct").span, 4);
        assert_eq!(d.model("bot").pipe_ticks, 2);
        // The same table at a hundred parts to a level: a twentieth of a
        // level is five parts, and two thousandths is not a whole one.
        let coarse = MachinesData::parse_in(
            &MACHINES_TOML.replace("water_drain = \"0.002\"", "water_drain = \"0.01\""),
            100,
        );
        let e = coarse.expect_err("print_water is 0.008");
        assert!(e.message.contains("print_water"), "{e}");
        let swap = |from: &str, to: &str| {
            assert!(
                MACHINES_TOML.contains(from),
                "the shipped table lacks {from:?}"
            );
            MachinesData::parse(&MACHINES_TOML.replace(from, to))
        };
        let e = swap("pump_rate = \"0.05\"", "pump_rate = \"0.0505\"").expect_err("half a part");
        assert!(e.message.contains("whole number of parts"), "{e}");
        let e = swap("tank = 20", "tank = -1").expect_err("negative");
        assert!(e.message.contains("model.tank.tank"), "{e}");
        let e = swap("pipe_cost = { ore = 3 }", "pipe_cost = { ore = -3 }").expect_err("negative");
        assert!(e.message.contains("pipe_cost"), "{e}");
        // Nothing holds the well up: a printer may be left to its network.
        let d = swap("well = \"0.01\"", "well = 0").expect("no well");
        assert_eq!(d.models["printer"].well, 0);
    }

    /// Q69 (`docs/10`, Data): the waste tables as shipped, a model's
    /// waste zero where its row says nothing, and `grains` refused at
    /// zero.
    #[test]
    fn the_waste_tables_load_and_grains_is_never_zero() {
        let d = Data::load().expect("data");
        let n = |s: &str| Num::parse_literal(s).unwrap();
        let w = d.world.waste;
        assert_eq!((w.grains, w.decay), (1000, 2));
        assert_eq!((w.damage, w.fouled_damage), (n("0.2"), n("0.1")));
        let bot = d.model("bot");
        assert_eq!(bot.dump_ticks, 2);
        assert_eq!(
            (bot.capacity["waste"], bot.pick_rate["waste"]),
            (n("4"), n("4"))
        );
        let printer = d.model("printer");
        assert_eq!(printer.print_waste, n("0.02"));
        assert_eq!(printer.waste_rate, Num::ZERO);
        assert_eq!(printer.store["waste"], n("10"));
        assert_eq!(d.model("landfill").store["waste"], n("500"));
        assert_eq!(d.model("composter").compost_rate, n("0.05"));
        assert_eq!(d.model("incinerator").burn_rate, n("0.1"));
        assert_eq!(d.model("incinerator").generation, n("4"));
        let purifier = d.model("purifier");
        assert_eq!((purifier.purify_rate, purifier.tank), (50, 1000));
        assert_eq!(purifier.drain, Num::ONE);
        assert!(!d.model("depot").store.contains_key("waste"));
        let swap = |from: &str, to: &str| {
            assert!(
                WORLD_TOML.contains(from),
                "the shipped table lacks {from:?}"
            );
            WorldData::parse(&WORLD_TOML.replace(from, to))
                .expect_err(to)
                .message
        };
        assert!(swap("grains = 1000", "grains = 0").contains("waste.grains"));
        assert!(swap("fouled_damage = \"0.1\"", "fouled_damage = -1").contains("negative"));
        assert!(swap("decay = 2", "decay = -2").contains("waste.decay"));
        let e = MachinesData::parse(
            &MACHINES_TOML.replace("compost_rate = \"0.05\"", "compost_rate = -1"),
        )
        .expect_err("negative");
        assert!(e.message.contains("compost_rate"), "{e}");
    }

    /// Q70 (`docs/11`, Data): the smog table as shipped, a model's
    /// `smog_rate` zero where its row says nothing and above it for the
    /// incinerator alone, and `decay` refused at zero.
    #[test]
    fn the_smog_table_loads_and_decay_is_never_zero() {
        let d = Data::load().expect("data");
        let s = d.world.smog;
        assert_eq!((s.decay, s.harm), (2, 60));
        assert_eq!(s.damage, Num::parse_literal("0.1").unwrap());
        let makers: Vec<(&str, u32)> = d
            .machines
            .models
            .iter()
            .filter(|(_, m)| m.smog_rate > 0)
            .map(|(name, m)| (name.as_str(), m.smog_rate))
            .collect();
        assert_eq!(makers, [("incinerator", 120)]);
        let swap = |from: &str, to: &str| {
            assert!(
                WORLD_TOML.contains(from),
                "the shipped table lacks {from:?}"
            );
            WorldData::parse(&WORLD_TOML.replace(from, to))
                .expect_err(to)
                .message
        };
        assert!(swap("decay = 2\nharm", "decay = 0\nharm").contains("smog.decay"));
        assert!(swap("harm = 60", "harm = -1").contains("smog.harm"));
        assert!(
            swap("damage = \"0.1\"\n\n[deposit", "damage = -1\n\n[deposit").contains("smog.damage")
        );
        assert!(swap("harm = 60\n", "").contains("harm"));
        // A level of nothing is allowed: every tile is then at it.
        WorldData::parse(&WORLD_TOML.replace("harm = 60", "harm = 0")).expect("no level");
        let e = MachinesData::parse(&MACHINES_TOML.replace("smog_rate = 120", "smog_rate = -1"))
            .expect_err("negative");
        assert!(e.message.contains("smog_rate"), "{e}");
        let e =
            MachinesData::parse(&MACHINES_TOML.replace("smog_rate = 120", "smog_rate = \"0.5\""))
                .expect_err("half a smog");
        assert!(e.message.contains("smog_rate"), "{e}");
    }

    #[test]
    fn an_unknown_model_field_is_refused() {
        let text = MACHINES_TOML.replace("build_reach = 3", "build_reach = 3\nspeed = 4");
        let e = MachinesData::parse(&text).expect_err("unknown field");
        assert!(e.message.contains("speed"), "{e}");
    }
}
