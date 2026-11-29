//! Waste (`docs/10`; Q69): what buildings make as they work, what a
//! building does when it can hold no more, and the buildings that keep
//! it, rot it and burn it. The step is in step 7 of the tick, after
//! regrowth and before the network step (`docs/06`).

use crate::command::TeamId;
use crate::map::{Terrain, TilePos};
use crate::world::{EntityId, Machine, Model, WASTE, World};
use lang::Num;

/// The room a building's store has for waste: its capacity less what it
/// holds, and never below nothing.
pub(crate) fn room_for_waste(m: &Machine) -> Num {
    let capacity = m.store_capacity.get(WASTE).copied().unwrap_or(Num::ZERO);
    let held = m.store.get(WASTE).copied().unwrap_or(Num::ZERO);
    capacity
        .checked_sub(held)
        .unwrap_or(Num::ZERO)
        .max(Num::ZERO)
}

impl World {
    /// The waste step for one team (`docs/10`, The waste step): `own` is
    /// its machines, in ascending id. Each of its buildings makes its
    /// waste or is clogged, and then a composter destroys some of what
    /// it holds. Nothing here moves waste between machines.
    ///
    /// `clogged` is set here for every building, clogged or not, so that
    /// what the last network step set does not outlive a tick: it is
    /// set here, may be set again in the same tick's network step, and
    /// holds until the next waste step.
    ///
    /// A clogged building is a stopped one, and a stopped building sees
    /// nothing, so a change to `clogged` is a change to what its team
    /// sees: whatever sets or clears it says so with
    /// [`World::sight_changed`], as the power step does for `powered`
    /// and the network step for `watered`.
    pub fn waste_step(&mut self, team: TeamId, own: &[EntityId]) {
        let data = self.data.clone();
        let mut changed = false;
        for id in own {
            let Some(m) = self.machines.get_mut(id) else {
                continue;
            };
            if m.team != team || !m.is_building() {
                continue;
            }
            // A site does nothing, and is never clogged.
            if m.model == Model::Site {
                changed |= m.clogged;
                m.clogged = false;
                continue;
            }
            let md = data.model(m.model.name());
            // What it would make: nothing for a building whose work has
            // stopped already, dark, dry or flooded. A clogged one is
            // none of the three, so what a clogged printer would make
            // stays what it was, and it stays clogged until it is
            // emptied.
            let idle = m.is_dark() || m.is_dry() || m.flooded;
            let would = if idle {
                Num::ZERO
            } else if m.model == Model::Printer && m.printing > 0 {
                md.waste_rate
                    .checked_add(md.print_waste)
                    .unwrap_or(Num::MAX)
            } else {
                md.waste_rate
            };
            // All of it joins its store, or none does and it is clogged.
            let mut clogged = false;
            if would > Num::ZERO {
                if would <= room_for_waste(m) {
                    let held = m.store.entry(WASTE.to_string()).or_insert(Num::ZERO);
                    *held = held.checked_add(would).unwrap_or(Num::MAX);
                } else {
                    clogged = true;
                }
            }
            // A model that strains waste out of water — the purifier —
            // is clogged, besides, when its store has no room at all.
            if md.purify_rate > 0 && room_for_waste(m) <= Num::ZERO {
                clogged = true;
            }
            changed |= m.clogged != clogged;
            m.clogged = clogged;
            // Then a composter destroys a little of what it holds,
            // unless it is flooded.
            if md.compost_rate > Num::ZERO
                && !m.flooded
                && let Some(held) = m.store.get_mut(WASTE)
            {
                *held = held
                    .checked_sub(md.compost_rate)
                    .unwrap_or(Num::ZERO)
                    .max(Num::ZERO);
            }
        }
        if changed {
            self.sight_changed();
        }
    }

    /// Whether the tile `p` takes waste put on it (`docs/10`, Hauling
    /// it): `ground`, with no building and no site on it. A bot, a
    /// deposit and water are no bar: waste blocks nothing, and in water
    /// it dissolves.
    pub fn takes_waste(&self, p: TilePos) -> bool {
        self.tile(p).is_some_and(|t| t.terrain == Terrain::Ground)
            && !self
                .machines
                .values()
                .any(|m| m.pos == p && m.is_building())
    }

    /// Put `amount` of waste on the tile `p`: the one place waste lands
    /// on the ground, from a bot's `dump` and from a building's spill.
    /// The tile is stirred, so that the next water step looks at it:
    /// waste on a wet tile dissolves there (`docs/10`, Dirty water),
    /// however still its water was.
    pub(crate) fn put_waste(&mut self, p: TilePos, amount: Num) {
        if amount <= Num::ZERO {
            return;
        }
        let Some(idx) = self.tile_index(p) else {
            return;
        };
        let tile = &mut self.tiles[idx];
        tile.waste = tile.waste.checked_add(amount).unwrap_or(Num::MAX);
        self.stir(idx);
    }

    /// A building that left the world spills the waste its store held
    /// onto its tile (`docs/10`, Hauling it); see [`Machine::spilling`].
    pub(crate) fn spill(&mut self, spilt: Option<(TilePos, Num)>) {
        if let Some((p, amount)) = spilt {
            self.put_waste(p, amount);
        }
    }
}
