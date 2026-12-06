*Part of [02-machines](../02-machines.md).*

# Printing and health

A printer's prints, a machine's health and what damages it, and what each
interrupt does to its body.

## Printing

A printer prints by rule, not by its program (Q42), so printing is not an
action: it never sets `busy`, and a printer's program may `wait`, `log` and
`rename` while it prints. A printer's own attribute `printing` counts its
print down. A printer that is not printing is **ready**, a different thing
from idle (`busy` is `None`): a printer whose program waits may be ready,
and one that prints may be idle.

- **Beginning**, in the tick's power and print step (`06`, step 6), team by
  team in order, after the team's grids are served (`08`). A team's
  **shortfall** is its cap (Q24) minus its bots, `dying` ones included,
  minus its printers whose `printing` is above zero. A printer may begin a
  print if it is ready, powered (`08`) and its health is above zero; one
  at or below zero may not, even before its `dying` handler has run. While
  the shortfall is above zero and such a printer remains, the one to begin
  is the one with the least entity id greater than the team's **print
  turn**, or, if there is none, the one with the least entity id; its
  `printing` becomes `print_ticks`, it emits the `"print"` sound, the
  print turn becomes its id, and the shortfall falls by one. The print
  turn is team state in the hash, an entity id, and starts as `0`, which
  no machine has — entity ids begin at `1` — so the first print goes to
  the team's least id. A printer whose `printing` is above zero needs
  `print_drain` more power each tick (`08`).
- **Completing**, in step 3 of every later tick, with the action
  completions and in entity-id order among them: a powered printer's
  `printing` falls by one — a dark one's holds (`08`) — and at `0` the
  print completes. The bot appears on the first tile
  adjacent to the printer of `n`, `e`, `s`, `w` that is on the map,
  passable (`03`) and unoccupied, on the printer's team, on the `bot`
  deployment, named `bot` plus its id, its battery full (`08`), in main
  flow, its first slice next tick. If none qualifies the print is cancelled with nothing made. Either
  way the printer is ready again, and may begin another print in the same
  tick's print step. A print begun in tick `T` completes in tick
  `T + print_ticks`, later by each tick its printer was dark.
- **Losing a print.** A printer loses its print in progress — its
  `printing` becomes `0`, and nothing else follows — the moment its health
  falls to zero or below, whether in a fault's prologue during its slice or
  in the damage step (`06`, step 4); when its `death` runs; and when it is
  deconstructed. A print so lost never completes in step 3. There is no queue, so the next print step's shortfall already
  counts the bot that was not made.

## Health, damage and the interrupts

Every machine has **health**, a `num` from its model's `health` in data down
to nothing. **Damage** subtracts an amount; nothing adds one back. What
follows depends only on the result:

| Health after damage | Raises |
|---|---|
| above zero | nothing |
| zero or below, above the model's `death_threshold` | `dying`, at the boundary where the damage lands |
| at or below `death_threshold` (a negative number) | `death`, directly |

A machine already in `dying` has its health **frozen**; further damage of its
own making — a fault in `on_dying` — escalates as the language rules and
deals nothing. A tile is never destroyed (`03`), so damage is the only
cause of `death` today.

The causes of damage are five. **A flooded machine loses `flood_damage`**
each tick, and **a fallen bot `fall_damage`** a level (Q65; `09`, `03`). **A fault costs `fault_damage` health**,
charged by the `fault` prologue beside the record it writes, so a program
that faults on every restart dies after `health / fault_damage` faults
instead of looping forever. **An attack costs `attack_damage`** (Q25), landed
in the tick's damage step, where every hit on one target this tick is summed
before the rules below run. **A printer defends itself** (Q30): in the same
step, every printer deals its model's `defence_damage` to every bot of
another team on an adjacent tile, every tick it stands and is powered
(`08`) — with printing (Printing, above) and power
([08-power](../08-power.md)), one of the things in the design that act
without a program, because a building does not decide.
`defence_damage` is per model in data and zero for every model but the
printer.
Nothing else deals damage, and nothing repairs; each is a new question
number if wanted.

[01-language](../01-language/execution.md) fixes what each interrupt does to
*execution*. This table fixes what it does to the machine's **body**, which
is what the prologues and epilogues do beyond the language's rules.

<!-- rows:interrupts -->
| Kind | Raised by | Prologue does to the body | The hook may | Epilogue does to the body |
|---|---|---|---|---|
| `death` | health at or below the threshold, from faults, attacks or a printer's defence; `dying`'s epilogue | nothing | — | removes the machine, at the end of the tick's damage step even when the epilogue ran in its own slice (`06`, step 4); its load or store, and a printer's print, is lost; its tile is then free; a site it was building stays; the team's cap updates if it was a printer |
| `dying` | health at or below zero, from faults, attacks or a printer's defence | cancels the action in progress; freezes health (a printer's print was already lost when its health fell, Printing) | call the senses, `log`, `wait`, `rename`, `set_color` (Q43) and `drop`; any other action is a `ValueError` | nothing beyond raising `death` |
| `fault` | the program | cancels the action in progress; charges `fault_damage` | anything | nothing beyond the restart |
| `low_power` | a bot's charge falling to the level, or the bot waking from being out of power (Q62, Q63; `08`, Low power) | nothing: it is delivered only once the action in progress has completed | anything | nothing: main flow goes on where it was |
| `redeploy` | the command log | cancels the action in progress | — | nothing beyond the swap |
<!-- /rows:interrupts -->

## What this doc leaves open

- **A building that attacks, and repair.** Q25 ruled bots attack and
  nothing else, and the printer's defence (Q30) is its only rule of the
  kind; a turret model or a repair action is a new question number.
- **Further models**: a building that extends senses, a second bot model, a
  second resource. Each is a new question number and a row here.
- **More of power** is [08-power](../08-power.md)'s to list.
