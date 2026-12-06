*Closed record — see [../README.md](../README.md). Not spec.*

# T60 — `build` refuses a tile that is not buildable before it begins

[P16](../problems-fixed/problem-fixed-0016.md). `build(model, x, y)` raises `ValueError` before it
begins on a tile with a spring, a sink or standing water, as it does
on a deposit or waste; one test of what makes a tile buildable for
`build`, `build_nearest` and the action's completion, so the three
cannot differ again. A tile that floods while the action runs still
ends with nothing placed, and where a plan has the bot take a building
down first, the building is not removed unless the new one can stand.
Tests: each of the three refused at the call, with no sound and no
action begun; and a planned tile whose building stands in a flood
keeping its building.

Completed in `95f5be1`, the merge of #175; the task's own commit
is `8d91491`. `World::takes_site` is the one test `build`,
`build_nearest` and the action's completion all make: the tile
buildable and unoccupied, but for the building its plan has the bot
take down. A spring, a sink and a wet tile are refused at the call,
and a building is no longer taken down unless the site can stand, so a
tile that floods while the action runs keeps its building. Seven tests
in `crates/sim/tests/build.rs`, six failing before. The golden replay
did not move.

One case the task did not foresee, which the user ruled on: a building
that holds waste would spill it on its tile as it left and leave the
tile not buildable, so `build` on it is refused until it is emptied.
`02`'s `build` row says so.

Left as it is: `data/language/docs.toml`'s help for `build` still
gives the old conditions.
