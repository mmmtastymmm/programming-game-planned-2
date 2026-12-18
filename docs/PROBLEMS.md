# Known Problems Register

Defects found in the design docs that are **not open questions** — nobody is
undecided about them. Each is a decision that was made and then contradicted, a
number that does not survive arithmetic against the constants it derives from,
or a ratified decision the implementation never caught up to.

**This file holds open entries only.** Fixing one moves it into
[history/problems-fixed/](history/problems-fixed/README.md) as its own file, with
the commit that closed it. What stays here is the working set; what leaves is the
record.

Numbering is stable — **append new problems, never renumber**, and never reuse a
number after it moves to history. Open design questions still go in
[QUESTIONS.md](QUESTIONS.md); this file is for text that is already wrong **or a
ruling the code has not caught up to** — never for anything still undecided.
Unsorted observations start in [INBOX.md](INBOX.md) and become numbered entries
here once triaged. Answered questions are the other source: a ruling whose
consequence is that existing text or code is now wrong opens an entry here and
cites it from its `## Outcome` section.

An implementation-lag entry is fixed by *code*, so it closes with the
implementing commit rather than with a docs edit, and the work itself is tracked
in [TASKS.md](TASKS.md). Living in both files is the normal pipeline, not
duplication: the register owns the **gap**, the task owns the **work**.

Entries are written as `**P<n> — <short title>**` on their own line, which is
how `scripts/check-registers.mjs` finds them. The status headline below is
**derived** — open entries counted here, fixed entries counted in
[history/problems-fixed/](history/problems-fixed/README.md) — and machine-checked
on every CI run. Do not hand-edit half of it, and do not restate it anywhere
else; other docs cite entries and their relationships, never totals. There is one
status block and it is rewritten in place: `git log -p` is the history.

**Status 2026-12-18: 25 opened, 20 fixed — 5 open.**

## Open

**P3 — No rival bot can deconstruct a printer at today's numbers**

`05`'s table, `02`'s Q30 bullet and `04`'s ending all name a rival's
deconstruction as a way to lose a printer, and the numbers in
`data/machines.toml` make it impossible. A bot adjacent to a rival printer
takes `defence_damage` (1) every tick, so its `health` (10) reaches zero on
the tenth and it goes `dying`, which cancels the action in progress; the
printer's `deconstruct_ticks` is 30, and a second bot cannot help, since
each runs its own action. Attacking is possible but slow: a bot lands about
three hits of `attack_damage` (1) before it falls, so a printer's `health`
(60) takes some twenty bots, four at a time. The numbers were set for Q30's
conversion and never rechecked against deconstruction once Q42 made it the
way to take a printer down. The user deferred retuning them to
playtesting; this entry holds the arithmetic until then, and closes with
the commit that changes the numbers or the rule.

**P22 — After a desync the driver still takes sets into the log**

`06` has a desync stop the match (Q38), and the log hold every command
every peer applied and no other. `Driver::receive` leaves the batch it
is reading when it records a desync, and on the next frame takes sets
again: one for a tick not yet run enters the log, though no tick will
run it, and a replay saved from the log holds it (I26). The work is
[T66](TASKS.md), and this entry closes with the commit that does it.

**P23 — The stall report names the next tick, whichever set is awaited**

`07` has the stall's banner name the peer awaited, the tick and the
wait. `Driver::stall` reports the tick after the last one run and the
peers whose set for it is missing; a paused driver waits on every tick
up to the one that carries a command, so the set it lacks can be for a
later tick, and the report then names a tick with nobody awaited
(I27). The work is [T67](TASKS.md), and this entry closes with the
commit that does it.

**P24 — A change of speed takes effect at the end of the frame it lands in, not on its tick**

`06`'s driver loop takes the speed afresh for each tick: after a tick
on which `SetSpeed(0)` lands, nothing more runs until a command is in
the log. `Driver::advance` works out the ticks of a frame from the
speed the frame began with and runs them all, so a pause lets the
frame run out, a test holds it to that, and two peers whose frames
fall differently pause on different ticks (I28). The work is
[T68](TASKS.md), and this entry closes with the commit that does it.

**P25 — The code lags Q75: `pick` and `drop` return nothing**

Q75 ruled that `pick` and `drop` each return the amount moved when the
action completed, and `02` states it as current. Both still return
`None`, so a program whose source was emptied, or whose store was
filled, while the action ran is told nothing. The work is
[T72](TASKS.md), and this entry closes with the commit that does it.
