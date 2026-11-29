# A starter spout. A spout pours what its network gives it — water a pump
# lifts or a tank holds, joined to it by touching, pipe or aqueducts
# (docs/09) — onto the tile beside it that its program names with pour().
#
# This one pours onto the lowest ground beside it, so a spout built at the
# rim of a hollow fills the hollow. Among tiles of one height it takes the
# first of north, east, south and west. Digging changes the ground, so it
# looks again every CHECK ticks. With no ground beside it, only rock or the
# map's edge, it shuts: pour(None).
#
# The rule is lowest(), below. To pour one way always, replace the loop's
# call with a direction: pour("e"). To stop at a full hollow, compare
# t.height + t.water with the height of the spout's own tile.

from geo import DIRS, step

# Ticks between looks at the ground.
CHECK: int = 20


def lowest() -> str | None:
    """The direction of the lowest ground tile beside this spout, the
    first in DIRS order among equals, or None if no tile beside it is
    ground."""
    here = me().pos
    best = None
    least = None
    for d in DIRS:
        p = step(here, d)
        t = tile(p[0], p[1])
        if t is None or t.terrain != "ground":
            continue
        if least is None or t.height < least:
            best = d
            least = t.height
    return best


while True:
    pour(lowest())
    wait(CHECK)
