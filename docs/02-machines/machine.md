*Part of [02-machines](../02-machines.md).*

# A machine

Every machine has exactly these four things, and nothing else about it is
identity:

| | Is | Set |
|---|---|---|
| **kind** | `"bot"` or `"building"`; every machine also has a **model** — `"bot"` for a bot, `"printer"`, `"depot"`, `"solar"`, `"charger"`, `"pylon"`, `"pump"`, `"tank"`, `"spout"`, `"aqueduct"`, `"landfill"`, `"composter"`, `"incinerator"`, `"purifier"` or `"site"` for a building | at print or build, never changed |
| **team** | the allegiance it acts for, a small integral `num`; every machine of a team shares senses, memory, stores, deployments and the bot cap | at print or build, from the machine that made it; never changed |
| **program** | the bundle of its **deployment**, which is its model's name: every bot runs the `bot` bundle, a building the bundle deployed to its model (Q42); a site, a pylon, an aqueduct, a landfill and a composter run none | by the command log, through the deployment (Q11) |
| **name** | a `str` of at most `name_max` scalars, for the player's eyes and the log; not identity, not unique, and never read by the sim | at print, to `bot` plus the entity id (`bot17`); at build, a site to the name of the model it will become plus its entity id (`printer23`), and the completed building, a machine of its own, to its model plus its own id (Q42); changed by `rename` |

Two machines with the same team, kind and deployment are the same program in
two bodies, which is Q2's fleet; what tells them apart is the entity `id`,
which the sim assigns and never reuses.

## Deployments

A **deployment** is a named slot that holds a bundle. Deploying (Q3) writes a
bundle into a slot; every machine on that slot takes the new bundle at its
next operation boundary (Q11).

- **One deployment per model that runs a program** (Q42, as Q62, Q67 and
  Q69 amended): a team has exactly `"bot"`, `"printer"`, `"depot"`,
  `"solar"`, `"charger"`, `"pump"`, `"tank"`, `"spout"`, `"incinerator"`
  and `"purifier"`, each from the start, never locked, and no others; a
  `Deploy` naming anything else is refused at submission (`06`). Every
  bot runs the `bot` bundle. A site, a pylon, an aqueduct, a landfill
  and a composter run no program and have no deployment; the building that replaces a site when it completes takes
  its model's, if its model has one.
- **The opening program set** (Q9) is one deploy per deployment the team's
  starting bundles name, agreed for tick 0.

## Kinds

Every kind and model is a row in [data/machines.toml](../../data/machines.toml)
with the numbers below. The list is closed; a new model is a new question
number. The kinds form a tree: what every machine has and does sits at the
root, bots and buildings split below it, and the building models are leaves.

```mermaid
classDiagram
  class machine {
    id
    name
    kind
    model
    team
    deployment
    pos
    health
    charge
    battery
    busy
    progress
    see()
    hear()
    tile()
    tiles()
    me()
    wait()
    log()
    rename()
    plans()
    painted()
    overlaid()
    flooded
    power()
    wires()
    water()
    pipes()
  }
  class bot {
    load
    color
    flat
    pace
    move()
    move_to()
    pick()
    drop()
    recharge()
    build()
    build_nearest()
    deconstruct()
    attack()
    set_color()
    paint()
    unpaint()
    overlay()
    unoverlay()
    wire()
    unwire()
    pipe()
    unpipe()
    dig()
    fill()
    mine()
    dump()
  }
  class building {
    store
    powered
    grid
    water
    tank
    watered
    network
    clogged
    fouled
    dirt
    burning
  }
  class printer {
    printing
  }
  class depot
  class solar
  class charger
  class pylon {
    runs no program
  }
  class pump
  class tank
  class spout {
    pouring
    pour()
  }
  class aqueduct {
    runs no program
  }
  class landfill {
    runs no program
  }
  class composter {
    runs no program
  }
  class incinerator
  class purifier {
    pouring
    pour()
  }
  class site {
    runs no program
  }
  machine <|-- bot
  machine <|-- building
  building <|-- printer
  building <|-- depot
  building <|-- solar
  building <|-- charger
  building <|-- pylon
  building <|-- pump
  building <|-- tank
  building <|-- spout
  building <|-- aqueduct
  building <|-- landfill
  building <|-- composter
  building <|-- incinerator
  building <|-- purifier
  building <|-- site
```

A field is an attribute every machine of that kind carries; a name with
parentheses is a builtin its program may call. Everything at the root is
shared by every kind, so a printer senses exactly as a bot does and a site
carries a team and a position like any building.

| Model | Moves | Store | Made by | Does |
|---|---|---|---|---|
| `bot` | yes | none; a **load** up to its capacity | a printer, in `print_ticks`, under the team's cap | senses, moves, picks, drops, builds, wires, recharges; its calls cost charge (`08`) |
| `printer` | no | no ore; a small capacity for `waste`, which it makes (Q69) | the map, one on each starting tile at tick 0 (`03`); then a bot's `build`, at a price rising with the team's printers and printer sites (Q42) | senses; prints by turns and defends itself, by rule; raises the cap by `bots_per_printer`; generates, and recharges bots (`08`) |
| `depot` | no | capacity per kind, large | a bot's `build` | senses, holds |
| `solar` | no | capacity zero | a bot's `build` (Q62) | senses; generates, by rule (`08`) |
| `charger` | no | capacity zero | a bot's `build` (Q62) | senses; holds charge and recharges bots, by rule (`08`) |
| `pylon` | no | capacity zero | a bot's `build` (Q62) | joins its team's grid across its span (`08`); runs no program |
| `pump` | no | capacity zero | a bot's `build` (Q67) | senses; lifts water off a wet tile beside it, while powered (`09`) |
| `tank` | no | capacity zero | a bot's `build` (Q67) | senses; holds water (`09`) |
| `spout` | no | capacity zero | a bot's `build` (Q67) | senses; pours water onto the tile it faces (`09`) |
| `aqueduct` | no | capacity zero | a bot's `build` (Q67) | joins its team's network across its span (`09`); runs no program |
| `landfill` | no | a very large capacity for `waste` | a bot's `build` (Q69) | keeps waste (`10`); runs no program |
| `composter` | no | a capacity for `waste` | a bot's `build` (Q69) | destroys a little of the waste it holds, every tick (`10`); runs no program |
| `incinerator` | no | a capacity for `waste` | a bot's `build` (Q69) | senses; burns the waste it holds and generates only while it does (`10`, `08`) |
| `purifier` | no | a capacity for `waste` | a bot's `build` (Q69) | senses; passes water one way between two networks and strains its dirt out as waste (`10`) |
| `site` | no | capacity equal to the price of what it becomes (Q42) | a bot's `build`, at once | holds; replaced by its building when full and built |

A **site** is a building for every purpose but one: it has a team, a tile, a
store, ranges and health, and appears in sightings and memory like any
building, but it runs **no program** and has no deployment. When it
completes it is removed and its building placed on its tile as a new
machine with a new entity id (the `build` row, Actions). A **pylon**
(Q62) is a building for every purpose but the same one: it runs no
program and has no deployment. So is an **aqueduct** (Q67), and so are a **landfill** and a **composter** (Q69). `docs/03` says which tiles may be built
on.
