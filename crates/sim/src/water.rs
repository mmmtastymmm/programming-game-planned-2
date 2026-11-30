//! Water (`docs/09`; Q65): parts that stand on the ground and flow to
//! lower ground a tile a tick. The water step is the only thing in the sim
//! that moves water.
//!
//! Water may hold **dirt** (`docs/10`, Dirty water; Q69): waste dissolved
//! in it, in grains. The water step dissolves waste lying on a wet tile,
//! carries dirt with every gift and with what a sink takes, leaves a
//! dried film's dirt behind as waste, and breaks dirt down. None of it
//! changes how much water moves or where.

use crate::map::{Terrain, index};
use crate::world::World;
use lang::Num;
use std::collections::BTreeSet;

/// How many share a difference between a tile and a lower one beside it
/// (`docs/09`): the tile and its four sides.
const SHARING: u32 = 5;

/// The dirt that goes with water (`docs/10`, Dirty water, 2): `given`
/// parts out of `held`, which held `dirt` grains, carry
/// `dirt × given / held` of them, rounded down. All of it when all the
/// water goes, and never more than there is.
pub(crate) fn carried(dirt: u32, given: u32, held: u32) -> u32 {
    let share = u64::from(dirt)
        .saturating_mul(u64::from(given))
        .checked_div(u64::from(held))
        .unwrap_or(0);
    u32::try_from(share).unwrap_or(u32::MAX).min(dirt)
}

impl World {
    /// An open tile's surface in parts (`docs/09`): its height in parts,
    /// plus its water.
    pub fn surface(&self, idx: usize) -> u32 {
        let t = &self.tiles[idx];
        u32::from(t.height.level())
            .saturating_mul(self.data.world.water.parts)
            .saturating_add(t.water)
    }

    /// Whether the tile is wet (`docs/09`): holding water that counts.
    pub fn is_wet(&self, idx: usize) -> bool {
        self.tiles[idx].water >= self.data.world.water.wet
    }

    /// The tiles beside `idx`, in the order `n`, `e`, `s`, `w`, each
    /// `None` off the map. The tile vector is row-major from the
    /// south-west, so north is a row on.
    pub(crate) fn beside(&self, idx: usize) -> [Option<usize>; 4] {
        let width = self.map.width as usize;
        let col = idx.checked_rem(width).unwrap_or(0);
        [
            idx.checked_add(width).filter(|n| *n < self.tiles.len()),
            (col.saturating_add(1) < width).then(|| idx.saturating_add(1)),
            idx.checked_sub(width),
            (col > 0).then(|| idx.saturating_sub(1)),
        ]
    }

    /// Say that the water on `idx` may no longer be still: its water, its
    /// height or its terrain changed. It and the tiles beside it are looked
    /// at in the next water step. Everything that changes one of those
    /// three must call this, or the step would skip a tile that now gives.
    ///
    /// And say that what the tile holds of waste or of dirt changed
    /// (`docs/10`): whatever puts waste on a tile, or dirt in its water,
    /// must call this after it has, or the water step would not dissolve
    /// the one on a tile whose water is still, nor break the other down.
    pub fn stir(&mut self, idx: usize) {
        self.stirred.insert(idx);
        for n in self.beside(idx).into_iter().flatten() {
            self.stirred.insert(n);
        }
        let t = &self.tiles[idx];
        if t.waste > Num::ZERO {
            self.heaped.insert(idx);
        }
        if t.dirt > 0 {
            self.dirty.insert(idx);
        }
    }

    /// The whole grains of dirt an amount of waste dissolves into
    /// (`docs/10`, Dirty water, 1): `waste.grains` to a unit, any less
    /// than a grain lost.
    pub(crate) fn grains_in(&self, waste: Num) -> u32 {
        let per_unit = Num::from_int(i128::from(self.data.world.waste.grains));
        let grains = per_unit
            .and_then(|per| waste.checked_mul(per))
            .ok()
            .and_then(|n| n.trunc().as_integral());
        match grains {
            Some(g) => u32::try_from(g.max(0)).unwrap_or(u32::MAX),
            None => u32::MAX,
        }
    }

    /// The waste so many grains of dirt are (`docs/10`): a unit to
    /// `waste.grains` of them, floored to what a `num` holds.
    pub(crate) fn waste_in(&self, grains: u64) -> Num {
        let per_unit = Num::from_int(i128::from(self.data.world.waste.grains));
        match (Num::from_int(i128::from(grains)), per_unit) {
            (Ok(g), Ok(per)) => g.checked_div(per).unwrap_or(Num::ZERO),
            _ => Num::ZERO,
        }
    }

    /// Waste dissolves (`docs/10`, Dirty water, 1), before the springs
    /// run: on every wet tile that holds waste, all of it becomes dirt in
    /// that tile's water. Only the tiles stirred since they held waste
    /// are looked at. A heap on ground that is not wet is dropped from
    /// them here: nothing dissolves it until its tile's water changes,
    /// and whatever changes that stirs the tile, which brings it back.
    fn dissolve(&mut self) {
        if self.heaped.is_empty() {
            return;
        }
        for idx in std::mem::take(&mut self.heaped) {
            let waste = self.tiles[idx].waste;
            if waste <= Num::ZERO || !self.is_wet(idx) {
                continue;
            }
            let grains = self.grains_in(waste);
            let t = &mut self.tiles[idx];
            t.waste = Num::ZERO;
            t.dirt = t.dirt.saturating_add(grains);
            if t.dirt > 0 {
                self.dirty.insert(idx);
            }
        }
    }

    /// The water step (`docs/09`): springs, the flow in its passes, sinks,
    /// drying. Only tiles that may have been disturbed are looked at for
    /// the flow — one whose own surface and whose neighbours' surfaces are
    /// what they were when it last gave nothing gives nothing again — so
    /// still water costs nothing, and the result is the one a walk of
    /// every tile gives. A match runs it in step 7 and nowhere else; it
    /// is public so that the scaling benchmark can time it alone.
    ///
    /// Dirt (`docs/10`, Dirty water) has its four rules at the places
    /// that doc names: waste dissolving before the springs, dirt carried
    /// by each gift and by what a sink takes, a dried film's dirt left as
    /// waste, and decay last. Dirt moves only with water, so still water
    /// is still skipped; decay alone reaches a tile whose water did not
    /// move, and it walks the dirty tiles and no others.
    pub fn water_step(&mut self) {
        let wd = self.data.world.water;
        // Waste on a wet tile dissolves, before the springs.
        self.dissolve();
        // Every tile this step looks at or changes, for the drying at
        // its end; and the tiles given water in it, by a spring or by a
        // neighbour, since a film that is still being fed does not dry.
        let mut touched: BTreeSet<usize> = BTreeSet::new();
        let mut fed: BTreeSet<usize> = BTreeSet::new();

        // 1. Springs, in the order of their tiles.
        for i in 0..self.springs.len() {
            let idx = self.springs[i];
            let rate = u64::from(self.tiles[idx].spring.unwrap_or(0));
            // A spring with a head brings up only what leaves its tile's
            // surface at or below it.
            let room = match self.tiles[idx].head {
                Some(head) => u64::from(head.saturating_sub(self.surface(idx))),
                None => u64::MAX,
            };
            let up = rate.min(self.ground_water).min(room);
            if up > 0 {
                self.ground_water = self.ground_water.saturating_sub(up);
                let t = &mut self.tiles[idx];
                t.water = t.water.saturating_add(up as u32);
                fed.insert(idx);
                self.stir(idx);
            }
        }

        // 2. The flow, `passes` times over. In each pass every gift is
        // worked out from the water as the pass began, and all are
        // applied together; the next pass looks at what this one changed.
        for _ in 0..wd.passes {
            let looking = std::mem::take(&mut self.stirred);
            if looking.is_empty() {
                break;
            }
            // Each gift: from, to, its parts, and the grains of dirt it
            // carries, worked out as its parts are from the pass's
            // opening state.
            let mut gifts: Vec<(usize, usize, u32, u32)> = Vec::new();
            for &idx in &looking {
                let tile = &self.tiles[idx];
                if tile.terrain != Terrain::Ground || tile.water == 0 {
                    continue;
                }
                let own = self.surface(idx);
                // Its lower neighbours: open, and below it.
                let mut lower: Vec<(u32, usize, usize)> = Vec::new();
                for (dir, n) in self.beside(idx).into_iter().enumerate() {
                    let Some(n) = n else { continue };
                    if self.tiles[n].terrain != Terrain::Ground {
                        continue;
                    }
                    let theirs = self.surface(n);
                    if theirs < own {
                        lower.push((theirs, dir, n));
                    }
                }
                // Met lowest surface first, then in the order n, e, s,
                // w, while its water lasts.
                lower.sort();
                let mut left = tile.water;
                for (theirs, _, n) in lower {
                    // A fifth of the difference: the tile and its four
                    // sides share, however many of the sides are lower.
                    // A larger share makes water in a channel swing back
                    // and forth for ever.
                    let offer = own.saturating_sub(theirs).checked_div(SHARING).unwrap_or(0);
                    let given = offer.min(left);
                    if given > 0 {
                        let grains = carried(tile.dirt, given, tile.water);
                        gifts.push((idx, n, given, grains));
                        left = left.saturating_sub(given);
                    }
                }
            }
            touched.extend(looking);
            for &(from, to, parts, grains) in &gifts {
                let giver = &mut self.tiles[from];
                giver.water = giver.water.saturating_sub(parts);
                giver.dirt = giver.dirt.saturating_sub(grains);
                let given = &mut self.tiles[to];
                given.water = given.water.saturating_add(parts);
                given.dirt = given.dirt.saturating_add(grains);
                fed.insert(to);
                touched.insert(from);
                touched.insert(to);
                self.stir(from);
                self.stir(to);
            }
            // A tile with no water has no dirt (`docs/10`): each gift's
            // share is rounded down, so a tile that gave all it held and
            // was given none may be left a grain or two, and they are
            // lost.
            for &(from, ..) in &gifts {
                let giver = &mut self.tiles[from];
                if giver.water == 0 {
                    giver.dirt = 0;
                }
            }
        }
        // What the last pass left stirred is the next step's to look at,
        // and may hold a film for this one to dry.
        touched.extend(self.stirred.iter().copied());

        // 3. Sinks, in the order of their tiles.
        for i in 0..self.sinks.len() {
            let idx = self.sinks[i];
            let rate = self.tiles[idx].sink.unwrap_or(0);
            // A sink with a sill takes only what stands above it.
            let above = match self.tiles[idx].sill {
                Some(sill) => self.surface(idx).saturating_sub(sill),
                None => u32::MAX,
            };
            let down = rate.min(self.tiles[idx].water).min(above);
            if down > 0 {
                // What it takes carries its share of the tile's dirt,
                // which is gone (`docs/10`): the ground water holds none.
                let t = &mut self.tiles[idx];
                t.dirt = t.dirt.saturating_sub(carried(t.dirt, down, t.water));
                t.water = t.water.saturating_sub(down);
                self.ground_water = self.ground_water.saturating_add(u64::from(down));
                touched.insert(idx);
                self.stir(idx);
            }
        }

        // 4. Thin water dries on a step in which it was given none, a
        // spring's own tile aside. A thin tile is one this step touched
        // or one something stirred — the last step's gift to it, or
        // whatever else changed its water — so those are all that need
        // looking at.
        for idx in touched {
            let t = &self.tiles[idx];
            if t.water == 0 || t.water > wd.film {
                continue;
            }
            if t.spring.is_none() && !fed.contains(&idx) {
                // Its dirt is left behind as waste on the tile
                // (`docs/10`, Dirty water, 3).
                let left = if t.dirt > 0 {
                    self.waste_in(u64::from(t.dirt))
                } else {
                    Num::ZERO
                };
                let t = &mut self.tiles[idx];
                self.ground_water = self.ground_water.saturating_add(u64::from(t.water));
                t.water = 0;
                t.dirt = 0;
                t.waste = t.waste.checked_add(left).unwrap_or(Num::MAX);
                self.stir(idx);
            } else {
                // A film that stood this step is looked at in the next,
                // which dries it if nothing more arrives.
                self.stirred.insert(idx);
            }
        }

        // Dirt breaks down, last (`docs/10`, Dirty water, 4): every tile
        // that holds dirt loses `waste.decay` grains, or all it has. A
        // tile whose dirt has gone, here or with its water, is dirty no
        // longer.
        if !self.dirty.is_empty() {
            let decay = self.data.world.waste.decay;
            let tiles = &mut self.tiles;
            self.dirty.retain(|&idx| {
                let t = &mut tiles[idx];
                t.dirt = t.dirt.saturating_sub(decay);
                t.dirt > 0
            });
        }

        // 5. `flooded`, from the water as the drying left it: a bot in
        // more than it wades, a building or a site on a wet tile. A
        // building is dark from here, before the next power step runs.
        let mut darkened = false;
        for m in self.machines.values_mut() {
            let water = index(m.pos, self.map.width, self.map.height)
                .map_or(0, |idx| self.tiles[idx].water);
            m.flooded = if m.is_bot() {
                water > wd.wade
            } else {
                water >= wd.wet
            };
            if m.flooded && m.powered {
                m.powered = false;
                darkened = true;
            }
        }
        // A dark building sees nothing, so what its team sees changed.
        if darkened {
            self.sight_changed();
        }
    }

    /// All the dirt of the match, in grains (`docs/10`): what the water
    /// on every tile holds and what every tank's does. Nothing raises it
    /// but waste dissolving, and what is strained or dried out of it
    /// becomes waste again.
    pub fn dirt_total(&self) -> u64 {
        let standing = self
            .tiles
            .iter()
            .fold(0u64, |sum, t| sum.saturating_add(u64::from(t.dirt)));
        self.machines
            .values()
            .fold(standing, |sum, m| sum.saturating_add(u64::from(m.dirt)))
    }

    /// All the water of the match, in parts: what stands on the tiles,
    /// the ground water, and what every tank holds. Neither the water
    /// step nor the network step ever changes it (`docs/09`).
    pub fn water_total(&self) -> u64 {
        let standing = self.tiles.iter().fold(self.ground_water, |sum, t| {
            sum.saturating_add(u64::from(t.water))
        });
        self.machines
            .values()
            .fold(standing, |sum, m| sum.saturating_add(u64::from(m.water)))
    }
}
