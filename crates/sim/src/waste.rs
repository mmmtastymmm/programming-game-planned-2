//! Waste (`docs/10`; Q69): what buildings make as they work, what a
//! building does when it can hold no more, and the buildings that keep
//! it, rot it and burn it. The step is in step 7 of the tick, after
//! regrowth and before the network step (`docs/06`).

use crate::command::TeamId;
use crate::world::{EntityId, World};

impl World {
    /// The waste step for one team (`docs/10`, The waste step): `own` is
    /// its machines, in ascending id.
    ///
    /// PLACEHOLDER (T52): nothing is made, nothing clogs and nothing is
    /// composted yet. All this does is clear `clogged` on each of the
    /// team's buildings, which is the step's first duty and what the
    /// network step relies on: `clogged` is set here, may be set again
    /// in the same tick's network step, and holds until the next waste
    /// step. T52 replaces this body with the rule.
    ///
    /// A clogged building is a stopped one, and a stopped building sees
    /// nothing, so a change to `clogged` is a change to what its team
    /// sees: whatever sets or clears it says so with
    /// [`World::sight_changed`], as the power step does for `powered`
    /// and the network step for `watered`.
    pub fn waste_step(&mut self, team: TeamId, own: &[EntityId]) {
        let mut changed = false;
        for id in own {
            if let Some(m) = self.machines.get_mut(id)
                && m.team == team
                && m.is_building()
            {
                changed |= m.clogged;
                m.clogged = false;
            }
        }
        if changed {
            self.sight_changed();
        }
    }
}
