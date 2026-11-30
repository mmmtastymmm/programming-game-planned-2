//! Smog (`docs/11`; Q70): what buildings put in the air as they work,
//! how it spreads to the tiles beside it and thins, and nothing else.
//! The smog step is the only thing in the sim that changes a tile's
//! smog; what smog does to a bot is step 4's (`tick`).

use crate::map::index;
use crate::world::{Model, World};
use lang::Num;

/// How many share a difference between a tile and one beside it that
/// holds less (`docs/11`, The smog step): the tile and its four sides,
/// as with water (`docs/09`), so that no two tiles trade places.
const SHARING: u32 = 5;

impl World {
    /// Whether any tile holds smog.
    pub fn any_smog(&self) -> bool {
        !self.smoggy.is_empty()
    }

    /// Set the smog on a tile, and keep the step's index of the tiles
    /// that hold any. The smog step is the only thing in a match that
    /// changes smog; this is for what puts some on a tile by fiat, a
    /// test or a benchmark.
    pub fn set_smog(&mut self, idx: usize, smog: u32) {
        self.tiles[idx].smog = smog;
        if smog > 0 {
            self.smoggy.insert(idx);
        } else {
            self.smoggy.remove(&idx);
        }
    }

    /// All the smog of the match, on every tile.
    pub fn smog_total(&self) -> u64 {
        self.smoggy.iter().fold(0u64, |sum, idx| {
            sum.saturating_add(u64::from(self.tiles[*idx].smog))
        })
    }

    /// The smog step (`docs/11`, The smog step), three things in order:
    /// the makers that worked this tick add theirs, smog spreads, smog
    /// thins. A match runs it in step 7 after the water step and nowhere
    /// else; it is public so that the scaling benchmark can time it
    /// alone.
    ///
    /// A tile that holds no smog gives none and loses none, so the tiles
    /// that hold some — and the makers' own, and the tiles those give to
    /// — are all the step looks at: clean air costs nothing, and the
    /// result is the one a walk of every tile gives.
    pub fn smog_step(&mut self) {
        self.make_smog();
        if self.smoggy.is_empty() {
            return;
        }
        self.spread_smog();
        self.thin_smog();
    }

    /// First, each building, in ascending entity id, adds its model's
    /// `smog_rate` to the smog of its own tile, if it worked this tick
    /// (`docs/11`, Making it): a model with a `burn_rate` if it burned
    /// in this tick's power step, any other unless it is dark, dry,
    /// clogged or flooded. A site is no building at work and makes none.
    fn make_smog(&mut self) {
        // The models that make any, which in most tables is one: a
        // machine of any other is passed over without its row read.
        let data = self.data.clone();
        let makers: Vec<(&str, u32, bool)> = data
            .machines
            .models
            .iter()
            .filter(|(_, md)| md.smog_rate > 0)
            .map(|(name, md)| (name.as_str(), md.smog_rate, md.burn_rate > Num::ZERO))
            .collect();
        if makers.is_empty() {
            return;
        }
        let (width, height) = (self.map.width, self.map.height);
        for m in self.machines.values() {
            if !m.is_building() || m.model == Model::Site {
                continue;
            }
            let name = m.model.name();
            let Some(&(_, rate, burns)) = makers.iter().find(|(maker, ..)| *maker == name) else {
                continue;
            };
            let worked = if burns {
                m.burning
            } else {
                !(m.is_dark() || m.is_dry() || m.is_clogged() || m.flooded)
            };
            if !worked {
                continue;
            }
            let Some(idx) = index(m.pos, width, height) else {
                continue;
            };
            let t = &mut self.tiles[idx];
            t.smog = t.smog.saturating_add(rate);
            self.smoggy.insert(idx);
        }
    }

    /// Second, every tile gives each of the four tiles beside it that holds
    /// less a fifth of the difference between them, rounded down. Every
    /// gift is worked out from the smog as the spread began, and all
    /// are applied together. Terrain and height make no difference, and
    /// a tile at the map's edge has fewer tiles beside it and gives to
    /// those: nothing leaves the map.
    ///
    /// A tile gives at most a fifth of what it holds to each side, so
    /// all its gifts together are less than it holds.
    fn spread_smog(&mut self) {
        let mut gifts: Vec<(usize, usize, u32)> = Vec::new();
        for &idx in &self.smoggy {
            let own = self.tiles[idx].smog;
            // Less than a fifth's worth is a gift of nothing to anyone.
            if own < SHARING {
                continue;
            }
            for n in self.beside(idx).into_iter().flatten() {
                let theirs = self.tiles[n].smog;
                let gift = own.saturating_sub(theirs).checked_div(SHARING).unwrap_or(0);
                if gift > 0 {
                    gifts.push((idx, n, gift));
                }
            }
        }
        for (from, to, gift) in gifts {
            let giver = &mut self.tiles[from];
            giver.smog = giver.smog.saturating_sub(gift);
            let given = &mut self.tiles[to];
            given.smog = given.smog.saturating_add(gift);
            self.smoggy.insert(to);
        }
    }

    /// Third, every tile that holds smog loses `smog.decay`, or all it holds
    /// if that is less; a tile left with none is one the next step does
    /// not look at.
    fn thin_smog(&mut self) {
        let decay = self.data.world.smog.decay;
        let tiles = &mut self.tiles;
        self.smoggy.retain(|&idx| {
            let t = &mut tiles[idx];
            t.smog = t.smog.saturating_sub(decay);
            t.smog > 0
        });
    }
}
