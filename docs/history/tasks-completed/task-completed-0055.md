*Closed record — see [../README.md](../README.md). Not spec.*

# T55 — The starter library hauls waste

`07`'s starter tree. A program for the `incinerator` and the
`purifier`, the purifier's facing away from the pump it is fed by; `jobs` gains a waste step that empties the team's
buildings that make waste, the fullest first, into the nearest
building that keeps it, and `act` the guarded calls; a bot crossing
waste takes the way round where there is one. The starter tests run a
match in which a printer would clog and does not.

Completed in `73d699a`, the merge of #163; the task's own commit is
`8106a2a`. `jobs.waste_step` runs after a bot has saved itself and
recharged and before it builds: it empties the team's printers and
purifiers once they are half full, the fullest first, a bot or two to
each, into the nearest landfill, composter or incinerator with room.
Since the user ruled that waste goes into any building with room, a
careless `drop` would refill the printer just emptied, so a bot picks
and drops only from a tile where the engine's own choice is the
building it means. With no keeper that has room it carries the load
to a tip three to six tiles from the base, on open ground clear of
deposits, buildings, water and plans, and dumps there, on one heap.
`nav` steps round a tile that holds waste where there is a way.
`robots/incinerator.py` only waits; `robots/purifier.py` faces away
from the team's nearest pump. Ten tests in
`crates/sim/tests/starter_waste.rs`, the purifier's in
`starter_water.rs`; on the first map both teams run 800 ticks with
nothing clogged.

What it cost: the scaling benchmark's step a fifth to a third dearer,
half of it the look before each step and half the waste check; a
stride boundary spending 196 of a tick's 200 units where it spent
186, so the pace test has no slack; and the starter's planned channel
dug by tick 615 where it was 254, the bot holding the earth being
drafted to haul first. Left as it is: waste already on the ground is
not picked up again, even after a landfill is built.
