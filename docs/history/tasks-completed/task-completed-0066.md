*Closed record — see [../README.md](../README.md). Not spec.*

# T66 — The driver takes nothing after a desync, and the host's reader ends cleanly

[P22](../problems-fixed/problem-fixed-0022.md). `Driver::receive` takes no set once a desync is
recorded: what arrives after is dropped, and the log and the replay
saved are as they stood at the desync. In `crates/net`'s reader, a
frame that will not decode shuts the socket as a message under another
team's name does (T62), so the joiner hears of it; and on the host a
message of the handshake that arrives once the match has begun is
dropped, not passed up. Tests: a set for a tick not yet run, sent after
a desync, leaving the log and the replay unchanged; a joiner sending a
frame that will not decode finding its socket shut and the others told
it is lost; and a `Hello` sent mid-match reaching no driver.

Completed in `cca3525`, the merge of #187; the task's own commit
is `76fe56e`. `Driver::receive` takes no set once a desync is
recorded, in that frame's batch or any later; a hash is still compared
and a peer leaving still heeded, which change neither the log nor the
replay. A refused set no longer ends the reading of its batch, which
had thrown away a goodbye that came with it. The host's reader shuts
the socket on a frame that will not decode, and a message of the
handshake a joiner sends mid-match goes to nobody. Four tests, each
failing before. No replay hash moved. It was merged with T67 and T68,
on top of T68's change to how a pause lands.

Left as they are, and in the inbox: the player's own `submit` still
takes a command after a desync or after the match has ended, `receive`
still takes sets after the match has ended, and a joiner's reader
still passes a message of the handshake up to its driver.
