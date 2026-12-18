*Closed record — see [../README.md](../README.md). Not spec.*

# I26 — After a desync the driver still takes sets, a frame that will not decode leaves a socket half open, and handshake messages reach the driver mid-match

Seen building T62, each left alone. `Driver::receive` (`crates/render/src/driver.rs`) returns from the batch it is reading when it records a desync, and on the next frame goes on taking sets: one that is no duplicate and for a tick not yet run enters the log, after the match has stopped. In `crates/net/src/tcp.rs`, `reader` ends when a frame fails to decode, reports the peer lost and tells the other joiners, and does not shut the socket: that joiner goes on receiving while nothing reads what it sends, and its send blocks once the buffer fills. T62 shuts the socket for a message under another team's name and not for this. And a `Hello`, `Welcome` or `Refuse` a joiner sends once the match has begun is passed up to the host's driver, which ignores it.

Triaged 2026-12-17. All three hold, as read. The first is against
`06`: a desync stops the match (Q38) and the log holds what every peer
applied, and a set taken after the desync is in the log and was applied
by nobody. The other two are no rule's: a joiner left half connected,
and messages of the handshake passed up after it.

## Outcome

- **Problem:** [P22](../../PROBLEMS.md) — after a desync the driver
  still takes sets into the log.
- **Task:** [T66](../../TASKS.md) — the fix, with the socket and the
  handshake messages.
