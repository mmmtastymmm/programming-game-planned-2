*Closed record — see [../README.md](../README.md). Not spec.*

# Q75 — What is a program told when a `pick` or a `drop` moves nothing?

## Ruling

*Ruling (2026-12-18):* **the amount it moved. `pick` and `drop` each
return a `num`, what was taken or put when the action completed, which
is nothing where the source was emptied or the store filled while it
ran.** It amends [Q22](question-answered-0022.md), under which both
returned `None`.

### The rule

It is the sim's and is hash-affecting. `pick(kind)` returns the amount
of `kind` the bot took when the action completed:
`min(pick_rate, what the source then holds, the bot's free capacity)`.
`drop(kind)` returns the amount it put:
`min(load, the room the store then has)`. Either is zero where nothing
moved. For waste as for ore and earth. No fault is raised when nothing
moved, and no second source or store is tried: the choice was made as
the action began (Q72). What is a `ValueError` before the action begins
is as it was.

### Consequences

- **A program reads one value** to know whether its pick or drop did
  anything, where it had to read its load before and after.
- **A program that ignores the value is unchanged.**
- **The ticks, the charge and the sound are still spent** on an action
  that moves nothing.

## Outcome

- **Docs:** [02-machines/actions.md](../../02-machines/actions.md) —
  the `pick` and `drop` rows.
  [02-machines/decided.md](../../02-machines/decided.md) — a Decided
  entry.
- **Problem:** [P25](../../PROBLEMS.md) — the code still returns
  `None` from both.
- **Task:** [T72](../../TASKS.md) — the two as ruled.

## Worksheet

The argument, not the conclusion — options weighed, paths not taken.
Cite the ruling above; open this half only to recover *why*.

### The question as asked

A `pick` chooses its source as it begins and takes what the source
holds when it completes; a `drop` likewise. If another bot empties the
source, or fills the store, in between, the action completes having
moved nothing: it returns `None`, as it always does, and raises
nothing, with its ticks, its charge and its sound spent (I24). A
program can tell only by reading its load before and after. The
question is whether the action should say: by returning the amount it
moved, in place of `None`; by trying another source at completion; or
not at all.

| Question | Option | What it costs |
|---|---|---|
| an action that moved nothing | Says nothing *(Q22)* | A program compares its load before and after, or does not notice. |
| an action that moved nothing | **Returns the amount moved** *(chosen)* | A return value where there was none; every replay in which a program reads it moves. |
| an action that moved nothing | Tries another source as it completes | A second rule for which source, at a moment the program did not choose. |
| an action that moved nothing | Raises as it completes | A fault for something that is no error of the program's, in the middle of its flow. |

### How the answer took its shape

I24 found it building T64, where a test emptied a depot under a bot in
the middle of its `pick`: the action completed, returned `None` and
moved nothing. The writer's leaning was to return the amount from both,
and the user agreed.
