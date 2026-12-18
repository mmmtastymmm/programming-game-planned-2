*Part of [02-machines](../02-machines.md).*

# Decided

Rulings this doc owns, moved here from the overview when it was written.
Q22's is shared with `docs/03`, which cites it. Where a ruling says
"role", this doc says **deployment**, the name Q24 settled on.

- **A machine senses by vision and by sound, and everything sensed is shared
  across its team's machines (Q7).** Machines come in kinds — `bot`, and
  several kinds of building — and each has a vision range and a hearing
  range, tuning constants in data. Distance is squared Euclidean in `num`
  against a squared range. Vision is state: a machine sees what is within
  its range and in line of sight, and `docs/03` pins what blocks sight and
  the ray-walk. Sound is a record of events: a noisy action emits a sound at
  the actor's position with a loudness from its cause, heard by any machine
  whose hearing range plus that loudness covers the distance, through
  terrain, and a hearing query returns the previous tick's sounds. A query
  from any machine returns the union of what every machine of its team
  senses, each thing once, sightings sorted by distance then entity id and
  sounds by distance, position and cause. Sightings are computed at query
  time from the world and never stored, so the state hash carries none of
  them; the previous tick's sounds are kept for one tick for `hear()`, and
  hashed (`06`); what the colony *remembers* is Q21's table, which is
  stored. A sighting
  carries the sighted machine's attributes as this doc defines them; a sound
  carries its cause, position, loudness and tick, never its emitter. Whether
  a sound can also interrupt a program was Q16, which ruled it cannot:
  programs poll.
- **Bots are printed by printers, buildings — printers among them — are
  built by bots, and a match starts with the printers the map places (Q9,
  as Q42 amended, which withdrew Q31).** There is no fixed roster. A bot's program
  calls `build` with a building model and a tile; printing is not a
  program's call but the printers' own rule (Q42, below). All bots are one
  kind and run one program. A print takes time and, as Q23 amended, costs
  no resource; a build takes time and costs resources, hauled to its site
  by bots (Q22). A printed bot appears on a tile adjacent to the printer on
  the tick the print completes, running the team's `bot` bundle from the
  top. The opening program set is the command log's first entries, one
  deploy per deployment the team has a program for, agreed for tick 0
  (`06`); a machine whose deployment has
  no bundle runs the empty program, which restarts once per tick and is not
  a state. The building list is this doc's table.
- **The colony remembers tiles, not machines (Q21).** The world is a grid of
  tiles, and for each team every tile is unknown, visible, or remembered as
  it was on the tick it was last seen. A remembered tile holds the terrain
  and any building on it with its attributes, and the tick — never a bot,
  which is only ever a live sighting. After every machine's slice and before
  the tick's state hash, the sim computes each team's visible tiles and
  refreshes their snapshots, so a tile that leaves vision keeps its last one.
  Memory has no expiry and belongs to the team: nothing clears it until the
  match ends, a destroyed building stays remembered until its tile is seen
  again, and sound is never remembered. A tile query returns the live tile if
  visible, the snapshot with its tick if remembered, and nothing at all if
  unknown; tiles sort by row then column. The memory table, per team and per
  tile, is the first sensing data in the state hash. `03` says what a tile
  and its terrain are; `06` places the pass in the tick loop.
- **Ore is gathered by bots from deposits that regrow, carried to buildings
  that hold it, and spent from where it is held (Q22; Q65 added earth and
  Q69 waste).**
  Resources are a table keyed by kind — the kinds are listed in
  [machine.md](machine.md#resources); Q65 added earth and Q69 waste —
  and every capacity,
  cost, load and deposit amount is a map from kind to `num`, so a second
  resource is a data row. Deposits are terrain with an amount, a cap and a
  regrowth rate per tick, remembered by Q21 as last seen. A bot has a
  capacity and a load, `pick`s from an adjacent deposit or depot and
  `drop`s into an adjacent building, and carries while doing anything else.
  Every building has a store with a capacity per kind: the printer's
  holds no ore, since Q23 made prints free, and a little waste, which
  it makes as it prints (Q69; `10`); the **depot** is a building whose store
  is large and whose purpose is to hold. A `build` places a site with a
  store whose capacity is the building's price (Q42's bullet below); bots
  fill it, construction runs for the build time, and the building appears
  with an empty store. Nothing starts stocked and nothing spends from a
  store it does not own; ore goes into sites and depots only, and waste
  into any building with room for it (Q69). The building models are the list in
  [machine.md](machine.md#models), which Q62, Q67 and Q69 each added to;
  the numbers are tuning in data; `03` defines deposits and places them.
- **Printing costs time and power, never ore; building costs resources
  (Q23, as Q62 amended).** A printer prints one bot per print time and
  consults no store; a `drop` of ore into a printer is a fault, and
  waste alone goes into one (Q69; `10`); a print drains
  its printer's power while it runs (`08`). The printer itself is built for ore like any building
  (Q42), so the economy prices the objective as well as depots. Q9's priced
  print and Q22's opening stock and printer store are withdrawn; Q23's own
  bound, printers and time, is replaced by Q24's cap.
- **Every machine has health; damage lowers it; zero is `dying`, the
  threshold below is `death`; a fault costs `fault_damage`; a team may have
  `bots_per_printer` bots per printer (Q24, as Q42 amended).** Health is
  a `num` per machine, starting at the kind's maximum, never regenerating by
  itself; sites have it too. Damage is the one mechanism; the `fault`
  prologue charges `fault_damage` beside the record it writes, so a
  fault-restart loop is finite, and attacks (Q25) and a printer's defence
  (Q30) are the other causes. `dying` is raised at the
  boundary where health reaches zero or below; `death` directly when health
  reaches the kind's death threshold, a negative number in data, or when the
  tile is destroyed. A dying machine's health is frozen. A team's bot cap is
  its standing printers times `bots_per_printer` — a printer stands until
  its `death` removes it, `dying` included — sites excluded; printers
  print nothing at the cap; losing a printer lowers the cap and bots above
  it are kept. Q24's deployment per printer, and Q40's numbering of them,
  are withdrawn by Q42's bullet below. What deals damage beyond a fault is
  Q25's bullet below.
- **Printers are built at a price that rises with how many the team has,
  print by themselves in turn up to the cap, and never change hands; a team
  has one deployment per model (Q42, amending Q9, Q23, Q24, Q30, Q31, Q35
  and Q40).** `build` accepts the model `printer`. A site's store capacity,
  its **price**, is `cost[model] + n × cost_step[model]`, `n` the team's
  standing buildings of that model and its other sites for one, counted
  just before the new site is placed, so losing printers lowers the next
  one's price. The map's starting printers count toward `n`. After out
  teams, each team's printers begin prints by turns while its bots and
  prints in progress fall short of its cap — the turn order, the print and
  its loss are [Printing](printing-and-health.md#printing); Q59's wait
  for spare power went with Q59
  (Q62). Nothing converts a printer. A team is out at the end
  of any tick it has no printer, whatever sites, bots or ore it holds
  (`04`). A team's deployments are those the list of models gives
  ([machine.md](machine.md#models)), and nothing else. Q31 and Q40 are withdrawn and
  have no entry here.
- **Printers defend themselves (Q30, as Q42 amended, which withdrew
  conversion).** Every printer deals `defence_damage` each tick to every
  adjacent bot of another team, in the damage step, so attacking or
  deconstructing a printer is a fight. Progression is
  [05-progression](../05-progression.md)'s doc; the mechanism is this one's.
- **A bot's program sets its color (Q43, amending Q35 and Q42).** A bot's
  `set_color(color)` sets its `color` attribute to a color from the paint
  list in data, or `None`, which it is when printed; the color survives a
  redeploy and a fault, a `dying` bot's hook may still set it, and a
  sighting carries it like every attribute.
  Buildings have none. How a color and a team are drawn is `07`'s.
- **Bots attack, and nothing else does (Q25).** A bot's `attack(id)` hits a
  machine its team can see, within `attack_range` and in line of sight, for
  `attack_damage` health when the action completes, landed in the tick's
  damage step; both numbers are per model in data and start at one. Anything
  with health is a target, on any team. An attack is loud. No building
  attacks — a printer's defence (Q30) is a rule, not an attack — and
  nothing repairs; each is a new question number if wanted. The world
  dealt no damage when this was ruled, and has since been given some: a
  fall and a flood (Q65; `03`, `09`), waste underfoot and fouled water
  (Q69; `10`), and smog (Q70; `11`).
- **Power is stored in batteries and shared across grids (Q62, which
  withdrew Q59, as Q63 amended).** The ruling and every rule of it are
  [08-power](../08-power.md)'s and are not repeated here. This doc carries
  what it adds to a machine: the `charger` and `pylon` models and the
  `solar` panel; the attributes `charge`, `battery`, `flat`, `powered` and
  `grid`; the senses `power()` and `wires()`; the actions `recharge`,
  `wire` and `unwire`; a print's hold while its printer is dark; and what
  `low_power` does to a bot's body. Q59 has no entry here.
- **The ground has a height that bots change, and water stands on it
  (Q65).** The rulings are [03-world](../03-world.md)'s and
  [09-water](../09-water.md)'s. This doc carries what they add to a machine:
  the actions `dig`, `fill` and `mine`, the resource `earth`, the
  attributes `flooded` and `pace`, what a `move` may do, and the damage
  of a flood and a fall.
- **Water is piped between buildings (Q67).** The ruling is
  [09-water](../09-water.md)'s. This doc carries the rows
  it adds to a machine: the models `pump`, `tank`, `spout` and
  `aqueduct`; the attributes `water`, `tank`, `watered`, `network` and
  `pouring`; the senses `water()` and `pipes()`; and the actions `pipe`,
  `unpipe` and `pour`.
- **`pick` takes from what holds some (Q72, amending Q22).** A bot's
  `pick(kind)` chooses among the adjacent deposits and depots that hold
  some of the kind — deposits before depots, in the order it always had
  — and is a `ValueError` only where none holds any or the bot has no
  room for it. A deposit mined out, or an empty depot, no longer stands
  between a bot and a stocked one beside it; `pick("waste")` already
  went so (Q69).
- **Ore and earth cross teams, as waste does (Q74).** A bot's `pick`
  takes from an adjacent depot whatever team it is of, and its `drop`
  puts into an adjacent depot or site whatever team: a depot may be
  raided, and a rival's site filled. Nothing defends a depot; a printer
  defends itself (Q30) and takes no ore.
- **`pick` and `drop` return what they moved (Q75, amending Q22).** Each
  moves, when it completes, what the source then holds or the store
  then has room for, and returns that amount, a `num`: nothing, where
  another bot emptied the source or filled the store while the action
  ran. No fault is raised for it, and no other source is tried.
- **Buildings make waste, and bots haul it (Q69).** The ruling is
  [10-waste](../10-waste.md)'s. This doc carries the rows it adds to a
  machine: the resource `waste`; the models `landfill`, `composter`,
  `incinerator` and `purifier`; the attributes `clogged`, `fouled` and
  `dirt`; the action `dump`; and what `pick` and `drop` do with waste.
- **Buildings foul the air (Q70).** The ruling is [11-air](../11-air.md)'s.
  This doc carries what it adds to a machine: the attribute `burning`,
  and `smog` on a tile's record.
