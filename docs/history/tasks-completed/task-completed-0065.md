*Closed record — see [../README.md](../README.md). Not spec.*

# T65 — A building with no need is watered as the network step begins

Q73, and [P21](../problems-fixed/problem-fixed-0021.md). In the network step, after the pumps find
their sources and before any network is served, every building of the
team that is not flooded and has no need is watered. Tests: a purifier
unflooded passing water in that tick with its inlet's network the
lower label and with its outlet's; a building older than the purifier
drawing from its tank in that tick's needs pass; and a building with a
need, unflooded, still as its network's needs leave it.

Completed in `7c33f2f`, the merge of #178; the task's own commit
is `a23cb27`. One walk of the team's buildings, after the
pumps find their sources and before any network is served, waters each
that is not flooded and has no need; it takes in what was a rule of
its own for a purifier with no network at its outlet. Four tests in
`crates/sim/tests/dirty.rs` and one beside the step, two failing
before. The golden replay did not move.

As ruled, the step is where it begins: in the tick a building
unfloods, its program, the power step and the waste step have already
run and saw it dry.
