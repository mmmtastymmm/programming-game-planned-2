*Closed record — see [../README.md](../README.md). Not spec.*

# I29 — The paused path between peers is tested with two peers and nothing else

Seen building T59. Its tests use the loopback pair. Not tested: three or more peers, and a host with a scripted team beside a joiner; for the second it was only reasoned that the peers converge.

Triaged 2026-12-17. It holds: the loopback is a pair, so nothing
with a third peer or a scripted team beside a joiner has been run
paused. T68 changes how a pause lands, so its tests are where the gap
is closed.

## Outcome

- **Task:** [T68](../../TASKS.md) — its tests run three peers, and a
  host with a scripted team beside a joiner.
