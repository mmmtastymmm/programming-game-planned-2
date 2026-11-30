# 11 — Air

Smog: what puts it in the air, how it spreads and thins, and what it
does to a bot standing in it. This doc is what the air half of
`crates/sim` is built from, and it is normative: two implementers
reading it must produce the same tick-by-tick behavior (design-invariant
DI7). The machines themselves are [02-machines](02-machines.md)'s, the
incinerator's burning is [10-waste](10-waste.md)'s and
[08-power](08-power.md)'s, and how smog is shown is
[07-interface](07-interface.md)'s.

## Decided

- **Buildings foul the air, and smog spreads, thins and hurts a bot
  (Q70, amending Q21, Q62 and Q69).** Every building model has a figure
  in data for the **smog** it makes a tick, which may be nothing; to
  begin with only an incinerator makes any, and only in a tick it burns.
  Smog is an amount on a tile, every tile alike: rock holds it as
  ground does, and height does nothing to it. Each tick a tile gives
  some to every tile beside it that holds less, and every tile loses a
  little, so a source that keeps going stands in a plume of a steady
  size, and a plume whose source has stopped thins and is gone. A bot on
  a tile whose smog has reached a level in data loses a little health
  each tick; smog does nothing else, to a bot or to a building, and
  nothing clears it but time. A tile's record carries it, and the map
  has a view that shows it (`07`).

## Smog on a tile

A tile's `smog` is a whole number, zero or more, with no limit. Every
tile holds it, whatever its terrain and its height; water, waste and
what stands on the tile make no difference to it, and it makes none to
them. It blocks no sight and no movement.

## Making it

Every model has a `smog_rate` in data, the smog it makes in a tick,
zero where its row says nothing. In the smog step (below), each building
in ascending entity id adds its model's `smog_rate` to the smog of its
own tile, if it **worked** this tick:

- a building whose model has a `burn_rate` (`10`) worked if it burned
  in this tick's power step, which its `burning` attribute says, even
  if this tick's water step has since flooded it;
- any other building worked unless it is dark (`08`), dry (`09`),
  clogged (`10`) or flooded.

Data starts with one maker, the incinerator, so smog is the price of
burning waste for power, and a landfill and a composter are the ways to
be rid of waste that make none.

`burning` is an attribute of every building (`02`): whether it burned
waste in the last power step. It is `False` on a model with no
`burn_rate`.

## The smog step

In step 7 of the tick (`06`), after the water step, three things in
order:

1. **The makers add theirs** (above).
2. **Smog spreads.** Every tile gives each of the four tiles beside it
   that holds less smog than it does a fifth of the difference between
   them, rounded down. Every gift is worked out from the smog as this
   step 2 began, and all are applied together. Nothing leaves the map:
   a tile at its edge has fewer tiles beside it and gives to those.
3. **Smog thins.** Every tile that holds smog loses `smog.decay` in
   data, or all it holds if that is less.

What the rules add up to:

- **A fifth cannot swing far.** A tile gives no more than a fifth of a
  difference to any one neighbour, so along a row of tiles two never
  trade places. On open ground a tile gives to four and may take from
  several, so a thin tile between two thick ones can end a tick above
  them; that is the rule, and an implementation keeps it.
- **A steady plume repeats.** In whole numbers a source that keeps
  going does not reach one fixed state: its plume settles into a short
  cycle of states, the same size throughout.
- **A plume has an edge.** Tiles less than five apart exchange nothing,
  and every tile loses `decay` a tick, so a source of a given rate
  feeds a plume of a given size and no more: across the whole plume,
  what thins in a tick is what the source makes in one.
- **It goes when the source does.** With nothing made, every tile of a
  plume loses `decay` a tick until none is left.

An implementation must leave the state these steps leave, however it
finds it. A tile with no smog and none beside it does nothing, so clean
air need cost nothing.

## What it does

In step 4 of every tick (`06`), each bot standing on a tile whose
`smog` is at least `smog.harm` in data loses `smog.damage`, with that
step's other damage. Thinner smog than that does nothing, and no smog
does anything to a building.

## What a program reads

A tile's record (`02`, `tile`) carries `smog`, as the team sees it or
last saw it on a remembered tile (Q21). A building's record carries
`burning`.

## Data

`[smog]` in [data/world.toml](../data/world.toml) holds `decay`, `harm`
and `damage`. Each model's row in
[data/machines.toml](../data/machines.toml) holds its `smog_rate`. Every
key is hash-affecting. The sim refuses data in which `decay` is nothing,
since smog would then never clear.

## What this doc leaves open

- **Ground that shapes it**: rock that stops smog, smog that pools in a
  hollow or clears from a height, and wind.
- **More that it does**: smog that hides what is in it, dims a solar
  panel, or harms a building.
- **Something that clears it**: a scrubber, rain, or trees.
- **More makers.** Only a burning incinerator makes smog today, and
  every number here is a placeholder until the game is played.
