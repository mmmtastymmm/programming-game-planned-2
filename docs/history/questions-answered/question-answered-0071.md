*Closed record — see [../README.md](../README.md). Not spec.*

# Q71 — Should ground a step apart be drawn as one slope, and not a ramp at a stair?

## Ruling

*Ruling (2026-11-29):* **yes. Two tiles of ground a step apart are
drawn as one slope from the middle of the lower to the middle of the
higher, so that ground a bot can walk reads as one continuous
surface.** Made under a new number because
[Q65](question-answered-0065.md), which it amends, is a closed record,
and opened and answered in one commit with the build. It is the
renderer's alone: no rule of the match changes, and no replay hash.

### The rule

- **A tile's centre stays at its height.** That is where a machine
  stands, and nothing about a machine's place changes.
- **The middle of each side lies halfway to the tile beside it**, when
  the two are ground the team knows and a step apart or less. So the
  lower tile rises half a level to the edge and the higher falls half a
  level to it.
- **A corner is shared.** Four tiles meet at a corner; it lies at the
  mean height of those of them joined to one another round it, each to
  the next by a step or less. Every tile of such a group puts the
  corner in one place, so tiles that share a slope share its edge from
  end to end, with no gap and no lip.
- **A cliff keeps its face.** Ground further apart than a step is not
  joined: each tile's side stays at its own height and the earth
  between shows. Where a slope meets a cliff's corner the face narrows
  to nothing.
- **Rock and buildings stand level.** Rock is a block and joins
  nothing. The ground under a building is level, a pad for it; the
  ground beside it still slopes toward it and ends in a low bank.
- **A tile the team has never seen joins nothing**, so the ground
  gives nothing away about what is under the cover beside it.
- **What lies flat on a tile lies as its ground does**: paint, a
  view's tint, a plan's square, hatch and line, a wire and a pipe, and
  the hover and selection markers. Water keeps its own surface, and a
  bank that slopes down into it gives it a shore.
- **A bot walking a step rises evenly** from the one tile's centre to
  the other's, and is halfway up at the edge between them. A fall is
  as it was, out over the cliff's edge and down.

## Outcome

- **Docs:** [07-interface/decided.md](../../07-interface/decided.md) —
  the Q65 entry, amended. [QUESTIONS.md](../../QUESTIONS.md) — the
  status block. `crates/render/CLAUDE.md` — the see-through mesh rule,
  for layers laid on a slope.

## Worksheet

The argument, not the conclusion — options weighed, paths not taken.
Cite the ruling above; open this half only to recover *why*.

| Question | Option | What it costs |
|---|---|---|
| a step of one level | A small ramp on the lower tile *(Q65)* | The map reads as stairs with wedges on them; a view's tint is broken by each wedge. |
| a step of one level | **One slope, centre to centre** *(chosen)* | Every flat layer on a tile has to follow its ground; a mesh for each shape of tile. |
| a corner's height | The mean of all four tiles | A cliff's top would be dragged down toward the ground below it. |
| a corner's height | **The mean of the tiles joined round it** *(chosen)* | A corner where a slope meets a cliff is shared by fewer than four. |
| the ground under a building | Slopes like any other | A building's foot floats on one side and is buried on the other. |
| the ground under a building | **Level** *(chosen)* | A low bank, half a level, round a building on a slope. |

### How the answer took its shape

The user asked for it after the views were built: two squares next to
each other with a difference of one should "raise up from the lower
side and slip down from the higher, so the map is like continuous and
smooth". That the centre stays put, that a corner goes by the tiles
joined round it, that rock and a building's ground stay level and that
flat layers follow the ground are the writer's, chosen so that nothing
a machine does is drawn anywhere new and nothing on a tile is buried.
