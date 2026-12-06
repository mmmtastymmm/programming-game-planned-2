# Inbox

Raw observations, in whatever words came out. **This file is never spec and holds
no rulings.**

The point of an inbox is that writing something down must be cheaper than
deciding where it goes. Dump it here; triage it later. An entry left here is a
review finding, not a backlog item — a doc pass that walks past this file has
missed something.

**This file holds untriaged entries only.** Triaging one moves it to
[history/inbox-triaged/](history/inbox-triaged/README.md) as its own file,
declaring where it went. Numbering is stable — **append new entries, never
renumber**, and never reuse a number. Entries are written as
`**I<n> — <short title>**` on their own line, which is how
`scripts/check-registers.mjs` finds them.

Triage means turning an entry into at least one of the outcomes below — two is
common, since an observation that opens a task often gets a doc fix at the same
time. The triaged file's `## Outcome` declares which, in these spellings and no
others:

- `- **Question:**` — a numbered question in [QUESTIONS.md](QUESTIONS.md),
  something undecided;
- `- **Problem:**` — a numbered entry in [PROBLEMS.md](PROBLEMS.md), decided
  text that is wrong;
- `- **Task:**` — a numbered task in [TASKS.md](TASKS.md), work to do;
- `- **Docs:**` — a documentation fix made on the spot, with the edits linked;
- `- **Dropped:**` — nothing, because it turned out to be a misreading.

That last outcome is the one this register has and the others do not, and it is
deliberate: an inbox that cannot absorb a false alarm stops being cheap to write
to, and then people stop writing to it. A dropped entry still gets a file and
still has to say why.

## Open

**I24 — A `pick` whose source is emptied while it runs takes nothing and says nothing, and any team's depot is a source**

Seen building T64. `pick` chooses its source when the action begins (`GameHost::action_pick`) and takes from that one source when it completes (`Effect::Pick` in `crates/sim/src/tick.rs`). If another bot empties the source in between, the action completes with nothing moved: `pick` returns `None`, there is no fault, and no other source beside the bot is tried, though the ticks, the charge and the sound are spent. A program cannot tell from the return value and has to compare its load. Q72 rules on the choice and on the fault before the action begins, and is silent on this.

Also in `action_pick`: an adjacent depot is a source whatever team it belongs to, so a bot beside a rival's depot takes its ore. `02`'s `pick` row says "an adjacent deposit or depot" and names no team. `pick("waste")` is ruled to take from any team's building (Q69); for ore and earth nothing says whether it is meant.

**I25 — The in-game help for `build` gives the old buildable conditions and five of the fourteen models**

Seen building T60. `data/language/docs.toml`, `[game.build]`: the tile "must be ground with no deposit or building, and holding no waste", with no spring, sink or standing water, and nothing of a building that holds waste; and `model` is "printer", "depot", "solar", "charger" or "pylon", which stops at Q62. The hover text is hand-kept and nothing checks it against `02` or the code. The other builtins' entries there have not been read for the same.

**I26 — After a desync the driver still takes sets, a frame that will not decode leaves a socket half open, and handshake messages reach the driver mid-match**

Seen building T62, each left alone. `Driver::receive` (`crates/render/src/driver.rs`) returns from the batch it is reading when it records a desync, and on the next frame goes on taking sets: one that is no duplicate and for a tick not yet run enters the log, after the match has stopped. In `crates/net/src/tcp.rs`, `reader` ends when a frame fails to decode, reports the peer lost and tells the other joiners, and does not shut the socket: that joiner goes on receiving while nothing reads what it sends, and its send blocks once the buffer fills. T62 shuts the socket for a message under another team's name and not for this. And a `Hello`, `Welcome` or `Refuse` a joiner sends once the match has begun is passed up to the host's driver, which ignores it.

**I27 — The stall report names the next tick, whichever set is awaited**

Seen building T59. `Driver::stall` reports `self.tick + 1` and the peers whose set for that tick is missing. Paused, a driver now waits on every tick up to the one that carries a command, so the set it is actually waiting for can be for a later tick; the report then names `tick + 1` with nobody awaited. Mending it means `stall` being told which tick.

**I28 — A pause that lands in the middle of a frame lets the frame run out, so two peers can pause a tick apart**

Seen building T59. In `Driver::advance`'s running loop the tick's period is worked out before the loop, and a `SetSpeed(0)` that lands in one of the frame's ticks does not end it: the loop runs out the time the frame had, at the old speed. An existing test holds this ("the clock ran the rest of the second"). `06`'s driver loop reads as taking the speed again each tick. Two peers whose frames fall differently so pause on different ticks, which is why a peer's command can be for a tick earlier than one a paused driver has already sent through; T59's change allows for that and one of its tests drives it by hand, but could arrange no two real drivers a tick apart.

**I29 — The paused path between peers is tested with two peers and nothing else**

Seen building T59. Its tests use the loopback pair. Not tested: three or more peers, and a host with a scripted team beside a joiner; for the second it was only reasoned that the peers converge.

**I30 — The language crate's golden fixtures hash the `Debug` text of two enums**

Seen building T63, which took `Debug` out of the state hash. `crates/lang/tests/golden.rs` builds each transcript with `format!("  event {ev:?}")` for a `lang::Event` (line 266) and `{slice:?}` for a `lang::Slice` (line 292), so the four pinned transcripts and their hashes under `crates/lang/tests/golden/` move when a variant or a field of either is renamed, or a toolchain prints one differently. `crates/lang/tests/determinism.rs` lines 85 and 87 do the same for the cross-process trace, which is pinned nowhere. These are test fixtures and no part of a replay's hash. T63's own tests have no seeded defect in `scripts/lib/rust-gates.mjs`, such as two kinds of effect sharing a tag; thirteen were tried by hand.

**I31 — A purifier with a need for water of its own cannot draw it from its own tank once it is dry**

Seen building T65, with edited data only: the shipped purifier has no need. `tank_gives` in `crates/sim/src/network.rs` shuts the tank of a purifier that is stopped, and a dry purifier is stopped, so a purifier given a `water_drain` that goes dry can only be watered again from another supply on the network at its outlet. T65's test of a building with a need fills a printer's tank for this reason.

**I32 — The link check does not follow `#section` anchors, and the pointers to the generated lists are anchors**

`scripts/check-links.mjs` resolves the file a link names and says how many fragments it did not check (50 now). The pointers that replaced the hand-kept lists (#182) go to `machine.md#models`, `machine.md#resources`, `senses.md#kinds-of-plan` and `00-overview.md#what-the-numbered-docs-will-hold`: renaming one of those headings breaks every pointer to it and no check says so.
