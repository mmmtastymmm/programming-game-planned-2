//! The water network (`docs/09`, The water network; Q67): a team's
//! buildings joined by adjacency, its pipe and its aqueducts, and the
//! network step that serves them — pumps lifting water off the map,
//! buildings using it, spouts pouring it back and tanks holding the rest.
//! The order inside it is that doc's, The network step;
//! [`Sim`](crate::tick::Sim) runs it in step 7, before the water step.
//!
//! Every amount here is a whole number of parts, and every part a pump
//! lifts leaves a tile for a tank, a tile or the ground water: the tiles,
//! the ground water and the tanks together never change
//! ([`World::water_total`]).
//!
//! A network carries dirt with its water (`docs/10`, Dirty water in a
//! network; Q69): every draw carries its share of the dirt in what it
//! draws, and the dirt goes where the water goes — onto the tile a spout
//! faces, into a tank, or, with a need, into the building's own store as
//! waste, which leaves it fouled. A **purifier** stands between two
//! networks and is a conductor of neither: it draws from the one behind
//! it, strains the dirt into its store, and its tank gives to the one in
//! front. None of it changes how much water is drawn.

use crate::command::TeamId;
use crate::map::{Dir, Terrain, TilePos};
use crate::power::Grid;
use crate::water::carried;
use crate::world::{EntityId, Machine, Model, NetworkFigures, World};
use lang::Num;
use std::collections::{BTreeMap, BTreeSet};

/// A pump with a source this tick: the tile it lifts from, and what it
/// may still lift of its `pump_rate`.
struct Lift {
    source: usize,
    left: u32,
}

/// The team's pumps that found a source, by entity id.
type Lifts = BTreeMap<EntityId, Lift>;

/// A draw on a network, worked out and not yet made: what each pump
/// would lift and each tank give, in the order they would, each with the
/// grains of dirt its parts carry. Working it out first is what lets a
/// building with no room for the dirt take none of the water
/// (`docs/10`).
struct Draw {
    parts: u32,
    grains: u64,
    /// Each pump, with the parts it lifts and the grains they carry.
    lifted: Vec<(EntityId, u32, u32)>,
    /// Each tank, the same.
    tanked: Vec<(EntityId, u32, u32)>,
}

/// How a building's need was met in the needs' pass.
enum Met {
    /// Nothing to meet, or met with clean water.
    Clean,
    /// Met with water that carried dirt (`docs/10`): it is fouled.
    Dirty,
    /// The network could not cover it: it is dry.
    Short,
    /// Its store had no room for the dirt the draw would carry: nothing
    /// was drawn, and it is clogged, not dry.
    NoRoom,
}

fn sum(a: u64, b: u32) -> u64 {
    a.saturating_add(u64::from(b))
}

/// Grains as a tile or a tank counts them, which is never past what it
/// can.
fn grains(g: u64) -> u32 {
    u32::try_from(g).unwrap_or(u32::MAX)
}

/// The way a purifier's inlet lies, which is opposite the way it pours.
fn behind(dir: Dir) -> Dir {
    match dir {
        Dir::N => Dir::S,
        Dir::E => Dir::W,
        Dir::S => Dir::N,
        Dir::W => Dir::E,
    }
}

/// Whether a building's tank gives to a draw: not a flooded one's, and
/// a purifier's only while it is passing water (`docs/10`, The four
/// buildings) — with a direction, and not dark, dry or clogged.
fn tank_gives(m: &Machine) -> bool {
    if m.flooded {
        return false;
    }
    m.model != Model::Purifier || (m.pouring.is_some() && !m.is_stopped())
}

impl World {
    /// The team's water networks (`docs/09`, Networks): `docs/08`'s grids
    /// in every respect but what joins — its pipe where a grid has its
    /// wire, and an aqueduct's span where a grid has a pylon's. Ascending
    /// label.
    ///
    /// A purifier's tile is no water conductor, and no aqueduct's span
    /// reaches it (`docs/10`, The four buildings): the team's
    /// `purifiers` are traced as if they were not there, nor any pipe
    /// under one, so what stands on each side of one is two networks
    /// unless something else joins them.
    fn trace_networks(&self, team: TeamId, own: &[EntityId], purifiers: &[EntityId]) -> Vec<Grid> {
        let none = BTreeSet::new();
        let pipe = self.teams.get(&team).map_or(&none, |t| &t.pipe_tiles);
        if purifiers.is_empty() {
            return self.trace_joined(team, own, pipe, Model::Aqueduct);
        }
        let conducting: Vec<EntityId> = own
            .iter()
            .copied()
            .filter(|id| purifiers.binary_search(id).is_err())
            .collect();
        let mut pipe = pipe.clone();
        for id in purifiers {
            pipe.remove(&self.machines[id].pos);
        }
        self.trace_joined(team, &conducting, &pipe, Model::Aqueduct)
    }

    /// The room a building's store has for waste, never below zero.
    fn waste_room(&self, id: EntityId) -> Num {
        let m = &self.machines[&id];
        let of = |held: &BTreeMap<String, Num>| held.get("waste").copied().unwrap_or(Num::ZERO);
        of(&m.store_capacity)
            .checked_sub(of(&m.store))
            .unwrap_or(Num::ZERO)
            .max(Num::ZERO)
    }

    /// Put waste in a building's store: the dirt of water it used or
    /// passed (`docs/10`). The caller has seen that there is room.
    fn store_waste(&mut self, id: EntityId, amount: Num) {
        if amount <= Num::ZERO {
            return;
        }
        let m = self.machines.get_mut(&id).expect("on the network");
        let held = m.store.entry("waste".to_string()).or_insert(Num::ZERO);
        *held = held.checked_add(amount).unwrap_or(Num::MAX);
    }

    /// A building's need for water this tick: its `water_drain`, and a
    /// printer's `print_water` while it prints, less its `well`, and
    /// nothing if that is below zero.
    fn water_need_of(&self, id: EntityId) -> u32 {
        let m = &self.machines[&id];
        let md = self.data.model(m.model.name());
        let gross = if m.model == Model::Printer && m.printing > 0 {
            md.water_drain.saturating_add(md.print_water)
        } else {
            md.water_drain
        };
        gross.saturating_sub(md.well)
    }

    /// A pump's source: of the wet tiles beside it, the one holding the
    /// most water, the first of `n`, `e`, `s`, `w` among equals. None for
    /// a building that lifts nothing, is not powered or is flooded, or
    /// has no wet tile beside it; nor for one the waste step left
    /// clogged, which is stopped as a dark one is (`docs/10`). Being dry
    /// does not stop a pump.
    fn source_of(&self, id: EntityId) -> Option<Lift> {
        let m = &self.machines[&id];
        let rate = self.data.model(m.model.name()).pump_rate;
        if rate == 0 || !m.powered || m.flooded || m.clogged {
            return None;
        }
        let mut best: Option<(u32, usize)> = None;
        for p in m.pos.neighbours() {
            let Some(idx) = self.tile_index(p) else {
                continue;
            };
            let water = self.tiles[idx].water;
            if self.is_wet(idx) && best.is_none_or(|(most, _)| water > most) {
                best = Some((water, idx));
            }
        }
        best.map(|(_, source)| Lift { source, left: rate })
    }

    /// Work out a draw of up to `want` parts from the network, moving
    /// nothing: lifted by its pumps in ascending entity id, each as far
    /// as it may and never more than its source holds as it lifts —
    /// two may share a tile, and the second lifts only what the first
    /// has left — and what they cannot give taken, with `tanks`, from
    /// its tanks in ascending entity id. Each takes with its parts their
    /// share of the dirt in the water it takes them from (`docs/10`,
    /// Dirty water in a network), `d × g / w` of what stands there as it
    /// takes.
    fn plan_draw(&self, net: &Grid, lifts: &Lifts, want: u32, tanks: bool) -> Draw {
        let mut draw = Draw {
            parts: 0,
            grains: 0,
            lifted: Vec::new(),
            tanked: Vec::new(),
        };
        let mut rest = want;
        // What this draw has already taken off each source: its parts
        // and their grains.
        let mut gone: Vec<(usize, u32, u32)> = Vec::new();
        for id in &net.buildings {
            if rest == 0 {
                break;
            }
            let Some(lift) = lifts.get(id) else {
                continue;
            };
            let tile = &self.tiles[lift.source];
            let before = gone.iter().position(|g| g.0 == lift.source);
            let (parts_gone, grains_gone) = before.map_or((0, 0), |i| (gone[i].1, gone[i].2));
            let water = tile.water.saturating_sub(parts_gone);
            let dirt = tile.dirt.saturating_sub(grains_gone);
            let take = lift.left.min(water).min(rest);
            if take == 0 {
                continue;
            }
            let with = carried(dirt, take, water);
            match before {
                Some(i) => {
                    gone[i].1 = parts_gone.saturating_add(take);
                    gone[i].2 = grains_gone.saturating_add(with);
                }
                None => gone.push((lift.source, take, with)),
            }
            draw.lifted.push((*id, take, with));
            draw.grains = sum(draw.grains, with);
            rest = rest.saturating_sub(take);
        }
        if tanks {
            for id in &net.buildings {
                if rest == 0 {
                    break;
                }
                let m = &self.machines[id];
                if !tank_gives(m) {
                    continue;
                }
                let take = m.water.min(rest);
                if take == 0 {
                    continue;
                }
                let with = carried(m.dirt, take, m.water);
                draw.tanked.push((*id, take, with));
                draw.grains = sum(draw.grains, with);
                rest = rest.saturating_sub(take);
            }
        }
        draw.parts = want.saturating_sub(rest);
        draw
    }

    /// Make a draw that was worked out from the world as it stands: the
    /// parts and their dirt leave the tiles and the tanks, and the
    /// caller owes both a home. A tile lifted from is disturbed.
    fn commit_draw(&mut self, lifts: &mut Lifts, draw: &Draw) {
        for &(id, take, with) in &draw.lifted {
            let lift = lifts.get_mut(&id).expect("a pump with a source");
            lift.left = lift.left.saturating_sub(take);
            let source = lift.source;
            let tile = &mut self.tiles[source];
            tile.water = tile.water.saturating_sub(take);
            tile.dirt = tile.dirt.saturating_sub(with);
            self.stir(source);
        }
        for &(id, take, with) in &draw.tanked {
            let m = self.machines.get_mut(&id).expect("on the network");
            m.water = m.water.saturating_sub(take);
            m.dirt = m.dirt.saturating_sub(with);
        }
    }

    /// Draw up to `want` parts from the network ([`World::plan_draw`]).
    /// Returns the parts drawn and the grains of dirt they carry, which
    /// the caller owes a home.
    fn draw(&mut self, net: &Grid, lifts: &mut Lifts, want: u32, tanks: bool) -> (u32, u64) {
        let draw = self.plan_draw(net, lifts, want, tanks);
        self.commit_draw(lifts, &draw);
        (draw.parts, draw.grains)
    }

    /// Meet a building's need (`docs/09`, The network step; `docs/10`,
    /// Dirty water in a network): drawn in full, to the ground water, if
    /// the pumps and the tanks cover it. Dirt the draw carries joins the
    /// building's own store as waste; if the store has no room for all
    /// of it, the need is not drawn at all.
    fn meet(&mut self, net: &Grid, lifts: &mut Lifts, id: EntityId, need: u32) -> Met {
        let draw = self.plan_draw(net, lifts, need, true);
        if draw.parts < need {
            return Met::Short;
        }
        let dirt = self.waste_in(draw.grains);
        if draw.grains > 0 && self.waste_room(id) < dirt {
            return Met::NoRoom;
        }
        self.commit_draw(lifts, &draw);
        // What a building uses goes to the ground water, and the ground
        // water holds no dirt.
        self.ground_water = self.ground_water.saturating_add(u64::from(draw.parts));
        if draw.grains == 0 {
            return Met::Clean;
        }
        self.store_waste(id, dirt);
        Met::Dirty
    }

    /// A purifier's draw from the network its inlet is on (`docs/10`,
    /// The four buildings): up to its `purify_rate`, or as much as its
    /// tank has room for, every grain of dirt in it joining its store
    /// as waste and the water, clean, its tank. If its store has no room
    /// for all that dirt it draws nothing and is clogged. Returns
    /// whether that clogged it.
    fn purify(&mut self, net: &Grid, lifts: &mut Lifts, id: EntityId) -> bool {
        let m = &self.machines[&id];
        let md = self.data.model(m.model.name());
        let want = md.purify_rate.min(md.tank.saturating_sub(m.water));
        let draw = self.plan_draw(net, lifts, want, true);
        if draw.parts == 0 {
            return false;
        }
        let dirt = self.waste_in(draw.grains);
        if draw.grains > 0 && self.waste_room(id) < dirt {
            let m = self.machines.get_mut(&id).expect("a purifier");
            let clogs = !m.clogged;
            m.clogged = true;
            return clogs;
        }
        self.commit_draw(lifts, &draw);
        let m = self.machines.get_mut(&id).expect("a purifier");
        m.water = m.water.saturating_add(draw.parts);
        self.store_waste(id, dirt);
        false
    }

    /// Serve one network, oldest building first, three times over
    /// (`docs/09`, The network step): each need drawn in full, to the
    /// ground water, or its building dry; each pouring spout's water
    /// drawn and put on the tile it faces; and the tanks filled by what
    /// the pumps may still lift. With `moving` false no water moves and
    /// every building is watered: the form a match is built in.
    ///
    /// `drawers` are the purifiers whose inlet is on this network, in
    /// ascending entity id: each draws in the spouts' pass, in its turn
    /// (`docs/10`). A purifier among the network's buildings is there by
    /// its outlet, as a tank that gives and is never filled.
    ///
    /// Returns the network's figures and whether any building's
    /// `watered` or `clogged` changed.
    fn serve_network(
        &mut self,
        net: &Grid,
        drawers: &[EntityId],
        lifts: &mut Lifts,
        moving: bool,
    ) -> (NetworkFigures, bool) {
        let mut figures = NetworkFigures {
            network: net.label,
            supply: 0,
            drain: 0,
            stored: 0,
            capacity: 0,
        };
        let mut changed = false;
        // The needs.
        for &id in &net.buildings {
            let need = self.water_need_of(id);
            let md = self.data.model(self.machines[&id].model.name());
            figures.drain = sum(figures.drain, need);
            figures.capacity = sum(figures.capacity, md.tank);
            if lifts.contains_key(&id) {
                figures.supply = sum(figures.supply, md.pump_rate);
            }
            // A flooded building takes no part: it is dry without being
            // tried.
            let met = if self.machines[&id].flooded {
                Met::Short
            } else if !moving || need == 0 {
                Met::Clean
            } else {
                self.meet(net, lifts, id, need)
            };
            let m = self.machines.get_mut(&id).expect("on the network");
            // One with no room for its water's dirt took none, and is
            // clogged, not dry (`docs/10`): it holds until the next
            // waste step.
            let watered = !matches!(met, Met::Short);
            let clogged = m.clogged || matches!(met, Met::NoRoom);
            changed |= m.watered != watered || m.clogged != clogged;
            m.watered = watered;
            m.clogged = clogged;
            m.fouled = matches!(met, Met::Dirty);
            m.network = Some(net.label);
        }
        if moving {
            // The spouts, and the purifiers that draw here, each in its
            // turn by entity id.
            let merged: Vec<EntityId>;
            let turns: &[EntityId] = if drawers.is_empty() {
                &net.buildings
            } else {
                let all: BTreeSet<EntityId> =
                    net.buildings.iter().chain(drawers).copied().collect();
                merged = all.into_iter().collect();
                &merged
            };
            for &id in turns {
                let m = &self.machines[&id];
                let Some(dir) = m.pouring else {
                    continue;
                };
                // One that is dark, dry, clogged or flooded pours
                // nothing and passes nothing.
                if m.flooded || !m.powered || !m.watered || m.clogged {
                    continue;
                }
                if m.model == Model::Purifier {
                    // On this network by its outlet alone, it draws in
                    // the service of its inlet's.
                    if drawers.binary_search(&id).is_ok() {
                        changed |= self.purify(net, lifts, id);
                    }
                    continue;
                }
                // A spout facing rock or the map's edge pours nowhere.
                let rate = self.data.model(m.model.name()).pour_rate;
                let Some(onto) = self
                    .tile_index(dir.of(m.pos))
                    .filter(|idx| self.tiles[*idx].terrain == Terrain::Ground)
                else {
                    continue;
                };
                // Never more than the tile can count, so no part is lost.
                let room = u32::MAX.saturating_sub(self.tiles[onto].water);
                let (poured, dirt) = self.draw(net, lifts, rate.min(room), true);
                if poured > 0 {
                    // The dirt lands on the tile with the water.
                    let tile = &mut self.tiles[onto];
                    tile.water = tile.water.saturating_add(poured);
                    tile.dirt = tile.dirt.saturating_add(grains(dirt));
                    self.stir(onto);
                }
            }
            // What is left: the tanks, by what the pumps may still lift,
            // which join them with their dirt. A purifier's is never
            // filled from this side.
            for &id in &net.buildings {
                let m = &self.machines[&id];
                if m.flooded || m.model == Model::Purifier {
                    continue;
                }
                let room = self.data.model(m.model.name()).tank.saturating_sub(m.water);
                if room == 0 {
                    continue;
                }
                let (lifted, dirt) = self.draw(net, lifts, room, false);
                let m = self.machines.get_mut(&id).expect("on the network");
                m.water = m.water.saturating_add(lifted);
                m.dirt = m.dirt.saturating_add(grains(dirt));
            }
        }
        figures.stored = net
            .buildings
            .iter()
            .fold(0, |held, id| sum(held, self.machines[id].water));
        (figures, changed)
    }

    /// The team's purifiers, in ascending entity id.
    fn purifiers_of(&self, team: TeamId, own: &[EntityId]) -> Vec<EntityId> {
        own.iter()
            .filter_map(|id| self.machines.get(id))
            .filter(|m| m.team == team && m.model == Model::Purifier)
            .map(|m| m.id)
            .collect()
    }

    /// Stand each purifier that has a direction between the networks on
    /// its two sides (`docs/10`, The four buildings): among the
    /// buildings of the one its outlet tile is on, whose tank it is and
    /// whose label is its `network`, and, returned by that network's
    /// place in `networks`, among those that draw from the one its
    /// inlet tile is on. A side with no network on it is left out, and a
    /// purifier with no direction has no sides. Returns, too, the
    /// purifiers on no network.
    fn stand_purifiers(
        &self,
        networks: &mut [Grid],
        purifiers: &[EntityId],
    ) -> (BTreeMap<usize, Vec<EntityId>>, Vec<EntityId>) {
        let mut drawers: BTreeMap<usize, Vec<EntityId>> = BTreeMap::new();
        let mut apart = Vec::new();
        if purifiers.is_empty() {
            return (drawers, apart);
        }
        // Which network each conductor is part of.
        let mut on: BTreeMap<TilePos, usize> = BTreeMap::new();
        for (i, net) in networks.iter().enumerate() {
            on.extend(net.buildings.iter().map(|id| (self.machines[id].pos, i)));
            on.extend(net.lines.iter().map(|p| (*p, i)));
        }
        for &id in purifiers {
            let m = &self.machines[&id];
            let side = |dir: Dir| on.get(&dir.of(m.pos)).copied();
            let outlet = m.pouring.and_then(side);
            let inlet = m.pouring.map(behind).and_then(side);
            match outlet {
                Some(i) => {
                    let buildings = &mut networks[i].buildings;
                    let place = buildings.binary_search(&id).unwrap_or_else(|p| p);
                    buildings.insert(place, id);
                }
                None => apart.push(id),
            }
            if let Some(i) = inlet {
                drawers.entry(i).or_default().push(id);
            }
        }
        (drawers, apart)
    }

    /// Trace the team's networks, find its pumps' sources, water each
    /// building with no need, serve the networks and keep their figures.
    /// A site is on no network and never watered.
    fn serve_team_water(&mut self, team: TeamId, own: &[EntityId], moving: bool) {
        let purifiers = self.purifiers_of(team, own);
        let mut networks = self.trace_networks(team, own, &purifiers);
        let (drawers, apart) = self.stand_purifiers(&mut networks, &purifiers);
        let mut changed = false;
        // Each pump finds its source, in ascending entity id, from the
        // water as it stands before any of the team's pumps has lifted.
        let mut lifts = Lifts::new();
        if moving {
            for net in &networks {
                for &id in &net.buildings {
                    if let Some(lift) = self.source_of(id) {
                        lifts.insert(id, lift);
                    }
                }
            }
        }
        // Each building with no need is watered (`docs/09`, The network
        // step, 3; Q73), on a network or on none, before any network is
        // served: one that has just unflooded is not dry to whatever
        // asks before its own network's needs pass, which finds the same
        // for it. A flooded one, and one with a need, wait on that pass;
        // but a purifier with no network at its outlet is on none, where
        // nothing is there to try it, and is dry.
        for id in own {
            let Some(m) = self.machines.get(id) else {
                continue;
            };
            if m.team != team || !m.is_building() || m.model == Model::Site {
                continue;
            }
            let on_none = apart.binary_search(id).is_ok();
            let watered = !m.flooded && (!moving || self.water_need_of(*id) == 0);
            let m = self.machines.get_mut(id).expect("a building");
            if watered || on_none {
                changed |= m.watered != watered;
                m.watered = watered;
            }
            if on_none {
                m.fouled = false;
                m.network = None;
            }
        }
        let mut figures = Vec::new();
        let mut live: BTreeSet<TilePos> = BTreeSet::new();
        let none = Vec::new();
        for (i, net) in networks.iter().enumerate() {
            let drawing = drawers.get(&i).unwrap_or(&none);
            let (f, c) = self.serve_network(net, drawing, &mut lifts, moving);
            figures.push(f);
            changed |= c;
            live.extend(net.lines.iter().copied());
        }
        let decay = self.data.world.waste.decay;
        for id in own {
            let Some(m) = self.machines.get_mut(id) else {
                continue;
            };
            if m.team != team {
                continue;
            }
            if m.model == Model::Site {
                m.watered = false;
                m.fouled = false;
                m.network = None;
            }
            // Dirt in a tank breaks down as on a tile (`docs/10`): each
            // tank loses `waste.decay` grains in every network step.
            if moving && m.dirt > 0 {
                m.dirt = m.dirt.saturating_sub(decay);
            }
        }
        if let Some(t) = self.teams.get_mut(&team) {
            t.networks = figures;
            t.live_pipes = live;
        }
        // A dry building sees nothing, nor a clogged one, so what the
        // team sees changed.
        if changed {
            self.sight_changed();
        }
    }

    /// A match's first water networks: traced, every building watered,
    /// the figures kept as they stand, no water moved.
    pub(crate) fn trace_and_keep_networks(&mut self, team: TeamId, own: &[EntityId]) {
        self.serve_team_water(team, own, false);
    }

    /// The network step for one team (`docs/09`): its networks traced,
    /// its pumps' sources found, each building with no need watered, and
    /// each network served. `own` is the team's machines in id order
    /// ([`World::rosters`]).
    pub(crate) fn network_step(&mut self, team: TeamId, own: &[EntityId]) {
        self.serve_team_water(team, own, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Height;
    use crate::{Data, Map, Sim};

    const MAP: &str = r#"
name = "clogged"
speed = 10
width = 7
height = 5
terrain = """
.......
.......
.......
.......
.o...o.
"""
[deposit_default]
cap = 50
regrowth = 1
amount = 50
[[team]]
start = [-3, -2]
[[team]]
start = [3, -2]
"#;

    /// `docs/10`, Making it, and a clogged building: a clogged building
    /// is stopped as a dark one is, and a dark pump lifts nothing. Only
    /// the waste step clogs a pump before the network step looks for its
    /// source, so this holds the network step to it alone: a pump that
    /// step finds clogged has no source, and one it finds unclogged
    /// lifts.
    #[test]
    fn a_clogged_pump_lifts_nothing() {
        let data = Data::load().unwrap();
        let map = Map::parse(MAP, &data).unwrap();
        let mut sim = Sim::with_data(map, data);
        let w = &mut sim.world;
        let team = TeamId(0);
        let pit = w.tile_index(TilePos::new(0, 0)).unwrap();
        let max = w.data.world.height.max;
        w.set_height(pit, Height::new(3, max).unwrap());
        w.tiles[pit].water = 1000;
        w.stir(pit);
        let pump = w.place(Model::Pump, team, TilePos::new(1, 0), Some("pump".into()));
        let tank = w.place(Model::Tank, team, TilePos::new(2, 0), Some("tank".into()));
        let rate = w.data.model("pump").pump_rate;
        assert!(rate > 0 && rate < 1000);
        let own = w.rosters()[&team].machines.clone();
        w.machines.get_mut(&pump).unwrap().clogged = true;
        w.network_step(team, &own);
        assert_eq!((w.machines[&tank].water, w.tiles[pit].water), (0, 1000));
        let figures = |w: &World| w.teams[&team].networks.iter().map(|n| n.supply).max();
        assert_eq!(figures(w), Some(0), "a pump with no source supplies none");
        w.machines.get_mut(&pump).unwrap().clogged = false;
        w.network_step(team, &own);
        assert_eq!(w.machines[&tank].water, rate);
        assert_eq!(figures(w), Some(u64::from(rate)));
    }

    /// `docs/09`, The network step, 3 (Q73): a building with no need is
    /// watered before any network is served, and a dry building sees
    /// nothing, so that is a change to what its team sees, said by the
    /// step that waters it — and only by one that does. The needs pass
    /// that follows finds it watered already and has nothing to say.
    #[test]
    fn watering_a_building_with_no_need_changes_what_its_team_sees() {
        let data = Data::load().unwrap();
        let map = Map::parse(MAP, &data).unwrap();
        let mut sim = Sim::with_data(map, data);
        let w = &mut sim.world;
        let team = TeamId(0);
        let tank = w.place(Model::Tank, team, TilePos::new(0, 0), Some("tank".into()));
        let own = w.rosters()[&team].machines.clone();
        assert_eq!(w.water_need_of(tank), 0);
        w.network_step(team, &own);
        let seen = w.generation;
        w.network_step(team, &own);
        assert_eq!(w.generation, seen, "nothing changed, and nothing said");
        // As the tick after a flood finds it: flooded no longer, and dry
        // still.
        w.machines.get_mut(&tank).unwrap().watered = false;
        w.network_step(team, &own);
        assert!(w.machines[&tank].watered);
        assert_ne!(w.generation, seen);
        let seen = w.generation;
        w.network_step(team, &own);
        assert_eq!(w.generation, seen);
    }
}
