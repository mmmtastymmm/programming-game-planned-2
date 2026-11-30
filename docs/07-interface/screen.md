*Part of [07-interface](../07-interface.md).*

# The screen and the match

The windows a match is played in, and the match from its start screen to
its end.

## The screen

The map fills the window; two fixed strips frame it and everything else
floats over it (Q39, Q41):

| Window | Holds | Ruled in |
|---|---|---|
| **the time bar** — fixed, across the top | the tick, the speed and its `−`/`+`, the delay, the state hash, the peers, a stall or desync report, the match's end, and on a replay its seek; nothing else | Q6, Q12, `06`, Q41, Q55 |
| **the tree** — fixed, down the left | `robots`, `interrupts`, then the player's folders and files, each marked ahead, error or open; new file and folder, rename, delete on the player's; at its foot the inspector, the tools, the log, and the debugger while a fork is open | Q41, Q55 |
| **one per open file** | the file being edited and its gutter breakpoints, the versions it is deployed as and those the team's machines run, each opening a version window, the deploy and export buttons, and while a fork is open *try in the fork* and *take it*; the faults naming this file | Q33, Q34, Q39, Q41, Q55 |
| **inspector** | the hovered tile as the team knows it, the selected machine's record and fault, and for a machine of the team the version of each file it runs, opening a version window; the teams and their deployments' versions, each team's color to change; the player's own team's grids — each one's generation and drain per second and its stored charge against its capacity — and the selected machine's `charge` against its `battery`, with a bot's `flat` or a building's `powered` and `grid`; the hovered tile's height and water, a spring's or a sink's rate, and the selected machine's `flooded` | Q34, Q43, Q45, Q55, Q62, Q65 |
| **tools** | the views of the map (Q70), the mark strip, its wire tool and its ground row among it, and resign | Q37, Q62, Q65 |
| **log** | machines' `log` lines, dropped commands, exchange events, the match's end | `02`, `06` |
| **debugger** | while a fork is open: its tick, state and controls, why the last step stopped, the hit list, the selected machine's stack, locals, globals, action, budget and interrupts | Q55 |
| **one per version window** | one version of a file — one content hash (`06`) — that a machine runs or a replay ran, read-only, apart from the tree; its breakpoints | Q55 |

Every window drags, resizes, collapses and closes, and several files may
be open at once. The layout is saved to `windows.toml` beside the programs
whenever it changes and restored at start; nothing about it reaches a
peer. The camera orbits, pans and zooms under the windows and never
matters to the sim.

## The match

**Before the first tick** (Q36) the start screen lists the maps in
`data/maps` and the cards in `data/opposition` (`04`), takes the programs
directory (Q33), and offers *play* alone against the cards, *host* on an
address, or *join* one (`06`), or *open a replay* from `replays/` (Q55).
Starting reads the programs in and builds the driver as the command line
does; every choice is also a flag, and a flag skips the screen, so a
headless run and CI need none — `--play`, which chooses nothing, starts the
defaults at once, and `--replay <path>` opens a replay.

**A replay** plays back in the match's screen with no peer, and sends no
command: the mark tools, resign and deploy are not offered. It plays on a
fork, its **playback**, whose pace and pause are the viewer's and whose
time bar also seeks, as `06`'s The driver rules. A replay that records its
team is drawn in that team's view and can be debugged (Debugging), the
playback standing for the match; one that does not is drawn in the first
team's view and can only be watched.

**A replay from another version** (Q60) — one whose recorded version is
not this build's, or that records none, being older than Q60 — opens with
a warning naming the version that wrote it: the rules may have changed
since, so it may not play back as it was played. It plays anyway; nothing
of the old rules is kept. Whatever the version, when the playback reaches
the replay's last tick it compares its state hash with the one the
replay recorded, and a difference is reported in the time bar: this build
played it back differently.

**After the last** the end screen names the winner or the draw (`04`), the
ending tick, the final hash and the replay's path; *again* returns to the
start, *quit* leaves. **The replay is always saved** when a match ends or
desyncs: `(map, command log)`, the saver's team (Q55), and the game's
version and the final state hash (Q60), in `crates/replay`'s RON, as
`replays/<map>-<tick>-<hash>-<team>.ron` inside the programs directory,
named by the tick and hash so two peers that agree write names that differ
only in the team, and two peers sharing one directory keep both.

**Stalled** (Q38) — past `stall_report_ticks`, `06` — a banner over the
map names the peer awaited, the tick and the seconds waited, with a resign
button beside it; the windows, the editor and the marks keep working, and a
submission lands on the first tick still open. The banner clears when the
set arrives. **Desynced**, the match is frozen where the driver stopped it:
a red banner with the report — the tick, this peer's hash, the other's —
the replay written at once with the desync tick and this peer's hash in its
name, the path in the banner, and *leave* to the end screen, which says the
match ended in a desync. A lost peer is neither: its sets stop being
awaited and the match continues, with a line in the log.

## What this doc leaves open

Nothing, for now. Dropping a late peer on a timeout, if PvP wants it, is
a `docs/06` rule under a new number, not an interface one (Q38).
