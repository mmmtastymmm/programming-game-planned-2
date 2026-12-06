*Closed record — see [../README.md](../README.md). Not spec.*

# T64 — `pick` passes over a source that holds none

Q72, and [P20](../problems-fixed/problem-fixed-0020.md). `pick(kind)` chooses among the adjacent
deposits that hold some of the kind, and with none among the adjacent
depots that do, in the order it has; a `ValueError` where none holds
any or the bot has no room. Tests: an empty deposit beside a stocked
depot, an empty depot of lower id beside a stocked one, a deposit and
a depot both stocked still taking from the deposit, and nothing
stocked still a fault before the action begins.

Completed in `bf8970b`, the merge of #177; the task's own commit
is `a6ec112`. `action_pick` keeps only the adjacent deposits
and depots that hold some of the kind, in the order it had. Six tests
in `crates/sim/tests/machines.rs`, three failing before. The starter
programs are unchanged and their tests pass. The golden replay did not
move: no bot in it picks beside an empty source with a stocked one in
reach.

Left as they are: a source emptied while the action runs gives nothing
when it completes and no other is tried, and `pick` takes from a
depot of any team.
