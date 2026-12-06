*Part of [07-interface](../07-interface.md).*

# The map: faults, machines and marks

How a fault reaches the player, how each machine on the map reads, and
the marks the player plans with.

## Faults

A machine's fault record (`02`, Q20) carries the exception, the file and
line, the tick, and the version it ran. The renderer shows it four ways,
so a player watching the map, the code, one machine or the log each learns
of it:

| Channel | Shows | For how long |
|---|---|---|
| **the mark** | a scribble over the machine | `fault_mark_ticks` after the record's tick, from `data/interface.toml` |
| **the summary** | per file, in its window: how many machines' latest records name each of its lines, across every deployment the file reaches, newest first | while the records stand |
| **the inspector** | the selected machine's full record, and the version it ran against the running version | while selected |
| **the log** | one line per new record: the machine, the exception, the file and line | until the log scrolls it out |

A record survives a redeploy (Q20), so a summary line for a file and line
the player has since edited is still shown, with the version it names, and
clears only when those machines fault again or die.

## Machines on the map

- **Body:** a bot is an atlas cube in its `color`, or the neutral body
  color while it is `None`; a printer, a depot, a solar panel, a charger,
  a pylon and a site are their own shapes in the neutral body color (Q43,
  Q62) — the panel a low tilted plate with a lamp at its foot, the charger
  a squat block with a gauge that fills with its charge, the pylon a thin
  mast with a lamp at its head.
- **Team:** a bot's lights glow in its team's color (Q45), and so do a
  printer's — its panel light, side markers and status light, made larger
  (Q48) — and a depot's lamp where its braces cross (Q47); a printer's trim
  — its bands and the rails of its top — is painted in it (Q48); a solar
  panel's, a charger's and a pylon's lamp glows in it (Q62); a site, which has no lights, is outlined
  in it (Q43). Power never dims them.
- **Number:** a bot's entity id, its last three digits, in fixed seven
  segments on its top face, lit in its team's color in the quarter turn
  that reads upright from the camera (Q46). The player's own team is green unless changed,
  each other team's from the list in data unless changed, so friend and
  foe read at a glance and three teams stay three.
- **Power** (Q62): a flat bot, and a dark building, carries a small mark
  over it — a struck-through bolt — while the snapshot says so (`08`); a
  selected or hovered machine with a battery shows its charge as a second
  bar under its health.
- **Wires** (Q62): every tile carrying a team's wire shows a short bar
  across its centre in that team's color, and from the centre a thin line
  to the centre of each adjacent tile carrying the same team's wire or one
  of its buildings — not a site, which conducts nothing (`08`) — so a lone
  wire still shows; drawn on the ground above paint and under machines,
  two teams' wires on one tile side by side. The player's own wires the
  snapshot marks as part of no grid (`06`, The snapshot) are drawn dimmed.
- **Pylons** (Q62): from the head of each pylon the snapshot shows, a
  thin line in its team's color to the head of every pylon, and to the top
  of every other building, of its team within its span (`08`) that the
  snapshot also shows, sites excluded. The renderer works the pairs out from the positions and the
  span in data, and draws the lines above machines, since bots pass under
  them.
- **Water** (Q67): a pump is a low drum, a tank a drum with a band of
  water round it that rises with what it holds, a spout a post whose arm
  swings to the way it pours, with a stream while it does, and an
  aqueduct an arch, each with a lamp in its team's color. A team's pipe
  is drawn as its wire is, wider and in water's color, and an
  aqueduct's joins as a pylon's lines. A dry building, and a flooded
  machine (Q65), carries a mark beside the power mark's place.
- **Waste** (Q69): a landfill, a composter, an incinerator and a
  purifier have bodies of their own, each with a lamp in its team's
  color: the first three show how full they are, an incinerator when it
  burns (Q70) and a purifier which way it passes water. A clogged
  building and a fouled one each carry a mark beside the power mark's
  place. Waste on the ground is a heap that grows with its amount, and
  dirty water takes a murk that deepens with its dirt.
- **Health:** a bar over the machine for a few seconds after any change.
- **Fault:** the mark above.
- **Fog:** as Q21 rules — a machine on a remembered tile is drawn as last
  seen, dimmed; on an unknown tile, not at all.

## Marks

The tools window is a strip (Q37): a row of the building models a plan may
name (`printer`, `solar`, `charger` and `pylon` among them, Q42, Q62, with
Q67's four and Q69's four, the entries past the ninth armed by a click), a row of the eight paint
colors, a row of the overlay labels in data (Q10, Q26, Q27), each row
ending in a *clear* — the plan to empty that slot — and a row holding the
**wire** tool and its *clear* (Q62), a row holding the **pipe** tool
and its *clear* (Q67), and a **ground** row (Q65). `B`,
`P`, `O`, `C` — for cable, since `W` pans the camera — `T`, for the
pipe, and `G` pick a row
and `1`–`9` an entry; a click arms a
tool, `Esc` or a second click disarms it.

With a tool armed, a left click on a tile is a `Mark` of that kind and
value; a left drag marks every tile the cursor crosses, once per drag,
and does not pan the camera. A left press with `Shift` held anchors a
rectangle instead (Q44): the drag moves its other corner, stopping at the
map's edge, the ghost covers every tile in it, and release marks them all
— `Esc` first fills nothing. *Clear* on a tile where the team already
holds a plan of that kind is an `Unmark` of it, and elsewhere the plan to
empty the slot, decided per tile against the plans the sim last reported.
The ground row's tools each send a `Mark` of a height (Q65; `03`, The
ground plan): *lower* one below, and *raise* one above, the height the
tile's plan already holds or else the height the team knows it at;
*level*, for every tile of a stroke, the known height of the tile the
stroke began on; its *clear* is the `Unmark`. None is sent for a tile the
team has not seen. Where a stroke asks for the height a tile is already
known to be ground at, there is nothing to plan, and a plan the tile
holds for another height is withdrawn.
With none armed, a click selects and a drag pans. The renderer submits
and forgets (Q15): what the player sees is the plan the sim reports,
`delay` ticks later.

A tile carrying the player's team's plan shows it as a smaller, see-through
version of its effect (Q50) — for paint, a solid square of the new color
(Q54) inset from the tile's edge, with any paint already there showing
round it; a smaller overlay marker under its label (Q51); a scaled-down
translucent ghost of the building, a printer for a printer plan; a
see-through line across the tile in the team's color for a wire plan (Q62);
a clear plan hatches the slot — and the armed tool shows the same ghost
under the cursor, or over a `Shift`+drag's rectangle, on the tiles it can
plan and that do not already carry exactly that plan (Q51): paint, overlays
and wires go only on ground the team has seen (`03`, Q49, Q62) — a new wire
plan, too, only where the tile lacks the team's wire, and a clear that
plans a removal only where it has one, while a clear on a tile holding the
team's wire plan withdraws that plan as any clear does — so a single mark
elsewhere is refused with the reason and a stroke marks the rest and says
how many it skipped. Only the player's team's plans are drawn, since plans
are private (`03`), and the snapshot carries that team's plan values per
tile for it: a read, in no hash.

## Views

A **view** (Q70) is a way of looking at the map that shows one thing
about every tile at once. The tools window lists them and `V` steps
through them in this order, starting from `plain`:

<!-- rows:views -->
| View | Tints a tile by | From |
|---|---|---|
| `plain` | nothing | — |
| `smog` | its `smog`, with the level that harms a bot marked on the key | `11` |
| `water` | how deep its water stands | `09` |
| `dirt` | the dirt in its water against the water it holds | `10` |
| `waste` | the waste lying on it | `10` |
| `height` | its height | `03` |
<!-- /rows:views -->

A view lays a tint over each tile the team knows, on one ramp from the
least to the most, and shows a key beside the map with the ramp and the
amounts at its ends; a tile holding none of the thing is left untinted,
so that what there is stands out. It reads the team's own memory, so a
remembered tile shows what the team last saw there, dimmed as a
remembered tile is, and a tile never seen shows nothing. Machines, their
marks, plans and the armed tool's ghost are drawn over a view exactly as
over the plain map, and every tool works in every view. The view in use
is the renderer's own state, kept with the layout: it is no part of the
match, sends no command, and a replay and a fork have it too.

A new thing a tile holds joins this table as a view, by a new question
number only if it changes a rule above.
