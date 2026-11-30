# A starter bot. Each time round it takes the first job it finds:
#
#   1. Waste. A printer makes waste as it prints, and stops when it is full
#      of it. A bot or two take the waste out of a building that is half
#      full and carry it to a landfill or a composter of the team's, or to
#      an incinerator when neither has room; with none of those, they
#      dump it on open ground away from the base.
#   2. Build. Carry ore to the team's building plans and unfinished sites,
#      place the site once beside a plan, and take down a building under a
#      plan to clear it.
#   3. Wire and pipe. Lay the team's planned wire and then its planned
#      pipe, each costing a little ore a tile, and take up what is planned
#      for removal.
#   4. Ground. Bring a tile to the height the team planned for it: mine
#      rock, dig it down, or fill it up with earth dug elsewhere.
#   5. Paint. Carry out the team's paint and overlay plans: a color or a
#      label, or a clear.
#   6. Patrol. Walk straight until the map's edge or something in the way,
#      turn, and go on, which uncovers the map as it goes.
#
# Everything a bot does runs its battery down, so before each job a bot
# whose battery is half empty goes to a printer or a charger of its team to
# recharge. If it runs low anyway, the hook in interrupts/on_low_power.py
# takes it there, and the bot then goes on with what it was doing.
#
# The ground has a height. A bot steps up or down one level at a time and
# wades water a level deep; lib/nav.py never walks it off a drop, and finds
# its way round cliffs and deep water. A bot the water has risen on is
# flooded: it cannot move and it is losing health, so before anything else
# it digs the ground beside it to drain its tile, or dams the stream with
# earth it carries (escape_step, in lib/nav.py).
#
# A burning incinerator stands in smog, and a bot in smog thick enough
# loses health every tick. lib/nav.py keeps a bot's steps out of it, as it
# keeps them off waste lying on the ground; and a bot that finds itself in
# it steps out before it looks for work (clear_step), because looking
# takes many ticks.
#
# Place plans with the mark tools in the game (B, P, O, C, G) and the bots act
# on them. The jobs are in lib/jobs.py, built from the rest of lib/:
#
#   geo    positions, directions, distances
#   sense  what the team knows: tiles, machines, ore
#   act    actions that return True or False instead of raising
#   nav    go_to and approach, which find a way round rock, cliffs and water
#   share  splitting a list of jobs between bots
#   jobs   waste, build, wire, pipe, ground, paint, patrol and recharge, one
#          step at a time

from jobs import low, recharge_step, build_step, wire_step, ground_step, mark_step
from jobs import pipe_step, patrol_step, waste_step
from nav import escape_step, clear_step

# Each bot sets off in a different direction, so they spread out.
leg = me().id % 4
steps = 0
while True:
    if escape_step():
        continue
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
    if pipe_step():
        continue
    if ground_step():
        continue
    if mark_step():
        continue
    leg, steps = patrol_step(leg, steps)
