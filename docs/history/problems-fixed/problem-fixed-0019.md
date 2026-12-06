*Closed record — see [../README.md](../README.md). Not spec.*

# P19 — The state hash writes an action's effect as its debug text

`06` gives the state hash one canonical encoding: every `num` its
i128, every `str` its bytes with their length, every collection its
elements in order. An action in progress goes in as the text `Debug`
prints for its effect, which no release of the language promises to
keep and which renaming a field changes, so a hash can move with no
rule changed (I22).

From [I22](../inbox-triaged/inbox-triaged-0022.md). The work was
[T63](../tasks-completed/task-completed-0063.md).

Fixed in `cd4961f`, the merge of #180.
