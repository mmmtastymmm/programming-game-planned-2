*Closed record — see [../README.md](../README.md). Not spec.*

# P17 — `plans(kind)` takes a kind that is none while the team holds no plan

`02` gives `plans` six kinds. A `kind` that is none of them is a
`ValueError` only once the team holds some plan on the map, and an
empty list until then, since the kind is checked inside the walk of the
tiles that hold plans (I18).

From [I18](../inbox-triaged/inbox-triaged-0018.md). The work was
[T61](../tasks-completed/task-completed-0061.md).

Fixed in `395af72`, the merge of #176.
