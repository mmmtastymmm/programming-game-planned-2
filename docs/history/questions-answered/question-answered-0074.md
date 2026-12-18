*Closed record — see [../README.md](../README.md). Not spec.*

# Q74 — Do `pick` and `drop` of ore and earth reach another team's depot or site?

## Ruling

*Ruling (2026-12-18):* **yes, as it stands. `pick` takes ore and earth
from an adjacent depot of any team, and `drop` puts them into an
adjacent depot or site of any team.** It is what the sim did; `02`
named no team and now says so.

### The rule

No rule changes and no replay hash moves. A deposit is nobody's. A
depot is a source for `pick`, and a depot or a site is a place for
`drop`, whatever team it is of, chosen with the others beside the bot
by the order `02` gives (Q72 for `pick`). A printer takes no ore from
anyone (Q23). Waste crosses teams by Q69's rule, unchanged.

### Consequences

- **A depot can be raided.** A rival's bot beside it takes its ore a
  `pick` at a time; nothing defends a depot but the team's own bots.
- **A site can be built for a rival**, or a rival's depot filled. It
  costs the giver its ore.
- **A printer is still the one thing that defends itself** (Q30), and
  the one building ore cannot be dropped into.

## Outcome

- **Docs:** [02-machines/actions.md](../../02-machines/actions.md) —
  the `pick` and `drop` rows.
  [02-machines/decided.md](../../02-machines/decided.md) — a Decided
  entry.
- **Task:** [T72](../../TASKS.md) — tests that hold it, with Q75's
  work, since none does today.

## Worksheet

The argument, not the conclusion — options weighed, paths not taken.
Cite the ruling above; open this half only to recover *why*.

### The question as asked

`02` has `pick` take from an adjacent deposit or depot and `drop` put
into the adjacent building or site with the most room, and names no
team for either; the sim takes that as any team's. So a bot beside a
rival's depot takes its ore, and one beside a rival's site can fill it
(I24). Waste is ruled to go either way across teams (Q69). The question
is whether ore and earth do: whether a depot may be raided, and whether
a team may be given ore, or its site built for it. A printer defends
itself against a rival's bot beside it (Q30) and a depot does not.

| Question | Option | What it costs |
|---|---|---|
| another team's depot or site | **Reached, as now** *(chosen)* | A depot wants guarding; nothing to build. |
| another team's depot or site | The bot's own team's only | A rule and a replay hash changed to remove something to fight over; waste would cross teams and ore would not. |
| another team's depot or site | Reached by `pick`, not by `drop` | Two rules where there was one, to forbid a gift. |

### How the answer took its shape

I24 found it reading `action_pick` for T64: the sim took "a depot" as
any team's and `02` did not say. The writer's leaning was to keep it
and say so, since it gives a team something to raid and to defend, and
the user agreed.
