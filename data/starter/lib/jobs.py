"""The starter bot's jobs, one step at a time.

Each *_step function does one step of its job (a move, a pick, a drop, a
build, a paint or a wire) and returns True, or returns False at once when
its job has nothing to do, so a bot can try them in order:

    while True:
        if clear_step():
            continue
        if low() and recharge_step(True):
            continue
        if waste_step():
            continue
        if build_step():
            continue
        if wire_step():
            continue
        if ground_step():
            continue
        if mark_step():
            continue
        leg, steps = patrol_step(leg, steps)

Plans come from the mark tools in the game (B, P, O, C and G):
`plans(kind)` reads them as (x, y, value) tuples, value None for a plan to
clear. A ground plan's value is the height the tile should be brought to.

A bot goes to recharge when its battery is half empty (low()), so that it
gets there on what it has left. The low-power hook
(interrupts/on_low_power.py) runs recharge_step too, at a fifth, for a bot
that did not make it.

A printer makes waste as it prints, and one whose store is full of it is
clogged: it stops, and prints nothing more until a bot has taken some out.
waste_step keeps that from happening, so it comes before the building.

A burning incinerator stands in smog, and a bot that stands in smog thick
enough loses health every tick (docs/11). So the bots take waste to a
landfill or a composter while one has room (CHOICES), feed an incinerator
from two tiles off (feed), and pick and drop from a spot in clean air when
there is one (reach); and nav.clear_step takes a bot out of smog before it
looks for work, since the looking is what takes the time.
"""

from geo import DIRS, at, same, step, adjacent, neighbors, dist2, direction_to
from sense import known, passable, has_building, buildable, nearest, machines
from sense import ore_sources, charge_sources, earth_sources
from act import try_move, try_move_to, try_pick, try_drop, try_build, try_deconstruct
from act import try_dump
from act import try_paint, try_unpaint, try_overlay, try_unoverlay
from act import try_wire, try_unwire, try_recharge
from act import try_pipe, try_unpipe
from act import try_dig, try_fill, try_mine
from nav import approach, go_to
from share import rank
from nav import march, try_step, smoggy, clear_step, forget

# Ore a bot carries at most (data/machines.toml).
CAPACITY: int = 10
# Steps a patrol leg may take before the bot turns anyway.
LEG_STEPS: int = 40
# Ore one tile of wire costs (data/machines.toml).
WIRE_COST: int = 3
# Earth a bot carries at most (data/machines.toml).
EARTH_ROOM: int = 4
# The share of its battery a bot recharges to before going back to work.
FULL = 0.9
# The share below which a bot goes to recharge before it takes another job.
# Half a battery is enough to cross the first map; the low-power hook, at a
# fifth, is the fallback for a bot that could not get home.
RESERVE = 0.5


# Hauling waste


# What each model's store holds of waste (data/machines.toml). The models
# in KEEPERS are where waste is taken. The others here fill with it as
# they work, a printer as it prints and a purifier as it strains dirty
# water, and are emptied.
WASTE_ROOM: dict[str, int] = {
    "printer": 10,
    "purifier": 20,
    "landfill": 500,
    "composter": 40,
    "incinerator": 40,
}
KEEPERS: list[str] = ["landfill", "composter", "incinerator"]
# Where a load of waste goes, the first choice first: it goes to a keeper
# in a later row only when none in an earlier row has room. A landfill
# and a composter make no smog. An incinerator burns its waste into
# power, and into smog (docs/11), which hurts a bot that stands in it.
# To burn for the power, put the incinerator's row first.
CHOICES: list[list[str]] = [["landfill", "composter"], ["incinerator"]]
# The keepers that make smog while they work (data/machines.toml,
# smog_rate).
SMOKY: list[str] = ["incinerator"]
# The share of its store at which a building is emptied. A full store
# stops the building, so this is well short of full: a printer at half
# has 250 ticks of printing left in it.
HAUL_AT = 0.5
# How many bots go to empty one building.
HAULERS: int = 2
# How many times in a row a bot looks only at the buildings it knows make
# waste, which is cheap, before it looks again for new ones (waste_due).
WATCH: int = 10
# The team's buildings that make waste, where this bot last found them,
# and how many cheap looks are left before it finds them again.
watch: dict = {"at": [], "left": 0}
# For a team with nowhere to keep waste, which dumps it on the ground in
# one heap, the tip (find_tip). The tip is at least TIP_NEAR tiles from
# the row and from the column of the team's building that makes waste,
# and at most TIP_FAR; and the ground is open for TIP_CLEAR tiles round
# it, each way.
TIP_NEAR: int = 3
TIP_FAR: int = 6
TIP_CLEAR: int = 2
# The four quarters a tip is looked for in, the north-east first.
CORNERS: list[tuple[int, int]] = [(1, 1), (1, -1), (-1, -1), (-1, 1)]
# The tip this bot dumps on, and the tips it found no way to.
tip: dict = {"at": None, "barred": []}


def waste_step() -> bool:
    """One step of hauling waste; False when this bot has none to haul.

    A bot carrying waste takes it to the nearest of the team's landfills
    and composters with room for it, or to an incinerator if only that
    has room (unload_step, CHOICES), or with none of those dumps it on
    the ground away from the base (dump_step).
    Otherwise it looks for a building of the team's to empty: one that
    makes waste and holds HAUL_AT of what its store has room for, the
    fullest first. HAULERS bots go to each, the nearest ones (waste_job);
    the rest get on with their other jobs.

    pick("waste") takes from whichever building beside the bot has the
    lowest id, and drop("waste") fills whichever has the most room, a
    printer too. So the bot picks and drops only from a tile where that
    is the building it means (picks_from, drops_into): it never puts
    waste back into a printer or a purifier.
    """
    bot = me()
    if bot.load["waste"] > 0:
        return unload_step(bot, see())
    if not waste_due(bot.team):
        return False
    # One look at the machines in sight serves the rest of the step.
    seen = see()
    source = waste_job(bot, seen)
    if source is None:
        return False
    stores = [m for m in seen if m.model in WASTE_ROOM]
    spots = [
        q
        for q in neighbors(source.pos)
        if passable(q[0], q[1]) and picks_from(q, stores) == source.id
    ]
    if not spots:
        return False
    if reach(spots, bot, seen) and not try_pick("waste"):
        wait(1)
    return True


def brimming(m: Machine, team: int) -> bool:
    """True if m is a building of `team` that makes waste and holds at
    least HAUL_AT of what its store has room for: one to empty."""
    if m.team != team or m.model not in WASTE_ROOM or m.model in KEEPERS:
        return False
    return m.store["waste"] >= WASTE_ROOM[m.model] * HAUL_AT


def waste_due(team: int) -> bool:
    """True if a building of the team's is due to be emptied.

    This runs every time round the bot's loop, so it is cheap: it reads
    the tiles of the buildings it knows make waste, a few units each,
    where see() costs a unit for every machine in sight and more to go
    through them. One call in WATCH looks through see() for buildings
    built since. A building no machine of the team sees reads as it was
    when last seen.
    """
    if watch["left"] <= 0:
        watch["left"] = WATCH
        watch["at"] = [
            m.pos
            for m in see()
            if m.model in WASTE_ROOM and m.team == team and m.model not in KEEPERS
        ]
    watch["left"] -= 1
    for p in watch["at"]:
        b = tile(p[0], p[1]).building
        if b is not None and brimming(b, team):
            return True
    return False


def waste_job(bot: Machine, seen: list[Machine]) -> Machine | None:
    """The building the bot should go and empty, or None. `seen` is what
    see() returned.

    The team's buildings that make waste and hold at least HAUL_AT of
    their store's room (brimming), the fullest first. Each is the job of
    the HAULERS bots nearest it, the lower id among equals, counting only
    bots that could go: not out of power and not flooded. So a bot beside
    the printer takes the job from one across the map, and as a bot
    carries its load away the next nearest comes for what is left.
    """
    full = []
    others = []
    for m in seen:
        if m.team != bot.team:
            continue
        if m.model == "bot":
            if m.id != bot.id and not m.flat and not m.flooded:
                others.append(m)
        elif brimming(m, bot.team):
            full.append(m)
    full.sort(key=lambda m: m.store["waste"] / WASTE_ROOM[m.model], reverse=True)
    for source in full:
        far = dist2(bot.pos, source.pos)
        ahead = 0
        for m in others:
            d = dist2(m.pos, source.pos)
            if d < far or (d == far and m.id < bot.id):
                ahead += 1
        if ahead < HAULERS:
            return source
    return None


def picks_from(p: tuple[int, int], stores: list[Machine]) -> int | None:
    """The id of the building pick("waste") takes from for a bot on p: of
    those beside p that hold waste, the one with the lowest id. None if
    there is none, and the pick is off the ground. `stores` is every
    building in sight with a store for waste, any team's: pick and drop
    do not ask whose a building is."""
    best = None
    for m in stores:
        if adjacent(m.pos, p) and m.store["waste"] > 0:
            if best is None or m.id < best:
                best = m.id
    return best


def drops_into(p: tuple[int, int], stores: list[Machine]) -> Machine | None:
    """The building drop("waste") fills for a bot on p: of those beside p,
    the one with the most room for it, the lowest id among equals. None
    if none has room."""
    best = None
    most = 0
    for m in stores:
        room = WASTE_ROOM[m.model] - m.store["waste"]
        if adjacent(m.pos, p) and room > 0:
            if room > most or (room == most and m.id < best.id):
                best = m
                most = room
    return best


def stand_on(spots: list[tuple[int, int]], bot: Machine, seen: list[Machine]) -> bool:
    """True if the bot stands on one of spots. If not, it walks toward
    the nearest, a stride at most, and this is False: by the time it is
    there things may have changed, so the caller looks again. A spot
    another bot stands on is left for a free one, if there is one."""
    if at(bot.pos) in spots:
        return True
    taken = [at(m.pos) for m in seen if m.model == "bot" and m.id != bot.id]
    free = [q for q in spots if q not in taken]
    go_to(nearest(free if free else spots))
    return False


def reach(spots: list[tuple[int, int]], bot: Machine, seen: list[Machine]) -> bool:
    """True once the bot stands on one of spots, ready to pick or drop;
    until then it walks toward one, a stride at most, and this is False.

    A bot in smog of nav.SMOG_HARM or more loses health every tick, so
    it stands on a spot in clean air if there is one (stand_on). With
    every spot in such smog it goes to one all the same, and this is
    True as it arrives, not when it is next called: the bot's program
    takes it out of smog before it looks for work (nav.clear_step), so
    a bot that did not act on arriving would never act.
    """
    clean = [q for q in spots if not smoggy(q)]
    if clean:
        return stand_on(clean, bot, seen)
    return stand_on(spots, bot, seen) or at(me().pos) in spots


def unload_step(bot: Machine, seen: list[Machine]) -> bool:
    """One step of taking the waste the bot carries where it goes; always
    True.

    It goes to the nearest of the team's keepers with room for the whole
    load, or failing that the nearest with any room: a landfill or a
    composter, and an incinerator only when none of those has room
    (CHOICES). It is dropped from a tile where the drop goes into one of
    the team's keepers (drops_into); a keeper that makes smog is fed
    from a door (feed). With no keeper, the load is dumped on the ground
    (dump_step).
    """
    team = bot.team
    load = bot.load["waste"]
    stores = [m for m in seen if m.model in WASTE_ROOM]
    for models in CHOICES:
        for whole in [True, False]:
            # see() answers nearest first, so the first keeper that will
            # do is the nearest.
            for keeper in stores:
                if keeper.team != team or keeper.model not in models:
                    continue
                room = WASTE_ROOM[keeper.model] - keeper.store["waste"]
                if room <= 0 or (whole and room < load):
                    continue
                spots = []
                for q in neighbors(keeper.pos):
                    into = drops_into(q, stores)
                    if into is not None and into.team == team and into.model in KEEPERS:
                        if passable(q[0], q[1]):
                            spots.append(q)
                if spots:
                    if keeper.model in SMOKY:
                        feed(keeper.pos, spots, bot)
                    elif reach(spots, bot, seen) and not try_drop("waste"):
                        wait(1)
                    return True
    return dump_step()


def feed(burner: tuple[int, int], spots: list[tuple[int, int]], bot: Machine) -> None:
    """One step of dropping the bot's waste into the keeper on burner,
    one that makes smog, from one of spots.

    A burning incinerator stands in smog, thick enough on every tile
    beside it to hurt a bot (nav.SMOG_HARM), and a bot's looking takes
    many ticks. So the bot looks from a door: the tile straight out from
    a spot, two from the keeper, where the air is clean. It walks to a
    door, and called again there it steps in, drops and steps straight
    back out, three ticks in the smog. It goes by a door when the keeper
    is cold as well: one that is fed burns, and the tiles beside it are
    thick with smog a few ticks later.

    With no door in clean air it goes straight to a spot and drops as
    it arrives.
    """
    here = at(bot.pos)
    if here not in spots:
        # Each door, and the spot it opens onto.
        doors = {}
        for spot in spots:
            q = (2 * spot[0] - burner[0], 2 * spot[1] - burner[1])
            # On the map, which an unknown tile this near a building of
            # the team's is not.
            if known(q[0], q[1]) and passable(q[0], q[1]) and not smoggy(q):
                doors[q] = spot
        if here in doors:
            # In, if no bot is in the way.
            spot = doors[here]
            if not try_step(direction_to(here, spot), False, True):
                wait(1)
                return
            if at(me().pos) != spot:
                return
        elif doors:
            # A fresh look at who stands where: finding the keeper took a
            # while.
            seen = see()
            stand_on(free_doors([q for q in doors], bot, seen), bot, seen)
            return
        elif not go_to(nearest(spots)):
            return
    if not try_drop("waste"):
        wait(1)
    elif not back_off(burner):
        # A bot stands on the door: out by any other way.
        clear_step()


def free_doors(
    doors: list[tuple[int, int]], bot: Machine, seen: list[Machine]
) -> list[tuple[int, int]]:
    """The doors this bot may make for: all of doors, less those another
    bot of the team's carrying waste will take. `seen` is what see()
    returned.

    Two bots that set out for one door meet at it, and the one that
    finds it taken is shouldered into the smog. So a door is left to
    another carrier that is nearer it, or that has a lower id and no
    door nearer; unless that leaves this bot none.
    """
    here = at(bot.pos)
    mine = [q for q in doors]
    for m in seen:
        if m.team != bot.team or m.model != "bot" or m.id == bot.id:
            continue
        if m.load["waste"] <= 0:
            continue
        theirs = None
        for q in doors:
            d = dist2(q, m.pos)
            if theirs is None or d < dist2(theirs, m.pos):
                theirs = q
            if d < dist2(q, here) and q in mine:
                mine.remove(q)
        if m.id < bot.id and theirs in mine:
            mine.remove(theirs)
    return mine if mine else doors


def back_off(p: tuple[int, int]) -> bool:
    """Step straight back from the building on p, which the bot stands
    beside; True if it moved. A bot passing behind it is gone in a tick,
    so it tries twice."""
    d = direction_to(p, me().pos)
    if try_step(d):
        return True
    wait(1)
    return try_step(d)


def dump_step() -> bool:
    """One step of dumping the waste this bot carries on the ground, for a
    team with nowhere to keep it; always True.

    Waste on the ground hurts a bot that stands on it, and nothing can be
    built on it, but a clogged printer is worse. The bot carries its load
    to the tip (find_tip), stands beside the tip and dumps onto it, so
    the team's waste lies in one heap that nav keeps bots off. It goes on
    using the tip it found for as long as that tile takes a dump. If it
    finds no way there it looks for another, and with nowhere fit for a
    tip it dumps beside where it stands.
    """
    if tip["at"] is None or not open_ground(tip["at"], 0):
        tip["at"] = find_tip()
    spot = tip["at"]
    if spot is None:
        here = at(me().pos)
        for q in neighbors(here) + [here]:
            if try_dump("waste", q[0], q[1]):
                return True
        wait(1)
        return True
    near = approach(spot)
    if near is None:
        tip["barred"].append(spot)
        tip["at"] = None
    elif near and not try_dump("waste", spot[0], spot[1]):
        wait(1)
    return True


def find_tip() -> tuple[int, int] | None:
    """The tile to dump waste on, or None if there is nowhere fit.

    The rule gives every bot the same answer, so the waste makes one
    heap: of the tiles a tip may be on (tip_spots), in their order,

    1. one that holds waste already, which is the heap; else
    2. the first with open ground all round it, TIP_CLEAR tiles each way
       (open_ground): that far from every building, plan to build,
       deposit and water, and from the map's edge, which a patrol
       follows; else
    3. the same with less open ground round it, down to the tile alone.

    Looking costs some tens of ticks of thinking where the ground is
    crowded, so a bot keeps the tip it found (dump_step).
    """
    home = me().pos
    for m in machines():
        if m.model in WASTE_ROOM and m.model not in KEEPERS:
            home = m.pos
            break
    spots = [p for p in tip_spots(home) if p not in tip["barred"]]
    for p in spots:
        t = tile(p[0], p[1])
        if t is not None and t.waste > 0 and open_ground(p, 0):
            return p
    for clear in range(TIP_CLEAR, -1, -1):
        for p in spots:
            if open_ground(p, clear):
                return p
    return None


def tip_spots(home: tuple[int, int]) -> list[tuple[int, int]]:
    """The tiles a tip for the building on home may be on, the farthest
    first: at most TIP_FAR tiles from home each way, and at least
    TIP_NEAR from its row and from its column. Bots come and go along
    the rows and columns beside a building, and a bot stepping aside for
    another lands a tile further out, so the tip is clear of those."""
    spots = []
    for far in range(TIP_FAR, TIP_NEAR - 1, -1):
        for near in range(TIP_NEAR, far + 1):
            for c in CORNERS:
                spots.append((home[0] + c[0] * far, home[1] + c[1] * near))
                if near != far:
                    spots.append((home[0] + c[0] * near, home[1] + c[1] * far))
    return spots


def open_ground(p: tuple[int, int], clear: int) -> bool:
    """True if p and every tile within `clear` of it, each way, is open:
    ground the team has seen, dry, with no building, site, deposit,
    spring or sink on it, and nothing planned to be built or dug there."""
    box = tiles(p[0] - clear, p[1] - clear, p[0] + clear, p[1] + clear)
    side = clear * 2 + 1
    # tiles() leaves out what is off the map and what was never seen.
    if len(box) < side * side:
        return False
    for t in box:
        if t.terrain != "ground" or t.water > 0 or t.building is not None:
            return False
        if t.deposit is not None or t.spring is not None or t.sink is not None:
            return False
        if t.plans["building"] is not None or t.plans["ground"] is not None:
            return False
    return True


# Building


def build_step() -> bool:
    """One step of building; False when there is nothing it can do.

    Takes down a building under a plan to clear it first. Otherwise fetches
    ore, carries it to the nearest planned or unfinished site, places the
    site beside a plan, and drops the ore in.
    """
    plan = plans("building")
    teardown = [(p[0], p[1]) for p in plan if p[2] is None and has_building(p[0], p[1])]
    target = nearest(teardown)
    if target is not None:
        if approach(target) and not try_deconstruct(target[0], target[1]):
            wait(1)
        return True
    sites = [(p[0], p[1]) for p in plan if p[2] is not None and buildable(p[0], p[1])]
    for m in machines("site"):
        if m.progress == 0:
            sites.append(m.pos)
    if not sites:
        return False
    load = me().load["ore"]
    if load < CAPACITY:
        source = nearest(ore_sources())
        if source is not None:
            if approach(source) and not try_pick("ore"):
                wait(1)
            return True
        if load == 0:
            return False
    target = nearest(sites)
    if approach(target):
        for p in plan:
            if same(p, target) and p[2] is not None:
                try_build(p[2], p[0], p[1])
        if not try_drop("ore"):
            wait(1)
    return True


# Wiring


def wire_step() -> bool:
    """One step of wiring; False when there is no wire plan to act on.

    Takes up wire planned for removal first. Otherwise fetches ore, since a
    tile of wire costs WIRE_COST, and lays the nearest planned wire.
    """
    plan = plans("wire")
    target = nearest([(p[0], p[1]) for p in plan if p[2] is None])
    if target is not None:
        if approach(target) and not try_unwire(target[0], target[1]):
            wait(1)
        return True
    lay = [(p[0], p[1]) for p in plan if p[2] is not None]
    if not lay:
        return False
    if me().load["ore"] < WIRE_COST:
        source = nearest(ore_sources())
        if source is None:
            return False
        if approach(source) and not try_pick("ore"):
            wait(1)
        return True
    target = nearest(lay)
    if approach(target) and not try_wire(target[0], target[1]):
        wait(1)
    return True


# Piping


# Ore one tile of pipe costs (data/machines.toml).
PIPE_COST: int = 3


def pipe_step() -> bool:
    """One step of piping; False when there is no pipe plan to act on.

    Pipe is wire's twin: it joins buildings into a water network as wire
    joins them into a grid. Takes up pipe planned for removal first.
    Otherwise fetches ore, since a tile of pipe costs PIPE_COST, and lays
    the nearest planned pipe.
    """
    plan = plans("pipe")
    target = nearest([(p[0], p[1]) for p in plan if p[2] is None])
    if target is not None:
        if approach(target) and not try_unpipe(target[0], target[1]):
            wait(1)
        return True
    lay = [(p[0], p[1]) for p in plan if p[2] is not None]
    if not lay:
        return False
    if me().load["ore"] < PIPE_COST:
        source = nearest(ore_sources())
        if source is None:
            return False
        if approach(source) and not try_pick("ore"):
            wait(1)
        return True
    target = nearest(lay)
    if approach(target) and not try_pipe(target[0], target[1]):
        wait(1)
    return True


# Shaping the ground


def ground_step() -> bool:
    """One step of shaping the ground; False when there is no ground plan
    to act on.

    A ground plan is a height. Rock under one is mined; a tile above its
    plan is dug down, a level a dig, and its earth goes into the load; a
    tile below its plan is filled, a level a fill, from the load. A bot
    with earth fills first. One with a full load and nothing to fill
    takes the earth to a depot, and one with a fill to do and no earth
    fetches some from a depot: with no depot, digging stops at a full
    load and filling waits for a dig.

    A dig or a fill is a whole level whoever does it, so two bots on one
    tile would take it a level too far. Each tile is therefore one bot's:
    the plans are dealt out by rank, and a bot leaves alone a tile that
    another is already at work on.
    """
    mines, digs, fills = [], [], []
    for p in plans("ground"):
        t = tile(p[0], p[1])
        if t is None:
            continue
        if t.terrain == "rock":
            mines.append((p[0], p[1]))
        elif t.height > p[2]:
            digs.append((p[0], p[1]))
        elif t.height < p[2]:
            fills.append((p[0], p[1]))
    if not mines and not digs and not fills:
        return False
    place, bots = rank()
    digs = [p for i, p in enumerate(digs) if i % bots == place and not at_work(p)]
    fills = [p for i, p in enumerate(fills) if i % bots == place and not at_work(p)]
    earth = me().load["earth"]
    if fills and earth >= 1:
        target = nearest(fills)
        if approach(target) and not try_fill(target[0], target[1]):
            wait(1)
        return True
    if mines:
        target = nearest(mines)
        if approach(target) and not try_mine(target[0], target[1]):
            wait(1)
        return True
    if digs and earth < EARTH_ROOM:
        target = nearest(digs)
        if approach(target) and not try_dig(target[0], target[1]):
            wait(1)
        return True
    if digs:
        # A full load: somewhere has to take the earth.
        depot = nearest([m.pos for m in machines("depot", me().team)])
        if depot is None:
            return False
        if approach(depot) and not try_drop("earth"):
            wait(1)
        return True
    if fills:
        source = nearest(earth_sources())
        if source is None:
            return False
        if approach(source) and not try_pick("earth"):
            wait(1)
        return True
    return False


def at_work(p: tuple[int, int]) -> bool:
    """Whether p is another bot's for now: one of the team's stands on it,
    so it cannot be dug or filled, or one beside it is digging or filling.
    Two bots each standing on the tile the other wants would otherwise
    wait on each other for ever."""
    for m in machines("bot", me().team):
        if m.id == me().id:
            continue
        if same(m.pos, p) or (m.busy in ("dig", "fill") and adjacent(m.pos, p)):
            return True
    return False


# Recharging


def low() -> bool:
    """True once the battery is below RESERVE of what it holds: time to go
    and recharge, while there is charge enough to get there."""
    m = me()
    return m.charge < m.battery * RESERVE


def recharge_step(search: bool = False) -> bool:
    """One step toward a nearly full battery; False once it is, or when
    there is nothing more this step can do about it.

    Heads for the team's nearest powered building holding charge and
    recharges there; a recharge moves only so much at a time, so call it
    until it returns False. It gives up rather than wait beside a building
    that has run low.

    search: find a way round rock and water, as the other jobs do, and
    round smog. Leave it False in the low-power hook, which has a budget
    a route search could use up: the bot then takes move_to's one greedy
    step and searches for nothing.
    """
    m = me()
    if m.charge >= m.battery * FULL:
        return False
    target = nearest(charge_sources())
    if target is None:
        return False
    if search:
        # It recharges as it arrives: a bot whose only place beside the
        # building is in smog acts before its program takes it out again
        # (nav.clear_step).
        near = approach(target)
        if near:
            return try_recharge()
        return near is not None
    if adjacent(m.pos, target):
        return try_recharge()
    if not try_move_to(target[0], target[1]):
        wait(1)
    return True


# Painting


def mark_jobs() -> list[tuple[int, int, str, str | None]]:
    """Every paint and overlay plan there is something to do about, as
    (x, y, slot, value) tuples, slot "paint" or "overlay"."""
    jobs = []
    for slot in ["paint", "overlay"]:
        for p in plans(slot):
            t = tile(p[0], p[1])
            # A clear on a tile with nothing to clear can never be done.
            if p[2] is None and t is not None:
                now = t.paint if slot == "paint" else t.overlay
                if now is None:
                    continue
            jobs.append((p[0], p[1], slot, p[2]))
    return jobs


def do_mark(job: tuple[int, int, str, str | None]) -> bool:
    """Carry out one mark job on its adjacent tile; True if it started."""
    x, y, slot, value = job
    if slot == "paint":
        return try_unpaint(x, y) if value is None else try_paint(x, y)
    return try_unoverlay(x, y) if value is None else try_overlay(x, y)


def mark_step() -> bool:
    """One step of painting; False when there is nothing to paint."""
    jobs = mark_jobs()
    target = nearest([(j[0], j[1]) for j in jobs])
    if target is None:
        return False
    if approach(target):
        for j in jobs:
            if same(j, target):
                if not do_mark(j):
                    wait(1)
                break
    return True


# Patrolling


def patrol_step(leg: int, steps: int) -> tuple[int, int]:
    """One stretch of the patrol, which uncovers the map as it goes.

    leg is the direction being walked (an index into DIRS) and steps how
    many steps this leg has taken; returns both for the next call. The bot
    walks straight, a stride of steps at a time (nav.march), until the leg
    has taken LEG_STEPS steps or the tile ahead is not one it may step
    onto: off the map, rock, a building, a cliff up or down, water
    deeper than it wades, waste, or smog that would harm it. Then it
    turns right and starts the next leg. It never steps off a drop, and
    where another bot stands in its way it steps round it. Walking to
    each edge in turn and turning rounds the map, so the loop grows with
    the map and the patrol costs the same on any: two tiles looked at
    for each step.

    The steps of a stride follow one another without the bot's other jobs
    being looked for in between, which is what lets it reach its full
    pace and hold it; they are looked for again between strides.
    """
    # A bot on patrol follows no route: one left over from a job would
    # keep it where it stands in smog (nav.clear_step).
    forget()
    if steps < LEG_STEPS:
        took = march(DIRS[leg])
        if took:
            return leg, steps + took
    return (leg + 1) % 4, 0
