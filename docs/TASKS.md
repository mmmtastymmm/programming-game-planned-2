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

## M18 — What the inbox found

From I15 through I22: the work of each problem they opened, and of
Q72 and Q73, the two rulings they led to. None waits on another.

**T59 — A paused match between peers reaches its command, and a desync stops the driver at once**

[P15](PROBLEMS.md). In `Driver::advance`, paused: the driver's own sets
are sent through the tick that carries the command before any of the
ticks is waited on, so the other peer learns of it. In both loops, a
tick that finds a desync is the last the frame runs. Tests, each with
two peers over a loopback: paused, one submits and both reach the
agreed tick, whichever submitted; and a peer's wrong hash already in
hand when a frame would run several ticks stops it on that tick.

**T60 — `build` refuses a tile that is not buildable before it begins** `⚠HASH`

[P16](PROBLEMS.md). `build(model, x, y)` raises `ValueError` before it
begins on a tile with a spring, a sink or standing water, as it does
on a deposit or waste; one test of what makes a tile buildable for
`build`, `build_nearest` and the action's completion, so the three
cannot differ again. A tile that floods while the action runs still
ends with nothing placed, and where a plan has the bot take a building
down first, the building is not removed unless the new one can stand.
Tests: each of the three refused at the call, with no sound and no
action begun; and a planned tile whose building stands in a flood
keeping its building.

**T61 — `plans(kind)` checks its kind first** `⚠HASH`

[P17](PROBLEMS.md). A `kind` that is none of the six raises
`ValueError` whether or not the team holds a plan. A test with no plan
on the map and one with.

**T62 — A peer refuses a set it should not have been sent, and the host relays only what a joiner says as itself**

[P18](PROBLEMS.md). `Driver::receive` takes a sender's set for a tick
once: a second set for that tick, or a set for a tick this peer has
already run, is refused as a set it cannot validate is, a desync that
names the sender and the tick, and nothing of it enters the log. The
host's reader drops a message whose sender is not the team of the
socket it came in on, and reports the peer lost. Tests: each of the
two sets refused and the saved replay's log unchanged by it; and a
joiner speaking as another team relayed to nobody.

**T63 — An action's effect enters the state hash in the canonical encoding** `⚠HASH`

[P19](PROBLEMS.md). Each kind of effect is written as a tag and its
fields in `06`'s encoding, in place of its `Debug` text; a test that
fails when a kind of effect is added and not encoded. Every hash of a
tick with an action in progress moves, and the golden replay is
regenerated for that reason alone.

**T64 — `pick` passes over a source that holds none** `⚠HASH`

Q72, and [P20](PROBLEMS.md). `pick(kind)` chooses among the adjacent
deposits that hold some of the kind, and with none among the adjacent
depots that do, in the order it has; a `ValueError` where none holds
any or the bot has no room. Tests: an empty deposit beside a stocked
depot, an empty depot of lower id beside a stocked one, a deposit and
a depot both stocked still taking from the deposit, and nothing
stocked still a fault before the action begins.

**T65 — A building with no need is watered as the network step begins** `⚠HASH`

Q73, and [P21](PROBLEMS.md). In the network step, after the pumps find
their sources and before any network is served, every building of the
team that is not flooded and has no need is watered. Tests: a purifier
unflooded passing water in that tick with its inlet's network the
lower label and with its outlet's; a building older than the purifier
drawing from its tank in that tick's needs pass; and a building with a
need, unflooded, still as its network's needs leave it.
