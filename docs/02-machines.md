# 02 — Machines

What a machine is, what it senses, and what it does. A machine has a
program, a team, a kind and a name; it senses passively through two shared
senses and acts through a handful of builtins, every one of which is a row in
the cost table. This doc is what the game half of the language crate is built
from, and it is normative: two implementers reading it must produce the same
tick-by-tick behavior (design-invariant DI7). The language itself is
[01-language](01-language.md); this doc names the builtins that language
calls the game's own.

This doc is split Rust-module style: this file is the doorway and holds only
what crosses its parts; each part owns its subject in full. The rulings this
doc owns are a part of their own, [decided](02-machines/decided.md): a doc's
Decided section is what an implementer builds from (CLAUDE.md), so that
part gets a reading pass of its own (design-invariant DI3).

## Parts

| Part | Owns |
|---|---|
| [decided](02-machines/decided.md) | The **Decided** section: every ruling this doc owns, and what the rulings other docs own add to a machine |
| [machine](02-machines/machine.md) | What a machine is — its kind, team, program and name; deployments; the tree of kinds; the model table; sites and pylons |
| [attributes](02-machines/attributes.md) | The attribute table: what a sighting carries, what a remembered tile holds for a building, and what `me()` returns |
| [senses](02-machines/senses.md) | The queries that read what the team senses, remembers and has marked; vision and hearing; sounds and their causes |
| [actions](02-machines/actions.md) | What an action is — its wait, what cancels it, its charge; one row per action builtin; the order actions resolve in across machines |
| [printing-and-health](02-machines/printing-and-health.md) | How a printer prints, by rule; health, the causes of damage, `dying` and `death`; what each interrupt does to a machine's body; what this doc leaves open |

## Invariants that cross the parts

**Occupancy.** A tile holds at most one machine. A bot cannot move onto an
occupied tile, a print needs a free adjacent tile, and a build needs a free
tile.

**Adjacency** is the four tiles sharing an edge, `(x, y±1)` and `(x±1, y)`.
Every rule that says "adjacent" means those four. North is `+y` and east
is `+x` (`03`), and "row then column" means north to south, then west to
east.

### Game modules and builtins

The closed module set (Q13) is the bundle's own files plus the game's
modules. **There are no game modules yet**; every builtin in these parts is
a global name, and a bundle file named `game.py` or the like collides with nothing.
There are no root or trigonometric builtins; a program that needs one writes
it, and `01`'s mention of a root as a possible game builtin is exactly that,
a possibility. Python's `print` does not exist (`01`), and nor does a game
`print`: printers print by rule (Q42), so no program calls one.

### Costs

Every builtin in these parts has a row in the `[game]` table of
[data/language/costs.toml](../data/language/costs.toml), in the shape
[costs](01-language/costs.md) fixed: a base cost, plus `factor.traverse` per
element for a query that returns a list. An action's base cost is charged
when it begins; its wait costs nothing, since the program is paused. Each
also has a charge cost, a row of `[power.cost]` in
[data/machines.toml](../data/machines.toml), which is `08`'s.
