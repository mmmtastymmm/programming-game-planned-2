*Closed record — see [../README.md](../README.md). Not spec.*

# T61 — `plans(kind)` checks its kind first

[P17](../problems-fixed/problem-fixed-0017.md). A `kind` that is none of the six raises
`ValueError` whether or not the team holds a plan. A test with no plan
on the map and one with.

Completed in `395af72`, the merge of #176; the task's own commit
is `ad1d92e`. The kind is checked once, before the walk of
the map. Three tests in `crates/sim/tests/power.rs`; the one with no
plan on the map failed before. The golden replay did not move.
