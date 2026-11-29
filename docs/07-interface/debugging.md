*Part of [07-interface](../07-interface.md).*

# Debugging

A program is debugged on a **fork** (Q55): a private copy of the sim, as
[06-architecture](../06-architecture.md)'s Forks section defines it, which
never feeds back into the match. Everything here is the renderer's; the
match's sim is only read — its snapshot, its hit reports and its saved
states — and given breakpoint watches, which change nothing.

- **Breakpoints.** A click in a window's gutter sets a breakpoint on that
  line of the text the window shows, scoped to the selected machine if it
  is the team's and runs exactly that text, and otherwise to every machine
  of the team; on a line where no statement begins (`06`) it moves to the
  next one. It becomes `06`'s watch on that text's content hash, so it hits
  wherever that exact text runs, and is greyed while nothing runs it. In a
  **file window** the text is the tree's, which the player edits: editing
  carries breakpoints with their lines, as it carries the cursor, and they
  hit once the edited text runs — in the match once deployed and taken
  (Q11), in a fork once what-if has sent it. In a **version window** the
  text is a version a machine runs, read-only, so breakpoints there hit the
  code already running even while the tree's file is ahead of it. A file
  window's breakpoints are kept with the tree, and a version window's for
  as long as its match or replay is open, since the text they sit on is
  that match's; none is sent to a peer, and only the team's machines hit
  them.
- **Version windows.** A version is one file's text, by its content hash
  (`06`). A file window offers each version of its file that a machine of
  the team runs, the inspector, for a selected machine of the team, the
  version of each file it runs, and the debugger's stack each frame's; each
  opens a read-only version window, apart from the tree, never exported or
  deployed. Only the team's own code is shown, never another team's, though
  every team's bundles are in the log; on a replay, the versions are those
  the team's own deploys carried.
- **Saved states.** While a breakpoint is set or a fork is open, the driver
  saves the match's state at once — at the latest completed tick, so a hit
  or a fork opened by hand always has one to start from — and at every
  later tick that is a multiple of `debug_checkpoint_ticks`, keeping the
  last `debug_checkpoints_kept`; a fork saves its own on the same terms. A
  replay's playback (`06`, The driver) saves its own whether or not a
  breakpoint is set, for seeking and for forks: before tick 1, which it
  keeps beside the count, at every multiple of its interval — at first
  `debug_checkpoint_ticks` — and at once when a fork is opened by hand. It
  keeps them spread over the replay rather than the last few: once it holds
  `debug_checkpoints_kept`, it drops every other one and doubles its
  interval, so a seek anywhere re-runs at most one interval. A saved state
  a fork was opened from, or that a listed hit needs, is kept for as long
  as that fork or that hit is, beyond the count. With no usable state a
  fork re-runs from the start (`06`). This bullet is the one statement of
  these terms.
- **A hit** opens a fork at the earliest position among the tick's hits
  (`06` orders them): from the latest saved state before the hit's tick,
  run to that position; the tick's other hits are listed as further hits.
  The map draws the fork under a banner naming its tick, the machine, and
  its state — faithful, or each of ahead, stale and diverged that holds
  (`06`) — and the debugger window opens on that machine. In single-player
  and PvE the match is also paused by a `SetSpeed(0)`, which lands `delay`
  ticks later (Q12), unless the speed the match will have once every
  `SetSpeed` the player has submitted lands — the speed in force, if none
  is in flight — is already `0`: a resume still in flight is overtaken by
  the pause, and a pause already in force is not woken by a redundant
  `SetSpeed(0)`; in PvP it runs on, and the time bar keeps the live tick.
  On a replay, which sends no command, the playback pauses at once, at the
  end of the hit's tick.
- **Further hits** while a fork is open leave it as it is: the debugger
  window lists them by position, the latest first, keeping the last
  `debug_hits_kept`, each with the count `06` reports of the beginnings it
  stands for, and reopens the fork at any listed one. Reopening replaces
  the open fork, its log and its own saved states, asking first if it is
  diverged; there is one fork at a time. Further hits submit no further
  pause.
- **A fork can also be opened by hand** at the match's latest completed
  tick, or at the tick a replay's playback stands at, which a seek moves to
  any: from a state saved there as it opens, standing at that tick's end,
  stopped as *opened* (`06`).
- **The map of a fork** is `06`'s snapshot of it at its position, mid-tick
  ones included: the team's machines as they stand there, and everything
  else as at the end of the last tick the fork completed, in the team's
  view (Q21). Only the team's machines can be
  selected or inspected.
- **The match while a fork is open** keeps its own controls: resign, the
  speed, and every file window's deploy button act on the match, never
  the fork. The mark tools rest while the map draws a fork, since they act
  on a map the player is not looking at; *show the match* in the banner
  draws the match again, with the tools, and the fork stays open. The
  match's later commands can make the fork stale (`06`). On a replay the
  time bar's pace and seek act on the playback, never the fork.
- **Stepping**: *line*, *over*, *tick*, *continue*, *run* and *back*, as
  `06` defines each, with the keys the build chooses; *run* goes at the
  speed the debugger window sets, with a pause. The whole world advances;
  *line* and *over* need a selected machine. The window says why the fork
  stopped: opened, a statement, a watched line and whose, `dying`
  delivered, death, its team out, a restart, the end of the tick, *run*
  paused at it, the step limit, the live tick, or the match ending. *Back*
  is not offered at a fork's first stop.
- **Inspection**: the selected machine's call stack, each frame with its
  file, line, function and locals, the frame's line marked in a version
  window of the text the machine runs; the globals of each module it has
  run; its record, action and progress; its tick budget and deficit; its
  pending interrupts; and whether it is in a handler, which, and the hook
  budget spent — all from the fork at the stop, not from a snapshot.
- **Editing a variable**: a local of a frame the stack shows, or a global
  of a module the selected machine has run, typed as `06` allows, on a
  fork paused at any stop but one in step 4, which takes no edit (the
  tick's end, a *tick* away, does), and never of the machine at its own
  death, which is being removed; a machine at `dying` may be edited. The
  fork is marked *diverged* in its banner from then on.
- **What-if**: while a fork is open, paused at any stop but one in step 4,
  each file window offers *try in the fork*, which sends that file's
  deploys into the fork, not the match, for its next tick — a bundle that
  fails to load is refused there as a deploy is, with the error shown, and
  nothing is sent; the fork is *diverged*, and the file's breakpoints now
  hit in it. Beside it in a match is the deploy button, and *take it*,
  which deploys to the match the bundles that file's last *try* sent into
  the fork, `delay` ticks after the match's own tick. It is offered only
  while the tree still holds every file of those bundles as it was tried,
  so it deploys exactly what was tried and never reverts a file edited or
  deployed since; after any such edit, *try* again. On a replay there is no
  match: file windows offer *try in the fork* alone.
- **PvP**: in a live PvP match a fork stops at the match's latest completed
  tick and waits there, and never diverges: neither edits nor what-if are
  offered, and deploy acts on the match as always. A replay of a PvP match
  is a replay: its match is over, and every rule above applies.
- **Replays**: a replay that records its team (The match) is debugged as
  that team on its playback, its programs in version windows. A replay
  with no recorded team — one saved before Q55, or one a tool wrote rather
  than a match's end, such as a golden fixture — can be watched but not
  debugged.
- **Closing** the fork returns the map and the windows to the match.
