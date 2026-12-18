*Part of [02-machines](../02-machines.md).*

# Actions

A machine acts by calling an **action builtin**. An action is a **waiting
operation**: the builtin checks its preconditions, begins the action, and
the machine then yields at the boundary after it until the action completes
— `progress` counting down one per tick, so an action of `n ≥ 1` ticks
begun in tick `T`'s slice completes in step 3 of tick `T + n - 1` (`06`),
and one of `0` ticks, such as `build`, in step 3 of tick `T` itself — each
tick a building is dark adds one for its own main flow's action, which a
dark tick holds (`08`) — after which main flow continues with the
builtin's return value. Interrupts are delivered at the boundaries inside
the wait as at any other, and a `fault` or `redeploy` epilogue **cancels**
the action in progress: the machine is idle when its program restarts, and
a cancelled pick, drop or build has transferred nothing.

Inside a hook, every tick an action spends waiting debits
`wait_per_tick` from the hook's budget (Q32), so a hook that waits is a
hook that runs out; main flow's waits cost nothing.

A machine does one action at a time. Calling an action builtin while `busy`
is not `None` is a `ValueError`. A precondition that fails is a `ValueError`
raised before anything begins, so a failed action has no effect and emits no
sound.

**Charge.** A bot's call of any builtin in this doc, a sense included,
takes the builtin's charge cost from the bot's battery as it begins, and a
bot whose charge is short of it is out of power: it waits, flat, at the
call until its solar has woken it (`08`, Charge costs and Out of power).
A failed precondition takes none.

<!-- rows:builtins -->
| Action | Who | Does | Takes | Noisy |
|---|---|---|---|---|
| `move(dir)` | bot | `dir` one of `"n"`, `"e"`, `"s"`, `"w"`; the target tile must be a step or a drop from this one (`03`) and unoccupied at the moment the move begins — or hold a bot to bonk (`03`, Moving) — and the bot not `flooded` (`09`); the bot is on the target tile when the move completes, and occupies **both** tiles meanwhile for occupancy purposes | by pace (`03`) | yes |
| `move_to(x, y)` | bot | **one step** toward `(x, y)`: of the adjacent tiles that are passable and unoccupied, the one with the least squared distance to `(x, y)`, ties in the order `n`, `e`, `s`, `w`; a `ValueError` if none qualifies or the bot is already there. A program that wants to arrive loops; there is no pathfinding, and a bot can be led into a dead end | by pace (`03`) | yes |
| `pick(kind)` | bot | from an adjacent deposit or depot that holds some of `kind` (Q72), a depot of any team's (Q74) — the nearest by squared distance, ties by lower `x` then `y` for deposits and lower `id` for depots, deposits before depots — take `min(pick_rate, available, free capacity)` of `kind`; the transfer happens when the action **completes**, of what the source then holds, and the call returns the amount taken, a `num`, which is nothing where the source was emptied meanwhile (Q75); with no such source, or no free capacity for `kind`, it is a `ValueError` before it begins. `waste` is picked by `10`'s rule: from any building that holds it or a tile that holds it (Q69) | `pick_ticks` | yes |
| `drop(kind)` | bot | into the adjacent building or site, any team's (Q74), with the most free capacity for `kind`, ties by lower `id`, transfer `min(load, free capacity)` on completion, of the room it then has, and the call returns the amount put, a `num`, which is nothing where it was filled meanwhile (Q75); a printer never qualifies; nothing adjacent with free capacity is a `ValueError`. `waste` goes into any building with room for it, a printer included (Q69; `10`) | `drop_ticks` | yes |
| `recharge()` | bot | from the adjacent building — any team's — that is powered (`08`) and holds the most `charge`, ties by lower `id`, take `min(recharge_rate, its charge, the bot's free battery)`, the rate the building's model's; the transfer happens when the action **completes**, from what the building then holds, and nothing moves if the building is then gone or dark; a result of zero is a `ValueError` before it begins | `recharge_ticks` | no |
| `build(model, x, y)` | bot | `model` a building model other than `site` — `printer` included (Q42); `(x, y)` adjacent and buildable (`03`): `ground`, no deposit, no spring or sink, not wet, no waste, **no building** — a tile carrying the team's building plan for `model` (Q27) is the usual target, and if that tile has a building the plan deconstructs it first (Q28), as one action of both durations — but only where the site can then stand: a building that holds waste would spill it on the tile as it left (`10`), so the call is a `ValueError` until it is emptied, and a tile that floods while the action runs keeps its building and takes no site; placing the site consumes the plan and no other mark. The site appears at once, on the bot's team, named `model` plus its `id`, with an empty store whose capacity is `model`'s price, as Q42's Decided bullet defines it, fixed at placement. When the site's store reaches its capacity, construction runs `build_ticks[model]`, and then the site is removed and the building placed on its tile, a new machine with a new entity id, named its model plus that id, with `deployment` the model's name and an empty store | `0`, or `deconstruct_ticks` of the old building first — the site is busy after that | yes, twice |
| `paint(x, y)` | bot | `(x, y)` adjacent and carrying the team's paint plan with a color; if the tile is already painted, the unpaint runs first (Q28), as one action of both durations; on completion the tile's paint is the plan's color and the plan is gone; no plan is a `ValueError` | `paint_ticks`, plus `unpaint_ticks` if painted | no |
| `unpaint(x, y)` | bot | `(x, y)` adjacent and painted; on completion its paint is `None`. Any team's bot may do it. A paint plan whose value is `None` is realised by this action and consumed | `unpaint_ticks` | no |
| `overlay(x, y)`, `unoverlay(x, y)` | bot | as `paint` and `unpaint`, for the overlay slot | `overlay_ticks`, `unoverlay_ticks` | no |
| `wire(x, y)` | bot | `(x, y)` adjacent, `ground` (`03`) and without the team's wire, and the bot's load holding `wire_cost` (Q62); a load short of it is a `ValueError`. A tile carrying the team's wire plan to lay one is the usual target. On completion, if the tile still has no wire of the team's, the wire is laid, `wire_cost` leaves the load and the tile's plan to lay one, if any, is consumed; if another of the team's bots laid one first this tick, nothing happens and nothing is taken | `wire_ticks` | no |
| `unwire(x, y)` | bot | `(x, y)` adjacent and carrying the team's own wire. On completion, if the wire is still there it is gone, nothing refunded, and the tile's wire plan to clear, if any, is consumed; if another of the team's bots removed it first this tick, nothing happens. Only the wire's team may do it | `unwire_ticks` | no |
| `pipe(x, y)`, `unpipe(x, y)` | bot | as `wire` and `unwire`, for the team's pipe, each tile priced in ore at `pipe_cost` (Q67; `09`, Pipes and aqueducts) | `pipe_ticks`, `unpipe_ticks` | no |
| `dig(x, y)` | bot | lower the adjacent tile `(x, y)` a level and take its earth into the load (Q65); `03`, Changing the ground, has what it needs and does | `dig_ticks` | yes |
| `fill(x, y)` | bot | raise the adjacent tile `(x, y)` a level with earth from the load (Q65; `03`) | `fill_ticks` | yes |
| `mine(x, y)` | bot | turn the adjacent `rock` tile `(x, y)` to ground at its height (Q65; `03`) | `mine_ticks` | yes |
| `deconstruct(x, y)` | bot | `(x, y)` adjacent and holding a building or a site; on completion it is gone — its store and any print in progress lost, but for the waste in its store, which is spilled on its tile (Q69; `10`), and its team's cap updated as on its death (Q24). Any team's bot may do it. A building plan whose value is `None` is realised by this action and consumed | the model's `deconstruct_ticks` | yes |
| `build_nearest(model)` | bot | as `build`, on the nearest tile to the bot that is buildable and unoccupied, by squared distance, ties by lower `x` then `y`, within `build_reach` tiles; none is a `ValueError` | `0` | yes, twice |
| `attack(id)` | bot | `id` a machine the team can currently see — a sighting's `id` — within `attack_range` by squared distance and in the attacker's line of sight (`03`); any team, the bot's own included; anything with health: a bot, a building, a site. On completion, if the target still exists and is still in range and sight, `attack_damage` is subtracted from its health in the tick's damage step (`06`), where hits on one target are summed before `dying` or `death` is raised (Q25); otherwise nothing | `attack_ticks` | yes |
| `wait(ticks)` | any | nothing, for `ticks` ticks, integral and `≥ 1` | `ticks` | no |
| `log(*values, level="info")` | any | appends `str` of each value, joined by spaces, at `level` — one of `"debug"`, `"info"`, `"warn"`, `"error"` — to the machine's diagnostic log, which the renderer shows and which is **not** world state | `0` | no |
| `rename(name)` | any | sets `name`; a `str` longer than `name_max` is a `ValueError` | `0` | no |
| `set_color(color)` | bot | sets `color` (Q43); `color` a color from the paint list, or `None`; anything else is a `ValueError` | `0` | no |
| `pour(dir)` | spout, purifier | sets `pouring` (Q67; `09`, Pumps, tanks and spouts; and, for a purifier, Q69; `10`); `dir` one of `"n"`, `"e"`, `"s"`, `"w"`, or `None`; no other model's | `0` | no |
| `dump(kind, x, y)` | bot | `(x, y)` adjacent or the bot's own tile, `ground`, with no building or site on it; `kind` is `"waste"`, the one kind that may be dumped, and the bot's load of it above zero (Q69; `10`, Hauling it). On completion the whole load of it lies on the tile | `dump_ticks` | no |
<!-- /rows:builtins -->

**Ordering across machines** (determinism rule 6): actions begin in slice
order within a tick (`06`) and complete in entity-id order among those that
complete on the same tick, so two bots picking from one deposit on the same
tick are resolved lower `id` first.
