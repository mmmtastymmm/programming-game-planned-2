*Closed record — see [../README.md](../README.md). Not spec.*

# P21 — The code lags Q73: a building with no need is watered only in its network's needs pass

Q73 ruled that a building that is not flooded and has no need is
watered as the network step begins, and `09` states it as current. The
sim still sets `watered` only as each network's needs are met, so a
purifier in the tick after a flood passes water or does not by which
of its networks is served first.

From [Q73](../questions-answered/question-answered-0073.md). The work was
[T65](../tasks-completed/task-completed-0065.md).

Fixed in `7c33f2f`, the merge of #178.
