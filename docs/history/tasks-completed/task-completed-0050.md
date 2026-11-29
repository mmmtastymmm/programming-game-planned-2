*Closed record — see [../README.md](../README.md). Not spec.*

# T50 — The starter library pipes water

`07`'s starter tree. A program each for `pump`, `tank` and `spout`,
the spout's pouring toward the lowest ground beside it; `jobs` lays
and takes up planned pipe as it does wire, and `act` gains the guarded
calls. The starter tests run a match in which a pump, pipe and a spout
are planned and built and a hollow fills.

Completed in `1faeb44`, the merge of #155; the task's own commit is
`4462c59`. `robots/pump.py` and `tank.py` only wait, as the charger's
does. `robots/spout.py` pours toward the lowest ground beside it, the
first of n, e, s, w among equals, looks again every twenty ticks and
shuts if no ground is beside it; it keeps pouring once a hollow is
full, and its header says how to stop it. `pipe_step` in `lib/jobs.py`
is `wire_step` over the pipe plans, with `try_pipe` and `try_unpipe`
in `lib/act.py`. Four tests in `crates/sim/tests/starter_water.rs`, on
a map of their own.

The work found a deadlock that was on `main` already: two bots could
each stand on the tile the other was dealt to dig, and since a tile
with a machine on it cannot be dug, both waited for ever. A few units
of load time either way hid it or showed it. `at_work` now also counts
a bot standing on a tile, so its owner leaves for other work and comes
back.
