*Closed record — see [../README.md](../README.md). Not spec.*

# Q72 — Should `pick` pass over a deposit or a depot that holds none of the kind?

## Ruling

*Ruling (2026-12-05):* **yes. `pick(kind)` chooses among the adjacent
deposits and depots that hold some of the kind, and is a `ValueError`
only where none does or the bot has no room.** It amends
[Q22](question-answered-0022.md), whose `pick` took the nearest
source whatever it held.

### The rule

It is the sim's and is hash-affecting. Of the deposits adjacent to the
bot that hold some of `kind`, the nearest by squared distance, ties by
lower `x` then `y`; with none, of the adjacent depots that hold some,
the lower `id`. Deposits still come before depots. The amount is as it
was, `min(pick_rate, available, free capacity)`. With no source that
holds any, or no free capacity for the kind, the call is a `ValueError`
before it begins. `pick("waste")` is unchanged: it already chose among
what holds some (Q69).

### Consequences

- **A mined-out deposit no longer blocks a depot beside it**, nor an
  empty depot a stocked one.
- **The fault means there is nothing to take**, or nowhere to put it,
  which is what a program that catches it assumes.
- **A deposit is still preferred to a depot** while it holds anything,
  so a bot beside both mines before it draws down the team's store.

## Outcome

- **Docs:** [02-machines/actions.md](../../02-machines/actions.md) —
  the `pick` row.
  [02-machines/decided.md](../../02-machines/decided.md) — a Decided
  entry. [00-overview.md](../../00-overview.md) — the Decided listing.
  [QUESTIONS.md](../../QUESTIONS.md) — the status block.
- **Problem:** [P20](../../PROBLEMS.md) — the code still takes the
  nearest source whatever it holds.
- **Task:** [T64](../../TASKS.md) — `pick` as ruled.

## Worksheet

The argument, not the conclusion — options weighed, paths not taken.
Cite the ruling above; open this half only to recover *why*.

### The question as asked

`02` has `pick(kind)` take from the nearest adjacent deposit, and from
a depot only where no deposit is adjacent, and makes a result of
nothing a `ValueError`. So a bot beside a deposit that is mined out
and a depot that is full takes nothing and faults, and so does one
beside two depots when the older is empty (I17). `pick("waste")`
already looks only at what holds some. The question is whether `pick`
of any kind should choose among the sources that hold the kind, by the
order it has now, and fault only when none does. It changes what a
program's `pick` does, and so every replay hash of a match where it
matters.

| Question | Option | What it costs |
|---|---|---|
| a source that holds none | Still chosen, and the call faults *(Q22)* | A bot beside an empty deposit and a full depot takes nothing; a program must walk away to try the other. |
| a source that holds none | **Passed over** *(chosen)* | One more test a source; every replay where it matters moves. |
| a source that holds none | Depots before deposits when a deposit is low | A second rule, and a team's store drained while ore still stands in the ground. |

### How the answer took its shape

I17 found it reading `action_pick`: the code did what `02` said, and
what `02` said faulted a bot with ore within reach. The writer's
leaning was to go as waste already went, and the user took it in a
word.
