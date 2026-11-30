//! The air on the map (`docs/07`, Q70; `docs/11`): what to draw and say
//! of smog, worked out from the snapshot as plain values, so the rules
//! can be tested without a window, as [`crate::waste`]'s are. The smog
//! view itself is an entry of [`crate::views::VIEWS`]; the drawing is
//! `view`'s and the inspector is `ui`'s.

use crate::views::Shown;
use sim::TilePos;
use sim::world::{MachineRecord, TileMemory, TileState};

/// Whether smog is thick enough to harm a bot standing in it (`docs/11`,
/// What it does): at `harm` in data, or over it.
pub fn harmful(smog: u32, harm: u32) -> bool {
    smog >= harm
}

/// The tiles that lie under a haze (`docs/07`, Q70), each with whether
/// the team only remembers it, which is drawn dimmed: every tile the
/// team knows whose smog, as it sees it or last saw it, would harm a
/// bot. Only on the plain map: a view shows its one thing, and the smog
/// view's tint and its key's notch already say where the air harms, so
/// a haze over a tint would only muddy the ramp the key gives.
pub fn haze<'a>(
    shown: Shown,
    tiles: impl IntoIterator<Item = (TilePos, &'a TileMemory)>,
    harm: u32,
) -> Vec<(TilePos, bool)> {
    if shown != Shown::PLAIN {
        return Vec::new();
    }
    tiles
        .into_iter()
        .filter(|(_, mem)| mem.state != TileState::Unknown && harmful(mem.smog, harm))
        .map(|(p, mem)| (p, mem.state == TileState::Remembered))
        .collect()
}

/// The inspector's line on a tile's smog (`docs/07`, Q70): how much is
/// on it, and that it is enough to harm a bot where it is, with the
/// level it harms from. Nothing for clean air.
pub fn tile_lines(mem: &TileMemory, harm: u32) -> Vec<String> {
    if mem.smog == 0 {
        return Vec::new();
    }
    vec![if harmful(mem.smog, harm) {
        format!("smog: {}, enough to harm a bot ({harm})", mem.smog)
    } else {
        format!("smog: {}", mem.smog)
    }]
}

/// The inspector's line on a building's `burning` (`docs/07`, Q70;
/// `docs/11`): whether it burned waste in the last power step, for a
/// model that burns any — `burns`, which is that its model has a
/// `burn_rate` — and for any building that says it is burning. Nothing
/// for the rest, on which the attribute is always false, nor for a bot,
/// which has none. The fire itself follows the same attribute
/// ([`crate::waste::burning`]).
pub fn machine_lines(r: &MachineRecord, burns: bool) -> Vec<String> {
    match r.burning {
        Some(true) => vec!["burning".to_string()],
        Some(false) if burns => vec!["not burning".to_string()],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::tests::tile;
    use sim::world::Model;

    /// A tile at `(x, 0)` holding `smog`, seen as `state`.
    fn smoggy(x: i32, smog: u32, state: TileState) -> (TilePos, TileMemory) {
        let p = TilePos::new(x, 0);
        let mut mem = tile(&[], None, p);
        (mem.smog, mem.state) = (smog, state);
        (p, mem)
    }

    fn hazy(shown: Shown, tiles: &[(TilePos, TileMemory)]) -> Vec<(TilePos, bool)> {
        haze(shown, tiles.iter().map(|(p, m)| (*p, m)), 60)
    }

    #[test]
    fn smog_harms_from_the_level_in_data() {
        assert!(!harmful(0, 60) && !harmful(59, 60));
        assert!(harmful(60, 60) && harmful(137, 60));
    }

    #[test]
    fn a_haze_lies_over_each_known_tile_whose_smog_would_harm_a_bot() {
        let tiles = [
            smoggy(0, 0, TileState::Visible),
            smoggy(1, 59, TileState::Visible),
            smoggy(2, 60, TileState::Visible),
            smoggy(3, 137, TileState::Visible),
            // What the team last saw, dimmed; and nothing never seen.
            smoggy(4, 108, TileState::Remembered),
            smoggy(5, 31, TileState::Remembered),
            smoggy(6, 500, TileState::Unknown),
        ];
        let at = |x| TilePos::new(x, 0);
        assert_eq!(
            hazy(Shown::PLAIN, &tiles),
            [(at(2), false), (at(3), false), (at(4), true)]
        );
        // Rock holds smog as ground does.
        let mut rock = smoggy(0, 80, TileState::Visible);
        rock.1.terrain = sim::map::Terrain::Rock;
        assert_eq!(hazy(Shown::PLAIN, &[rock]), [(at(0), false)]);
    }

    /// The haze is the plain map's: no view carries it, the smog view
    /// least of all, whose tint shows the same smog.
    #[test]
    fn no_view_has_a_haze_over_its_tint() {
        let tiles = [smoggy(0, 137, TileState::Visible)];
        for shown in Shown::all() {
            let plain = shown == Shown::PLAIN;
            assert_eq!(hazy(shown, &tiles).len(), usize::from(plain), "{shown:?}");
        }
        assert!(hazy(Shown::named("smog"), &tiles).is_empty());
    }

    #[test]
    fn the_inspector_says_a_tiles_smog_and_when_it_would_harm() {
        let line = |smog| tile_lines(&smoggy(0, smog, TileState::Visible).1, 60);
        assert!(line(0).is_empty(), "clean air");
        assert_eq!(line(1), ["smog: 1"]);
        assert_eq!(line(59), ["smog: 59"]);
        assert_eq!(line(60), ["smog: 60, enough to harm a bot (60)"]);
        assert_eq!(line(137), ["smog: 137, enough to harm a bot (60)"]);
        // A remembered tile says what the team last saw.
        let kept = smoggy(0, 108, TileState::Remembered).1;
        assert_eq!(
            tile_lines(&kept, 60),
            ["smog: 108, enough to harm a bot (60)"]
        );
    }

    #[test]
    fn the_inspector_says_whether_a_building_that_burns_is_burning() {
        let at = TilePos::new(0, 0);
        let building = |model| tile(&[], Some((0, model)), at).building.unwrap();
        let mut incinerator = building(Model::Incinerator);
        assert_eq!(machine_lines(&incinerator, true), ["not burning"]);
        incinerator.burning = Some(true);
        assert_eq!(machine_lines(&incinerator, true), ["burning"]);
        // A model that burns nothing says nothing of it, unless its
        // record says it is burning; a bot has no such attribute.
        let mut depot = building(Model::Depot);
        assert!(machine_lines(&depot, false).is_empty());
        depot.burning = Some(true);
        assert_eq!(machine_lines(&depot, false), ["burning"]);
        let mut bot = building(Model::Bot);
        bot.burning = None;
        assert!(machine_lines(&bot, false).is_empty());
        assert!(machine_lines(&bot, true).is_empty());
    }
}
