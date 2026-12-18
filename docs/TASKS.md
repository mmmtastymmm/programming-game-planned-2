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

## M19 — What M18's work turned up

From I24 through I32, and Q74 and Q75, the rulings I24 led to. None
waits on another, but that T68 changes how a pause lands, which T66's
and T67's tests should be run with, and that T69 and T72 both touch
the help for `pick` and `drop`.

**T66 — The driver takes nothing after a desync, and the host's reader ends cleanly**

[P22](PROBLEMS.md). `Driver::receive` takes no set once a desync is
recorded: what arrives after is dropped, and the log and the replay
saved are as they stood at the desync. In `crates/net`'s reader, a
frame that will not decode shuts the socket as a message under another
team's name does (T62), so the joiner hears of it; and on the host a
message of the handshake that arrives once the match has begun is
dropped, not passed up. Tests: a set for a tick not yet run, sent after
a desync, leaving the log and the replay unchanged; a joiner sending a
frame that will not decode finding its socket shut and the others told
it is lost; and a `Hello` sent mid-match reaching no driver.

**T67 — The stall report names the tick it waits on**

[P23](PROBLEMS.md). The report names the lowest tick some awaited
peer's set is missing for, and those peers; paused, that is found among
the ticks up to the one that carries the command. Tests: paused with
the next tick's sets in hand and a later one missing, the report names
the later tick and the peer; running, it is as it was.

**T68 — A change of speed lands on its tick, and the paused path is run with three peers**

[P24](PROBLEMS.md), and I29. In `Driver::advance`, the tick on which a
`SetSpeed` lands is the last the frame runs at the old speed: a pause
ends the frame there, and another speed is used for what is left of
it. The test that held a pause to the end of its frame is corrected.
Two peers that pause do so on one tick whatever their frames. A
loopback of more than two, and tests of the paused path with three
peers and with a host that has a scripted team beside a joiner: one
submits and all reach the agreed tick; each of the others in turn.

**T69 — The in-game help says what `02` says**

I25. Each of the thirty-eight game entries of `data/language/docs.toml`
is read against its row in `02`'s senses or actions and corrected
where it is behind. `build`'s names no model and gives the conditions
`03` gives for a buildable tile, the building that holds waste among
them (T60). A test holds that no entry lists the models, the kinds of
plan or the resources by hand where the lists are generated: an entry
that would name them says where they are, or names every one, and the
test fails when one is missing.

**T70 — The language's transcripts are written field by field**

I30. `crates/lang/tests/golden.rs` and `determinism.rs` write an event
and a slice into the transcript by an explicit form of each kind, in
place of their `Debug` text, with no wildcard arm, so that a renamed
variant or field moves no pinned hash. The four pinned transcripts and
their hashes are regenerated once, and the change says that this alone
moved them. A seeded defect in `scripts/lib/rust-gates.mjs` for two
kinds of effect sharing a tag in the state hash (T63).

**T71 — The link check follows a fragment to a heading**

I32. `scripts/check-links.mjs` resolves `file.md#fragment`, and
`#fragment` within a file, to a heading of the file it names, by the
slug a renderer gives the heading, and reports one that names none.
Seeded defects in `scripts/check-checks.mjs`: a heading renamed under
a pointer to a generated list, and a fragment that never named a
heading. The count of fragments not checked goes to nothing, or to
those of a kind it says it cannot check.

**T72 — `pick` and `drop` return what they moved** `⚠HASH`

Q75, and [P25](PROBLEMS.md); with tests for Q74. `pick(kind)` and
`drop(kind)` return the amount moved when the action completed, a
`num`, for waste as for ore and earth: nothing where the source was
emptied or the store filled while the action ran. The help for both
says so, and gives the return as a `num`. The starter library's
`try_pick` and `try_drop` say whether anything moved. Tests: each
returning what it moved, a part where the source held less than the
rate, and nothing where it was emptied or filled meanwhile; and, for
Q74, a `pick` from a rival's depot and a `drop` into a rival's depot
and a rival's site. If a replay hash moves, the change says which
program reads the value.
