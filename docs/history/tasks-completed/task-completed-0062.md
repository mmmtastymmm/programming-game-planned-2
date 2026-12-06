*Closed record — see [../README.md](../README.md). Not spec.*

# T62 — A peer refuses a set it should not have been sent, and the host relays only what a joiner says as itself

[P18](../problems-fixed/problem-fixed-0018.md). `Driver::receive` takes a sender's set for a tick
once: a second set for that tick, or a set for a tick this peer has
already run, is refused as a set it cannot validate is, a desync that
names the sender and the tick, and nothing of it enters the log. The
host's reader drops a message whose sender is not the team of the
socket it came in on, and reports the peer lost. Tests: each of the
two sets refused and the saved replay's log unchanged by it; and a
joiner speaking as another team relayed to nobody.

Completed in `213ac4f`, the merge of #179; the task's own commit
is `4b54d08`. In `crates/render`'s driver and `crates/net`,
and no replay hash moved. `Driver::receive` refuses a second set for a
tick and a set for a tick already run, each a desync naming the sender
and the tick, with nothing of it in the log; tick 0, which is never
stepped, counts as run once tick 1 has. The host's reader drops a
message whose sender is not its socket's team, shuts the socket so the
joiner hears of it, and reports the peer lost. Three tests, each
failing before; the relay's takes three joiners. It was merged after
T59, without which a paused driver could send a set twice.

Left as they are: `receive` goes on taking sets after a desync, and a
frame that will not decode ends the reader without shutting its
socket. `06` now says what a peer does with such a set.
