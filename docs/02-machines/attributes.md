*Part of [02-machines](../02-machines.md).*

# A machine's attributes

The attributes are what a sighting carries (Q7), what a remembered tile
holds for a building (Q21), and what `me()` returns for the machine itself.
Every attribute is readable by a program as a field of the record; none is
writable except through an action.

| Attribute | Type | Holds |
|---|---|---|
| `id` | `num`, integral | the entity id, unique for the match, never reused |
| `name` | `str` | the machine's name |
| `kind` | `str` | `"bot"` or `"building"` |
| `model` | `str` | `"bot"`, `"printer"`, `"depot"`, `"solar"`, `"charger"`, `"pylon"`, `"pump"`, `"tank"`, `"spout"`, `"aqueduct"`, `"landfill"`, `"composter"`, `"incinerator"`, `"purifier"` or `"site"` |
| `team` | `num`, integral | the team's number |
| `deployment` | `str` or `None` | the model name whose bundle the machine runs — `"bot"` for every bot (Q42); `None` for a site, a pylon, an aqueduct, a landfill or a composter |
| `pos` | `(num, num)` | the tile it occupies, as `(x, y)`, integral |
| `health` | `num` | current health; the model's maximum is in data |
| `charge` | `num` | the charge its battery holds (`08`); zero on a model with no battery |
| `battery` | `num` | its battery's capacity, the model's in data |
| `busy` | `str` or `None` | the name of the action in progress — any of the [action builtins](actions.md), `"move"` for both move forms — or `None` |
| `load` | `dict` of kind to `num` | a bot's carried resources, every kind present; absent on a building |
| `color` | `str` or `None` | a bot's color, set by `set_color` (Q43), from the paint list `deployment.colors` in [data/machines.toml](../../data/machines.toml); `None` when printed; absent on a building |
| `store` | `dict` of kind to `num` | a building's held resources, every kind present; absent on a bot |
| `progress` | `num` | ticks remaining on `busy`, or on a site's construction; `0` when idle |
| `printing` | `num` | a printer's ticks remaining on its print in progress, `0` when not printing ([Printing](printing-and-health.md#printing)); absent on every other model |
| `flat` | `bool` | whether the bot is out of power, from a call it could not pay for until it wakes (`08`, Q63); absent on a building |
| `powered` | `bool` | whether the last power step powered the building or left it dark (`08`); `False` on a site; absent on a bot |
| `grid` | `num`, integral, or `None` | the label of the grid the last power step found the building on (`08`); `None` on a site; absent on a bot |
| `pace` | `num`, integral | what a bot has gained by keeping moving (`03`, Moving; Q65); absent on a building |
| `flooded` | `bool` | whether the last water step left the machine flooded (`09`, Q65): a bot in more water than it wades, a building or a site on a wet tile |
| `water` | `num` | the water its tank holds, in levels, never above its `tank` (`09`, Q67) |
| `tank` | `num` | the most its tank holds, in levels: its model's `tank` in data, zero where data gives none (`09`) |
| `watered` | `bool` | whether the last network step watered the building or left it dry (`09`); `False` on a site; absent on a bot |
| `network` | `num`, integral, or `None` | the label of the network the last network step found the building on (`09`); `None` on a site; absent on a bot |
| `pouring` | `str` or `None` | the direction a spout pours in, or a purifier passes water in (Q69; `10`), `"n"`, `"e"`, `"s"` or `"w"`, set by `pour`, or `None`, which it is when built (`09`); absent on every other model |
| `clogged` | `bool` | whether the building last had waste to put in its store and no room for all of it — what it would make, or the dirt of water it would use or pass — and so is stopped (`10`, Q69); absent on a bot |
| `fouled` | `bool` | whether the last network step met the building's need with dirty water (`10`); absent on a bot |
| `dirt` | `num` | the dirt in the water its tank holds, in units of waste (`10`); zero where it has no tank |
| `burning` | `bool` | whether the building burned waste in the last power step (`10`, `11`, Q70); `False` on a model that burns none; absent on a bot |
