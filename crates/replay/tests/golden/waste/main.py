# The fixture's waste program (Q69; docs/10), deployed to `bot` once the
# waterworks' last site is full. A printer makes waste while it prints
# and is clogged when its store is full, which one printer alone takes
# five hundred ticks of printing to come to; so here a bot carries the
# second printer's waste to the first, which clogs inside the run, and
# three bots standing by it then empty it: one into a landfill, one into
# an incinerator, and the carrier onto the ground, where another bot
# walks through the heap. Before that, one bot takes a little of the
# second printer's waste south and dumps it in the channel by the lake,
# upstream of the pump, as a purifier goes up between the waterworks
# and the second printer.
#
# What a bot is and where it works are read once, as in water/main.py,
# and the low-power hook is the one bot.py had. The ground by the two
# printers is narrow, so no bot here looks for a way round another:
# each has a way of its own, a tile at a time, and waits when the next
# tile is taken.
CAPACITY = 10
FIRST = (-9, 4)
SECOND = (-9, 2)
# The carrier's two ends: west of each printer, where it touches no
# other building, so that what it picks is the second printer's and
# what it drops goes into the first; and the tile between, where it
# stands when it is done. It leaves the second printer's waste to lie
# until there is a load of it, and once the first has room for less
# than a load it waits beside that one. The load was found by hand: at
# this much the last of them fills the first printer to its brim.
TAKE = (-10, 2)
GIVE = (-10, 4)
CLEAR = (-10, 3)
LOAD = 0.32
FULL = 10
# The heap: where the carrier dumps what it took from the clogged
# printer, and west of it, where the walker waits for one.
HEAP = (-11, 4)
WEST = (-12, 4)
# The keeper stands north of the first printer, beside the deposit, the
# landfill's site and the incinerator's, and so fills both without a
# step; and the burner east of it, where it was printed, beside the
# incinerator.
KEEP = (-9, 5)
LANDFILL = (-9, 6)
INCINERATOR = (-8, 5)
# The purifier, on the wire the waterworks laid; the tile west of it,
# where a bot stands to build and fill it; and the two tiles of pipe,
# from the tank to it and from it to the second printer, each with the
# bot that lays it and the tile west of it that bot lays it from.
PURIFIER = (-9, 0)
GAP = (-10, 0)
PIPES = {22: ((-9, -1), (-10, -1)), 27: ((-9, 1), (-10, 1))}
# The channel between the lake and the hollow the pump lifts from, the
# bank east of it, and south of the second printer, where a bot touches
# that printer alone; it takes what lies there once the carrier has been
# and there is this much again, and dumps it when the purifier is this
# many ticks from built.
CHANNEL = (-10, -4)
BANK = (-9, -4)
SOUTH = (-9, 1)
LITTLE = 0.2
NEARLY = 4
ME = me().id
KEEPER = ME == 12
BURNER = ME == 40
CARRIER = ME == 14
FOULER = ME == 41
WALKER = ME == 8
# Each bot's way: the tiles it makes for in turn, along the row and
# then the column. Those with ore for the purifier, and the layer of the
# northern pipe, go down the column west of the printers, east to the
# pipe's tile, south to the gap and out of it west, and nothing comes
# the other way. A bot not named here was printed since, beside a
# printer: it goes west along its row to the map's edge, so that the
# tile it appeared on is free for the next.
WAYS = {
    3: [(-12, -2)],
    5: [(-11, 1), (-10, 1), GAP, (-12, -1)],
    8: [(-11, 1), (-10, 1), GAP, (-12, 0), WEST, HEAP, (-11, 5)],
    12: [KEEP],
    19: [(-8, 0)],
    20: [(-11, 1), (-10, 1), GAP, (-11, 0)],
    22: [(-10, -1), (-7, -1)],
    24: [],
    27: [(-11, 1), (-10, 1), GAP, (-12, 0)],
    40: [],
    41: [SOUTH, (-10, -1), (-8, -4), BANK],
}
WAY = WAYS.get(ME, [(-12, me().pos[1])])
state = {"leg": 0, "deliver": me().load["ore"] >= CAPACITY, "clogged": False, "emptied": False, "fouled": False}


def wants(p):
    # water/main.py's: the model planned on `p`, or "site" for its site
    # while that is short of ore, or None once it is full or built.
    t = tile(p[0], p[1])
    kind = t.plans["building"]
    if kind is not None:
        return kind
    b = t.building
    if b is not None and b.model == "site" and b.busy != "build":
        return "site"
    return None


def go(pos, p, pace):
    # A step toward `p`, along the row and then the column, or a tick's
    # wait when the tile is taken; False once there. A bot with pace
    # would bonk a bot standing in its way, so it looks first: `see`
    # gives the nearest first, and so the tiles beside it before any
    # other.
    x = pos[0]
    y = pos[1]
    if x != p[0]:
        d = "e" if p[0] > x else "w"
        x += 1 if p[0] > x else -1
    elif y != p[1]:
        d = "n" if p[1] > y else "s"
        y += 1 if p[1] > y else -1
    else:
        return False
    if pace > 0:
        for m in see():
            q = m.pos
            if q[0] == x and q[1] == y:
                wait(1)
                return True
            if abs(q[0] - pos[0]) + abs(q[1] - pos[1]) > 1:
                break
    try:
        move(d)
    except ValueError:
        wait(1)
    return True


def follow(pos, pace):
    # A step along this bot's way; False at its end.
    i = state["leg"]
    while i < len(WAY) and pos[0] == WAY[i][0] and pos[1] == WAY[i][1]:
        i += 1
    state["leg"] = i
    return i < len(WAY) and go(pos, WAY[i], pace)


def empty():
    # Take waste from the first printer, once.
    state["emptied"] = True
    pick("waste")
    log("emptied", me().load["waste"], "left", tile(FIRST[0], FIRST[1]).building.store["waste"])


def carry(pos, m):
    waste = m.load["waste"]
    first = tile(FIRST[0], FIRST[1]).building
    if first.clogged:
        state["clogged"] = True
    if state["clogged"]:
        # No more goes into it: with the keeper and the burner the
        # carrier takes what it holds, and dumps its share on the ground.
        if state["emptied"] and waste <= 0:
            # Done: it stands clear, so that the print the clog held
            # has a tile to come out on.
            if not go(pos, CLEAR, m.pace):
                wait(5)
            return
        if go(pos, GIVE, m.pace):
            return
        try:
            if not state["emptied"]:
                empty()
            else:
                dump("waste", HEAP[0], HEAP[1])
                log("dumped", tile(HEAP[0], HEAP[1]).waste)
        except ValueError:
            wait(1)
        return
    if waste > 0:
        if go(pos, GIVE, m.pace):
            return
        try:
            drop("waste")
            log("carried, first holds", tile(FIRST[0], FIRST[1]).building.store["waste"])
        except ValueError:
            wait(1)
        return
    if FULL - first.store["waste"] < LOAD:
        # The first printer has room for less than a load: wait beside
        # it for it to clog.
        if not go(pos, GIVE, m.pace):
            wait(1)
        return
    if go(pos, TAKE, m.pace):
        return
    try:
        if tile(SECOND[0], SECOND[1]).building.store["waste"] < LOAD:
            wait(1)
        else:
            pick("waste")
    except ValueError:
        wait(1)


def keep(load, own, model):
    # Beside the first printer and `own`, once that stands: take waste
    # from the printer when it has clogged, and put it in `own`.
    b = tile(own[0], own[1]).building
    if b is None or b.model != model:
        return False
    try:
        if load["waste"] > 0:
            drop("waste")
            log("kept", tile(own[0], own[1]).building.store["waste"])
        elif not state["emptied"] and tile(FIRST[0], FIRST[1]).building.clogged:
            empty()
        else:
            wait(1)
    except ValueError:
        wait(1)
    return True


def build_both(load):
    # The landfill's site and the incinerator's, placed and filled from
    # the deposit without a step: a drop goes into the emptier.
    short = False
    for site in [LANDFILL, INCINERATOR]:
        kind = wants(site)
        if kind == "site":
            short = True
        elif kind is not None:
            try:
                build(kind, site[0], site[1])
                log("waste site", kind)
            except ValueError:
                wait(1)
            return True
    if not short:
        return False
    if load["ore"] >= CAPACITY:
        state["deliver"] = True
    elif load["ore"] <= 0:
        state["deliver"] = False
    try:
        if state["deliver"]:
            drop("ore")
        else:
            pick("ore")
    except ValueError:
        wait(1)
    return True


def foul(pos, waste):
    # South of the second printer, take a little of its waste; on the
    # bank, dump it in the channel.
    if waste <= 0 and pos[0] == SOUTH[0] and pos[1] == SOUTH[1]:
        held = tile(SECOND[0], SECOND[1]).building.store["waste"]
        try:
            if held < LITTLE or held >= LOAD:
                wait(1)
            else:
                pick("waste")
        except ValueError:
            wait(1)
        return True
    if waste > 0 and pos[0] == BANK[0] and pos[1] == BANK[1]:
        b = tile(PURIFIER[0], PURIFIER[1]).building
        try:
            if b is None or (b.model == "site" and (b.busy != "build" or b.progress > NEARLY)):
                wait(1)
            else:
                dump("waste", CHANNEL[0], CHANNEL[1])
                state["fouled"] = True
                log("fouled with", waste)
        except ValueError:
            wait(1)
        return True
    return False


def work(pos, m):
    # What this bot has to do on the tile it stands on, if anything.
    if ME in PIPES:
        at = PIPES[ME][0]
        stand = PIPES[ME][1]
        if pos[0] == stand[0] and pos[1] == stand[1] and tile(at[0], at[1]).plans["pipe"]:
            try:
                pipe(at[0], at[1])
                log("waste piped", at[1])
            except ValueError:
                wait(1)
            return True
    if pos[0] == GAP[0] and pos[1] == GAP[1] and m.load["ore"] > 0:
        kind = wants(PURIFIER)
        if kind is not None:
            try:
                if kind == "site":
                    drop("ore")
                else:
                    build(kind, PURIFIER[0], PURIFIER[1])
                    log("waste site", kind)
            except ValueError:
                wait(1)
            return True
    if WALKER and pos[0] == WEST[0] and pos[1] == WEST[1] and tile(HEAP[0], HEAP[1]).waste <= 0:
        wait(1)
        return True
    if KEEPER and pos[0] == KEEP[0] and pos[1] == KEEP[1]:
        return build_both(m.load) or keep(m.load, LANDFILL, "landfill")
    if BURNER:
        return keep(m.load, INCINERATOR, "incinerator")
    if FOULER and not state["fouled"]:
        return foul(pos, m.load["waste"])
    return False


# One of the pipe layers was printed long ago and stands beside the
# first printer nearly flat: it tops up before it sets off.
if ME in PIPES and me().charge < 30:
    try:
        recharge()
        recharge()
    except ValueError:
        pass
while True:
    m = me()
    pos = m.pos
    if CARRIER:
        carry(pos, m)
    elif not work(pos, m) and not follow(pos, m.pace):
        wait(3)
