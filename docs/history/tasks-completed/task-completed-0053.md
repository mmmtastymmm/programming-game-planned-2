*Closed record — see [../README.md](../README.md). Not spec.*

# T53 — Dirty water in `sim`

`10`'s Dirty water and Dirty water in a network. `[waste]` in
`data/world.toml`. A tile's `dirt`, in grains. In the water step:
waste dissolving on a wet tile, dirt carried by each gift and by what
a sink takes, drying leaving waste, and decay; with still water still
skipped, and the result the one a walk of every tile gives. In the
network step: dirt lifted with water, held in a tank, landing with
what a spout pours, and `fouled` on a building whose need was met
dirty, which keeps the dirt as waste, with `waste.fouled_damage` in
step 4; a building with no room for that dirt drawing nothing and
clogged. The `purifier` model: no conductor of water, its `pouring` and
`pour`, its draw from its inlet's network into its own tank with the
dirt strained into its store, its tank given to its outlet's network,
and clogged when its store is full. Tests: a heap dissolving when water reaches it; dirt
moving downstream and thinning; a lake fouled and recovering; a film
drying to a heap; a sink taking its share; a pump lifting dirt and a
printer fouled by it; a printer behind a purifier drinking clean from a fouled lake, the
two sides staying two networks, a purifier filling with waste and
passing nothing, a printer with a full store refusing dirty water and
clogged, and one with no direction passing nothing; a spout pouring dirty water out; a tank's dirt decaying;
and the dirt of the world never rising but by dissolving. The golden
replay gains a fouled lake and a purifier.

Completed in `e4bdc1f`, the merge of #162; the task's own commit is
`cd5bc30`. In the water step the amounts of water and where they go
are untouched, and every water test passed as it stood. The step
still skips still water: it keeps the tiles that hold dirt, which
decay walks, and the heaps that have been disturbed, which dissolving
drains, and `stir` is the one notice for water, waste and dirt alike.
The test that holds the skipping step to a walk of every tile walks
waste and dirt too. In the network step every draw is worked out
before it is made, so that a need refused for want of room for its
dirt draws nothing at all. The purifier is no conductor of water,
draws in the spouts' pass into its own tank, and is listed among its
outlet network's buildings. Twenty-four tests in
`crates/sim/tests/dirty.rs`, two of them of this and T52 together,
and thirty-six mutations tried by hand, all caught.

Readings the build made, which `10` now states: a tile left with no
water keeps no dirt, so a grain the rounding leaves there is lost;
and, a share being rounded down, thin dirt in slow water stops moving
and lies until it breaks down, so the dirt of a river does not all
reach its sink. Others it left unstated: a refused need leaves the
building clogged, watered and not fouled, and its own tank still
filled; a pump clogged within a network step keeps its lift for that
step; and a purifier whose two sides are one network may draw from
its own tank, to no effect.

A dirty flood moving across a whole map cost about a tenth more a
water step; clean water cost what it did. No golden hash moved.

The golden replay's part came after, in `a7c5234`, merged as #164 once
T53 was in: the scenario gained a printer that clogs and is emptied, a
landfill, an incinerator fed and burning, a dump with a bot hurt
crossing it, a fouled channel and a purifier that turns itself, each
asserted. It runs 590 ticks where it ran 540, since the waste a clog
needs does not exist before about tick 556; its first 488 hashes are
what they were. A building fouled by dirty water is not in it: on
today's numbers a printer's well covers its whole need and nothing
else drinks.
