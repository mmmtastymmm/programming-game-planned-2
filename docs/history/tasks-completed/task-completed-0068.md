*Closed record — see [../README.md](../README.md). Not spec.*

# T68 — A change of speed lands on its tick, and the paused path is run with three peers

[P24](../problems-fixed/problem-fixed-0024.md), and I29. In `Driver::advance`, the tick on which a
`SetSpeed` lands is the last the frame runs at the old speed: a pause
ends the frame there, and another speed is used for what is left of
it. The test that held a pause to the end of its frame is corrected.
Two peers that pause do so on one tick whatever their frames. A
loopback of more than two, and tests of the paused path with three
peers and with a host that has a scripted team beside a joiner: one
submits and all reach the agreed tick; each of the others in turn.

Completed in `cca3525`, the merge of #187; the task's own commit
is `550306d`. The running loop takes the speed afresh for every tick:
the tick a `SetSpeed` lands on is the last the frame runs at the old
speed, a pause ends the frame there and keeps none of its time, and
another speed paces what is left. `crates/net`'s loopback is a mesh
of any number of ends, each with the teams seated beside it; a pair
is its case of two. Three tests that held the old loop are corrected:
the pause stops on its tick, 8 where it was 15, in two, and the replay
fixture of the third runs a second more after its resume. New tests
of two and three peers with differing frames pausing on one tick, of
three paused peers reaching the command of each in turn, and of a
paused host with a scripted team beside a joiner reaching the command
of either. No replay hash moved.

I29 had only reasoned that a host with a scripted team and a joiner
converge. On the old loop they did not: they stopped a tick apart and
stayed there, the joiner having taken the scripted team's set past
the pause for a player's command.

Left as it is, and in the inbox: a joiner loads no scripts, so it
cannot tell a scripted team's command from a player's.
