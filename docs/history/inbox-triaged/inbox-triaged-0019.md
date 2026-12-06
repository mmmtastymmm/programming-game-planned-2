*Closed record — see [../README.md](../README.md). Not spec.*

# I19 — A purifier's `watered` state is read stale across networks and entity ids after it unfloods

In `crates/sim/src/network.rs` (`World::serve_team_water` and `World::serve_network`), `m.watered` is refreshed during a building's outlet network's needs pass, while networks are served in ascending label order. On the tick after a purifier unfloods (`m.flooded` becomes `false` in the previous water step while `m.watered` stays `false`), if the purifier's inlet network has a lower label than its outlet network, `serve_network` checks `!m.watered` before the outlet network runs and skips `purify` for that tick; with the reverse label order it purifies. Inside the outlet network's own needs pass, any building with a lower entity id than the purifier calling `meet` → `plan_draw` → `tank_gives` sees `is_stopped() == true` from the stale `m.watered == false` and cannot draw from the purifier's tank, while a higher-id building can.

Triaged 2026-12-05. The code is as described, read and not run. It
is also what `09` says: `watered` is set in a network's needs pass and
holds until the next, and the networks are served in ascending label,
so which side of a purifier is served first decides whether it passes
water in the tick after it unfloods, and a building with a lower id
than the purifier's finds its tank shut where one with a higher id
does not. Every peer computes the same, so it is no desync. Whether
the rule should make the order matter is not decided.

## Outcome

- **Question:** [Q73](../questions-answered/question-answered-0073.md) — when a building just
  unflooded counts as watered again.
