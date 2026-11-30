*Closed record — see [../README.md](../README.md). Not spec.*

# T56 — Smog in `sim`

`11`. `[smog]` in `data/world.toml` with `decay`, `harm` and `damage`,
and `smog_rate` on a model, the incinerator's above zero. A tile's
`smog`, on every tile whatever its terrain, in a team's memory, the
tile's record, the snapshot and the hash. `burning` on a building, set
in the power step. The smog step in step 7 after the water step:
makers that worked, the spread by a fifth worked out from one state,
and the thinning; with clean air skipped, and the result the one a
walk of every tile gives. `smog.damage` to a bot on a tile at
`smog.harm` or more, in step 4. Tests: a burning incinerator's plume
growing to a steady size and no further; an incinerator with no fuel,
and one flooded, making none; a plume gone some ticks after its fuel
is; smog crossing rock and a cliff as it crosses ground; a tile at the
map's edge; a row of tiles that only settles; a bot at the level
losing health and one a part under it losing none, and a building
none; what a program reads; and the skipping step held to a walk of
every tile over random makers. The golden replay's incinerator makes a
plume, and the alive test says a bot was hurt in it or that none was.
`crates/replay/benches/scale.rs` says what the smog step costs.

Completed in `90a3542`, the merge of #168; the task's own commit is
`0f4e3a1`. `crates/sim/src/smog.rs` holds the step, with an index of
the tiles that hold smog so clean air costs nothing, and a test holds
its result to a walk of every tile under makers switching on and off.
The numbers are a decay of 2, harm at 60, damage of 0.1 and an
incinerator's rate of 120: one burning without pause stands in a plume
of about 49 tiles, harmful on its own tile and the eight round it; its
own tile is harmful after 4 ticks, nothing is harmful 5 ticks after it
stops, and nothing is left after 20. Twenty-five tests in
`crates/sim/tests/smog.rs`. The step costs about 0.015 ms a tick with
four incinerators and 0.09 with twenty, under half a percent of a
step, and `--smog` on the scaling benchmark reports it.

The golden replay's incinerator makes a plume from tick 571, and the
alive test walks it: two bots are hurt, seventeen bot-ticks in all.
Every hash moved, each tile and record hashing more; with the new
bytes left out the first 576 matched, tick 577 being the first a bot
is hurt.

Three readings of `11` came out of the build, and `11` now says each:
in whole numbers a steady plume is a short repeating cycle, not one
fixed state; two tiles never trade places along a row, but can on open
ground, where a tile gives to four and takes from several; and an
incinerator flooded by the same tick's water step still makes the smog
of the burn before it.
