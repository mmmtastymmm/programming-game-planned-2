*Closed record — see [../README.md](../README.md). Not spec.*

# T47 — The starter library and the shipped maps know height and water

`07`'s starter tree and `data/maps`. The first map gains heights, a
lake with a spring and ground worth digging, kept fair between its
teams. The starter's `nav` steps only where a step is allowed, never
drops by accident, keeps a bot moving so that it keeps its pace, and
treats deep water as closed; `jobs` gains a ground step that carries
out the team's ground plans — mining, digging and filling, taking earth
to a depot or to a fill and fetching it when a fill needs it — and
`act` its guarded calls; a flooded bot digs or fills its way out, or
waits. The Fool keeps working on a map with heights. The starter tests
run a match in which a channel is planned and dug and no bot faults.

Completed in `386c129`, the merge of #156; the task's own commit is
`f24e9e5`. The ground step and its guarded calls had come earlier,
with digging, in `f9648c0`.

The map keeps its size, starts and lakes and is exactly mirrored
through the centre, which the old terrain was not by two rock tiles:
each start on a level plateau, a hill beside each rising to 7 by steps
with cliffs behind, a wash a level down across the middle, each lake
kept by a spring with a head, and one tile of bank holding each lake
back from a dry gully that runs to a basin by the start. Cut, the
basin fills to wading depth and nothing spills.

Navigation is `lib/nav.py`: `go_to` and `approach` move only with
`move_to`, take the greedy step while it makes progress and search for
a way round when it stalls, joining only tiles a level apart, and walk
a stride of up to eight steps a call, so a bot holds `pace_max` on a
clear run where on the old library it never passed a pace of one.
`move(dir)` is reached only through `try_step`. A flooded bot dams the
inflow with earth, or digs a sump, or waits. The Fool's script needed
no change. Eleven tests in `crates/sim/tests/starter_height.rs`.

The golden replay runs on the new map: its fixture adds only the sink,
the waterworks program lands at tick 399 where it was 386, and the bot
ids it names by hand were re-found; no assertion changed and every
hash moved. The fixture stays tied to the shipped map's ground.

Left as it is: a bot in a flood a spring keeps full dies; a drained
bot can be left in a pit; a search costs tens of ticks of thought, and
the scaling benchmark's step is 5 to 10% dearer; the starter bot still
loses its pace between strides, to what its job checks cost.
