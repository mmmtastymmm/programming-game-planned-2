*Closed record — see [../README.md](../README.md). Not spec.*

# Q69 — What do buildings leave behind as they work, and what becomes of it?

## Ruling

*Ruling (2026-11-29):* **waste: a resource buildings make, bots haul,
and four buildings keep, rot, burn or strain out; it hurts a bot on the
ground and turns water dirty.** Made under a new number because
[Q65](question-answered-0065.md) and [Q67](question-answered-0067.md),
which it amends, are closed records, and opened and answered in one
commit.

### The rules

All of them are the sim's and are hash-affecting.

1. **A resource of its own.** `waste` is the third resource kind. It has
   no deposit; buildings make it, by a figure in data, into their own
   stores. To begin with only a printer makes it, and only while it
   prints.
2. **Clogged.** A building that would put waste in its store and has
   no room for all of it places none, and is clogged: it stops as a
   dark one does, until a bot has taken waste out of it. That is so
   for what it would make, and for the dirt of water it would use or
   pass.
3. **Bots carry it.** `pick` takes it out of any building that holds
   some, or off the ground; `drop` puts it into any building with room
   for it, a printer included; and `dump`, a new action, puts a bot's
   load on a tile.
4. **Four buildings.** A landfill keeps it. A composter slowly destroys
   what it holds. An incinerator burns what it holds and generates
   power only while it does. A purifier is the fourth, below.
5. **On the ground** waste lies where it is. A bot standing on it loses
   a little health each tick; nothing is built on it; a bot may pick it
   up again. A building that leaves the world spills what it held.
6. **Dirty water.** Waste on a wet tile dissolves into the water, which
   is then dirty. Dirty water flows exactly as water does and carries
   its dirt with it; the dirt breaks down slowly; and where dirty water
   dries, its dirt is left as waste on the tile.
7. **In a network** a pump lifts the dirt with the water and a tank
   holds it. A building whose need is met with dirty water is fouled,
   loses a little health, and keeps the dirt as waste in its own store.
8. **A purifier is one-way.** It stands between two networks and joins
   neither: it draws from the one behind it, strains the dirt out as
   waste in its own store, and gives the water, clean, to the one in
   front. Its direction is set by its program, as a spout's is. It
   stops when nobody empties it. This amends Q67, whose networks had
   no direction anywhere.
9. **Dirty water does not hurt a bot.**

### Consequences

- **A base has a third thing to keep moving.** Power arrives, water
  arrives, and waste has to leave, by bots.
- **Dumping is the cheap way out and a weapon.** Waste at a rival's
  door hurts its bots; waste in a rival's lake fouls what its pumps
  lift; waste dropped into a rival's printer clogs it. Waste in one's
  own lake does the same at home.
- **Plumbing has a direction where it matters.** What stands in front
  of a purifier drinks clean whatever the lake behind it holds, and a
  base may keep a dirty side and a clean one.
- **Waste becomes power**, through an incinerator, so a team may want
  more of it than it makes.
- **Water has consequences beyond flooding.** Where a spill runs is
  where its dirt goes, and a stream carries it off where a lake holds
  it.
- **Nothing changes for a base that does not print**, since nothing
  else makes waste yet.

## Outcome

- **Docs:** [10-waste.md](../../10-waste.md), a new doc — the ruling and
  every rule of it. [02-machines.md](../../02-machines.md)'s parts — a
  Decided entry, the four models, `clogged`, `fouled` and `dirt`, the
  `dump` row, and what `pick`, `drop` and `deconstruct` do with waste.
  [03-world.md](../../03-world.md) — a tile's `waste` and `dirt`, and
  buildable. [06-architecture.md](../../06-architecture.md) — steps 3,
  4, 6, 7 and 8, validation, the snapshot and the hash.
  [07-interface.md](../../07-interface.md)'s Decided part — an entry.
  [08-power.md](../../08-power.md) — an incinerator's generation, and a
  clogged building beside a dark one.
  [09-water.md](../../09-water.md) — where dirt enters the water step
  and the network step. [00-overview.md](../../00-overview.md) — the
  Decided listing and the table of docs.
  [QUESTIONS.md](../../QUESTIONS.md) — the status block. The root
  CLAUDE.md names the new doc.
- **Problem:** [P13](../../PROBLEMS.md) — none of it is built.
- **Task:** [T52](../../TASKS.md), [T53](../../TASKS.md),
  [T54](../../TASKS.md) and [T55](../../TASKS.md) — waste in `sim`,
  dirty water in `sim`, both in `render`, and the starter library.

## Worksheet

The argument, not the conclusion — options weighed, paths not taken.
Cite the ruling above; open this half only to recover *why*.

| Question | Option | What it costs |
|---|---|---|
| what waste is | Dirty water: the parts a building uses, come out again | One conserved quantity; nothing is made unless water is used, and nothing to carry. |
| what waste is | **A resource of its own** *(chosen)* | A third kind to haul, and a second thing in water to count. |
| how it moves | In the water network's pipes | Nothing for a bot to do; a base's waste is solved by laying pipe once. |
| how it moves | **By bots** *(chosen)* | Hauling it is work a program must be written to do. |
| on the ground | Flows as water does | A second fluid, and rules for where the two meet. |
| on the ground | **Lies where it is, and dissolves in water** *(chosen)* | Water must carry dirt: a number a tile, moved with every gift. |
| a building that cannot shed it | Works on, at a cost | A softer failure, and one more thing to tune. |
| a building that cannot shed it | **Stops, as dark and dry do** *(chosen)* | A third reason for a building to be stopped. |
| what ends it | Only a landfill | The map only ever gets fuller. |
| what ends it | **Compost, fire, slow decay in water, and a purifier** *(chosen)* | Four buildings to model and draw. |
| cleaning water in a network | A purifier that strains whatever its network draws | No direction needed; nothing "passes through" anything, so where it stands means nothing. |
| cleaning water in a network | **A one-way purifier between two networks** *(chosen)* | A building that is no conductor, with a facing; networks keep no direction otherwise. |
| cleaning water in a network | Pipes that each point one way, water travelling along them | Plumbing as a routing puzzle; the network step, the pipe plan, the drawing and the starter's pipe-laying built again. |
| cleaning water in a network | Pipes that flow as the ground does | A second flow to simulate, and the least predictable to play. |
| who is hurt by dirty water | Bots that wade it too | Every stream below a base is a hazard. |
| who is hurt by dirty water | **Only a building that uses it** *(chosen)* | A fouled lake costs nothing until someone pumps from it. |

### How the answer took its shape

The user asked for a waste system like water's, and the first sketch
took that to mean dirty water: the parts a building uses coming out
again, moved by pipe. The user's answers made it something else. Waste
is its own resource, made by buildings; bots carry it; it sits on the
ground and hurts a bot that rolls over it; touching water it makes
dirty water, which hurts the buildings that use it; and it ends in a
landfill, a power plant that burns it, compost, slow decay in water, or
a plant that separates it from water. A second round settled that all
four of those are buildings, that waste reaches the ground by a bot
dumping it or a building being destroyed, that it can be picked up
again and is not built on, that it hurts a bot each tick as a flood
does, that dirty water flows as water does and leaves its dirt where it
dries, that it does not hurt a wading bot, that pumps and tanks carry
dirt and a purifier strains it out for bots to haul, that the printer
alone makes waste to begin with and only while printing, and the names.

Shown the draft, the user changed four things. Any building with room
in its store for waste may be filled and emptied, where the draft had
waste come only out of buildings that make it and go only into ones
that keep it. A building that uses dirty water keeps the dirt as waste,
where the draft had it vanish. And the purifier, which the draft had
strain whatever its network drew: the user asked whether water wanted
a direction, so that a purifier cleans what passes through it, and of
three ways to give it one chose the smallest, a one-way building
between two networks, over pipes that each point one way. The user
agreed that a heap dissolves at once, that an incinerator burns
whenever it can, that any building leaving the world spills, and that
a landfill and a composter run no program.

Shown that, the user changed one more: a building that would have to
place waste and cannot is paused, where the draft had dirt with no
room for it be lost. So a building with a full store refuses dirty
water and is clogged, and a purifier the same.

These are still the writer's: that a stopped building makes no waste, while a clogged one
stays clogged until emptied; that a purifier's direction is set by
`pour`, as a spout's is, and is none when it is built; and that a
purifier has a small tank, filled from behind in the spouts' pass and
given to the network in front as any tank's is.
