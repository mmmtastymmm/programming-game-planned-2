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

**I33 — After a match has ended or desynced the driver still takes the player's own command, and a joiner's reader still passes the handshake up**

Seen building T66, each left alone. `Driver::submit` (`crates/render/src/driver.rs`) checks that the engine is a match and that the command validates, and neither `ended` nor `desync`: a command the player gives after either enters `submitted` and the log, for a tick that will not run, and a replay saved from the log holds it. T66 closed this for a peer's set after a desync, in `receive`, and not for the player's own. `receive` checks `desync` and not `ended`, so a peer's set that arrives once the match has ended enters the log the same way. And in `crates/net/src/tcp.rs`, `reader` drops a `Hello`, `Welcome` or `Refuse` that arrives mid-match only where its socket has a team, which is on the host: a joiner's reader still passes one from the host, or one the host relays, up to its driver, which ignores it.

**I34 — A joiner loads no scripts, so a scripted team's command counts as a player's on its side**

Seen building T68. A paused driver runs to the next tick that carries a player's command, a scripted team's not counting (Q55), and tells the two apart by `scripted_teams`, the teams it loaded scripts for. A joiner is made with no scripts (`Driver::with_exchange(…, &[], …)` in T68's test; `--join` takes no `--opposition`), so the host's scripted team is to it a peer like any other, and its command is one to run to. T68's test of a paused host with a script beside a joiner says so in its comment: the host does not run to the script's entry and the joiner, once sent it, does, and they meet again on the next player's command. No hash differs, since each runs the same ticks in the end; what differs is the tick each is paused on meanwhile. Mending it means the joiner learning which teams are scripted, from the handshake or from the scripts themselves.

**I35 — `06` says the driver "stalls" on a desync, and does not say what a pause does to the rest of its frame**

From T66 and T68, which each suggested a sentence and left the doc alone. `06`, The state hash: "`net` reports it, the driver stalls". A stall ends when the set arrives; after a desync the driver runs no further tick and takes no further set (T66), which `07` calls frozen. And `06`'s "Speed lives in the driver" says a `SetSpeed` lands on its agreed tick and not what T68 built around it: the tick it lands on is the last the frame runs at the old speed, another speed paces what is left of the frame, and a pause ends the frame and keeps none of its time, so the first tick after a resume is a whole period after the tick that resumed. The last of these, the time thrown away, is a choice the code makes and no doc states.

**I36 — Five rows of `02` are behind the code**

Seen building T69 and T72, which read the help against `02` and found the rows themselves behind. In `senses.md`: `tile`'s row gives `state` as one of `"unknown"`, `"visible"`, `"remembered"`, and the same row says an unknown tile is `None`, so no record carries `"unknown"` (`tile_record` in `crates/sim/src/records.rs`; the rest are in `crates/sim/src/host.rs`); `plans`' row does not say that a kind that is none of the kinds of plan is a `ValueError` (T61 made it one before the walk, in `plans`). In `actions.md`: `move_to`'s row does not say that a flooded bot's call is a `ValueError`, which `move`'s row does (`action_move_to`); `recharge`'s row has the building "powered" and nothing move "if the building is then gone or dark", where the code passes over any stopped building, dry or clogged as well as dark (`action_recharge`); and `drop`'s row gives "nothing adjacent with free capacity" as its `ValueError` and not the other one, a bot carrying none of the kind (the last check of `action_drop`). The help for each says what the code does (T69, T72), so the help and the row now differ in these five places.

**I37 — A bonked `pick` or `drop` returns zero, which no ruling says**

From T72. Q75 rules that `pick` and `drop` return the amount moved when the action completed. A bonk ends an action without completing it, and neither Q75, `03`'s paragraph on a bonk nor the two rows in `02` say what the call then returns. T72 made it nothing moved, a `num` (`World::bonk`, `crates/sim/src/moving.rs`), where every other bonked action still returns `None`: with `None`, a program that compares the amount, as the starter's `try_pick` does with `pick(kind) > 0`, would fault with a `TypeError` only when its bot is bonked, and the help's `-> num` would be untrue. It is in the code and the golden replay (tick 76 of the fixture is such a bonk) and in no doc. Either it is ruled and written into `02` and `03`, or the branch is taken out and the starter guards for `None`.

**I38 — One starter test passes with nothing to spare since T72, and `feed` waits in smog on a drop that moved nothing**

From T72. `with_nowhere_to_keep_waste_the_starter_bots_dump_it_in_one_heap_clear_of_the_base` allows a bot three ticks standing on waste and 0.6 of health lost; before T72 no bot stood on waste at all, and now one stands on it for three ticks and loses 0.6. What changed is one call: at tick 564 a hauler's `pick("waste")` took nothing, `try_pick` said `False` where it had said `True`, and the caller waited a tick; the ticks on waste come two and three hundred ticks later (775, 875, 877, 879) and the path between was not traced. Any change to the starter or to the sim's timing can now fail this test without being wrong. Separately, `feed` in `data/starter/lib/jobs.py` does `wait(1)` beside the incinerator when its drop moved nothing, as it did for a drop refused, and so stands a tick longer in the smog there where it could back off.

**I39 — The language's transcripts keep the capitalised words `Debug` gave them, and `interrupts.rs` has a second way of writing an event**

From T70. The explicit forms in `crates/lang/tests/common/mod.rs` keep the words the fixtures held, so that only event lines moved: a line reads `tick 5: Wait mode=main spent=3 deficit=0` or `  event Redeploy swapped=true`, the kind capitalised as the Rust variant is and everything else lower case. Nothing depends on it; changing it would move all four fixtures once more. And `kinds` in `crates/lang/tests/interrupts.rs` is its own formatter of an event's kind for its assertions, lower case (`fault:IndexError`, `abandoned:…`), written by hand beside the shared one; it is pinned nowhere, and its match on `Event` has no wildcard arm, so a new kind does not compile until it is given a word there too.

**I40 — The Rust gates are listed short in two places, and the table of where a change reaches still gives the help as by hand**

From T69 and T70. `scripts/lib/rust-gates.mjs` has nine gates. The root `CLAUDE.md`, under the check on the checks, names five: "the golden replay, the language fixtures, the source scan, the determinism battery and its cross-architecture compare"; the comment over the `--rust` branch of `scripts/check-checks.mjs` names the same five. Missing from both are the forks, the generated lists (#182) and the effect hash (T70). It is a hand-kept list of something the code knows, which the rule on generated lists is against; `06`'s table of gates is the one the code is held to. And `CLAUDE.md`'s "Where a change reaches" gives a new builtin's help in `data/language/docs.toml` under "also, by hand", where T69's two tests now hold part of it: that an entry naming a generated list names all of it, and that the entry of a builtin returning a record names every field.

**I41 — Three small things the link check's task left**

From T71. `scripts/check-structure.mjs` has its own copy of the regex for a heading, the same text as the one in `scripts/lib/markdown.mjs`, where T71 put the shared `headings`; one can change without the other. `scripts/ci.sh`'s step is still titled "relative links and line citations resolve" and now checks fragments too. And the check's "citation past EOF" message prints its target as `relative(".", dest)`, a path relative to wherever the script was run from, where the rest of its messages are relative to the repository it was given.

**I42 — Flowing water flickers along the seams between its tiles**

Seen reviewing #191, and already so on `main`. On a river five tiles wide, running down a bed that steps a level every three tiles, with the sim paused and every animated texture held still, eight frames one after another are not the same: lines a pixel or two wide, along the seams between one row of water sheets and the next, change from frame to frame, by up to 37 of 255 in a channel, and nothing else in the frame changes. The scene had well over 64 water tiles in view. It reads as the trap in `crates/render/CLAUDE.md`: every clean water tile shares `water_sheet` and one material, so they are one merged draw whose order changes each frame, and where two neighbouring sheets stand at different heights or are tipped differently they cover each other in a sliver at the seam, the two lit a little differently, so the order shows. That is a reading and was not confirmed by taking the cause away. With #191's textured water the same seams change and by less, up to 19, so the texture is not the cause. Still water was not tried; a lake at rest has its sheets level and edge to edge, and should have no sliver to show it. Found by a test build that pauses the sim and saves frames in a row, which is in no branch.
