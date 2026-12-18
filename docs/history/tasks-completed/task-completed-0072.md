*Closed record — see [../README.md](../README.md). Not spec.*

# T72 — `pick` and `drop` return what they moved

Q75, and [P25](../problems-fixed/problem-fixed-0025.md); with tests for Q74. `pick(kind)` and
`drop(kind)` return the amount moved when the action completed, a
`num`, for waste as for ore and earth: nothing where the source was
emptied or the store filled while the action ran. The help for both
says so, and gives the return as a `num`. The starter library's
`try_pick` and `try_drop` say whether anything moved. Tests: each
returning what it moved, a part where the source held less than the
rate, and nothing where it was emptied or filled meanwhile; and, for
Q74, a `pick` from a rival's depot and a `drop` into a rival's depot
and a rival's site. If a replay hash moves, the change says which
program reads the value.

Completed in `ce7d1c8`, the merge of #189; the task's own commit
is `5ccedef`. `Sim::finish` returns the amount moved from a `pick` and
a `drop`, zero included; what is a `ValueError` before the action
begins is as it was. The help for both gives the return as a `num`
and agrees with its row in `02`. The starter library's `try_pick` and
`try_drop` say whether anything moved; their nine callers, all in
`lib/jobs.py`, wait a tick and look again on `False`, as they did for
a call refused. Ten tests of what each returns, for ore and for
waste, each failing before; the starter's two calls; and three that
hold Q74, which passed before.

The golden replay moved: 215 of its 590 ticks, the first tick 50 and
the last 589. No program of the fixture reads the value. The amount
returned sits on the caller's stack from the step that completes the
action until the program's next slice discards it, and the stack is in
the state hash, so a tick differs when an amount sits there at its end
where `None` sat; every other tick is what it was, tick 590 among
them.

Beyond the ruling, and in the inbox to be ruled on: a `pick` or a
`drop` that a bonk ends returns nothing moved, a `num`, where every
other bonked action returns `None`. Q75 does not say what a bonked
one returns, and `None` there would fault a program that compares the
amount. `02` and `03` do not say it yet.

Also in the inbox: one starter test now passes with nothing to spare,
and `drop`'s row in `02` does not say that carrying none of the kind
is a `ValueError`.
