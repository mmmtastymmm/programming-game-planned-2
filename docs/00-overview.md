# 00 — Overview

A lockstep-multiplayer programming game. The player writes a small number of
programs and a fleet of identical machines runs them — and when a program turns out
to be wrong, the player rewrites it while the match is still running. Watching a
plan meet the world, and patching it under fire, is the game.

Unlike the other numbered docs, `00-overview.md` stays a single file — it is
short by construction, and splitting a pitch defeats it. It owns the
pitch-level rulings below and nothing more specific; a ruling that belongs
to a numbered doc lives there.

## Architecture, fixed before the design

Two things were settled before any design question was asked, and neither is
reopened by this corpus:

1. **The game is lockstep multiplayer.** Every peer runs the same simulation and
   exchanges only ordered input. This is the constraint that generates
   CLAUDE.md's determinism rules, and it is expensive to reverse — a sim built
   without it does not become deterministic later.
2. **`sim` is renderer-free plain Rust.** Whatever renders the game reads sim
   state and never writes it. A debugger may run a private copy of the sim,
   and a replay plays on one (Q55); the copy is not the match, and nothing
   it does reaches it.

```mermaid
flowchart LR
  seed["map (data file)"] --> sim["sim: deterministic world"]
  progs["opening program set"] --> log["ordered command log"]
  edit["mid-match program update"] --> log
  peer["remote peer's updates"] --> log
  log --> sim
  sim --> hash["state hash per tick"]
  sim --> render["renderer: floats fine here"]
  hash --> desync{"hashes agree?"}
  desync -->|no| report["replay: map + command log"]
```

The diagram is why the crate boundary is worth its inconvenience: the arrow from
`render` back to `sim` does not exist, and any commit that draws one is the
architecture violation to catch in review. The debugger (Q55) passes the match's
sim breakpoint watches and reads its hit reports and saved states, none of which
changes the world or its hash, and edits only private copies, the kind a
replay also plays on; that is not the arrow.

Note the shape of the arrows that *do* reach the sim. Player edits and a remote
peer's edits enter by the same road — the ordered command log — and neither
reaches the world any other way. That single funnel is what makes a mid-match
program update synchronizable at all: an update is agreed for a future tick, so
every peer holds it before that tick runs. There is deliberately no arrow from
the player to an individual machine.

## Decided

Rulings this doc owns. Each is normative — an implementer builds from this
section. The reasoning behind each, and the options rejected, live in
[history/questions-answered/](history/questions-answered/README.md) — one file
per ruling, each carrying the worksheet behind it. Don't read those in a normal
pass.

- **This is a fresh take on the predecessor project's core idea (Q1).** Lockstep
  multiplayer, player-programmed machines, deterministic plain-Rust sim. The
  architecture is inherited and already proven in CI; the game around it is
  re-decided, and so is the corpus discipline that holds it.
- **The player programs a fleet of identical machines (Q2).** Many machines, few
  programs. Programs are addressed to a deployment, never to an individual
  machine, so the language needs no machine-identity concept in its core. Difficulty
  is sourced from interaction between copies rather than from authored puzzles.
- **The player updates programs while the match runs, and never orders an
  individual machine (Q3).** A program update is a lockstep-synchronized command,
  agreed for a future tick so every peer applies it on the same tick. Updates
  are to programs, which by Q2 address a deployment. What else enters the
  sim mid-match — marks on the map, the speed, a resignation — is Q10's
  ruling, in [06-architecture](06-architecture.md); this ruling forbids
  machine orders and nothing else. So
  `Command` is a real ordered log whose principal variant is a program deploy, a
  replay is `(map, timed command log)` — the map being a data file, `docs/03`
  — and determinism rule 7 is load-bearing:
  which byte-exact program version a machine runs is part of the state hash.
- **Every other ruling lives in the `Decided` section of the numbered doc
  that owns it**, and none is listed here: the docs are the table below,
  and a ruling's record, in
  [history/questions-answered/](history/questions-answered/README.md),
  names the docs it changed. A roster of every ruling by doc, which stood
  here, went stale with each ruling after it (I23).

## What the numbered docs will hold

Every numbered doc is written. The numbering is
deliberately sparse so a topic can be
inserted without renumbering:

<!-- rows:numbered-docs -->
| Doc | Owns | Blocked on |
|---|---|---|
| `01` | [The language](01-language.md) — syntax, execution model, cost model | — |
| `02` | [Machines](02-machines.md) — what they are, what they sense, what they do | — |
| `03` | [The world](03-world.md) — tiles, terrain, deposits, line of sight, the map | — |
| `04` | [Opposition](04-opposition.md) — teams, scripted teams, how a match ends, PvE now, PvP later | — |
| `05` | [Progression](05-progression.md) — building printers and powering what they print inside a match; nothing between matches | — |
| `06` | [Architecture](06-architecture.md) — crates, the driver and tick loop, the command log, the snapshot, the state hash, testing strategy | — |
| `07` | [Interface](07-interface.md) — the screen, the editor, how a fault reaches the player, how a machine on the map reads | — |
| `08` | [Power](08-power.md) — batteries and charge, a bot's low power, grids and how they are served, dark buildings, pylons and wire | — |
| `09` | [Water](09-water.md) — what stands on the ground and how it flows, springs, sinks and the ground water, wading and flooding, and the water network: pumps, tanks, spouts, pipes and aqueducts | — |
| `10` | [Waste](10-waste.md) — the resource, a clogged building, hauling and dumping, waste on the ground, dirty water on the map and in a network, and the landfill, composter, incinerator and purifier | — |
| `11` | [Air](11-air.md) — smog: what makes it, how it spreads and thins, and what it does to a bot | — |
<!-- /rows:numbered-docs -->

Each becomes a doorway plus a parts directory only when it outgrows one file
(CLAUDE.md, *Splitting a doc*).

## Where to go next

[QUESTIONS.md](QUESTIONS.md) holds what is still open — in numeric order, since
numbering is append-only, so it is not a reading order. The table above is the
map from question to doc. **Every numbered doc is written**, each a row
of the table under [What the numbered docs will hold](#what-the-numbered-docs-will-hold), and the table
above, not this sentence, is the authority on what blocks the rest: earlier
passes misread `01` as having a single blocker while it had three.
