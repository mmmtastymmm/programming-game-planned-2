"""Getting a bot from here to there, over ground that has a height.

A bot steps between tiles at most one level apart, and into water no
deeper than it wades. A tile lower by more than that is a drop: only
`move(dir)` takes one, and the bot falls and is hurt. Nothing here drops
unless you ask it to (`try_step(d, drop=True)`): walking is done with the
game's `move_to`, which only ever steps, and `try_step` looks at the
ground before it moves.

`move_to` takes one greedy step: toward the target, round nothing. It
walks into dead ends behind rock, cliffs and deep water. go_to and
approach use it while it makes progress, and when the bot is boxed in or
starts pacing back and forth they search for a route and follow it.

A bot gathers pace by keeping moving: its next move must begin in the
tick after the last one ended, and a tick's thinking is 200 units. So
go_to and approach each walk up to STRIDE steps before they return, a
step costing well under a tick, and a bot on a clear path holds its full
pace for the whole stride. The program that called them thinks again
only between strides, when deciding what to do next may cost it its pace.

Searching is expensive. path() looks at tiles one by one, roughly 100
units for each, so a long search spends many ticks of thinking (the
bot still acts, a little later). The search stays inside a box round the
start and the goal, a narrow one first (NEAR) and then a wider (MARGIN),
and gives up after SEARCH_LIMIT tiles; raise them to find longer detours,
lower them to save budget.

Each machine keeps its own route between calls, so call go_to or approach
in a loop:

    while not go_to((5, 3)):
        pass

A flooded bot (in water deeper than it wades) cannot move, and go_to and
approach then work on getting it out: see escape_step.

Waste lying on a tile hurts a bot that stands on it, a little every tick.
So before each step go_to and approach look at the tile `move_to` would
take the bot onto, and if waste lies on it they step round it (skirt);
`try_step` and `march` refuse such a tile, so a patrol turns at it, and
a searched route (path) keeps off waste. With no way round, the bot
crosses. One thing can still put a bot on waste: `move_to` steps aside
when another bot stands where it was going, onto whatever is there.

Smog is kept out of in the same way. A burning incinerator stands in a
plume of it, and a bot on a tile whose smog has reached SMOG_HARM loses
health every tick, as it does on waste: so a step, a patrol and a route
treat such a tile as they treat one that holds waste, round it where
there is a way and through it where there is none. Smog comes and goes
with the burning, so a bot may find itself in it all the same, and a
bot thinks for many ticks between one job and the next: clear_step
takes it out to clean air, and the starter bot calls that before it
looks for work. A search for a route is a long think too, and a bot
steps out to thin air before it begins one.
"""

from geo import DIRS, OFFSETS, at, same, neighbors
from act import try_move, try_move_to, try_dig, try_fill

# How many levels up or down one step may go (data/world.toml, height.step).
STEP: int = 1
# The deepest water, in levels, a bot walks into (data/world.toml, water.wade).
WADE: int = 1
# Earth a bot carries at most (data/machines.toml).
EARTH_ROOM: int = 4
# The smog on a tile at which a bot standing there loses health
# (data/world.toml, smog.harm).
SMOG_HARM: int = 60
# The smog a bot steps out of before it stands for long to search for a
# route: half of what harms, since a plume grows while a bot thinks.
THIN: int = 30
# How far clear_step looks, in tiles, for clean air to walk to.
AIR: int = 5
# How far beyond the box round the start and the goal a route may wander.
MARGIN: int = 4
# The same, for the quick search that is tried first.
NEAR: int = 2
# The most tiles one search looks at before it gives up.
SEARCH_LIMIT: int = 150
# How many recent tiles to remember; standing on one again means pacing.
TRAIL: int = 6
# The most steps one call of go_to or approach walks before it returns.
STRIDE: int = 8
# How far a tile's water must stand above a flooded bot's own, in levels,
# for the bot to take it for a stream running in and dam it.
STREAM = 0.1

# What one move toward a goal came to: a step on a clear path, something
# slower (a search, a wait, a dig), or a search that found no route.
STEPPED: int = 2
SLOW: int = 1
NO_ROUTE: int = 0

# The route being followed. A function cannot rebind a module's name, but it
# can change a dict the name holds, so the state lives here. "at" is the
# tile the last step along the route should have reached, and "aired"
# whether the bot has stepped out of smog to search (advance).
route: dict = {"aim": None, "steps": [], "at": None, "trail": [], "aired": False}
# The map's edges, once a bot has stood at them: the last row or column
# on the map on each side.
edge: dict = {"n": None, "e": None, "s": None, "w": None}
# The tile a flooded bot is digging down to drain its own (escape_step).
sump: dict = {"at": None}
# Whether the last search passed over a tile for the waste on it, or for
# the smog over it (path).
shut: dict = {"waste": False}


# Looking at the ground


def standable(t: Tile | None) -> bool:
    """True if a bot may stand on the tile record t: ground, with no
    building, under water no deeper than WADE. An unknown tile (None)
    counts, so a route may lead into the fog."""
    return t is None or (
        t.terrain == "ground" and t.building is None and t.water <= WADE
    )


def can_step(d: str) -> bool:
    """True if the tile one step in direction d is one a bot may step
    onto from here: on the map, ground, with no building, at most STEP
    levels higher or lower, and under water no deeper than WADE.

    Another bot standing there does not count, since it will move.
    """
    here = me().pos
    o = OFFSETS[d]
    t = tile(here[0] + o[0], here[1] + o[1])
    # A bot always sees the tiles around it: one it does not know is off
    # the map.
    if t is None or not standable(t):
        return False
    return abs(t.height - tile(here[0], here[1]).height) <= STEP


def try_step(d: str, drop: bool = False, foul: bool = False) -> bool:
    """Step one tile in direction d if the ground allows it; True if the
    bot moved.

    Unlike `try_move`, it never takes a drop: a tile lower by more than
    STEP is refused, and so is a cliff up, deep water, rock, a building
    and the map's edge. Pass drop=True to step off a drop as well, and
    fall.

    A tile that holds waste is refused too, and one in smog of
    SMOG_HARM or more, since a bot standing on either loses health every
    tick: pass foul=True to step onto it.

    A bot with pace that moves into a standing bot bonks it a tile
    onward, off a cliff if there is one. So a bot with pace steps with
    `move_to` here, which never bonks: if another bot is in the way it
    steps aside instead, and this still returns True.
    """
    m = me()
    here = m.pos
    o = OFFSETS[d]
    x = here[0] + o[0]
    y = here[1] + o[1]
    if drop:
        return try_move(d)
    t = tile(x, y)
    if t is None or not standable(t):
        return False
    if (t.waste > 0 or t.smog >= SMOG_HARM) and not foul:
        return False
    if abs(t.height - tile(here[0], here[1]).height) > STEP:
        return False
    if m.pace > 0:
        return try_move_to(x, y)
    return try_move(d)


def march(d: str, most: int = STRIDE) -> int:
    """Walk in direction d, up to `most` steps, stopping where the next
    would not be a step; returns how many it took.

    The steps follow one another without a pause, so a bot on a clear
    run reaches its full pace and holds it.
    """
    took = 0
    while took < most and try_step(d):
        took += 1
    return took


def learn_edges(here: tuple[int, int]) -> None:
    """Remember any edge of the map the bot is standing at: a tile beside
    it that the team does not know is off the map."""
    if edge["n"] is None and tile(here[0], here[1] + 1) is None:
        edge["n"] = here[1]
    if edge["e"] is None and tile(here[0] + 1, here[1]) is None:
        edge["e"] = here[0]
    if edge["s"] is None and tile(here[0], here[1] - 1) is None:
        edge["s"] = here[1]
    if edge["w"] is None and tile(here[0] - 1, here[1]) is None:
        edge["w"] = here[0]


# Finding a route


def path(
    goals: list[tuple[int, int]],
    limit: int = SEARCH_LIMIT,
    margin: int = MARGIN,
    foul: bool = False,
) -> list[str] | None:
    """The shortest list of directions from here to any tile in goals,
    by steps a bot may take, that stays within `margin` tiles of the
    box round here and the goals.

    A route keeps off tiles that hold waste and tiles in smog of
    SMOG_HARM or more, but for the goals themselves, and shut["waste"]
    says afterward whether the search passed over any tile for either.
    Pass foul=True for a route that may cross them.

    Returns [] when already on a goal, and None when no route is found
    within the search box and limit. A route goes only between tiles at
    most STEP levels apart, so it climbs a hill by its steps and never
    crosses a cliff, up or down; and only over ground with no building
    and no water deeper than WADE. An unknown tile is taken to be open,
    so a route may run into the fog, where a step along it may turn out
    not to be one; the map's edges, once a bot has stood at them, are
    not crossed. Other bots are ignored, since they move.

    What hides ground from sight is higher ground: the top of a cliff is
    not seen from its foot. So an unknown tile is taken to be as high as
    the highest tile beside it that the search has looked at, and a
    route does not run up a cliff face into the fog behind it.

    Costs roughly 100 units per tile searched, more in the fog: at
    most SEARCH_LIMIT tiles, so a search that fails for want of a route
    takes some seventy ticks.
    """
    shut["waste"] = False
    here = at(me().pos)
    wanted = set([at(g) for g in goals])
    if here in wanted:
        return []
    if not wanted:
        return None
    learn_edges(here)
    xs = [here[0]] + [g[0] for g in wanted]
    ys = [here[1]] + [g[1] for g in wanted]
    x0 = min(xs) - margin
    x1 = max(xs) + margin
    y0 = min(ys) - margin
    y1 = max(ys) + margin
    if edge["w"] is not None:
        x0 = max(x0, edge["w"])
    if edge["e"] is not None:
        x1 = min(x1, edge["e"])
    if edge["s"] is not None:
        y0 = max(y0, edge["s"])
    if edge["n"] is not None:
        y1 = min(y1, edge["n"])
    # The search is the inner loop, so it is written to be cheap. The
    # box's tiles are numbered row by row from its south-west corner,
    # with a ring of closed tiles round it: a tile's neighbours are then
    # its number plus or minus one (east, west) or plus or minus a row
    # (north, south), and the ring ends the search at the box's sides
    # with no test for them. Tile (x, y) is number
    # (x - bx) + (y - by) * row.
    bx = x0 - 1
    by = y0 - 1
    row = x1 - x0 + 3
    rows = y1 - y0 + 3
    # came: for each tile reached, the tile it was reached from and the
    # direction taken; None for the start and for a tile no bot may
    # stand on. high: the height of each tile looked at that a bot may
    # stand on, reached or not.
    came = {}
    top = (rows - 1) * row
    for x in range(row):
        came[x] = None
        came[x + top] = None
    for y in range(rows):
        came[y * row] = None
        came[y * row + row - 1] = None
    targets = set()
    for g in wanted:
        if g[0] >= x0 and g[0] <= x1 and g[1] >= y0 and g[1] <= y1:
            targets.add(g[0] - bx + (g[1] - by) * row)
    if not targets:
        return None
    start = here[0] - bx + (here[1] - by) * row
    came[start] = None
    high = {start: tile(here[0], here[1]).height}
    ways = [row, 1, -row, -1]
    names = {row: "n", 1: "e", -row: "s", -1: "w"}
    frontier = [start]
    i = 0
    while i < len(frontier) and i < limit:
        p = frontier[i]
        i += 1
        ph = high[p]
        for way in ways:
            q = p + way
            if q in came:
                continue
            x = q % row + bx
            y = q // row + by
            t = tile(x, y)
            if t is None:
                qh = ph
                for side in ways:
                    h = high.get(q + side)
                    if h is not None and h > qh:
                        qh = h
            elif t.terrain != "ground" or t.building is not None or t.water > WADE:
                came[q] = None
                continue
            elif (t.waste > 0 or t.smog >= SMOG_HARM) and not foul and q not in targets:
                shut["waste"] = True
                came[q] = None
                continue
            else:
                qh = t.height
            high[q] = qh
            # A cliff from this side; another side may be a step.
            if abs(qh - ph) > STEP:
                continue
            came[q] = (p, names[way])
            if q in targets:
                return trace(came, q)
            frontier.append(q)
    return None


def trace(came: dict, q: tuple[int, int] | int) -> list[str]:
    """The directions that led to q, from path()'s record of where each tile
    was reached from: came[q] is (the tile before q, the direction taken
    from it), and None for the tile the route starts on."""
    dirs = []
    while came[q] is not None:
        prev, d = came[q]
        dirs.append(d)
        q = prev
    dirs.reverse()
    return dirs


# Walking


def forget() -> None:
    """Drop the route being followed, so the next call starts fresh."""
    route["aim"] = None
    route["steps"] = []
    route["at"] = None
    route["trail"] = []
    route["aired"] = False


def along(here: tuple[int, int]) -> bool:
    """Take the next step of the route being followed; False, with the
    route dropped, if there is none, the bot is not where the route
    left it, or it cannot move.

    The step is a `move_to` of the next tile, which never drops and
    never bonks: if that tile turns out to be no step, or a bot is on
    it, the bot steps aside instead, and the next call finds it off the
    route.
    """
    steps = route["steps"]
    if steps and route["at"] == here:
        o = OFFSETS[steps.pop(0)]
        q = (here[0] + o[0], here[1] + o[1])
        route["at"] = q
        if try_move_to(q[0], q[1]):
            return True
    route["steps"] = []
    return False


def skirt(here: tuple[int, int], aim: tuple[int, int], upright: bool) -> bool:
    """Step round the waste on the tile ahead, or the smog over it, the
    tile `move_to` would step onto on the way to aim; True if the bot
    moved.

    A bot standing on waste loses health every tick, and so does one in
    smog of SMOG_HARM or more. So it steps to one side instead, the side
    nearer aim first, and goes on from there: `upright` says the tile
    ahead is north or south of it, so the sides are east and west. It
    takes no step back onto a tile it has just left, and none onto more
    waste or into more such smog. False, and no step, when the tile
    ahead is aim itself or neither side is a step: there is no way
    round, and the bot crosses.
    """
    dx = aim[0] - here[0]
    dy = aim[1] - here[1]
    if upright:
        if dx == 0 and abs(dy) == 1:
            return False
        sides = ["e", "w"] if dx >= 0 else ["w", "e"]
    else:
        if dy == 0 and abs(dx) == 1:
            return False
        sides = ["n", "s"] if dy >= 0 else ["s", "n"]
    for d in sides:
        o = OFFSETS[d]
        if (here[0] + o[0], here[1] + o[1]) not in route["trail"] and try_step(d):
            return True
    return False


def advance(m: Machine, aim: tuple[int, int], beside: bool) -> int:
    """One move toward aim, or toward any tile next to it if `beside`,
    for the bot whose record is m: STEPPED after a step on a clear path,
    SLOW after anything that took longer (a search, a wait, getting out
    of a flood), NO_ROUTE when it searched and found no route.

    Does not check whether the bot has arrived; go_to and approach do
    that first, and are the usual way in.
    """
    if m.flooded:
        escape_step()
        return SLOW
    here = m.pos
    if route["aim"] != aim:
        forget()
        route["aim"] = aim
    if route["steps"] and along(here):
        return STEPPED
    trail = route["trail"]
    if here not in trail:
        trail.append(here)
        if len(trail) > TRAIL:
            trail.pop(0)
        # The tile move_to would step onto: the one beside the bot that
        # is nearest aim, the first of n, e, s and w among equals. If
        # waste lies on it, or smog that harms, the bot steps round.
        x, y = here
        ax, ay = aim
        dx = ax - x
        dy = ay - y
        if abs(dy) > abs(dx) or (abs(dy) == abs(dx) and (dy > 0 or dx < 0)):
            t = tile(x, y + (1 if dy > 0 else -1))
        else:
            t = tile(x + (1 if dx > 0 else -1), y)
        if t is not None and (t.waste > 0 or t.smog >= SMOG_HARM) and skirt(here, aim, t.x == x):
            return STEPPED
        try:
            move_to(ax, ay)
            return STEPPED
        except ValueError:
            pass
    # Pacing, or boxed in: search. A search takes many ticks, and smog
    # rises and falls while it runs. So a bot in smog, or in air not
    # far short of it, first steps out to thinner, once, and searches
    # from where that leaves it.
    route["trail"] = []
    if not route["aired"]:
        route["aired"] = True
        if clear_step(THIN):
            while clear_step(THIN):
                pass
            return SLOW
    route["aired"] = False
    # A way round something small is close by: look there first, which
    # is quick, and only then further out.
    goals = neighbors(aim) if beside else [aim]
    found = path(goals, SEARCH_LIMIT, NEAR)
    if found is None:
        found = path(goals)
    if found is None and shut["waste"]:
        # Waste or smog was in the way, and there is no way round it:
        # cross.
        found = path(goals, SEARCH_LIMIT, MARGIN, True)
    if found is None:
        wait(1)
        return NO_ROUTE
    route["steps"] = found
    route["at"] = here
    if not along(here):
        wait(1)
    return SLOW


def follow(goals: list[tuple[int, int]], aim: tuple[int, int]) -> bool | None:
    """One step toward aim, or toward standing beside it if goals is
    more than aim itself.

    Does not check whether the bot is already there; go_to and approach
    do that first, and are the usual way in. Returns False after a step
    (or a wait), and None when it searched and found no route.
    """
    aim = at(aim)
    beside = len(goals) != 1 or not same(goals[0], aim)
    if advance(me(), aim, beside) == NO_ROUTE:
        return None
    return False


def go_to(p: tuple[int, int]) -> bool | None:
    """Walk toward standing on p, up to STRIDE steps; True once there.

    False if it is not there yet, None when no route was found (the bot
    waits a tick, and the next call tries again).
    """
    aim = (p[0], p[1])
    m = me()
    took = 0
    while m.pos != aim:
        if took >= STRIDE:
            return False
        did = advance(m, aim, False)
        if did != STEPPED:
            return None if did == NO_ROUTE else False
        took += 1
        m = me()
    forget()
    return True


def step_off() -> bool:
    """Step to any free neighboring tile, or wait a tick if there is none."""
    for d in DIRS:
        if try_step(d):
            return True
    wait(1)
    return False


def approach(p: tuple[int, int]) -> bool | None:
    """Walk toward standing beside p, up to STRIDE steps; True once
    beside it.

    For working on a tile: pick, drop, build, paint and the rest reach only
    an adjacent tile. Standing on p itself counts as not beside, and steps
    off. False if it is not there yet, None when no route was found.
    """
    aim = at(p)
    took = 0
    while True:
        m = me()
        here = m.pos
        gap = abs(here[0] - aim[0]) + abs(here[1] - aim[1])
        if gap == 0:
            step_off()
            return False
        if gap == 1:
            forget()
            return True
        if took >= STRIDE:
            return False
        did = advance(m, aim, True)
        if did != STEPPED:
            return None if did == NO_ROUTE else False
        took += 1


# Getting out of smog


def smoggy(p: tuple[int, int]) -> bool:
    """True if the smog on tile p would harm a bot standing there: it
    has reached SMOG_HARM, as far as the team knows."""
    t = tile(p[0], p[1])
    return t is not None and t.smog >= SMOG_HARM


def clear_step(level: int = SMOG_HARM) -> bool:
    """One move out of smog that harms, to clean air; False at once when
    the air where the bot stands does no harm: when its smog is under
    `level`.

    A bot in smog of SMOG_HARM or more loses health every tick, and
    looking for work takes many ticks. So a program calls this before it
    looks, and the bot does its thinking in clean air: a job whose place
    is in the smog steps in, acts and comes back round to this.

    The bot steps to the tile beside it with the least smog, if that is
    clean air. With none beside it, it looks further, straight north,
    east, south and west, AIR tiles at most, over ground it may stand on
    and that holds no waste, and walks to the nearest clean air it sees,
    through the smog between: a plume against the map's edge is thinnest
    in the corner, which is no way out. Seeing none, it steps to a tile
    beside it with less smog than its own.

    False, and no step, when there is nowhere better to go or bots stand
    in the way. And False while the bot is following a searched route,
    which crosses smog only where there is no way round: stepping back
    out would undo the crossing.
    """
    here = me().pos
    mine = tile(here[0], here[1])
    if mine.smog < level or route["steps"]:
        return False
    # The tiles beside the bot, as (smog, direction): those in clean
    # air, and those in smog, which it may look past.
    clean = []
    smoky = []
    for d in DIRS:
        o = OFFSETS[d]
        t = tile(here[0] + o[0], here[1] + o[1])
        if t is not None and standable(t) and t.waste <= 0:
            if t.smog < level:
                clean.append((t.smog, d))
            else:
                smoky.append((t.smog, d))
    clean.sort()
    for w in clean:
        if try_step(w[1], False, True):
            return True
    # Clean air further off, as (steps to it, direction).
    far = []
    for w in smoky:
        o = OFFSETS[w[1]]
        for n in range(2, AIR + 1):
            t = tile(here[0] + o[0] * n, here[1] + o[1] * n)
            if t is None or not standable(t) or t.waste > 0:
                break
            if t.smog < level:
                far.append((n, w[1]))
                break
    far.sort()
    for w in far:
        took = 0
        while took < w[0]:
            # A bot with pace steps aside for one in its way, back into
            # the smog as likely as not: it waits a tick, and has none.
            if took:
                wait(1)
            if not try_step(w[1], False, True):
                break
            took += 1
        if took:
            return True
    smoky.sort()
    for w in smoky:
        if w[0] < mine.smog and try_step(w[1], False, True):
            return True
    return False


# Getting out of a flood


def escape_step() -> bool:
    """One step of getting out of water too deep to move in; False at
    once when the bot is not flooded.

    A flooded bot cannot move and loses health every tick, but it can
    still dig and fill the tiles beside it, and water runs to wherever
    is lower. So, in this order:

    1. With earth in its load, and before it has dug anything, it fills
       a tile beside it that water is pouring in from (one whose water
       stands well above its own, by STREAM), to dam the stream.
    2. It digs a sump: one tile beside it, dug down a level at a time,
       for its own tile to drain into. The tile is a wall it could not
       have climbed anyway, if there is one, so that a step that is its
       way out is left alone. Once it has a sump it dams nothing: water
       draining past it looks like a stream, and the tile it comes off
       may be the way out.
    3. With a full load of earth and nothing to dam, it drops a level of
       earth on a wall beside it, to make room to dig again.
    4. Otherwise it waits two ticks: there is nothing it can do.

    Once its tile holds no more than it wades, the bot is no longer
    flooded and walks on. It may still stand in a hollow with no step
    out; a sump drains a pit, it does not build a ramp. And no sump
    drains a lake a spring keeps full.
    """
    m = me()
    if not m.flooded:
        sump["at"] = None
        return False
    here = m.pos
    mine = tile(here[0], here[1])
    top = mine.height + mine.water
    earth = m.load["earth"]
    # The tiles beside the bot that may be dug or filled.
    beside = {}
    for q in neighbors(here):
        t = tile(q[0], q[1])
        if (
            t is not None
            and t.terrain == "ground"
            and t.building is None
            and t.deposit is None
            and t.spring is None
            and t.sink is None
        ):
            beside[q] = t
    if earth >= 1 and sump["at"] is None:
        source = None
        for q in beside:
            t = beside[q]
            over = t.height + t.water
            if t.water > 0 and over > top + STREAM:
                if source is None or over > source[0]:
                    source = (over, q)
        if source is not None and try_fill(source[1][0], source[1][1]):
            return True
    walls = [q for q in beside if beside[q].height > mine.height + STEP]
    if earth < EARTH_ROOM:
        target = sump["at"]
        if target not in beside:
            target = None
            pool = walls
            if not pool:
                # Every tile beside is a way out: keep the highest.
                pool = [q for q in beside]
                keep = None
                for q in pool:
                    if keep is None or beside[q].height > beside[keep].height:
                        keep = q
                if len(pool) > 1:
                    pool.remove(keep)
            for q in pool:
                if beside[q].height > 0 and (
                    target is None or beside[q].height < beside[target].height
                ):
                    target = q
        sump["at"] = target
        if target is not None and try_dig(target[0], target[1]):
            return True
        sump["at"] = None
    else:
        for q in walls:
            if q != sump["at"] and beside[q].water == 0 and try_fill(q[0], q[1]):
                return True
    wait(2)
    return True
