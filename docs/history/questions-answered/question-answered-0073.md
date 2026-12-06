*Closed record — see [../README.md](../README.md). Not spec.*

# Q73 — When does a building that has just unflooded count as watered again?

## Ruling

*Ruling (2026-12-05):* **as the network step begins. Before any network
is served, every building of the team that is not flooded and has no
need for water is watered; only a building with a need waits on its
own network's needs.** It amends [Q67](question-answered-0067.md),
which set `watered` in each network's needs pass alone, and
[Q69](question-answered-0069.md), whose purifier that left a tick
behind.

### The rule

It is the sim's and is hash-affecting. In the network step, after the
networks are traced and the pumps have found their sources, and before
the first network is served: each building of the team that is not
flooded and whose need for water this tick is nothing is watered,
whether it is on a network or on none. Serving a network then finds
the same for it, so nothing else of the step changes. A flooded
building is dry without being tried, as before; a building with a need
is watered or dry as its network's needs pass leaves it, as before.

### Consequences

- **A purifier that has just unflooded passes water that tick**,
  whichever of its two networks has the lower label.
- **A building older than a purifier draws from its tank** in the
  needs pass of the tick it unfloods, as a younger one already did.
- **A building with a need still waits a tick's turn.** One that has
  just unflooded is dry to whatever asks before its own network's
  needs pass; nothing asks that of any model there is today.
- **It moves replay hashes only where a building unfloods.**

## Outcome

- **Docs:** [09-water.md](../../09-water.md) — a Decided entry, and a
  step of The network step.
  [00-overview.md](../../00-overview.md) — the Decided listing.
  [QUESTIONS.md](../../QUESTIONS.md) — the status block.
- **Problem:** [P21](../../PROBLEMS.md) — the code still sets
  `watered` in the needs pass alone.
- **Task:** [T65](../../TASKS.md) — the step as ruled.

## Worksheet

The argument, not the conclusion — options weighed, paths not taken.
Cite the ruling above; open this half only to recover *why*.

### The question as asked

`09` sets `watered` in a network's needs pass, to hold until the next,
has a flooded building dry without being tried, and serves the
networks in ascending label. So in the tick after a building unfloods
it is still dry to everything that asks before its own network's needs
pass has tried it. For a purifier, which stands on the network at its
outlet and draws in the service of the one at its inlet, that makes
the order matter: with the inlet's network served first it passes no
water that tick, and with the outlet's first it does; and in the
outlet's own needs pass a building older than the purifier finds its
tank shut where a younger one finds it open (I19). Every peer computes
the same, so nothing desyncs. The question is whether that tick's
delay, and its turning on a label and an entity id, is the rule, or
whether a building is judged before any network is served.

| Question | Option | What it costs |
|---|---|---|
| a building just unflooded | Dry until its network's needs pass *(Q67)* | A purifier's first tick back turns on a label and an entity id. |
| a building just unflooded | **Watered as the step begins, if it has no need** *(chosen)* | One walk of the team's buildings a step; a building with a need still waits. |
| a building just unflooded | Every network's needs met before any spout pours | The order water is drawn in changes for every team with two networks, to mend one tick. |

### How the answer took its shape

I19 found it reading the network step: nothing desynced, since every
peer serves the networks in one order, but what a purifier did in the
tick after a flood turned on which of its networks had the lower
label. The writer's leaning was to judge a building with no need
before any network is served, and the user took it in a word.
