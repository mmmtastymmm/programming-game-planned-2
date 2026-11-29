*Closed record — see [../README.md](../README.md). Not spec.*

# P12 — The code lags Q67: no water network

Q67 ruled that a team's buildings pipe water — networks served oldest
first, dry buildings, pumps, tanks, spouts, pipes and aqueducts — and
`09`, with `02`, `03`, `06`, `07` and `08`, stated it as current, and
when this entry opened none of it was built: no model, no pipe, no
network step, nothing drawn, and nothing in the starter library. From
[Q67](../questions-answered/question-answered-0067.md). The work was
[T48](../tasks-completed/task-completed-0048.md),
[T49](../tasks-completed/task-completed-0049.md) and
[T50](../tasks-completed/task-completed-0050.md).

Fixed in `1faeb44`, the merge of #155, which finished T50, the last of
the three: the starter library has a program for a pump, a tank and a
spout and lays planned pipe. The sim had the network from T48 and the
renderer from T49, merged just before as `0e5b9c1`.
