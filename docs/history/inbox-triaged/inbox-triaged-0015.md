*Closed record — see [../README.md](../README.md). Not spec.*

# I15 — A paused networked match deadlocks when a player submits a command, and `advance` runs past a buffered desync

In `crates/render/src/driver.rs` (`Driver::advance`), when `self.speed == 0`, `(self.tick + 1..=target).all(|t| self.ready(t))` short-circuits at `tick + 1` while waiting for a remote peer's set. With `delay = 3` (`data/net.toml`), the submitting peer only flushes an empty set for `tick + 1` and never sends `target` (which carries `SetSpeed` or another command). The remote peer receives an empty set, sees `next_tick_with_a_player_command == None`, returns early, and never sends its own `tick + 1` set, causing a permanent stall. Flushing local sets through `target` before checking `have_all_sets` avoids the deadlock.

Also in `Driver::advance`, both the paused `while self.tick < target` loop and the running catch-up loop check `self.ended` but not `self.desync`, so if a peer's mismatching hash was already buffered in `peer_hashes`, `run_tick()` detects the desync and the loop still steps additional ticks.

Triaged 2026-12-05. Both halves hold. The stall was reproduced with
two peers over a loopback: paused at tick 32, one submitted a command
agreed for tick 35, and after two hundred frames both still stood at
tick 32, each waiting for a set the other never sends. The second half
is as read: neither loop of `advance` looks at `desync` between ticks.
`06` has a paused driver reach a player's command (Q32) and a desync
stop the match (Q38), so this is code that lags a ruling.

## Outcome

- **Problem:** [P15](../../PROBLEMS.md) — a paused match between peers
  cannot reach a command, and the driver steps on after a desync.
- **Task:** [T59](../../TASKS.md) — the fix, with a two-peer test of
  each.
