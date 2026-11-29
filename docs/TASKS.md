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

## M16 — Waste

Q69, in the order to build it, and [P13](PROBLEMS.md) closes with the
last.

**T52 — Waste in `sim`: the resource, clogging, hauling, the ground, and three of its buildings** `⚠HASH`

`10` but for dirty water. `waste` as a third resource kind, with a
bot's capacity and `pick_rate` for it. `waste_rate` and `print_waste`
on a model and a store for waste on the printer; the waste step in
step 7, before the network step: what each building would make, and
`clogged`, a building stopped as a dark one is, a print held and none
begun. `pick` and `drop` for waste by `10`'s rule, and `dump` with its
ticks, cycle cost and charge cost. A tile's `waste`: seen and
remembered, not buildable, and `waste.damage` to a bot standing on it,
in step 4. A building that leaves the world spilling its store's
waste. The models `landfill`, `composter` and `incinerator`, with a
deployment for the last; `compost_rate`; and `burn_rate`, with an
incinerator's generation counted in the power step only in a tick it
burns. Every new attribute in the record, the snapshot and the hash.
Tests: a printing printer filling and clogging, and one that is idle,
dark or dry making nothing; a clogged printer's print held and resumed
when a bot empties it; `pick` from a building and from the ground, and
`drop` into any building with room, a rival's printer among them; a
dump onto ground, onto the bot's own tile, and refused onto a building
and onto rock; a bot crossing waste losing health each tick and one
beside it losing none; nothing built on waste; a dead and a
deconstructed building spilling; a composter emptying; an incinerator
generating with fuel and not without, and a grid lit by one. The
golden replay gains a printer that clogs and is emptied, a landfill
and a dump.

**T53 — Dirty water in `sim`** `⚠HASH`

`10`'s Dirty water and Dirty water in a network. `[waste]` in
`data/world.toml`. A tile's `dirt`, in grains. In the water step:
waste dissolving on a wet tile, dirt carried by each gift and by what
a sink takes, drying leaving waste, and decay; with still water still
skipped, and the result the one a walk of every tile gives. In the
network step: dirt lifted with water, held in a tank, landing with
what a spout pours, and `fouled` on a building whose need was met
dirty, which keeps the dirt as waste, with `waste.fouled_damage` in
step 4; a building with no room for that dirt drawing nothing and
clogged. The `purifier` model: no conductor of water, its `pouring` and
`pour`, its draw from its inlet's network into its own tank with the
dirt strained into its store, its tank given to its outlet's network,
and clogged when its store is full. Tests: a heap dissolving when water reaches it; dirt
moving downstream and thinning; a lake fouled and recovering; a film
drying to a heap; a sink taking its share; a pump lifting dirt and a
printer fouled by it; a printer behind a purifier drinking clean from a fouled lake, the
two sides staying two networks, a purifier filling with waste and
passing nothing, a printer with a full store refusing dirty water and
clogged, and one with no direction passing nothing; a spout pouring dirty water out; a tank's dirt decaying;
and the dirt of the world never rising but by dissolving. The golden
replay gains a fouled lake and a purifier.

**T54 — Waste in `render`**

`07`'s Q69 entry. Waste on the ground as a heap that grows with its
amount; dirty water a murk that deepens with its dirt; the four
models' bodies, the keepers showing how full they are and an
incinerator when it burns; the clogged mark and the fouled mark; the
building row's four new entries; and the inspector's waste, dirt,
`clogged` and `fouled`.

**T55 — The starter library hauls waste**

`07`'s starter tree. A program for the `incinerator` and the
`purifier`, the purifier's facing away from the pump it is fed by; `jobs` gains a waste step that empties the team's
buildings that make waste, the fullest first, into the nearest
building that keeps it, and `act` the guarded calls; a bot crossing
waste takes the way round where there is one. The starter tests run a
match in which a printer would clog and does not.
