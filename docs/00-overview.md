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
- **The language's rulings live in [01-language](01-language.md)** — Q5 and
  Q13 (the boundary), Q8, Q11, Q16, Q17, Q18 and Q20 (execution and
  interrupts), Q62's fifth interrupt, which Q63 has return to main flow,
  and their wait for charge, Q14 and Q19
  (numbers), Q41's hook sources, Q52 (free docstrings) and Q56 (type
  annotations) are the Decided entries of the
  parts that elaborate them, and they are not repeated here.
- **The machines' rulings live in [02-machines](02-machines.md)** — Q7 and
  Q21 (sensing and memory), Q9 (production), Q22 and Q23 (the economy,
  which `docs/03` cites, and what it prices), Q24 (health and the cap), Q25
  (combat), Q30 (a printer's defence), Q42 (building printers, printing and
  the deployments), Q43 (a bot's color) and Q62 (what power adds to a
  machine) are its Decided entries, and they are not repeated here; Q31
  and Q40, which Q42 withdrew, and Q59, which Q62 withdrew, have none.
- **Power's rulings live in [08-power](08-power.md)** — Q62 (batteries,
  grids, chargers, pylons and wire) and Q63 (a `low_power` that returns,
  and a bot out of power) are its Decided entries, and they are not
  repeated here.
- **The world's rulings live in [03-world](03-world.md)** — Q49 (paint,
  overlays and, as Q62 extends it, wires only on ground the team has seen)
  Q65 (a height on every tile, and bots that dig, fill and mine) and Q68
  (ground no higher than the seer never blocks its sight) are its
  Decided entries, and they are not repeated here; Q21 and Q22, which
  `03` cites, are `02`'s.
- **Water's rulings live in [09-water](09-water.md)** — Q65 (water as
  small parts that flow, springs, sinks and the ground water, and
  flooding) and Q66 (a fifth to each lower tile, the flow in passes, a
  film that dries only unfed, a spring's head and a sink's sill, and
  water written in levels) and Q67 (water piped between buildings:
  networks served oldest first, dry buildings, pumps, tanks, spouts,
  pipes and aqueducts) and Q73 (a building with no need watered as
  the network step begins) are its Decided entries, and they are not
  repeated here.
- **Waste's ruling lives in [10-waste](10-waste.md)** — Q69 (buildings
  that make waste and clog on it, bots that haul it to a landfill, a
  composter or an incinerator or dump it, waste on the ground, dirty
  water, and a purifier) is its Decided entry, and it is not repeated
  here.
- **The air's ruling lives in [11-air](11-air.md)** — Q70 (smog that
  buildings make, that spreads to the tiles beside it and thins, and
  that hurts a bot standing in it) is its Decided entry, and it is not
  repeated here; the map's views, of which smog is one, are `07`'s.
- **The architecture's rulings live in [06-architecture](06-architecture.md)**
  — Q6 (the speed), Q10 with Q26, Q27 and Q28 (the command log and marks),
  Q12 (scheduling), Q15 (the renderer), Q32 (the paused driver) and Q55
  (forks, the sim's half of debugging) are its Decided entries, and they
  are not repeated here; Q32's other half is
  [01-language](01-language.md)'s.
- **The interface's rulings live in [07-interface](07-interface.md)** — Q33
  (the editor), Q34 (faults), Q35 and Q43 (a bot's color and the team
  outline), Q36 (the start and end screens), Q37 (the mark tools), Q38 (the
  stall and the desync), Q39 (windows, amending Q33), Q41 (the program
  tree, amending Q33 and Q39), Q44 (the rectangle mark and the withdrawing
  clear, amending Q37), Q45, Q47 and Q48 (a team shown by lights and trim),
  Q46 (a bot's id on its top), Q50, Q51 and Q54 (plan previews), Q53 (the
  starter library), Q55 (the debugger and what-if), Q57 and Q58 (a name's
  hover and going to its definition), Q61 (type errors underlined), Q62
  (power on the map), Q65 and Q71 (height and water on the map, and
  ground drawn as slopes), Q67 (the water network on the map), Q69
  (waste on the map), Q70 (the map's views) and Q60 (a replay's
  version) are its Decided entries, and they are not repeated
  here.
- **The opposition's ruling lives in [04-opposition](04-opposition.md)** —
  Q4 (PvE before PvP) and Q29 (the roster) are its Decided entries — and
  **progression's in [05-progression](05-progression.md)** — Q42 and Q62
  (building printers and powering what they print); neither is repeated
  here.

## What the numbered docs will hold

Every numbered doc is written. The numbering is
deliberately sparse so a topic can be
inserted without renumbering:

| Doc | Owns | Blocked on |
|---|---|---|
| `01` | The language — syntax, execution model, cost model | — |
| `02` | Machines — what they are, what they sense, what they do | — |
| `03` | The world — tiles, terrain, deposits, line of sight, the map | — |
| `04` | Opposition — teams, scripted teams, how a match ends, PvE now, PvP later | — |
| `05` | Progression — building printers and powering what they print inside a match; nothing between matches | — |
| `06` | Architecture — crates, the driver and tick loop, the command log, the snapshot, the state hash, testing strategy | — |
| `07` | Interface — the screen, the editor, how a fault reaches the player, how a machine on the map reads | — |
| `08` | Power — batteries and charge, a bot's low power, grids and how they are served, dark buildings, pylons and wire | — |
| `09` | Water — what stands on the ground and how it flows, springs, sinks and the ground water, wading and flooding, and the water network: pumps, tanks, spouts, pipes and aqueducts | — |
| `10` | Waste — the resource, a clogged building, hauling and dumping, waste on the ground, dirty water on the map and in a network, and the landfill, composter, incinerator and purifier | — |
| `11` | Air — smog: what makes it, how it spreads and thins, and what it does to a bot | — |

Each becomes a doorway plus a parts directory only when it outgrows one file
(CLAUDE.md, *Splitting a doc*).

## Where to go next

[QUESTIONS.md](QUESTIONS.md) holds what is still open — in numeric order, since
numbering is append-only, so it is not a reading order. The table above is the
map from question to doc. **Every numbered doc is written** —
[01-language](01-language.md), [02-machines](02-machines.md),
[03-world](03-world.md), [04-opposition](04-opposition.md),
[05-progression](05-progression.md), [06-architecture](06-architecture.md),
[07-interface](07-interface.md), [08-power](08-power.md),
[09-water](09-water.md), [10-waste](10-waste.md) and
[11-air](11-air.md) — and the table
above, not this sentence, is the authority on what blocks the rest: earlier
passes misread `01` as having a single blocker while it had three.
