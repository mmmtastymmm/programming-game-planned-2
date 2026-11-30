*Closed record — see [../README.md](../README.md). Not spec.*

# T58 — The starter library keeps out of smog

`07`'s starter tree. `nav` treats a tile whose smog would harm a bot as
it treats waste: round it where there is a way, through it where there
is none. The waste step prefers a landfill or a composter to an
incinerator when both have room. The starter tests run a match with a
burning incinerator in which no bot loses more than a little health to
its plume.

Completed in `53e51fe`, the merge of #170; the task's own
commit is `18bb912`. In `data/starter` and one new test file, and no
replay hash moved.

`nav` keeps a greedy step, a patrol leg and a searched route off a
tile whose smog has reached the harm level, and crosses where there is
no way round; a test holds its `SMOG_HARM` to `data/world.toml`.
Measuring found that nearly all of a bot's time in smog was spent
standing still to think, so most of the work went there:
`nav.clear_step` takes a bot out to clean air and `robots/bot.py`
calls it before it looks for work; a bot steps out to thin air before
a route search; and `jobs.feed` has a bot think at a door two tiles
from an incinerator, step in, drop and step straight back, three ticks
in the smog a load. Two carriers do not make for one door. A load of
waste goes to a landfill or a composter while one has room and to an
incinerator only then, which is one line in `jobs` (`CHOICES`) to turn
round for the power.

In a 900-tick match with one incinerator kept lit, the bots spent 38
bot-ticks in harmful smog and none fell under 8.7 health, against 244
and 4.4 with the avoidance switched off, for the same 18 loads burned.
Nine tests in `crates/sim/tests/starter_smog.rs`. The smog read costs
four units a step, and `go_to` and `advance` gave them back: a level
step is 149 units where it was 150 and a stride boundary 188 where it
was 196, so the pace test has slack again.

Left as it is: `approach` does not choose a clean side of its target;
`move_to`'s own side-step can still put a bot in smog, as it can on
waste; a greedy crossing of a plume with no way round is slow; and a
tile just under the harm level can turn while a bot thinks on it.
