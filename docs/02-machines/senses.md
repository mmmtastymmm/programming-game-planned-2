*Part of [02-machines](../02-machines.md).*

# Senses

Sensing is **passive**: every machine sees and hears every tick without
doing anything, and the queries below read what the whole team senses now.
Two queries, two more that read the colony's memory, three that read the
team's plans and marks (Q10, Q26, Q27), two that read its power and
wires (Q62), and two that read its water and pipes (Q67). All of them return
lists or records sorted as Q7 and Q21 rule, computed when called —
`power()` and `water()` excepted, which return what the power step and
the network step kept — and cost
their `[game]` row plus `factor.traverse` per element returned
([costs](../01-language/costs.md)).

<!-- rows:builtins -->
| Query | Returns |
|---|---|
| `see()` | a list of **sightings**: every machine any of the team's machines sees now, each once, sorted by squared distance from the calling machine then by `id`. A sighting is a machine's attribute record. The team's own machines are always included. |
| `hear()` | a list of **sounds** emitted during the previous tick that any of the team's machines hears, each once, sorted by squared distance from the calling machine, then by position, then by cause. A sound is a record `cause`, `pos`, `loudness`, `tick`. |
| `tile(x, y)` | the tile's record for the team — `x` and `y`; `state` one of `"unknown"`, `"visible"`, `"remembered"`; `terrain`, `height`, `water`, `spring` and `sink` as `03` and `09` define them (Q65); `deposit`, a `dict` of resource kind to amount or `None` (`03`); `building` a machine record or `None`; `seen_at` the tick; `paint` and `overlay`, the tile's realised marks, `wires`, the sorted team numbers with a wire on it (Q62), `pipes`, the same for pipes (Q67), `waste` and `dirt` as `10` defines them (Q69), `smog` as `11` does (Q70), and `plans`, the team's pending plans by kind, as `03` defines them, present whatever the state — or `None` for an unknown tile. A visible tile is the world now; a remembered one is its snapshot. |
| `tiles(x0, y0, x1, y1)` | the records of every tile in the rectangle, clipped to the map, that is not unknown, sorted by row then column. |
| `me()` | the calling machine's own attribute record. |
| `plans(kind)` | the team's pending plans of `kind`, one of the [kinds of plan](#kinds-of-plan), as `(x, y, value)` tuples, sorted by row then column; the value is a color, a label, a model, `True` for a wire or a pipe, or a height for the ground, or `None` for a plan to clear. |
| `painted(color)` | every tile the team sees or remembers whose paint is `color` — paint is the tile's, not a team's (Q28) — as `(x, y)` tuples, sorted by row then column. |
| `overlaid(label)` | every tile the team sees or remembers whose overlay is `label`, as `(x, y)` tuples, sorted by row then column. |
| `power()` | the team's grids as the last power step kept them (`08`): a list of records, one per grid, each `grid`, its label, and `generation`, `drain`, `stored` and `capacity`, sorted by `grid`. |
| `wires()` | every tile the team sees or remembers that carries the team's own wire, as `(x, y)` tuples, sorted by row then column. |
| `water()` | the team's networks as the last network step kept them (`09`, Q67), as `power()` does its grids: a list of records, one per network, each `network`, its label, and `supply`, `drain`, `stored` and `capacity`, in levels, sorted by `network`. |
| `pipes()` | every tile the team sees or remembers that carries the team's own pipe (`09`, Q67), as `wires()` does its wire: `(x, y)` tuples, sorted by row then column. |
<!-- /rows:builtins -->

### Kinds of plan

The kinds of plan a team may hold on a tile (Q10, Q27, Q62, Q65, Q67), as
the sim has them. This list is written by the code:

<!-- generated:plan-kinds from the sim: UPDATE_SPEC=1 cargo test -p sim --test spec_tables -->
| Kind of plan |
|---|
| `"paint"` |
| `"overlay"` |
| `"building"` |
| `"wire"` |
| `"ground"` |
| `"pipe"` |
<!-- /generated:plan-kinds -->

**Vision** (Q7): machine `u` sees a machine at `q` if
`dist²(u.pos, q) ≤ vision²` for `u`'s model and the line of sight from
`u.pos` to `q` is clear, by `03`'s ray-walk. **Hearing**: `u` hears a sound
at `s` with loudness `L` if `dist²(u.pos, s) ≤ (hearing + L)²`. Both ranges
are per model in data. A building that is stopped — dark (`08`), dry
(`09`) or clogged (`10`) — sees and hears nothing, and adds nothing to
either query.

## Sounds

Every [action](actions.md) that is marked *noisy* emits a sound at the actor's
position on the tick the action **begins**, with the loudness its row gives.
The causes, which are the `cause` strings a sound carries:

| Cause | Emitted by |
|---|---|
| `"move"` | a bot beginning a move |
| `"pick"`, `"drop"` | a bot beginning a pick or a drop |
| `"print"` | a printer beginning a print (Q42: by rule, not by a program) |
| `"build"` | a bot placing a site, and a site completing |
| `"deconstruct"` | a bot beginning a deconstruction |
| `"attack"` | a bot beginning an attack |
| `"dig"`, `"fill"`, `"mine"`, `"bonk"` | a bot beginning to dig, fill, mine or bonk (Q65) |

Loudness per cause is in `data/machines.toml`. A sound never names its
emitter.
