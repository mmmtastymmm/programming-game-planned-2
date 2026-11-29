//! The water network on the map (`docs/07`, Q67; `docs/09`, The water
//! network): what to draw, worked out from the snapshot as plain values,
//! so the rules can be tested without a window, as [`crate::power`]'s are.
//! The drawing itself is `view`'s.

use crate::power::{self, WireLook, per_second};
use sim::world::{MachineRecord, Model, NetworkFigures, TileMemory};
use sim::{TeamId, TilePos};
use std::collections::HashMap;

/// One team's pipe on a tile, as drawn: a wire's look in every respect
/// (`docs/07`), `dim` where the player's own pipe is part of no network.
pub type PipeLook = WireLook;

/// The pipes to draw on `p` as the player's team knows it: one per team
/// with a pipe there, in team order, each with a line toward every
/// neighbour that carries the same team's pipe or one of its buildings —
/// not a site, which joins nothing (`docs/09`, Networks). `live` holds the
/// player's own pipe tiles and whether each is part of a network.
pub fn pipes_on(
    p: TilePos,
    mem: &TileMemory,
    memory: &HashMap<TilePos, &TileMemory>,
    player: TeamId,
    live: &HashMap<TilePos, bool>,
) -> Vec<PipeLook> {
    power::runs_on(p, mem, memory, player, live, |m| &m.pipes)
}

/// The lines aqueducts draw (`docs/07`, Q67), as pylons draw theirs: from
/// each aqueduct to every aqueduct and building of its team within its
/// span, by squared distance, sites excluded — each pair once, in order.
/// `shown` is every building the map draws, with its team, model and
/// tile.
pub fn aqueduct_pairs(
    shown: &[(TeamId, Model, TilePos)],
    span: i64,
) -> Vec<(TeamId, TilePos, TilePos)> {
    power::span_pairs(shown, Model::Aqueduct, span)
}

/// Whether a building carries the dry mark (`docs/07`, Q67): one the last
/// network step left dry. Never a site, which is not watered and to which
/// it does not matter (`docs/09`), nor a bot, which has no `watered`.
pub fn dry(r: &MachineRecord) -> bool {
    r.watered == Some(false) && r.model != Model::Site
}

/// How full a tank is drawn: its water against the most it holds, from
/// nothing to one. A model with no tank holds nothing.
pub fn fill(water: u32, tank: u32) -> f32 {
    if tank == 0 {
        return 0.0;
    }
    (water as f32 / tank as f32).clamp(0.0, 1.0)
}

/// An amount of water in levels, exactly: the sim keeps it in parts, at
/// `parts` to a level (`docs/09`).
pub fn levels(amount: u64, parts: u32) -> String {
    let of = |n: u64| lang::Num::from_int(i128::from(n)).ok();
    match (of(amount), of(u64::from(parts.max(1)))) {
        (Some(a), Some(p)) => a
            .checked_div(p)
            .map_or_else(|_| "?".to_string(), |n| n.to_decimal()),
        _ => "?".to_string(),
    }
}

/// The inspector's lines on a machine's water (`docs/07`, the windows):
/// its `water` against its model's `tank`, where it has one, in levels; a
/// building's `watered` and `network`; and a spout's `pouring`. Nothing
/// for a bot, which carries no water, nor for a site but what it holds.
/// A purifier's `pouring` is the way it passes water and pours none on
/// the ground (`docs/10`): [`crate::waste::machine_lines`] says it.
pub fn machine_lines(r: &MachineRecord, tank: Option<u32>, parts: u32) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(tank) = tank {
        out.push(format!(
            "water {} / {}",
            levels(u64::from(r.water), parts),
            levels(u64::from(tank), parts)
        ));
    }
    if let Some(watered) = r.watered
        && r.model != Model::Site
    {
        let network = match r.network.flatten() {
            Some(n) => format!("network #{}", n.0),
            None => "no network".to_string(),
        };
        let state = if watered { "watered" } else { "dry" };
        out.push(format!("{state} · {network}"));
    }
    if let Some(pouring) = r.pouring
        && r.model != Model::Purifier
    {
        out.push(match pouring {
            Some(dir) => format!("pouring {}", dir.name()),
            None => "not pouring".to_string(),
        });
    }
    out
}

/// The inspector's line on one of the player's own networks, beside its
/// grids': its supply and drain per second at the speed in force, and the
/// water its tanks hold against what they can, all in levels.
pub fn network_line(n: &NetworkFigures, parts: u32, speed: u64) -> String {
    // A rate in parts a tick, as levels a second.
    let rate = |per_tick: u64| {
        let of = |v: u64| lang::Num::from_int(i128::from(v)).ok();
        match (of(per_tick), of(u64::from(parts.max(1)))) {
            (Some(a), Some(p)) => a
                .checked_div(p)
                .map_or_else(|_| "?".to_string(), |n| per_second(n, speed)),
            _ => "?".to_string(),
        }
    };
    format!(
        "  network #{}: +{}/s −{}/s · {} / {}",
        n.network.0,
        rate(n.supply),
        rate(n.drain),
        levels(n.stored, parts),
        levels(n.capacity, parts)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::tests::tile;
    use sim::EntityId;
    use sim::map::Dir;

    /// A tile carrying `pipes`, and `wires`, with a building or none.
    fn piped(
        pipes: &[u32],
        wires: &[u32],
        building: Option<(u32, Model)>,
        at: TilePos,
    ) -> TileMemory {
        let mut t = tile(wires, building, at);
        t.pipes = pipes.iter().map(|t| TeamId(*t)).collect();
        t
    }

    #[test]
    fn a_pipe_runs_to_its_teams_pipe_and_buildings_beside_it_and_to_no_wire_or_site() {
        let at = |x, y| TilePos::new(x, y);
        let tiles = [
            (at(0, 0), piped(&[0, 1], &[0], None, at(0, 0))),
            // North: the same team's pipe. East: its tank. South: a site
            // of its own. West: a rival's pipe, and the team's own wire,
            // which joins a grid and no network.
            (at(0, 1), piped(&[0], &[], None, at(0, 1))),
            (at(1, 0), piped(&[], &[], Some((0, Model::Tank)), at(1, 0))),
            (
                at(0, -1),
                piped(&[], &[], Some((0, Model::Site)), at(0, -1)),
            ),
            (at(-1, 0), piped(&[1], &[0], None, at(-1, 0))),
        ];
        let memory: HashMap<TilePos, &TileMemory> = tiles.iter().map(|(p, m)| (*p, m)).collect();
        let live: HashMap<TilePos, bool> = [(at(0, 0), true)].into_iter().collect();
        let looks = pipes_on(at(0, 0), &tiles[0].1, &memory, TeamId(0), &live);
        assert_eq!(
            looks,
            [
                PipeLook {
                    team: 0,
                    mask: 0b0011,
                    dim: false
                },
                // The rival's runs west, to its own; it is never dimmed.
                PipeLook {
                    team: 1,
                    mask: 0b1000,
                    dim: false
                },
            ]
        );
        // The wire on the same tile is drawn by its own rule, and runs
        // west to the wire there, not north to the pipe.
        let wires = power::wires_on(at(0, 0), &tiles[0].1, &memory, TeamId(0), &HashMap::new());
        assert_eq!(wires.len(), 1);
        assert_eq!(wires[0].mask, 0b1010, "the tank east, the wire west");
        // The player's own pipe that the network step found on no network.
        let off: HashMap<TilePos, bool> = [(at(0, 0), false)].into_iter().collect();
        let looks = pipes_on(at(0, 0), &tiles[0].1, &memory, TeamId(0), &off);
        assert!(looks[0].dim && !looks[1].dim);
        // A neighbour the team has never seen joins nothing.
        let mut fogged = tiles.clone();
        fogged[1].1.state = sim::world::TileState::Unknown;
        let memory: HashMap<TilePos, &TileMemory> = fogged.iter().map(|(p, m)| (*p, m)).collect();
        let looks = pipes_on(at(0, 0), &fogged[0].1, &memory, TeamId(0), &live);
        assert_eq!(looks[0].mask, 0b0010);
        // A lone pipe still shows, joined to nothing; a tile with none
        // draws none.
        let alone = piped(&[0], &[], None, at(5, 5));
        let memory: HashMap<TilePos, &TileMemory> = [(at(5, 5), &alone)].into_iter().collect();
        assert_eq!(
            pipes_on(at(5, 5), &alone, &memory, TeamId(1), &live)[0].mask,
            0
        );
        let bare = piped(&[], &[0], None, at(5, 5));
        assert!(pipes_on(at(5, 5), &bare, &memory, TeamId(0), &live).is_empty());
    }

    #[test]
    fn an_aqueduct_draws_to_its_teams_aqueducts_and_buildings_within_its_span_once_each() {
        let at = |x, y| TilePos::new(x, y);
        let t0 = TeamId(0);
        let shown = [
            (t0, Model::Aqueduct, at(0, 0)),
            (t0, Model::Aqueduct, at(3, 0)),
            (t0, Model::Tank, at(0, 4)),
            // Out of reach of the first, a site, a bot, and a rival's
            // spout in reach.
            (t0, Model::Pump, at(5, 0)),
            (t0, Model::Site, at(1, 0)),
            (t0, Model::Bot, at(0, 1)),
            (TeamId(1), Model::Spout, at(1, 1)),
            // A pylon is a building like any other to an aqueduct, and
            // draws no water line of its own.
            (t0, Model::Pylon, at(-2, 0)),
        ];
        assert_eq!(
            aqueduct_pairs(&shown, 4),
            [
                (t0, at(-2, 0), at(0, 0)),
                (t0, at(0, 0), at(0, 4)),
                (t0, at(0, 0), at(3, 0)),
                (t0, at(3, 0), at(5, 0)),
            ]
        );
        assert!(
            aqueduct_pairs(&shown[2..], 4).is_empty(),
            "no aqueduct, no line"
        );
        // The pylon's own lines are power's: it joins the aqueduct beside
        // it as it would any building, and the tank and the far aqueduct
        // are past its span.
        assert_eq!(power::pylon_pairs(&shown, 4), [(t0, at(-2, 0), at(0, 0))]);
    }

    #[test]
    fn the_dry_mark_is_over_a_dry_building_and_never_a_site_or_a_bot() {
        let at = TilePos::new(0, 0);
        let mut printer = tile(&[], Some((0, Model::Printer)), at).building.unwrap();
        assert!(!dry(&printer), "watered");
        printer.watered = Some(false);
        assert!(dry(&printer));
        let mut site = printer.clone();
        site.model = Model::Site;
        assert!(!dry(&site), "a site is not watered, and it does not matter");
        let mut bot = printer.clone();
        (bot.model, bot.watered) = (Model::Bot, None);
        assert!(!dry(&bot));
    }

    #[test]
    fn a_tank_is_drawn_as_full_as_it_is() {
        assert_eq!(fill(0, 20_000), 0.0);
        assert_eq!(fill(5_000, 20_000), 0.25);
        assert_eq!(fill(20_000, 20_000), 1.0);
        assert_eq!(fill(30_000, 20_000), 1.0, "never over the brim");
        assert_eq!(fill(7, 0), 0.0, "no tank, nothing to show");
    }

    #[test]
    fn the_inspector_says_a_machines_water_its_network_and_which_way_it_pours() {
        let at = TilePos::new(0, 0);
        let mut tank = tile(&[], Some((0, Model::Tank)), at).building.unwrap();
        tank.water = 1_250;
        tank.network = Some(Some(EntityId(4)));
        assert_eq!(
            machine_lines(&tank, Some(20_000), 1000),
            ["water 1.25 / 20", "watered · network #4"]
        );
        // A dry building on no network, of a model with no tank.
        let mut depot = tile(&[], Some((0, Model::Depot)), at).building.unwrap();
        depot.watered = Some(false);
        assert_eq!(machine_lines(&depot, None, 1000), ["dry · no network"]);
        // A spout says which way it pours, or that it is shut.
        let mut spout = tile(&[], Some((0, Model::Spout)), at).building.unwrap();
        spout.pouring = Some(Some(Dir::E));
        assert_eq!(
            machine_lines(&spout, None, 1000),
            ["watered · no network", "pouring e"]
        );
        spout.pouring = Some(None);
        assert_eq!(machine_lines(&spout, None, 1000)[1], "not pouring");
        // A purifier pours nothing: which way it passes water is waste's
        // line to say.
        let mut purifier = spout.clone();
        (purifier.model, purifier.pouring) = (Model::Purifier, Some(Some(Dir::E)));
        assert_eq!(
            machine_lines(&purifier, Some(1000), 1000),
            ["water 0 / 1", "watered · no network"]
        );
        // A site holds no water and its `watered` does not matter; a bot
        // has neither attribute.
        let mut site = depot.clone();
        site.model = Model::Site;
        assert!(machine_lines(&site, None, 1000).is_empty());
        let mut bot = depot.clone();
        (bot.model, bot.watered, bot.network) = (Model::Bot, None, None);
        assert!(machine_lines(&bot, None, 1000).is_empty());
    }

    #[test]
    fn water_is_written_in_levels_exactly() {
        assert_eq!(levels(0, 1000), "0");
        assert_eq!(levels(2, 1000), "0.002");
        assert_eq!(levels(1_250, 1000), "1.25");
        assert_eq!(levels(20_000, 1000), "20");
        assert_eq!(levels(168, 100), "1.68");
        assert_eq!(levels(5, 0), "5", "no parts to a level is taken as one");
    }

    #[test]
    fn a_network_line_gives_its_rates_per_second_and_its_store_in_levels() {
        let n = NetworkFigures {
            network: EntityId(7),
            supply: 50,
            drain: 2,
            stored: 4_500,
            capacity: 22_000,
        };
        assert_eq!(
            network_line(&n, 1000, 10),
            "  network #7: +0.5/s −0.02/s · 4.5 / 22"
        );
        assert_eq!(
            network_line(&n, 1000, 0),
            "  network #7: +—/s −—/s · 4.5 / 22",
            "paused"
        );
    }
}
