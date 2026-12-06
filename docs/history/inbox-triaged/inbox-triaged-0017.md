*Closed record — see [../README.md](../README.md). Not spec.*

# I17 — `pick()` for `ore` and `earth` picks an empty deposit or depot over a stocked one

In `crates/sim/src/host.rs` (`GameHost::action_pick`), adjacent deposits are filtered by `d.amount.contains_key(&kind)` and adjacent depots by `m.model == Model::Depot` without requiring `> Num::ZERO`. When an empty deposit sorts before a stocked deposit or depot (or an empty lower-id depot sorts before a stocked higher-id depot), `action_pick` selects the empty source and raises `ValueError`. `pick_waste` filters `> Num::ZERO` properly.

Triaged 2026-12-05. The code is as described, and it is also what
`02` says: `pick` takes from the nearest deposit, deposits before
depots, and a result of nothing is a `ValueError`. So nothing decided
is contradicted; what the entry raises is whether the rule should pass
over a source that holds none.

## Outcome

- **Question:** [Q72](../questions-answered/question-answered-0072.md) — whether `pick` passes over
  a deposit or a depot that holds none of the kind.
