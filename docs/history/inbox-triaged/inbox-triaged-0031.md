*Closed record — see [../README.md](../README.md). Not spec.*

# I31 — A purifier with a need for water of its own cannot draw it from its own tank once it is dry

Seen building T65, with edited data only: the shipped purifier has no need. `tank_gives` in `crates/sim/src/network.rs` shuts the tank of a purifier that is stopped, and a dry purifier is stopped, so a purifier given a `water_drain` that goes dry can only be watered again from another supply on the network at its outlet. T65's test of a building with a need fills a printer's tank for this reason.

Triaged 2026-12-17. It holds, and only for data nobody ships: the
purifier's row gives it no need. The rule is as `10` has it, a stopped
purifier's tank gives nothing, its own need included. `10` now says
so where it lists what it leaves open, so that whoever gives a
purifier a need meets it there first.

## Outcome

- **Docs:** [10-waste.md](../../10-waste.md) — What this doc leaves
  open.
