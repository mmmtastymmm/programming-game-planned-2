*Closed record — see [../README.md](../README.md). Not spec.*

# I24 — A `pick` whose source is emptied while it runs takes nothing and says nothing, and any team's depot is a source

Seen building T64. `pick` chooses its source when the action begins (`GameHost::action_pick`) and takes from that one source when it completes (`Effect::Pick` in `crates/sim/src/tick.rs`). If another bot empties the source in between, the action completes with nothing moved: `pick` returns `None`, there is no fault, and no other source beside the bot is tried, though the ticks, the charge and the sound are spent. A program cannot tell from the return value and has to compare its load. Q72 rules on the choice and on the fault before the action begins, and is silent on this.

Also in `action_pick`: an adjacent depot is a source whatever team it belongs to, so a bot beside a rival's depot takes its ore. `02`'s `pick` row says "an adjacent deposit or depot" and names no team. `pick("waste")` is ruled to take from any team's building (Q69); for ore and earth nothing says whether it is meant.

Triaged 2026-12-17. Both are as described, and neither is against
anything decided: `02` has the transfer made when the action completes,
of what is then there, and names no team for a deposit, a depot or a
site. `pick` and `drop` both return `None` whatever they moved, and
`drop` of ore reaches another team's depot and site as `pick` does its
depot. Whether either should is not decided.

## Outcome

- **Question:** [Q74](../questions-answered/question-answered-0074.md) — whether `pick` and `drop` of
  ore and earth reach another team's depot or site.
- **Question:** [Q75](../questions-answered/question-answered-0075.md) — what a program is told when
  a `pick` or a `drop` moves nothing.
