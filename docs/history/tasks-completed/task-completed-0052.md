*Closed record — see [../README.md](../README.md). Not spec.*

# T52 — Waste in `sim`: the resource, clogging, hauling, the ground, and three of its buildings

`10` but for dirty water. `waste` as a third resource kind, with a
bot's capacity and `pick_rate` for it. `waste_rate` and `print_waste`
on a model and a store for waste on the printer; the waste step in
step 7, before the network step: what each building would make, and
`clogged`, a building stopped as a dark one is, a print held and none
begun. `pick` and `drop` for waste by `10`'s rule, and `dump` with its
ticks, cycle cost and charge cost. A tile's `waste`: seen and
remembered, not buildable, and `waste.damage` to a bot standing on it,
in step 4. A building that leaves the world spilling its store's
waste. The models `landfill`, `composter` and `incinerator`, with a
deployment for the last; `compost_rate`; and `burn_rate`, with an
incinerator's generation counted in the power step only in a tick it
burns. Every new attribute in the record, the snapshot and the hash.
Tests: a printing printer filling and clogging, and one that is idle,
dark or dry making nothing; a clogged printer's print held and resumed
when a bot empties it; `pick` from a building and from the ground, and
`drop` into any building with room, a rival's printer among them; a
dump onto ground, onto the bot's own tile, and refused onto a building
and onto rock; a bot crossing waste losing health each tick and one
beside it losing none; nothing built on waste; a dead and a
deconstructed building spilling; a composter emptying; an incinerator
generating with fuel and not without, and a grid lit by one. The
golden replay gains a printer that clogs and is emptied, a landfill
and a dump.

Completed in `6d67758`, the merge of #160; the task's own commit is
`ef94a55`. It stands on a foundation merged first, `f2243b5` (#159):
the resource, the four models and their rows, every new field in the
record, the snapshot and the hash, a waste step that did nothing and
a `dump` that only refused, with no behaviour, so that this task, T53
and T54 could be built side by side. With the new hashed bytes left
out, that foundation matched the old golden fixture hash for hash.

The waste step is `crates/sim/src/waste.rs`. A clogged building is
stopped wherever a dark one is, `print_step` among them. `pick` and
`drop` take waste out of and into any building with a store for it,
any team's, a printer included, as the user ruled when shown the
draft; `dump` is checked again as it completes. A building leaving
the world spills its store's waste. An incinerator burns in the power
step's first pass and generates only in a tick it burned. Twenty-one
tests in `crates/sim/tests/waste.rs`, and forty-six mutations of the
rules tried by hand against them, all caught.

Readings the build made: a composter and an incinerator are stopped
only by a flood, as `10` names nothing else; a dump may land on a
deposit, in water or under a bot; a dead bot's load of waste is lost,
`10` speaking of buildings; and the waste step that finds room again
makes that tick's waste though the print was held through it.

Nothing hauled waste when this merged, so a printer printing without
pause clogged at tick 501; T55 was started at once for that.

The golden replay's part came after, in `a7c5234`, merged as #164 once
T53 was in: the scenario gained a printer that clogs and is emptied, a
landfill, an incinerator fed and burning, a dump with a bot hurt
crossing it, a fouled channel and a purifier that turns itself, each
asserted. It runs 590 ticks where it ran 540, since the waste a clog
needs does not exist before about tick 556; its first 488 hashes are
what they were. A building fouled by dirty water is not in it: on
today's numbers a printer's well covers its whole need and nothing
else drinks.
