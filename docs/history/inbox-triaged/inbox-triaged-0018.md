*Closed record — see [../README.md](../README.md). Not spec.*

# I18 — `plans(kind)` only validates `kind` when the team holds at least one plan

In `crates/sim/src/host.rs` (`GameHost::plans`), `PlanKind::from_name(&kind)` is checked inside the map-position loop after skipping tiles where `world.plans(team, p)` is `None`. Calling `plans("invalid")` returns `[]` if the team has no plans anywhere on the map, and raises `ValueError` as soon as the team holds any plan of any kind.

Triaged 2026-12-05. It holds: the kind is checked inside the walk of
the map, after the tiles the team holds no plan on are passed over, so
a kind that is none raises only once the team holds some plan. `02`
gives `plans` six kinds and no other.

## Outcome

- **Problem:** [P17](../../PROBLEMS.md) — `plans(kind)` takes a kind
  that is none while the team holds no plan.
- **Task:** [T61](../../TASKS.md) — the fix.
