"""Actions that report failure instead of raising.

Every action builtin raises ValueError when it cannot start: the tile is
taken, nothing is adjacent, the bot is already busy. Each function here
tries the action and returns True if it ran, False if it could not, so a
program can write `if not try_move("n"): ...` instead of a try block.

try_pick and try_drop say more: whether anything moved. A pick takes
what its source holds when the action completes, and a drop puts what
its store then has room for; each returns the amount, which is nothing
if another bot emptied the source or filled the store while the action
ran. Both are False then too, though the action ran and took its ticks.

A failed action does nothing and costs no game time, so a loop that keeps
failing spins through its budget: wait a tick (`wait(1)`) when there is
nothing better to do.
"""


def try_move(d: str) -> bool:
    """Step one tile in direction d ("n", "e", "s" or "w")."""
    try:
        move(d)
        return True
    except ValueError:
        return False


def try_move_to(x: int, y: int) -> bool:
    """Take move_to's one greedy step toward (x, y)."""
    try:
        move_to(x, y)
        return True
    except ValueError:
        return False


def try_pick(kind: str) -> bool:
    """Pick up kind from beside the bot: "ore" from a deposit or a depot,
    "earth" from a depot, "waste" from a building that holds some or off
    the ground. True if the bot took any."""
    try:
        return pick(kind) > 0
    except ValueError:
        return False


def try_recharge() -> bool:
    """Take charge from an adjacent powered building that holds some."""
    try:
        recharge()
        return True
    except ValueError:
        return False


def try_wire(x: int, y: int) -> bool:
    """Lay the team's wire under the adjacent tile (x, y); it costs ore."""
    try:
        wire(x, y)
        return True
    except ValueError:
        return False


def try_dig(x: int, y: int) -> bool:
    """Lower the adjacent tile (x, y) a level; its earth joins the load."""
    try:
        dig(x, y)
        return True
    except ValueError:
        return False


def try_fill(x: int, y: int) -> bool:
    """Raise the adjacent tile (x, y) a level with earth from the load."""
    try:
        fill(x, y)
        return True
    except ValueError:
        return False


def try_mine(x: int, y: int) -> bool:
    """Turn the adjacent rock tile (x, y) into ground."""
    try:
        mine(x, y)
        return True
    except ValueError:
        return False


def try_unwire(x: int, y: int) -> bool:
    """Remove the team's wire from the adjacent tile (x, y)."""
    try:
        unwire(x, y)
        return True
    except ValueError:
        return False


def try_pipe(x: int, y: int) -> bool:
    """Lay the team's pipe under the adjacent tile (x, y); it costs ore."""
    try:
        pipe(x, y)
        return True
    except ValueError:
        return False


def try_unpipe(x: int, y: int) -> bool:
    """Remove the team's pipe from the adjacent tile (x, y)."""
    try:
        unpipe(x, y)
        return True
    except ValueError:
        return False


def try_drop(kind: str) -> bool:
    """Drop kind into an adjacent building or site with room for it. True
    if the bot put any."""
    try:
        return drop(kind) > 0
    except ValueError:
        return False


def try_dump(kind: str, x: int, y: int) -> bool:
    """Put the whole load of kind ("waste") on the ground at (x, y): an
    adjacent tile or the bot's own, with no building on it."""
    try:
        dump(kind, x, y)
        return True
    except ValueError:
        return False


def try_build(model: str, x: int, y: int) -> bool:
    """Place a site for model at (x, y), which must be adjacent."""
    try:
        build(model, x, y)
        return True
    except ValueError:
        return False


def try_deconstruct(x: int, y: int) -> bool:
    """Take down the adjacent building or site at (x, y)."""
    try:
        deconstruct(x, y)
        return True
    except ValueError:
        return False


def try_paint(x: int, y: int) -> bool:
    """Carry out the team's paint plan on the adjacent tile (x, y)."""
    try:
        paint(x, y)
        return True
    except ValueError:
        return False


def try_unpaint(x: int, y: int) -> bool:
    """Remove the paint from the adjacent tile (x, y)."""
    try:
        unpaint(x, y)
        return True
    except ValueError:
        return False


def try_overlay(x: int, y: int) -> bool:
    """Carry out the team's overlay plan on the adjacent tile (x, y)."""
    try:
        overlay(x, y)
        return True
    except ValueError:
        return False


def try_unoverlay(x: int, y: int) -> bool:
    """Remove the overlay from the adjacent tile (x, y)."""
    try:
        unoverlay(x, y)
        return True
    except ValueError:
        return False
