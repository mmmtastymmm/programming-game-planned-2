# Tasks

What is left to build. **This file holds open tasks only** — completing one moves
it to [history/tasks-completed/](history/tasks-completed/README.md) as its own
file, with the commit that finished it. Anything here is open by definition, so
there are no checkboxes to keep in sync.

Numbering is stable — **append new tasks, never renumber**, and never reuse a
number after it moves to history. Entries are written as `**T<n> — <title>**` on
their own line, which is how `scripts/check-registers.mjs` finds them; it rejects
a number that is open and completed at once, and any gap *below* the highest
number recorded. Deleting the highest-numbered entry outright shrinks the range
and goes unnoticed — the same honest limit
[history/questions-answered/](history/questions-answered/README.md) states.

Milestones below are groupings, not entries. A milestone is finished when every
task under it has left the file.

Two conventions carried over from the predecessor project:

- **`⚠HASH` marks a task that changes sim behavior**, and therefore the
  golden-replay hashes. Such a task's PR regenerates the fixture and says why
  (CLAUDE.md). **No other register carries it** — CLAUDE.md and
  `.claude/design-invariants.md` define it, and `docs/history/` may narrate it,
  but no entry outside this file is marked. An open question is not work, and
  nearly every open question would qualify while the sim is unbuilt, so a marker
  on all of them selects nothing. Where a *ruling* cannot be discovered during
  implementation, the question says so in words.
- **Decided-but-unbuilt** work — a ruling the code has not caught up to — is
  tracked here *and* as an entry in [PROBLEMS.md](PROBLEMS.md). The register owns
  the gap; this file owns the work. A task is only lag once it is actually
  buildable; before that it is merely pending.

## M17 — Air, and views of the map

Q70, and [P14](PROBLEMS.md) closes with the last.

**T56 — Smog in `sim`** `⚠HASH`

`11`. `[smog]` in `data/world.toml` with `decay`, `harm` and `damage`,
and `smog_rate` on a model, the incinerator's above zero. A tile's
`smog`, on every tile whatever its terrain, in a team's memory, the
tile's record, the snapshot and the hash. `burning` on a building, set
in the power step. The smog step in step 7 after the water step:
makers that worked, the spread by a fifth worked out from one state,
and the thinning; with clean air skipped, and the result the one a
walk of every tile gives. `smog.damage` to a bot on a tile at
`smog.harm` or more, in step 4. Tests: a burning incinerator's plume
growing to a steady size and no further; an incinerator with no fuel,
and one flooded, making none; a plume gone some ticks after its fuel
is; smog crossing rock and a cliff as it crosses ground; a tile at the
map's edge; a row of tiles that only settles; a bot at the level
losing health and one a part under it losing none, and a building
none; what a program reads; and the skipping step held to a walk of
every tile over random makers. The golden replay's incinerator makes a
plume, and the alive test says a bot was hurt in it or that none was.
`crates/replay/benches/scale.rs` says what the smog step costs.

**T57 — Views of the map in `render`**

`07`'s Q70 entry and its Views section. The view switcher: `V` and a
row in the tools window, the view in use kept with the layout; the
tint over each known tile on a ramp, with a key beside the map; the
views `smog`, `water`, `dirt`, `waste` and `height`; machines, marks,
plans and the armed tool drawn over a view as over the plain map;
remembered tiles dimmed and unseen ones bare. The haze over a tile
whose smog would harm a bot, on the plain map. The inspector's smog
on a tile and `burning` on a building, and an incinerator's flames
following `burning`.

**T58 — The starter library keeps out of smog**

`07`'s starter tree. `nav` treats a tile whose smog would harm a bot as
it treats waste: round it where there is a way, through it where there
is none. The waste step prefers a landfill or a composter to an
incinerator when both have room. The starter tests run a match with a
burning incinerator in which no bot loses more than a little health to
its plume.
