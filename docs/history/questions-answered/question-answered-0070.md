*Closed record — see [../README.md](../README.md). Not spec.*

# Q70 — Should buildings foul the air, and how is that seen?

## Ruling

*Ruling (2026-11-29):* **yes. Buildings make smog, an amount on a tile
that spreads to the tiles beside it, thins by itself and hurts a bot
standing in enough of it; and the map gains views, each tinting every
tile by one thing about it, of which smog is one.** Made under a new
number because [Q69](question-answered-0069.md), whose incinerator it
gives a cost, is a closed record, and opened and answered in one
commit.

### The rules

The first six are the sim's and are hash-affecting; the seventh is the
renderer's.

1. **A figure on every model.** Each building model has a `smog_rate`
   in data, which may be nothing. To begin with only the incinerator
   has one, and it makes smog only in a tick it burns.
2. **An amount on a tile**, a whole number, on every tile alike: rock
   holds it as ground does and height does nothing to it.
3. **It spreads.** Each tick a tile gives each tile beside it that
   holds less a fifth of the difference, all worked out from one state
   and applied together.
4. **It thins.** Each tick every tile loses a flat amount, so a plume
   has an edge and is gone some time after its source stops. Nothing
   else clears it.
5. **It hurts a bot** on a tile where it has reached a level in data, a
   flat amount each tick, and does nothing else to anything.
6. **A program reads it** on a tile's record, as the team sees or last
   saw it; and a building's record says whether it is burning.
7. **Views.** The map can be looked at through a view that tints every
   known tile by one thing: smog, water, dirt, waste or height. A view
   is the renderer's alone.

### Consequences

- **Burning waste for power has a price**, paid by the bots that work
  near the furnace, and the landfill and the composter are the clean
  ways out.
- **Where a base puts its incinerator matters**: away from where its
  bots walk, or beside a rival's.
- **A program can route round a plume**, since it can read it.
- **The map can be read at a glance** for the things that are hard to
  see on it, water's depth and dirt among them, and the next thing a
  tile holds has a place to be shown.

## Outcome

- **Docs:** [11-air.md](../../11-air.md), a new doc — the ruling and
  every rule of smog. [07-interface.md](../../07-interface.md)'s parts
  — a Decided entry, the Views section of the map part, and the tools
  window's row. [02-machines.md](../../02-machines.md)'s parts — a
  Decided entry, `burning`, and `smog` on a tile's record.
  [03-world.md](../../03-world.md) — a tile's `smog`.
  [06-architecture.md](../../06-architecture.md) — steps 4, 6 and 7,
  the snapshot and the hash. [08-power.md](../../08-power.md) and
  [10-waste.md](../../10-waste.md) — the incinerator's burning.
  [00-overview.md](../../00-overview.md) — the Decided listing and the
  table of docs. [QUESTIONS.md](../../QUESTIONS.md) — the status block.
  The root CLAUDE.md names the new doc.
- **Problem:** [P14](../../PROBLEMS.md) — none of it is built.
- **Task:** [T56](../../TASKS.md), [T57](../../TASKS.md) and
  [T58](../../TASKS.md) — smog in `sim`, the map's views in `render`,
  and the starter library.

## Worksheet

The argument, not the conclusion — options weighed, paths not taken.
Cite the ruling above; open this half only to recover *why*.

| Question | Option | What it costs |
|---|---|---|
| what smog is | Near a source or not, worked out afresh each tick | No state; it cannot linger, so it cannot "dissipate". |
| what smog is | **An amount on each tile that spreads and thins** *(chosen)* | A second field over the map to step each tick. |
| the ground | Rock stops it; it pools in hollows; wind | Each a rule of its own, and a plume that is harder to predict. |
| the ground | **Every tile alike** *(chosen)* | Smog passes through a mountain. |
| who makes it | A list of dirty models | A rule about names. |
| who makes it | **A figure on every model, one above zero** *(chosen)* | Nothing; it is where the other systems put theirs. |
| what it does | Hides, dims, harms buildings | More to balance before any of it has been played. |
| what it does | **A little damage to a bot above a level** *(chosen)* | A plume matters only to what walks in it. |
| seeing it | A haze, and a number in the inspector | A plume's shape is guessed at. |
| seeing it | **A view of the map, among other views** *(chosen)* | A view switcher to build, and a ramp and key for each. |

### How the answer took its shape

The user asked for one more system before playing: air pollution, made
by buildings, as a smog that fades once its source is gone, doing a
little damage to bots to begin with, with an overlay to see it. Asked
eight things, the user took an amount on each tile that spreads and
thins; had it the same over every tile, rock included, where the
writer had rock stop it; put a figure on every building with the
incinerator the only one above zero; agreed to a flat hurt above a
level, to damage and nothing more, to smog on a tile's record, and to
nothing clearing it but time; and asked that the overlay be a piece of
work of its own, a set of overlays of which smog is one.

These are the writer's and not yet the user's: that a tile gives a
fifth of a difference, as water does, and thins by a flat amount; that
smog is made on the building's own tile, and the smog step comes after
the water step; that a building's record gains `burning`; that the
first views are smog, water, dirt, waste and height, stepped through on
`V`; that thick smog also shows as a haze on the plain map; and the
word *view*, since *overlay* was already the name of a mark.
