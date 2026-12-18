*Closed record — see [../README.md](../README.md). Not spec.*

# T67 — The stall report names the tick it waits on

[P23](../problems-fixed/problem-fixed-0023.md). The report names the lowest tick some awaited
peer's set is missing for, and those peers; paused, that is found among
the ticks up to the one that carries the command. Tests: paused with
the next tick's sets in hand and a later one missing, the report names
the later tick and the peer; running, it is as it was.

Completed in `cca3525`, the merge of #187; the task's own commit
is `494ce59`. `Driver::stall` names the lowest tick a peer's set is
missing for, among those the frame would have run, and those peers;
running, that is the next tick, as it was. The first tick waits on
the opening sets too, so a peer whose opening set is the one missing
is now named for it. Three tests; the paused one and the opening-set
one failed before. No replay hash moved.
