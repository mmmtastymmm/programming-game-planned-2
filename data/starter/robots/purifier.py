# A starter purifier. A purifier stands between two water networks and
# joins neither (docs/10): it draws from the pipe or building behind it,
# strains the dirt out of that water into its own store as waste, and
# gives the water, clean, to the pipe or building in front. Its program
# says which way is the front, with pour().
#
# This one faces away from the team's nearest pump, since a pump is where
# dirty water comes from: of the four tiles beside it, the front is the
# one farthest from that pump, the first of north, east, south and west
# among equals. A pump may be built later, so it looks again every CHECK
# ticks. With no pump at all it passes nothing: pour(None).
#
# The rule is away(), below. To pass water one way always, replace the
# loop's call with a direction: pour("e"). The waste it strains out has to
# be hauled away, or it clogs and passes nothing; the starter bots do
# that (lib/jobs.py, waste_step).

from geo import DIRS, step, dist2

# Ticks between looks for the team's pumps.
CHECK: int = 20


def away() -> str | None:
    """The direction to pass water in: away from the nearest of the
    team's pumps, the first in DIRS order among equals, or None while the
    team has no pump."""
    here = me().pos
    pump = None
    for m in see():
        if m.team == me().team and m.model == "pump":
            pump = m.pos
            break
    if pump is None:
        return None
    best = None
    most = -1
    for d in DIRS:
        far = dist2(step(here, d), pump)
        if far > most:
            best = d
            most = far
    return best


while True:
    pour(away())
    wait(CHECK)
