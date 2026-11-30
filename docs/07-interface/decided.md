*Part of [07-interface](../07-interface.md).*

# Decided

- **Programs are written in the game (Q33, as Q39 and Q41 amended).** The
  renderer holds the team's program tree — the programs directory, read at
  start and exported on request, never watched — and composes each
  deployment's bundle from it; a file is edited in a window over the map
  and deployed as one `Deploy` per deployment its bundle reaches.
- **The programs are one tree, shown as a file tree (Q41, as Q55 and Q62
  amended).** `robots/`
  with a file per deployment, `interrupts/` with `on_fault.py`,
  `on_dying.py` and, as Q62 added, `on_low_power.py`, all fixed, and the
  player's own files and folders,
  shared by every robot; a fixed panel down the left shows it and a click
  opens a file as a window; the top bar keeps the status alone, and on a
  replay its seek (Q55). A hook
  binds from the robot's file if it defines one, else from the interrupt
  file (`01`).
- **The starter tree carries a library (Q53, as Q62 amended).**
  `data/starter`, the default programs directory, holds `lib/` beside the
  fixed folders: ordinary player files, written in the game's language
  with a docstring and type annotations (`01`, Q56) on every function —
  `geo` (positions, directions, distances), `sense` (tiles, machines and
  ore the team knows of), `act` (actions that return `True` or `False`
  instead of raising), `nav` (`go_to` and `approach`, which step only
  where a step is allowed, search for a way round rock, a cliff or deep
  water, walk a stride at a time so a bot keeps its pace, get a
  flooded bot out, Q65, keep a bot's steps off waste and out of smog
  that would harm it, round either where there is a way, and take a bot
  out of such smog before it looks for work, Q69 and Q70), `share` (splitting a list
  of jobs between bots by rank) and `jobs` (the starter bot's build,
  paint, wire, pipe, ground, recharge and patrol steps — the wire step
  and the pipe step (Q67), carrying out the team's wire and pipe plans,
  the ground step (Q65), carrying out its ground plans, the waste
  step (Q69), emptying the team's printers and purifiers at half full
  into the nearest landfill or composter, or an incinerator when
  neither has room (Q70), or with none
  onto one heap clear of the base, and the
  recharge step, taking a bot low on charge to
  the nearest powered building that holds some, which the starter's
  `interrupts/on_low_power.py` calls, as Q62 and Q63 added). `robots/bot.py` imports `jobs` and is the loop
  alone. The player may read, edit, replace or delete any of it; none of
  it is a game module (`02`), and nothing in the sim knows it exists.
- **Everything floats over the map, as windows (Q39, amending Q33 and the
  screen as first ruled; Q41 moved the dock into the tree; Q55 added the
  debugger's and the version windows).** One window per open file, one each
  for the inspector, the tools and the log, the debugger's while a fork is
  open, and a read-only **version window** per version of a file the player
  opens to read or debug, dragged, resized, collapsed and closed by the
  player; the tree panel opens each but the version windows, which open
  from a file window, the inspector or the debugger's stack; the layout is
  remembered in `windows.toml` beside the programs.
- **A start screen, an end screen, and the replay always saved (Q36, as Q55
  and Q60 amended).** The map, the cards, the programs directory and play,
  host, join or open a replay are picked in the game; the end names the
  winner or the draw, the tick, the hash and the replay's path; the replay
  is written as `replays/<map>-<tick>-<hash>-<team>.ron` inside the
  programs directory whenever a match ends or desyncs, `<team>` the
  saver's, and records the version of the game that wrote it; a replay from
  another version opens with a warning that it may play back differently,
  and plays anyway (Q60); every option is also a command-line flag, which
  skips the screen.
- **The mark tools are a strip, a tool stays armed, a drag marks, and a
  plan previews (Q37, amended by Q44, Q49, Q50, Q51, Q54 and Q62).** Rows
  of building models, paint colors and overlay labels each ending in a
  clear, and a wire tool with its own clear (Q62), `B`/`P`/`O`/`C` and
  `1`–`9` to pick, `Esc` to disarm; a drag marks every tile it crosses
  once, and a `Shift`+drag fills the rectangle between its corners on
  release; *clear* withdraws the team's plan of its kind where one stands,
  and plans the slot emptied elsewhere; the player's own plans show as a
  smaller version of their effect — see-through, but for a paint plan's
  opaque square — and the armed tool as the same ghost under the cursor or
  over the rectangle, only on tiles it can plan — paint, overlays and wires
  on ground the team has seen, and a new wire plan only where it would
  change the tile — and never on a tile already carrying exactly that plan;
  a clear on a tile holding the team's wire plan withdraws it, as any clear
  does.
- **Height and water show on the map, and the strip plans the ground
  (Q65, amending Q37, as Q71 amended).** A tile is drawn at its height,
  so higher ground stands above lower. Two tiles of ground a step apart
  are drawn as one slope from the middle of the lower to the middle of
  the higher, each rising or falling to meet the other halfway, so
  ground a bot can walk reads as one surface (Q71); ground further
  apart than a step is a cliff and shows its face, rock stands as a
  block, and the ground under a building is level. What lies flat on a
  tile lies as its ground does, and a bot walking a step rises evenly
  from one tile to the next. Water is a see-through
  sheet at its surface over each wet tile, so moving water shows its
  slope; damp ground is only a darker tint; a spring and a sink are each
  marked on their tile. The strip gains a
  **ground** row on `G`: *lower*, *raise*, *level* and its clear. A ground
  plan to raise a tile shows as its outline at the planned height, on a
  see-through block of the earth to add; one to lower it, whose height
  is under the ground, as its outline on the tile, hatched. A flooded
  machine carries a mark over it, beside the power mark's place. The
  inspector gives the hovered tile's height and water, a spring's or a
  sink's rate, and a selected machine's `flooded`.
- **The map has views, and smog is one (Q70, amending Q37).** A
  **view** tints every tile the team knows by one thing about it, on a
  ramp from none to most with a key beside the map: `smog`, `water`,
  `dirt`, `waste` and `height` to begin with, and `plain`, which tints
  nothing and is where a match starts. `V` steps through them and the
  tools window lists them; machines, marks and plans are drawn over a
  view as over the plain map, a remembered tile shows what the team
  last saw, and a tile it has never seen shows nothing. A view is the
  renderer's alone: it changes nothing in the match and sends no
  command. Apart from its view, smog thick enough to harm a bot shows
  on the plain map as a haze over its tile, and the inspector gives the
  hovered tile's smog and a selected building's `burning`. They are
  called views because *overlay* is already a mark (Q10).
- **Waste shows on the map (Q69).** Waste on the ground is drawn as a
  heap that grows with its amount, and dirty water takes a murk that
  deepens with its dirt. A landfill, a composter, an incinerator and a
  purifier have bodies of their own, the first three showing how full
  they are, an incinerator when it burns and a purifier which way it
  passes water; a clogged building and a
  fouled one each carry a mark, beside the power mark's place. The
  inspector gives the hovered tile's waste and dirt, a selected
  machine's `clogged` and `fouled`, and its tank's dirt. The building
  row gains the four models.
- **The water network shows on the map, and the strip plans it (Q67,
  amending Q37).** A team's pipe is drawn as its wire is, in water's
  color, and an aqueduct's joins as a pylon's lines; a tank shows how
  full it is and a spout which way it pours; a dry building carries a
  mark beside the power mark's place. The strip gains a **pipe** tool
  and its clear on `T`, and its building row Q67's four models (`02`), an
  entry past the ninth armed by a click. The inspector gives a machine's
  `water` against its `tank`, its `watered`, `network` and `pouring`,
  and the team's networks' figures.
- **A stall is a banner with a resign; a desync freezes the match with
  the report and the replay saved (Q38).** The banner names the peer, the
  tick and the wait; everything else keeps working. A desync's banner
  carries the report and the replay's path, and *leave* goes to the end
  screen.
- **A fault reaches the player on every channel (Q34, as Q39 and Q41
  moved the panel into each file's window).** A mark over the machine
  while its fault record is fresh, a summary in each file's window counting
  its faults by line across every deployment the file reaches, the full
  record in the inspector, and a line in the log. The record itself is the sim's (Q20);
  the renderer only shows it.
- **A bot's body is the color its program set, and every team is a color
  the player chooses (Q43, amending Q35 and Q42; amended by Q45, Q47 and
  Q48).** A bot is drawn in its `color` (`02`), or a neutral body color
  while it has none, and its lights — the lens, the marker lights, the
  tail light, the dot on top — glow in its team's color over that paint; a
  printer's and a depot's body is the neutral color with its lights
  glowing in its team's color and a printer's trim painted in it, and a
  site, which has no lights, is outlined in it. The player's own team is
  green by default, each other team's the next of a list in
  `data/interface.toml` in team order, skipping the player's — blue first,
  so a default one-on-one is green against blue. The player may change any
  team's color, their own included, from the inspector; the choice is
  saved in `colors.toml` beside the programs and never reaches a peer.
- **Every bot wears its entity id on top (Q46, amending Q42 and Q43).**
  The id's last three digits, in a seven-segment display set into the top
  face: fixed segments, lit in the team's color in whichever quarter turn
  reads upright from the camera, so it redraws rather than spins; the
  chevron, the trim and the light around it keep the heading, the paint
  and the team readable from above.
- **Power shows on the map and in the inspector (Q62, amending Q37 and
  withdrawing Q59).** A wire is a line across its tile in its team's
  color, drawn for every team whose wire the player's team sees or
  remembers, joining it to the same team's wires and buildings beside it;
  a pylon is a thin mast, with a line to each of its team's pylons and
  buildings within its span; the mark strip has a wire tool and its clear,
  on `C`, and the charger and the pylon among its building models; a flat
  bot and a dark building carry a small mark over them — their lights keep
  their team's color, so friend and foe still read at a glance; a charger
  is a squat block with a gauge of its charge, a solar panel a low tilted
  plate, each with a lamp in its team's color; and the inspector shows the
  selected machine's charge and each of the player's own team's grids,
  which no other team's renderer sees, every rate **per second** at the
  speed in force — the sim's figure per tick times the speed, the
  renderer's own and read back by nothing.
- **A program is debugged on a fork (Q55, amending Q15, Q32, Q36, Q39
  and Q41).** Line breakpoints are the editor's; a hit opens a private copy of
  the sim at that point, where the player steps by line, over a call, by
  tick, on to the next breakpoint or runs freely, steps back, inspects the
  selected machine's execution and may edit its variables, and a
  **what-if** — its own button, beside deploy — sends the editor's text
  into the copy to try it before deploying it. A breakpoint sits on a line
  of the text its window shows — a file window's, which moves with its line
  as the text is edited, or a read-only version window's, showing what a
  machine runs — and watches whatever runs exactly that text. While the map
  draws a fork, the mark tools rest. The same tool opens on a live match or
  on a replay saved with its team, which itself plays on a fork. In a live
  PvP match a fork never passes the live tick and is never diverged — no
  edits, no what-if. [Debugging](debugging.md).
- **Resting on a name shows what it is (Q57).** In a file window, the
  pointer resting on a function, a class, a method, a module or a builtin
  shows its signature as written, its docstring and where it is defined;
  a name that resolves to nothing shows nothing.
  [Programs and the editor](editor.md).
- **A hover goes to the definition (Q58).** A name defined in a file of
  the tree carries a link in its box, and a command-click on the name
  does the same: the file's window opens in front and shows the line.
  [Programs and the editor](editor.md).
- **What the types say cannot fit is underlined (Q61).** The editor reads
  the annotations (`01`, Q56) and the builtins' signatures and underlines
  in red only what is certainly wrong — a call with the wrong arguments,
  a value its annotation rules out, an operator the language lacks, an
  annotation naming no type — and the box says why. It never stops a
  deploy. [Programs and the editor](editor.md).
