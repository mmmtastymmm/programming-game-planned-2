//! The game builtins (`docs/02`, Senses and Actions) as the language's
//! host: the queries answer at once, the actions begin and the machine
//! waits, and the interrupt prologues do what `docs/02` says to the body.

use crate::command::TeamId;
use crate::map::TilePos;
use crate::records::{list, machine_record, pos_value, sound_record, tile_record};
use crate::sense;
use crate::world::{
    Action, Effect, EntityId, LogEntry, MachineRecord, Model, PickSource, Plan, Slot, WASTE, World,
};
use lang::errors::{ExcClass, Exception};
use lang::value::{R, Value};
use lang::{Host, HostCall, Interrupt, Num, Program};

/// Every game builtin (`docs/02`), each with a row in the `[game]` cost
/// table and a charge cost in `[power.cost]` (`docs/08`).
pub const BUILTINS: [&str; 38] = [
    "see",
    "hear",
    "tile",
    "tiles",
    "me",
    "plans",
    "painted",
    "overlaid",
    "power",
    "wires",
    "water",
    "pipes",
    "move",
    "move_to",
    "pick",
    "drop",
    "recharge",
    "build",
    "build_nearest",
    "paint",
    "unpaint",
    "overlay",
    "unoverlay",
    "wire",
    "unwire",
    "pipe",
    "unpipe",
    "dig",
    "fill",
    "mine",
    "deconstruct",
    "attack",
    "wait",
    "log",
    "rename",
    "set_color",
    "pour",
    "dump",
];

/// One machine's view of the world for one slice.
pub struct GameHost<'a> {
    pub world: &'a mut World,
    pub id: EntityId,
}

/// Which of the three the ground's builtins is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    Dig,
    Fill,
    Mine,
}

fn value_error() -> Exception {
    Exception::value_error()
}

fn type_error() -> Exception {
    Exception::type_error()
}

fn coord(v: &Value) -> R<i32> {
    let i = v.expect_integral()?;
    i32::try_from(i).map_err(|_| value_error())
}

fn str_arg(v: &Value) -> R<String> {
    Ok(v.expect_str()?.to_string())
}

impl<'a> GameHost<'a> {
    fn me(&self) -> &crate::world::Machine {
        self.world
            .machines
            .get(&self.id)
            .expect("the running machine exists")
    }

    fn me_mut(&mut self) -> &mut crate::world::Machine {
        self.world
            .machines
            .get_mut(&self.id)
            .expect("the running machine exists")
    }

    fn team(&self) -> TeamId {
        self.me().team
    }

    fn pos(&self) -> TilePos {
        self.me().pos
    }

    /// The elements a list query returned, priced by `factor.traverse`
    /// each (`docs/02`, Costs).
    fn charged(&self, value: Value, n: usize) -> HostCall {
        let extra = (n as u64).saturating_mul(self.world.costs.factor_traverse);
        HostCall::Charged { value, extra }
    }

    // ---------------------------------------------------------- queries ---

    fn see(&mut self) -> HostCall {
        let team = self.team();
        let here = self.pos();
        let mut seen = sense::team_sees(self.world, team);
        // The team's own machines are always included: one no machine of
        // the team sees — a dark building alone — is still its own.
        seen.extend(
            self.world
                .machines
                .values()
                .filter(|m| m.team == team)
                .map(|m| m.id),
        );
        let mut records: Vec<MachineRecord> = seen
            .iter()
            .filter_map(|id| self.world.machines.get(id))
            .map(MachineRecord::of)
            .collect();
        records.sort_by(|a, b| {
            here.dist2(a.pos)
                .cmp(&here.dist2(b.pos))
                .then(a.id.cmp(&b.id))
        });
        let n = records.len();
        let values: Vec<Value> = records
            .iter()
            .map(|r| machine_record(self.world, r))
            .collect();
        let v = list(self.world, values);
        self.charged(v, n)
    }

    fn hear(&mut self) -> HostCall {
        let team = self.team();
        let here = self.pos();
        let idx = sense::team_hears(self.world, team);
        let mut sounds: Vec<crate::world::Sound> = idx
            .into_iter()
            .map(|i| self.world.sounds_prev[i].clone())
            .collect();
        sounds.sort_by(|a, b| {
            here.dist2(a.pos)
                .cmp(&here.dist2(b.pos))
                .then(crate::map::row_then_column(&a.pos, &b.pos))
                .then(a.cause.cmp(&b.cause))
        });
        let n = sounds.len();
        let values: Vec<Value> = sounds.iter().map(sound_record).collect();
        let v = list(self.world, values);
        self.charged(v, n)
    }

    fn tiles(&mut self, args: &[Value]) -> R<HostCall> {
        let [x0, y0, x1, y1] = args else {
            return Err(type_error());
        };
        let (x0, y0, x1, y1) = (coord(x0)?, coord(y0)?, coord(x1)?, coord(y1)?);
        let (lo, hi) = self.world.map.bounds();
        let xa = x0.min(x1).max(lo.x);
        let xb = x0.max(x1).min(hi.x);
        let ya = y0.min(y1).max(lo.y);
        let yb = y0.max(y1).min(hi.y);
        let team = self.team();
        let mut values = Vec::new();
        if xa <= xb && ya <= yb {
            // Row then column: north to south, then west to east.
            let mut y = yb;
            loop {
                for x in xa..=xb {
                    let p = TilePos::new(x, y);
                    let r = tile_record(self.world, team, p);
                    if !matches!(r, Value::None) {
                        values.push(r);
                    }
                }
                if y == ya {
                    break;
                }
                y = y.saturating_sub(1);
            }
        }
        let n = values.len();
        let v = list(self.world, values);
        Ok(self.charged(v, n))
    }

    fn plans(&mut self, args: &[Value]) -> R<HostCall> {
        let [kind] = args else {
            return Err(type_error());
        };
        let kind = str_arg(kind)?;
        // Before the walk: a kind that is none of the six is refused
        // whether or not the team holds a plan (`docs/02`, P17).
        let Some(kind) = crate::command::PlanKind::from_name(&kind) else {
            return Err(value_error());
        };
        let team = self.team();
        let mut out = Vec::new();
        for p in self.world.map.positions() {
            let Some(plans) = self.world.plans(team, p) else {
                continue;
            };
            if let Some(pl) = plans.of(kind) {
                let v = match pl {
                    // A wire plan to lay one reads `True` (`docs/02`), and
                    // a pipe plan (Q67).
                    Plan::Set(_)
                        if matches!(
                            kind,
                            crate::command::PlanKind::Wire | crate::command::PlanKind::Pipe
                        ) =>
                    {
                        Value::Bool(true)
                    }
                    // A ground plan reads the height it asks for (Q65).
                    Plan::Set(s) if kind == crate::command::PlanKind::Ground => {
                        s.parse::<i128>().map_or(Value::None, crate::records::int)
                    }
                    Plan::Set(s) => Value::str(s),
                    Plan::Clear => Value::None,
                };
                out.push(Value::tuple(vec![
                    crate::records::int(i128::from(p.x)),
                    crate::records::int(i128::from(p.y)),
                    v,
                ]));
            }
        }
        let n = out.len();
        let v = list(self.world, out);
        Ok(self.charged(v, n))
    }

    /// `painted(color)` / `overlaid(label)`: tiles seen or remembered
    /// whose slot holds the value, row then column.
    fn marked(&mut self, args: &[Value], slot: Slot) -> R<HostCall> {
        let [wanted] = args else {
            return Err(type_error());
        };
        let wanted = str_arg(wanted)?;
        let team = self.team();
        let mut out = Vec::new();
        for p in self.world.map.positions() {
            let idx = self.world.tile_index(p).expect("in bounds");
            let mem = &self.world.teams[&team].memory[idx];
            let value = match mem.state {
                crate::world::TileState::Unknown => None,
                crate::world::TileState::Visible => {
                    let t = &self.world.tiles[idx];
                    match slot {
                        Slot::Paint => t.paint.clone(),
                        Slot::Overlay => t.overlay.clone(),
                    }
                }
                crate::world::TileState::Remembered => match slot {
                    Slot::Paint => mem.paint.clone(),
                    Slot::Overlay => mem.overlay.clone(),
                },
            };
            if value.as_deref() == Some(wanted.as_str()) {
                out.push(pos_value(p));
            }
        }
        let n = out.len();
        let v = list(self.world, out);
        Ok(self.charged(v, n))
    }

    // ---------------------------------------------------------- actions ---

    /// Begin an action: refuse if busy or dying (unless allowed), then set
    /// it and emit its sound.
    fn begin(
        &mut self,
        name: &'static str,
        ticks: u64,
        effect: Effect,
        noisy: bool,
    ) -> R<HostCall> {
        self.begin_heard(name, ticks, effect, noisy.then_some(name))
    }

    /// [`GameHost::begin`], for an action whose sound is not its name: a
    /// bonk is a `move` that sounds `"bonk"` (`docs/03`, Moving).
    fn begin_heard(
        &mut self,
        name: &'static str,
        ticks: u64,
        effect: Effect,
        sound: Option<&'static str>,
    ) -> R<HostCall> {
        let me = self.me();
        if me.action.is_some() {
            return Err(value_error());
        }
        if me.dying && !matches!(name, "wait" | "drop") {
            return Err(value_error());
        }
        let pos = me.pos;
        self.me_mut().action = Some(Action {
            name,
            remaining: ticks,
            effect,
        });
        if let Some(cause) = sound {
            self.world.sound(cause, pos);
        }
        Ok(HostCall::Wait)
    }

    fn require_bot(&self) -> R<()> {
        if self.me().is_bot() {
            Ok(())
        } else {
            Err(value_error())
        }
    }

    fn model_data(&self) -> crate::data::ModelData {
        self.world.data.model(self.me().model.name()).clone()
    }

    /// Begin a move onto the adjacent `to`, which the caller has found
    /// open to it: its ticks are fixed here, from the bot's pace and how
    /// the ground lies (`docs/03`, Pace).
    fn begin_move(&mut self, to: TilePos) -> R<HostCall> {
        let ticks = self.world.move_ticks(self.id, to);
        self.begin("move", ticks, Effect::Move { to }, true)
    }

    /// `move(dir)`'s tile: a step or a drop — only this form drops
    /// (`docs/03`, A drop) — that is unoccupied, or that holds a bot a
    /// bot with pace bonks (`docs/03`, A bonk).
    fn move_onto(&mut self, to: TilePos) -> R<HostCall> {
        // A flooded bot cannot move (`docs/09`); every other call runs.
        if self.me().flooded || !self.world.steps_or_drops(self.pos(), to) {
            return Err(value_error());
        }
        if !self.world.occupied(to) {
            return self.begin_move(to);
        }
        // An occupied tile is the `ValueError` it always was, but for a
        // bot with pace that finds a bot there, not itself in a move.
        let target = self.world.bonkable(to).filter(|_| self.me().pace > 0);
        let Some(target) = target else {
            return Err(value_error());
        };
        let ticks = self.model_data().bonk_ticks;
        self.begin_heard("move", ticks, Effect::Bonk { to, target }, Some("bonk"))
    }

    fn action_move(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [dir] = args else {
            return Err(type_error());
        };
        let here = self.pos();
        let n = here.neighbours();
        let to = match &*dir.expect_str()? {
            "n" => n[0],
            "e" => n[1],
            "s" => n[2],
            "w" => n[3],
            _ => return Err(value_error()),
        };
        self.move_onto(to)
    }

    fn action_move_to(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [x, y] = args else {
            return Err(type_error());
        };
        let target = TilePos::new(coord(x)?, coord(y)?);
        let here = self.pos();
        if here == target || self.me().flooded {
            return Err(value_error());
        }
        let mut best: Option<(i64, TilePos)> = None;
        for n in here.neighbours() {
            if self.world.steps(here, n) && !self.world.occupied(n) {
                let d = n.dist2(target);
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, n));
                }
            }
        }
        let Some((_, to)) = best else {
            return Err(value_error());
        };
        // One step, never a drop and never a bonk.
        self.begin_move(to)
    }

    fn action_pick(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [kind] = args else {
            return Err(type_error());
        };
        let kind = str_arg(kind)?;
        if !self.world.data.machines.kinds.contains(&kind) {
            return Err(value_error());
        }
        let here = self.pos();
        if kind == WASTE {
            return self.pick_waste();
        }
        // Adjacent deposits that hold some of the kind (Q72) — earth is in
        // none (Q65) — ties by lower x then y; with none, the adjacent
        // depots that hold some, by id. A source that holds none is passed
        // over, so an empty one never stands in front of a stocked one.
        let some = |held: Option<&Num>| held.is_some_and(|n| *n > Num::ZERO);
        let mut deposits: Vec<TilePos> = here
            .neighbours()
            .into_iter()
            .filter(|p| {
                self.world.tile(*p).is_some_and(|t| {
                    t.deposit
                        .as_ref()
                        .is_some_and(|d| some(d.amount.get(&kind)))
                })
            })
            .collect();
        deposits.sort_by(|a, b| a.x.cmp(&b.x).then(a.y.cmp(&b.y)));
        let mut depots: Vec<EntityId> = self
            .world
            .machines
            .values()
            .filter(|m| m.model == Model::Depot && here.is_adjacent(m.pos))
            .filter(|m| some(m.store.get(&kind)))
            .map(|m| m.id)
            .collect();
        depots.sort();
        let from = match (deposits.first(), depots.first()) {
            (Some(p), _) => PickSource::Deposit(*p),
            (None, Some(id)) => PickSource::Depot(*id),
            (None, None) => return Err(value_error()),
        };
        // The source holds some, so none to take is no room for the kind.
        if self.pick_amount(&kind, &from) <= Num::ZERO {
            return Err(value_error());
        }
        let ticks = self.model_data().pick_ticks;
        self.begin("pick", ticks, Effect::Pick { kind, from }, true)
    }

    /// `pick("waste")` (Q69; `docs/10`, Hauling it): from an adjacent
    /// building whose store holds some, any model's and any team's, or
    /// from a tile that holds some, an adjacent one or the bot's own.
    /// Buildings come before tiles; among buildings the lower id, every
    /// adjacent one being as near as another; among tiles the bot's own
    /// first, then by lower x then y.
    fn pick_waste(&mut self) -> R<HostCall> {
        let here = self.pos();
        let building = self
            .world
            .machines
            .values()
            .filter(|m| m.is_building() && here.is_adjacent(m.pos))
            .filter(|m| m.store.get(WASTE).copied().unwrap_or(Num::ZERO) > Num::ZERO)
            .min_by_key(|m| (here.dist2(m.pos), m.id))
            .map(|m| m.id);
        let from = match building {
            Some(id) => PickSource::Store(id),
            None => {
                let mut beside = here.neighbours().to_vec();
                beside.sort_by(|a, b| a.x.cmp(&b.x).then(a.y.cmp(&b.y)));
                let tile = std::iter::once(here)
                    .chain(beside)
                    .find(|p| self.world.tile(*p).is_some_and(|t| t.waste > Num::ZERO));
                match tile {
                    Some(p) => PickSource::Tile(p),
                    None => return Err(value_error()),
                }
            }
        };
        if self.pick_amount(WASTE, &from) <= Num::ZERO {
            return Err(value_error());
        }
        let ticks = self.model_data().pick_ticks;
        let kind = WASTE.to_string();
        self.begin("pick", ticks, Effect::Pick { kind, from }, true)
    }

    /// `min(pick_rate, available, free capacity)` now.
    pub fn pick_amount(&self, kind: &str, from: &PickSource) -> Num {
        let me = self.me();
        let md = self.world.data.model("bot");
        let rate = md.pick_rate.get(kind).copied().unwrap_or(Num::ZERO);
        let free = md
            .capacity
            .get(kind)
            .copied()
            .unwrap_or(Num::ZERO)
            .checked_sub(me.load.get(kind).copied().unwrap_or(Num::ZERO))
            .unwrap_or(Num::ZERO);
        let available = match from {
            PickSource::Deposit(p) => self
                .world
                .tile(*p)
                .and_then(|t| t.deposit.as_ref())
                .and_then(|d| d.amount.get(kind).copied())
                .unwrap_or(Num::ZERO),
            PickSource::Depot(id) | PickSource::Store(id) => self
                .world
                .machines
                .get(id)
                .and_then(|m| m.store.get(kind).copied())
                .unwrap_or(Num::ZERO),
            // Waste is the one kind that lies on a tile (`docs/10`).
            PickSource::Tile(p) => self
                .world
                .tile(*p)
                .filter(|_| kind == WASTE)
                .map_or(Num::ZERO, |t| t.waste),
        };
        rate.min(available).min(free).max(Num::ZERO)
    }

    fn action_drop(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [kind] = args else {
            return Err(type_error());
        };
        let kind = str_arg(kind)?;
        if !self.world.data.machines.kinds.contains(&kind) {
            return Err(value_error());
        }
        let here = self.pos();
        // The adjacent building or site with the most free capacity, ties
        // by lower id; a printer never qualifies, but for waste, which
        // goes into any building with room for it, any team's (Q69;
        // `docs/10`, Hauling it).
        let mut best: Option<(Num, EntityId)> = None;
        for m in self.world.machines.values() {
            let barred = m.model == Model::Printer && kind != WASTE;
            if !m.is_building() || barred || !here.is_adjacent(m.pos) {
                continue;
            }
            let free = m
                .store_capacity
                .get(&kind)
                .copied()
                .unwrap_or(Num::ZERO)
                .checked_sub(m.store.get(&kind).copied().unwrap_or(Num::ZERO))
                .unwrap_or(Num::ZERO);
            if free <= Num::ZERO {
                continue;
            }
            if best.is_none_or(|(bf, _)| free > bf) {
                best = Some((free, m.id));
            }
        }
        let Some((_, into)) = best else {
            return Err(value_error());
        };
        if self.me().load.get(&kind).copied().unwrap_or(Num::ZERO) <= Num::ZERO {
            return Err(value_error());
        }
        let ticks = self.model_data().drop_ticks;
        self.begin("drop", ticks, Effect::Drop { kind, into }, true)
    }

    /// `dump(kind, x, y)` (Q69; `docs/10`, Hauling it): a bot puts its
    /// whole load of `kind` on a tile, adjacent or its own, that is
    /// `ground` with no building and no site on it. `waste` is the one
    /// kind that may be dumped. A load of none or a tile that will not
    /// take it is a `ValueError` before it begins; the waste lands when
    /// the action completes, `dump_ticks` on.
    fn action_dump(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [kind, x, y] = args else {
            return Err(type_error());
        };
        let kind = str_arg(kind)?;
        let at = TilePos::new(coord(x)?, coord(y)?);
        if kind != WASTE {
            return Err(value_error());
        }
        let here = self.pos();
        if at != here && !here.is_adjacent(at) {
            return Err(value_error());
        }
        if !self.world.takes_waste(at) {
            return Err(value_error());
        }
        if self.me().load.get(&kind).copied().unwrap_or(Num::ZERO) <= Num::ZERO {
            return Err(value_error());
        }
        let ticks = self.model_data().dump_ticks;
        self.begin("dump", ticks, Effect::Dump { kind, at }, false)
    }

    /// `build` on a given tile: the checks shared with `build_nearest`.
    fn build_at(&mut self, model: &str, at: TilePos, must_be_adjacent: bool) -> R<HostCall> {
        // Any building model but a site; printers too (Q42).
        let Some(model) = Model::from_name(model).filter(|m| m.buildable()) else {
            return Err(value_error());
        };
        let here = self.pos();
        if must_be_adjacent && !here.is_adjacent(at) {
            return Err(value_error());
        }
        let team = self.team();
        let Some(tile) = self.world.tile(at) else {
            return Err(value_error());
        };
        if tile.terrain != crate::map::Terrain::Ground || tile.deposit.is_some() {
            return Err(value_error());
        }
        // Nothing is built on a tile that holds waste (`docs/10`, Waste
        // on the ground), until it is cleared.
        if tile.waste > Num::ZERO {
            return Err(value_error());
        }
        let standing = self
            .world
            .machines
            .values()
            .find(|m| m.pos == at && m.is_building())
            .map(|m| (m.id, m.model));
        let planned = matches!(self.world.plans(team, at).and_then(|p| p.building.as_ref()), Some(Plan::Set(v)) if v == model.name());
        let (remove, ticks) = match standing {
            None => (None, 0),
            // A planned tile with a building: deconstruct first (Q28).
            Some((id, old)) if planned => (
                Some(id),
                self.world.data.model(old.name()).deconstruct_ticks,
            ),
            Some(_) => return Err(value_error()),
        };
        if remove.is_none() && self.world.occupied(at) {
            // A bot stands there or is moving onto it: not free.
            return Err(value_error());
        }
        self.begin("build", ticks, Effect::Build { model, at, remove }, true)
    }

    fn action_build(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [model, x, y] = args else {
            return Err(type_error());
        };
        let model = str_arg(model)?;
        let at = TilePos::new(coord(x)?, coord(y)?);
        self.build_at(&model, at, true)
    }

    fn action_build_nearest(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [model] = args else {
            return Err(type_error());
        };
        let model = str_arg(model)?;
        let here = self.pos();
        let reach = self.model_data().build_reach;
        let mut best: Option<(i64, TilePos)> = None;
        for p in self.world.map.positions() {
            let d = here.dist2(p);
            if d > reach.saturating_mul(reach) || d == 0 {
                continue;
            }
            if !self.world.buildable(p) || self.world.occupied(p) {
                continue;
            }
            let better = match best {
                None => true,
                Some((bd, bp)) => {
                    d < bd || (d == bd && (p.x < bp.x || (p.x == bp.x && p.y < bp.y)))
                }
            };
            if better {
                best = Some((d, p));
            }
        }
        let Some((_, at)) = best else {
            return Err(value_error());
        };
        self.build_at(&model, at, false)
    }

    fn action_paint(&mut self, args: &[Value], slot: Slot, set: bool) -> R<HostCall> {
        self.require_bot()?;
        let [x, y] = args else {
            return Err(type_error());
        };
        let at = TilePos::new(coord(x)?, coord(y)?);
        let here = self.pos();
        if !here.is_adjacent(at) {
            return Err(value_error());
        }
        let team = self.team();
        let Some(tile) = self.world.tile(at) else {
            return Err(value_error());
        };
        let current = match slot {
            Slot::Paint => tile.paint.clone(),
            Slot::Overlay => tile.overlay.clone(),
        };
        let md = self.model_data();
        let (name, value, ticks): (&'static str, Option<String>, u64) = if set {
            let plan = self.world.plans(team, at).and_then(|p| match slot {
                Slot::Paint => p.paint.clone(),
                Slot::Overlay => p.overlay.clone(),
            });
            let Some(Plan::Set(v)) = plan else {
                return Err(value_error());
            };
            let mut ticks = match slot {
                Slot::Paint => md.paint_ticks,
                Slot::Overlay => md.overlay_ticks,
            };
            if current.is_some() {
                ticks = ticks.saturating_add(match slot {
                    Slot::Paint => md.unpaint_ticks,
                    Slot::Overlay => md.unoverlay_ticks,
                });
            }
            (
                match slot {
                    Slot::Paint => "paint",
                    Slot::Overlay => "overlay",
                },
                Some(v),
                ticks,
            )
        } else {
            if current.is_none() {
                return Err(value_error());
            }
            let ticks = match slot {
                Slot::Paint => md.unpaint_ticks,
                Slot::Overlay => md.unoverlay_ticks,
            };
            (
                match slot {
                    Slot::Paint => "unpaint",
                    Slot::Overlay => "unoverlay",
                },
                None,
                ticks,
            )
        };
        self.begin(name, ticks, Effect::Paint { at, slot, value }, false)
    }

    fn action_deconstruct(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [x, y] = args else {
            return Err(type_error());
        };
        let at = TilePos::new(coord(x)?, coord(y)?);
        if !self.pos().is_adjacent(at) {
            return Err(value_error());
        }
        let Some((target, model)) = self
            .world
            .machines
            .values()
            .find(|m| m.pos == at && m.is_building())
            .map(|m| (m.id, m.model))
        else {
            return Err(value_error());
        };
        let ticks = self.world.data.model(model.name()).deconstruct_ticks;
        self.begin("deconstruct", ticks, Effect::Deconstruct { target }, true)
    }

    fn action_attack(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [id] = args else {
            return Err(type_error());
        };
        let target = EntityId(u32::try_from(id.expect_integral()?).map_err(|_| value_error())?);
        let team = self.team();
        if !sense::team_can_see(self.world, team, target) {
            return Err(value_error());
        }
        let md = self.model_data();
        let tpos = self.world.machines[&target].pos;
        let here = self.pos();
        if here.dist2(tpos) > md.attack_range.saturating_mul(md.attack_range)
            || !sense::clear(self.world, here, tpos)
        {
            return Err(value_error());
        }
        self.begin("attack", md.attack_ticks, Effect::Attack { target }, true)
    }

    fn action_wait(&mut self, args: &[Value]) -> R<HostCall> {
        let [n] = args else {
            return Err(type_error());
        };
        let n = n.expect_integral()?;
        if n < 1 {
            return Err(value_error());
        }
        let ticks = u64::try_from(n).map_err(|_| value_error())?;
        self.begin("wait", ticks, Effect::Wait, false)
    }

    fn log(&mut self, args: &[Value], kwargs: &[(String, Value)]) -> R<HostCall> {
        let mut level = "info".to_string();
        for (k, v) in kwargs {
            if k == "level" {
                level = str_arg(v)?;
                if !matches!(level.as_str(), "debug" | "info" | "warn" | "error") {
                    return Err(value_error());
                }
            } else {
                return Err(type_error());
            }
        }
        let text = args
            .iter()
            .map(Value::to_str_value)
            .collect::<Vec<_>>()
            .join(" ");
        let tick = self.world.tick;
        self.me_mut().log.push(LogEntry { tick, level, text });
        Ok(HostCall::Value(Value::None))
    }

    fn rename(&mut self, args: &[Value]) -> R<HostCall> {
        let [name] = args else {
            return Err(type_error());
        };
        let name = str_arg(name)?;
        if name.chars().count() > self.world.data.machines.name_max {
            return Err(value_error());
        }
        self.me_mut().name = name;
        Ok(HostCall::Value(Value::None))
    }

    /// `set_color(color)` (Q43): a zero-tick bot action, so a busy bot is
    /// refused; a `dying` one may still call it. The color is one from the
    /// paint list, or `None`; anything else is a `ValueError`.
    fn set_color(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        let [color] = args else {
            return Err(type_error());
        };
        if self.me().action.is_some() {
            return Err(value_error());
        }
        let color = match color {
            Value::None => None,
            v => {
                let c = v.expect_str().map_err(|_| value_error())?.to_string();
                if !self.world.data.machines.colors.contains(&c) {
                    return Err(value_error());
                }
                Some(c)
            }
        };
        self.me_mut().color = color;
        Ok(HostCall::Value(Value::None))
    }

    /// `pour(dir)` (Q67; `docs/09`, Pumps, tanks and spouts): a spout's,
    /// and a purifier's (Q69; `docs/10`, The four buildings), whose
    /// outlet it sets, and no other model's. It takes no ticks, as
    /// `set_color` takes none — so a busy one is refused, and a `dying`
    /// one, which may begin no action but the few `docs/02` names. The
    /// direction is `"n"`, `"e"`, `"s"` or `"w"`, or `None` to pour
    /// nowhere; anything else is a `ValueError`.
    fn pour(&mut self, args: &[Value]) -> R<HostCall> {
        let [dir] = args else {
            return Err(type_error());
        };
        let me = self.me();
        let pours = matches!(me.model, Model::Spout | Model::Purifier);
        if !pours || me.action.is_some() || me.dying {
            return Err(value_error());
        }
        let pouring = match dir {
            Value::None => None,
            v => {
                let name = v.expect_str().map_err(|_| value_error())?;
                Some(crate::map::Dir::from_name(&name).ok_or_else(value_error)?)
            }
        };
        self.me_mut().pouring = pouring;
        Ok(HostCall::Value(Value::None))
    }

    // ------------------------------------------------------------ power ---

    /// `power()`: the team's grids as the last power step kept them.
    fn power(&mut self) -> HostCall {
        let team = self.team();
        let grids = self.world.teams[&team].grids.clone();
        let n = grids.len();
        let values: Vec<Value> = grids.iter().map(crate::records::power_record).collect();
        let v = list(self.world, values);
        self.charged(v, n)
    }

    /// `wires()`: the tiles carrying the team's own wire, row then column.
    /// Only the team's bots lay and remove its wire, beside the tile, so
    /// every one is a tile the team has seen.
    fn wires(&mut self) -> HostCall {
        let team = self.team();
        let mut tiles: Vec<TilePos> = self.world.teams[&team].wire_tiles.iter().copied().collect();
        tiles.sort_by(crate::map::row_then_column);
        let n = tiles.len();
        let values: Vec<Value> = tiles.into_iter().map(pos_value).collect();
        let v = list(self.world, values);
        self.charged(v, n)
    }

    /// `water()`: the team's water networks as the last network step
    /// kept them (`docs/09`), as `power()` does its grids.
    fn water(&mut self) -> HostCall {
        let team = self.team();
        let networks = self.world.teams[&team].networks.clone();
        let n = networks.len();
        let per_level = self.world.data.world.water.parts;
        let values: Vec<Value> = networks
            .iter()
            .map(|f| crate::records::water_record(f, per_level))
            .collect();
        let v = list(self.world, values);
        self.charged(v, n)
    }

    /// `pipes()`: the tiles carrying the team's own pipe, row then
    /// column, as `wires()` does its wire.
    fn pipes(&mut self) -> HostCall {
        let team = self.team();
        let mut tiles: Vec<TilePos> = self.world.teams[&team].pipe_tiles.iter().copied().collect();
        tiles.sort_by(crate::map::row_then_column);
        let n = tiles.len();
        let values: Vec<Value> = tiles.into_iter().map(pos_value).collect();
        let v = list(self.world, values);
        self.charged(v, n)
    }

    /// What a `recharge` from `from` would move now: `min(recharge_rate,
    /// its charge, the bot's free battery)`, and nothing from a building
    /// that is gone, dark, dry or a site (`docs/02`, `recharge`;
    /// `docs/09`, A dry building).
    pub fn recharge_amount(&self, from: EntityId) -> Num {
        let me = self.me();
        let Some(b) = self.world.machines.get(&from) else {
            return Num::ZERO;
        };
        if !b.is_building() || b.model == Model::Site || b.is_stopped() {
            return Num::ZERO;
        }
        let rate = self.world.data.model(b.model.name()).recharge_rate;
        let free = self
            .world
            .data
            .model("bot")
            .battery
            .checked_sub(me.charge)
            .unwrap_or(Num::ZERO);
        rate.min(b.charge).min(free).max(Num::ZERO)
    }

    fn action_recharge(&mut self, args: &[Value]) -> R<HostCall> {
        self.require_bot()?;
        if !args.is_empty() {
            return Err(type_error());
        }
        let here = self.pos();
        // The adjacent powered building, any team's, holding the most
        // charge, ties by lower id. A dry one is stopped as a dark one is.
        let mut best: Option<(Num, EntityId)> = None;
        for m in self.world.machines.values() {
            if !m.is_building() || m.model == Model::Site || m.is_stopped() {
                continue;
            }
            if !here.is_adjacent(m.pos) || m.charge <= Num::ZERO {
                continue;
            }
            if best.is_none_or(|(c, _)| m.charge > c) {
                best = Some((m.charge, m.id));
            }
        }
        let Some((_, from)) = best else {
            return Err(value_error());
        };
        if self.recharge_amount(from) <= Num::ZERO {
            return Err(value_error());
        }
        let ticks = self.model_data().recharge_ticks;
        self.begin("recharge", ticks, Effect::Recharge { from }, false)
    }

    /// `wire(x, y)` and `unwire(x, y)` (Q62): the team's own wire, on an
    /// adjacent ground tile; laying one needs `wire_cost` in the load.
    fn action_wire(&mut self, args: &[Value], lay: bool) -> R<HostCall> {
        self.require_bot()?;
        let [x, y] = args else {
            return Err(type_error());
        };
        let at = TilePos::new(coord(x)?, coord(y)?);
        if !self.pos().is_adjacent(at) {
            return Err(value_error());
        }
        let team = self.team();
        let has = self.world.has_wire(team, at);
        let md = self.model_data();
        if !lay {
            if !has {
                return Err(value_error());
            }
            return self.begin("unwire", md.unwire_ticks, Effect::Unwire { at }, false);
        }
        let ground = self
            .world
            .tile(at)
            .is_some_and(|t| t.terrain == crate::map::Terrain::Ground);
        if !ground || has {
            return Err(value_error());
        }
        let me = self.me();
        let short = md
            .wire_cost
            .iter()
            .any(|(k, cost)| me.load.get(k).copied().unwrap_or(Num::ZERO) < *cost);
        if short {
            return Err(value_error());
        }
        self.begin("wire", md.wire_ticks, Effect::Wire { at }, false)
    }

    /// `pipe(x, y)` and `unpipe(x, y)` (Q67; `docs/09`, Pipes and
    /// aqueducts): `wire` and `unwire` in every rule, for the team's own
    /// pipe; laying one needs `pipe_cost` in the load.
    fn action_pipe(&mut self, args: &[Value], lay: bool) -> R<HostCall> {
        self.require_bot()?;
        let [x, y] = args else {
            return Err(type_error());
        };
        let at = TilePos::new(coord(x)?, coord(y)?);
        if !self.pos().is_adjacent(at) {
            return Err(value_error());
        }
        let team = self.team();
        let has = self.world.has_pipe(team, at);
        let md = self.model_data();
        if !lay {
            if !has {
                return Err(value_error());
            }
            return self.begin("unpipe", md.unpipe_ticks, Effect::Unpipe { at }, false);
        }
        let ground = self
            .world
            .tile(at)
            .is_some_and(|t| t.terrain == crate::map::Terrain::Ground);
        if !ground || has {
            return Err(value_error());
        }
        let me = self.me();
        let short = md
            .pipe_cost
            .iter()
            .any(|(k, cost)| me.load.get(k).copied().unwrap_or(Num::ZERO) < *cost);
        if short {
            return Err(value_error());
        }
        self.begin("pipe", md.pipe_ticks, Effect::Pipe { at }, false)
    }

    /// `dig(x, y)`, `fill(x, y)` and `mine(x, y)` (Q65; `docs/03`,
    /// Changing the ground): a bot lowers an adjacent tile a level and
    /// takes its earth, raises one a level with earth from its load, or
    /// turns an adjacent rock to ground. Any team's bot, on any tile.
    fn action_ground(&mut self, args: &[Value], what: Ground) -> R<HostCall> {
        self.require_bot()?;
        let [x, y] = args else {
            return Err(type_error());
        };
        let at = TilePos::new(coord(x)?, coord(y)?);
        if !self.pos().is_adjacent(at) {
            return Err(value_error());
        }
        let Some(tile) = self.world.tile(at) else {
            return Err(value_error());
        };
        let (terrain, level) = (tile.terrain, tile.height.level());
        let md = self.model_data();
        if what == Ground::Mine {
            if terrain != crate::map::Terrain::Rock {
                return Err(value_error());
            }
            return self.begin("mine", md.mine_ticks, Effect::Mine { at }, true);
        }
        if terrain != crate::map::Terrain::Ground || !self.world.clear(at) {
            return Err(value_error());
        }
        let hd = self.world.data.world.height;
        let earth = Num::from_int(i128::from(hd.earth_per_level)).unwrap_or(Num::ZERO);
        let held = self
            .me()
            .load
            .get(crate::world::EARTH)
            .copied()
            .unwrap_or(Num::ZERO);
        if what == Ground::Dig {
            // Above the lowest level, and room in the load for its earth.
            let room = md
                .capacity
                .get(crate::world::EARTH)
                .is_some_and(|cap| held.checked_add(earth).is_ok_and(|n| n <= *cap));
            if level == 0 || !room {
                return Err(value_error());
            }
            self.begin("dig", md.dig_ticks, Effect::Dig { at }, true)
        } else {
            // Below the highest level, and the earth in the load.
            if level >= hd.max || held < earth {
                return Err(value_error());
            }
            self.begin("fill", md.fill_ticks, Effect::Fill { at }, true)
        }
    }

    /// What a bot's call of `name` takes from its battery (`docs/08`,
    /// Charge costs); nothing for a building, whose calls take none.
    fn charge_cost(&self, name: &str) -> Num {
        if !self.me().is_bot() {
            return Num::ZERO;
        }
        self.world
            .data
            .machines
            .charge_cost
            .get(name)
            .copied()
            .unwrap_or(Num::ZERO)
    }

    /// Cancel the action in progress (a fault, dying or redeploy prologue).
    fn cancel(&mut self) {
        self.me_mut().action = None;
    }
}

impl<'a> Host for GameHost<'a> {
    /// A builtin that began — every one but an unknown name and a failed
    /// precondition, which is an `Err` — takes its charge cost from a
    /// bot's battery (`docs/08`, Charge costs). In main flow and in
    /// `on_low_power` [`Host::ready`] has seen that the battery covers
    /// it; in `on_fault` and `on_dying` it takes what there is.
    fn call(&mut self, name: &str, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> R<HostCall> {
        let began = self.dispatch(name, args, kwargs)?;
        if !matches!(began, HostCall::Unknown) {
            let cost = self.charge_cost(name);
            if cost > Num::ZERO {
                let me = self.me_mut();
                me.charge = me
                    .charge
                    .checked_sub(cost)
                    .unwrap_or(Num::ZERO)
                    .max(Num::ZERO);
                let id = self.id;
                self.world.charge_changed(id);
            }
        }
        Ok(began)
    }

    /// `docs/08`, Out of power: a flat bot begins no call that costs
    /// charge, and a bot that reaches one its battery does not cover is
    /// flat from then until it wakes.
    fn ready(&mut self, name: &str) -> bool {
        let cost = self.charge_cost(name);
        if cost <= Num::ZERO {
            return true;
        }
        let me = self.me_mut();
        if me.flat {
            return false;
        }
        if me.charge < cost {
            me.flat = true;
            return false;
        }
        true
    }

    fn take_raised(&mut self) -> Option<Interrupt> {
        let me = self.me_mut();
        std::mem::take(&mut me.low_power_due).then_some(Interrupt::LowPower)
    }

    fn current_program(&mut self) -> Option<Program> {
        let team = self.team();
        let deployment = self.me().deployment.clone()?;
        Some(self.world.program_of(team, &deployment))
    }

    /// `docs/02`, the interrupts table: what each prologue does to the body.
    fn on_prologue(&mut self, kind: Interrupt) -> Option<Interrupt> {
        match kind {
            Interrupt::Fault => {
                self.cancel();
                let damage = self.world.data.machines.fault_damage;
                let threshold = self.model_data().death_threshold;
                let me = self.me();
                if me.dying {
                    return None;
                }
                let health = me.health.checked_sub(damage).unwrap_or(Num::MIN);
                let id = self.id;
                self.world.set_health(id, health);
                if health <= threshold {
                    Some(Interrupt::Death)
                } else if health <= Num::ZERO {
                    Some(Interrupt::Dying)
                } else {
                    None
                }
            }
            Interrupt::Dying => {
                self.cancel();
                self.me_mut().dying = true;
                None
            }
            Interrupt::Redeploy => {
                self.cancel();
                None
            }
            // `low_power` waits for the action in progress and does
            // nothing to the body (Q63).
            Interrupt::LowPower | Interrupt::Death => None,
        }
    }
}

impl<'a> GameHost<'a> {
    fn dispatch(
        &mut self,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> R<HostCall> {
        if !kwargs.is_empty() && name != "log" {
            return Err(type_error());
        }
        match name {
            "see" => Ok(self.see()),
            "hear" => Ok(self.hear()),
            "tile" => {
                let [x, y] = &args[..] else {
                    return Err(type_error());
                };
                let p = TilePos::new(coord(x)?, coord(y)?);
                let team = self.team();
                Ok(HostCall::Value(tile_record(self.world, team, p)))
            }
            "tiles" => self.tiles(&args),
            "me" => {
                let r = MachineRecord::of(self.me());
                Ok(HostCall::Value(machine_record(self.world, &r)))
            }
            "plans" => self.plans(&args),
            "painted" => self.marked(&args, Slot::Paint),
            "overlaid" => self.marked(&args, Slot::Overlay),
            "power" if args.is_empty() => Ok(self.power()),
            "wires" if args.is_empty() => Ok(self.wires()),
            "water" if args.is_empty() => Ok(self.water()),
            "pipes" if args.is_empty() => Ok(self.pipes()),
            "power" | "wires" | "water" | "pipes" => Err(type_error()),
            "pipe" => self.action_pipe(&args, true),
            "unpipe" => self.action_pipe(&args, false),
            "pour" => self.pour(&args),
            "recharge" => self.action_recharge(&args),
            "wire" => self.action_wire(&args, true),
            "unwire" => self.action_wire(&args, false),
            "dig" => self.action_ground(&args, Ground::Dig),
            "fill" => self.action_ground(&args, Ground::Fill),
            "mine" => self.action_ground(&args, Ground::Mine),
            "move" => self.action_move(&args),
            "move_to" => self.action_move_to(&args),
            "pick" => self.action_pick(&args),
            "drop" => self.action_drop(&args),
            "dump" => self.action_dump(&args),
            "build" => self.action_build(&args),
            "build_nearest" => self.action_build_nearest(&args),
            "paint" => self.action_paint(&args, Slot::Paint, true),
            "unpaint" => self.action_paint(&args, Slot::Paint, false),
            "overlay" => self.action_paint(&args, Slot::Overlay, true),
            "unoverlay" => self.action_paint(&args, Slot::Overlay, false),
            "deconstruct" => self.action_deconstruct(&args),
            "attack" => self.action_attack(&args),
            "wait" => self.action_wait(&args),
            "log" => self.log(&args, &kwargs),
            "rename" => self.rename(&args),
            "set_color" => self.set_color(&args),
            _ => Ok(HostCall::Unknown),
        }
    }
}

/// Exception classes the host raises, for tests.
pub fn is_value_error(e: &Exception) -> bool {
    e.class == ExcClass::ValueError
}
