*Closed record — see [../README.md](../README.md). Not spec.*

# I23 — Design-doc drift from Q65–Q71 across live docs and `data/machines.toml`

- `docs/02-machines/decided.md` (normative Decided section): Q22 omits `waste`, states a printer's store is zero, and stops the building list at Q62 (omitting Q67 water and Q69 waste buildings); Q23 states a `drop` into a printer is a fault (`drop("waste")` into a printer is allowed under Q69); Q42 lists only `bot`, `printer`, `depot`, `solar` and `charger` as deployments (omitting `pump`, `tank`, `spout`, `incinerator` and `purifier`); Q25 still states the world deals no damage (falls, flooding, ground waste, fouled water and smog all deal damage).
- `docs/02-machines/machine.md`: the Mermaid `classDiagram` stops at Q62 (missing Q65, Q67, Q69 and Q70 attributes, builtins and building models), and the `printer` table row still says `capacity zero` for its store.
- `docs/02-machines/senses.md`: omits dry and clogged buildings from losing senses; `docs/02-machines/actions.md`: `build` row summarizes buildable without spring, sink, wet or waste.
- `docs/03-world.md`: still says a tile's `water` changes only in the water step (pumps and spouts change it in the network step), and the tick-end pass list omits the waste, network and smog steps.
- `docs/06-architecture.md`: Q10's Decided entry still says a plan is of four kinds (there are six: paint, overlay, building, wire, ground and pipe); the crates diagram and table omit `lang` as a direct dependency of `render` and `replay`; Validation at submission has a doubled `or` in the deployment list (`pump`, `tank` or `spout`, `incinerator` or `purifier`).
- `docs/07-interface/map.md`: Machines on the map and Marks omit Q67 water buildings and the pipe row (`T`) as well as Q69 waste buildings.
- `docs/10-waste.md`: What this doc leaves open still lists smoke from an incinerator despite Q70 and `11-air.md`.
- `docs/QUESTIONS.md` and `docs/00-overview.md`: both state every numbered doc is written and list `01` through `09`, omitting `10-waste` and `11-air` (`00-overview.md` also still says `as 01–06 get written` and omits Q61, Q65, Q67, Q69, Q70 and Q71 from its `07-interface` summary).
- `data/machines.toml`: the comment on `pour = 0` says `a spout's alone` (purifiers also call `pour`).

Triaged 2026-12-05. Every item was checked against the docs and the
data and every one holds; each is a ruling from Q65 through Q70 that
did not reach a sentence it changed. All are corrected in the commit
that brings this record, and no rule is changed by any of it.

## Outcome

- **Docs:** [02-machines/decided.md](../../02-machines/decided.md) —
  the Q22, Q23, Q25 and Q42 entries.
  [02-machines/machine.md](../../02-machines/machine.md) — the class
  diagram and the printer's row.
  [02-machines/senses.md](../../02-machines/senses.md) — a stopped
  building's senses.
  [02-machines/actions.md](../../02-machines/actions.md) — the `build`
  row. [03-world.md](../../03-world.md) — where a tile's water changes,
  and the passes at a tick's end.
  [06-architecture.md](../../06-architecture.md) — the kinds of plan,
  the crates' diagram and table, and the deployments at validation.
  [07-interface/map.md](../../07-interface/map.md) — the water and
  waste buildings, and the pipe row.
  [10-waste.md](../../10-waste.md) — what the doc leaves open.
  [QUESTIONS.md](../../QUESTIONS.md) and
  [00-overview.md](../../00-overview.md) — the numbered docs listed,
  and `07`'s rulings.
  [data/machines.toml](../../../data/machines.toml) — the comment on
  `pour`.
