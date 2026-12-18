# 10 — Waste

Waste that buildings make as they work: the resource, what a building
does when it can hold no more, how bots carry it and where they may
leave it, what it does lying on the ground, what it does to water, and
the four buildings that keep it, rot it, burn it and strain it out. This
doc is what the waste half of `crates/sim` is built from, and it is
normative: two implementers reading it must produce the same
tick-by-tick behavior (design-invariant DI7). The machines themselves —
their models, attributes and actions — are
[02-machines](02-machines.md)'s, water is [09-water](09-water.md)'s and
power [08-power](08-power.md)'s, and each row there that touches waste
cites this doc for the rule.

## Decided

- **Buildings make waste, bots haul it away, and it fouls what it touches
  (Q69, amending Q22, Q42, Q62, Q65 and Q67).** `waste` is a resource,
  the third, with no deposit: a building makes it as it works, by a
  figure in data, into its own store, and a building with no room for
  what it would make is **clogged**, and stops as a dark one does. Bots
  carry it as they carry ore, to a **landfill**, which keeps it, a
  **composter**, which slowly destroys it, or an **incinerator**, which
  burns it for power; or they **dump** it on the ground. Waste on the
  ground lies where it is and hurts a bot that stands on it. Where it
  meets water it dissolves, and that water is **dirty**: it flows as
  water does and carries its dirt with it, breaks down slowly, and
  leaves its dirt behind as waste where it dries. A pump lifts dirt with
  the water, a building that uses dirty water is **fouled**, loses a
  little health and keeps the dirt as waste, and a **purifier** passes water one way, from the
  network behind it to the one in front, and strains its dirt out as
  waste again, for bots to haul. Dirty water does not hurt a bot.

## Waste, the resource

`waste` is a resource kind (`02`, Q22), with `ore` and `earth`. It has
no deposit and never regrows: all of it is made by buildings. A bot
carries it in its load, to its `capacity` for it, and a building holds
it in its store, to the capacity its model's `store` gives. An amount of
waste is a `num`.

The models with some part in waste, from
[data/machines.toml](../data/machines.toml); a model with no row has
none. This table is written by the code:

<!-- generated:waste-parts from data: UPDATE_SPEC=1 cargo test -p sim --test spec_tables -->
| Model | Has a store for waste | Makes waste by the tick | Makes waste as it prints | Strains it from water | Composts | Burns | Makes smog |
|---|---|---|---|---|---|---|---|
| `printer` | yes | no | yes | no | no | no | no |
| `landfill` | yes | no | no | no | no | no | no |
| `composter` | yes | no | no | no | yes | no | no |
| `incinerator` | yes | no | no | no | no | yes | yes |
| `purifier` | yes | no | no | yes | no | no | no |
<!-- /generated:waste-parts -->

What each does:

| Model | Does |
|---|---|
| `printer` | — |
| `landfill` | keeps it; runs no program |
| `composter` | destroys a little of what it holds, every tick; runs no program |
| `incinerator` | burns what it holds, and generates only while it burns |
| `purifier` | passes water from the network behind it to the one in front, clean, while powered |
| every other building | — |

Every number is a row of the model in
[data/machines.toml](../data/machines.toml), zero where the table says
nothing: `waste_rate`, waste a tick whatever it is doing; `print_waste`,
more for a printer whose `printing` is above zero; `compost_rate`;
`burn_rate`; `purify_rate`, water a tick, in levels as `09`'s rates
are; and the store's capacity for `waste`. The
table is today's data, not a rule: the rules read the numbers. Data
starts with one maker, the printer while it prints, so a base that is
not printing clogs nothing.

## Making it, and a clogged building

In the waste step (below), each building in ascending entity id:

- **What it would make** is its model's `waste_rate`, plus `print_waste`
  for a printer whose `printing` is above zero — and nothing for a
  building that is dark (`08`), dry or flooded (`09`), whose work has
  stopped already.
- If that is nothing, it is not clogged. If its store has room for all
  of it, the waste joins its store and it is not clogged. Otherwise it
  makes none of it and is **clogged**.
- A building whose model has a `purify_rate` is clogged, besides, when
  its store has no room at all.

**Waste that cannot be placed stops the building.** That is the one
rule, and making is its first case: wherever a building would put
waste in its store and the store has no room for all of it, it places
none, does not do the thing that would have made it, and is clogged.
The other cases are the dirt of water a building would use and of
water a purifier would pass (Dirty water in a network, below), where
the network step that follows sets `clogged` as well.

`clogged` is set in the waste step, may be set again in the same
tick's network step, and holds until the next waste step; every
building is built unclogged. **A clogged building is stopped as a dark
one is** (`08`, A dark building): its rules, its program and its senses
stop, and everything else stands — it keeps its store, its charge and
its water, it still joins its grid and its network, and a clogged
printer still counts for its team's cap and for the team not being out.
A clogged printer begins no print and its print in progress holds, so
what it would make stays what it was, and it stays clogged until a bot
has taken waste out of it. Being clogged, dark and dry are apart.

## Hauling it

Waste moves by bots alone, with the actions ore moves by (`02`,
Actions) and one of its own.

- **`pick("waste")`** takes from an adjacent building whose store holds
  some, any model's and any team's, or from a tile that holds some — an
  adjacent one, or the one the bot stands on. Buildings come before
  tiles; among buildings the nearest by squared distance, ties by lower
  `id`; among tiles the bot's own first, then by lower `x` then `y`. It
  takes `min(pick_rate, available, free capacity)`.
- **`drop("waste")`** goes into the adjacent building with the most free
  capacity for it, ties by lower `id`, any model's and any team's — a
  printer too, which takes no other kind (`02`). So any building with
  room in its store for waste may be filled and may be emptied: waste
  comes back out of a landfill, and a bot may fill a rival's printer
  until it clogs.
- **`dump(kind, x, y)`** puts the bot's whole load of `kind` on the tile
  `(x, y)`: adjacent, or the bot's own, `ground`, with no building and
  no site on it. `waste` is the one kind that may be dumped. It takes
  `dump_ticks`, the waste lands when it completes, and a load of none or
  a tile that will not take it is a `ValueError` before it begins.

A building that leaves the world — deconstructed, dead, or its team
out — spills the waste in its store onto its tile.

## Waste on the ground

A tile's `waste` is the waste lying on it, a `num`, zero or more, with
no limit; only `ground` holds any. Every team sees and remembers it as
it does a deposit's amount.

- **It lies where it is.** It does not flow, slide or spread, and a tile
  whose ground is dug or filled keeps it.
- **It blocks nothing**: a bot may stand on it and walk through it, and
  it does not block sight.
- **It hurts a bot.** In step 4 of every tick (`06`), each bot standing
  on a tile that holds waste loses `waste.damage` in data, with that
  step's other damage. A building takes nothing from it.
- **Nothing is built on it**: a tile that holds waste is not buildable
  (`03`) until it is cleared.
- **It is cleared** by a bot's `pick`, or by water.

## Dirty water

Water holds **dirt**: waste dissolved in it, counted in **grains**,
`waste.grains` of them in data, a thousand, to one unit of waste. A
tile's `dirt` is the grains in the water standing on it, a whole number,
and its water is **dirty** while that is above zero. A tile with no
water has no dirt. These rules are part of the water step (`09`), in
the places named:

1. **Waste dissolves**, before the springs run: on every wet tile that
   holds waste, all of it becomes dirt in that tile's water, a grain
   for each thousandth of a unit, any less than a grain lost.
2. **Dirt flows with the water.** A gift of `g` parts from a tile that
   held `w` parts and `d` grains as the pass began carries
   `d × g / w` grains, rounded down, and they are applied with the
   gifts. A spring brings up clean water. What a sink takes carries its
   share by the same sum, and that dirt is gone. A tile left with no
   water keeps no dirt: a grain the rounding leaves on it is lost.
3. **Drying leaves it behind.** Where thin water dries, its dirt becomes
   waste on that tile, a thousandth of a unit a grain.
4. **Dirt breaks down**, last: every tile that holds dirt loses
   `waste.decay` grains, or all it has if that is less.

A share is rounded down, so thin dirt in slow water stops moving, and
lies where it is until it breaks down: the dirt of a river does not all
reach its sink. So waste dumped in a stream runs downstream and thins as it goes, waste
dumped in a lake fouls the lake and the lake recovers if the dumping
stops, and a spill that dries on open ground leaves its waste where the
water gave out. Dirty water does not hurt a bot, and it floods as clean
water does.

## Dirty water in a network

A network (`09`) carries dirt with its water, and nothing in it takes
the dirt out but a purifier (below).

- **Every draw carries dirt.** What a pump lifts from its source
  carries that tile's share, `d × g / w` as above. A tank holds dirt
  with its water — the machine's `dirt` attribute, in grains — and what
  is drawn from it carries its share by the same sum.
- **The dirt goes where the water goes.** Where a need's draw carries
  any, the building is **fouled**, and the dirt joins its own store as
  waste, a thousandth of a unit a grain. If its store has no room for
  all the dirt the draw would carry, the need is not drawn at all: the
  building takes no water this tick and is **clogged**, not dry. In a
  spout's draw, the dirt lands on the tile with the water. In a tank's
  filling, it joins the tank.
- **Dirt in a tank breaks down** as on a tile: each tank loses
  `waste.decay` grains in every network step.

`fouled` is set in the network step and holds until the next; a building
whose need was nothing, or was met clean, is not fouled. **A fouled
building loses `waste.fouled_damage`** in step 4 of every tick, with
that step's other damage, and is not otherwise hindered. A printer's
well (`09`) is clean. A building that leaves the world takes its tank's
dirt with it.

## The four buildings

Each is built by a bot from a site (`02`).

- **A landfill** only keeps waste. It runs no program and has no
  deployment, as a pylon has none.
- **A composter** destroys `compost_rate` of the waste in its store in
  every waste step, unless it is flooded. It runs no program.
- **An incinerator** generates only while it burns. In the power step
  (`08`), an incinerator whose store holds at least `burn_rate` of waste
  burns that much, which leaves its store, and its `generation` counts
  as any building's does; one that holds less burns nothing and
  generates nothing that tick. It burns whether or not its grid has a
  use for the power, and a flooded one burns nothing. It has a
  deployment and a program. In a tick it burns it makes smog (Q70;
  `11`), which is the price of this way of being rid of waste.
- **A purifier** passes water one way and cleans it. It has a
  deployment and a program, a small tank, and the attribute `pouring`,
  which its program sets with `pour(dir)` as a spout's does (`09`) and
  which is `None` when it is built. Its **outlet** is the tile beside
  it in that direction and its **inlet** the tile beside it opposite.

  A purifier's own tile is no water conductor (`09`, Networks): it
  joins nothing by standing beside it, and no aqueduct's span reaches
  it, so the pipe or building on its inlet and the one on its outlet
  are two networks unless something else joins them. It is still a
  conductor of power, and needs power by its `drain`.

  In the network step, a purifier whose `pouring` is a direction, and
  which is not dark, dry, flooded or clogged, does two things. In the
  service of the network its inlet tile is on, with the spouts and in
  its turn by entity id, it draws up to its `purify_rate`, or as much
  as its tank has room for if that is less; every grain of dirt in
  what it draws joins its store as waste, a thousandth of a unit a
  grain; and the water, clean, joins its tank. If its store has no
  room for all the dirt that draw would carry, it draws nothing and is
  clogged. And in the service of
  the network its outlet tile is on, it is a tank of that network: its
  tank gives as any tank does, and is never filled from that side. Its
  `network` is its outlet's. A purifier with no conductor on one side
  does nothing on that side.

  So water reaches what is in front of a purifier only through it, and
  clean; and a purifier nobody empties fills with waste, clogs, and
  passes nothing.

## The waste step

In step 7 of the tick (`06`), after regrowth and before the network
step, for each team in order and each of its buildings in ascending
entity id: what it makes and whether it is clogged (Making it, above),
then, for a composter, what it destroys. Nothing in it moves waste
between machines.

## What a program reads

A tile's record (`02`, `tile`) carries `waste`, the waste lying on it,
and `dirt`, the dirt in its water in units of waste, as the team sees
them or last saw them. A machine's record carries its load or its store
with `waste` among the kinds; a building's, `clogged` and `fouled`; and
one with a tank, `dirt`, in units of waste. `dump` has a row in the
`[game]` cost table and in `[power.cost]` (`02`, `08`).

## Data

`[waste]` in [data/world.toml](../data/world.toml) holds `grains`, how
finely dirt is counted; `damage`, what a bot on waste loses a tick;
`fouled_damage`; and `decay`, in grains. The bot's row in
[data/machines.toml](../data/machines.toml) holds its capacity and
`pick_rate` for `waste` and `dump_ticks`, and each model's row the
numbers the table above names. Every key is hash-affecting. The sim
refuses data in which `grains` is nothing.

## What this doc leaves open

- **Waste moved by anything but a bot**: a pipe or a belt for it.
- **Something back from compost.**
- **Waste that slides downhill**, or dirt that spreads through still
  water.
- **Dirty water that hurts a bot**, and waste that hurts a building it
  lies beside.
- **More makers.** Only a printing printer makes waste today, and every
  number here is a placeholder until the game is played.
- **A purifier with a need for water of its own.** Today's has none.
  One given a need could not meet it from its own tank once it was
  dry, since a stopped purifier's tank gives nothing (Dirty water in a
  network), and would wait on another supply at its outlet.
