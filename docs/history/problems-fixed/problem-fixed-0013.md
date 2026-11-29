*Closed record — see [../README.md](../README.md). Not spec.*

# P13 — The code lags Q69: no waste

Q69 ruled that buildings make waste, that bots haul it to a landfill,
a composter or an incinerator or dump it, that it hurts a bot on the
ground and turns water dirty, and that a purifier strains it out;
`10`, with `02`, `03`, `06`, `07`, `08` and `09`, stated it as current,
and when this entry opened none of it was built. From
[Q69](../questions-answered/question-answered-0069.md). The work was
[T52](../tasks-completed/task-completed-0052.md),
[T53](../tasks-completed/task-completed-0053.md),
[T54](../tasks-completed/task-completed-0054.md) and
[T55](../tasks-completed/task-completed-0055.md).

Fixed in `73d699a`, the merge of #163, which finished T55, the last of
the four: the starter library hauls waste and has a program for every
building. The sim had waste from T52 and dirty water from T53, and the
renderer drew both from T54.
