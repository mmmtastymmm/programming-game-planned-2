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

**Status 2026-12-05: 21 opened, 13 fixed — 8 open.**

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

**P15 — A paused match between peers cannot reach a command, and the driver steps on after a desync**

`06` has a paused driver run exactly the ticks up to the next one that
carries a player's command (Q32), and a desync stop the match (Q38).
Between peers the first never happens: the paused driver sends its own
sets only as far as the first tick it still waits on, so the set that
carries the command is never sent, and the other peer, which sees no
command, sends nothing either; both stand still for good (I15). And
neither loop of `Driver::advance` looks at `desync` between ticks, so a
frame that runs several goes on past the one a peer's hash already
disagreed on. The work is [T59](TASKS.md), and this entry closes with
the commit that does it.

**P16 — `build` begins on a tile that is not buildable**

`03` makes a tile with a spring, a sink or standing water not
buildable, and `02` has `build` refuse such a tile with a `ValueError`
before it begins. `GameHost::build_at` tests the terrain, the deposit
and the waste and none of those three, so the action begins and
sounds, and places nothing when it completes; where the tile's plan
had it take a building down first, the building is gone (I16). The
work is [T60](TASKS.md), and this entry closes with the commit that
does it.

**P17 — `plans(kind)` takes a kind that is none while the team holds no plan**

`02` gives `plans` six kinds. A `kind` that is none of them is a
`ValueError` only once the team holds some plan on the map, and an
empty list until then, since the kind is checked inside the walk of the
tiles that hold plans (I18). The work is [T61](TASKS.md), and this
entry closes with the commit that does it.

**P18 — A peer's set is taken twice, or for a tick already run, and the host relays a message under any sender's name**

`06` has a tick's set from a sender be every command of that sender
with that tick, sent once, and the log hold every command every peer
applied and no other. `Driver::receive` gives a second set for a tick,
and a set for a tick this peer has already run, to the log all the
same, so a replay saved from it holds commands no peer applied; and
the host's relay passes on a message whoever it names as its sender
(I21). No honest peer sends either. The work is [T62](TASKS.md), and
this entry closes with the commit that does it.

**P19 — The state hash writes an action's effect as its debug text**

`06` gives the state hash one canonical encoding: every `num` its
i128, every `str` its bytes with their length, every collection its
elements in order. An action in progress goes in as the text `Debug`
prints for its effect, which no release of the language promises to
keep and which renaming a field changes, so a hash can move with no
rule changed (I22). The work is [T63](TASKS.md), and this entry closes
with the commit that does it.

**P20 — The code lags Q72: `pick` still takes the nearest source whatever it holds**

Q72 ruled that `pick(kind)` chooses among the adjacent deposits and
depots that hold some of the kind, and `02` states it as current.
`GameHost::action_pick` still takes the first deposit, or with none the
first depot, and faults when that one is empty. The work is
[T64](TASKS.md), and this entry closes with the commit that does it.

**P21 — The code lags Q73: a building with no need is watered only in its network's needs pass**

Q73 ruled that a building that is not flooded and has no need is
watered as the network step begins, and `09` states it as current. The
sim still sets `watered` only as each network's needs are met, so a
purifier in the tick after a flood passes water or does not by which
of its networks is served first. The work is [T65](TASKS.md), and this
entry closes with the commit that does it.
