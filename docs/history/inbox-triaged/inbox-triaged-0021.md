*Closed record — see [../README.md](../README.md). Not spec.*

# I21 — `Driver::receive` accepts duplicate or past-tick sets, and the TCP relay does not check the sender against the socket's team

In `crates/render/src/driver.rs` (`Driver::receive`), incoming `Message::Set` messages are passed to `CommandLog::submit_set` without rejecting duplicates for an already-received `(sender, tick)` or sets for `tick <= self.tick`, which appends duplicate commands to `by_tick` and corrupts saved replays.

In `crates/net/src/tcp.rs` (`reader`), the host relays any `Message` without checking that `m.sender()` matches the `team` assigned to that socket.

Triaged 2026-12-05. Both hold, as read. `06` has a tick's set from a
sender be every command of that sender with that tick, and the log
hold every command every peer applied and no other; `receive` hands a
second set for a tick, and a set for a tick already run, to the log
all the same, and a replay saved from that log holds commands no peer
applied. The host's relay passing on a message under any sender's
name is the same trust given a second way. No honest peer sends
either, so nothing a match between honest peers does is wrong.

## Outcome

- **Problem:** [P18](../../PROBLEMS.md) — a peer's set is taken twice,
  or for a tick already run, and the host relays a message under any
  sender's name.
- **Task:** [T62](../../TASKS.md) — the fix.
