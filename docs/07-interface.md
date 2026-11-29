# 07 — Interface

What the player sees and touches: the screen a match is played on, the
editor the programs are written in, how a fault reaches the player, and how
a machine on the map reads. This doc is normative for the renderer's
choices that are not sim rules — everything here is on the far side of the
one-way arrows [06-architecture](06-architecture.md) draws: the renderer
reads the completed-tick snapshot and writes only commands (Q15). The
debugger alone also passes the match's sim breakpoint watches and reads its
hit reports and saved states; it and a replay's playback drive forks,
private copies that never reach the match (Q55). Nothing here changes a
hash; a peer with a different renderer sees the same match.

This doc is split Rust-module style: this file is the doorway and holds only
what crosses its parts; each part owns its subject in full. The rulings this
doc owns are a part of their own, [decided](07-interface/decided.md): a doc's
Decided section is what an implementer builds from (CLAUDE.md), so that
part gets a reading pass of its own (design-invariant DI3).

## Parts

| Part | Owns |
|---|---|
| [decided](07-interface/decided.md) | The **Decided** section: every ruling this doc owns |
| [screen](07-interface/screen.md) | The screen and its windows; the match — the start and end screens, a replay and its playback, the stall and the desync; what this doc leaves open |
| [editor](07-interface/editor.md) | The program tree and how a bundle is composed from it; deploying, the opening set and export; hovers, going to a definition and type underlines |
| [map](07-interface/map.md) | The channels a fault reaches the player on; how a machine, a wire and a pylon are drawn; the mark strip, its tools and how a plan previews |
| [debugging](07-interface/debugging.md) | Breakpoints, version windows and saved states; a hit and the fork it opens; stepping, inspection, editing a variable and what-if; PvP and replays |

## Invariants that cross the parts

What this doc opens with binds every part. So does this:

### Costs

Every number this doc names is a tuning constant in `data/interface.toml`:
`fault_mark_ticks`, `debug_checkpoint_ticks`, `debug_checkpoints_kept`,
`debug_step_max_ticks` and `debug_hits_kept` (Q55) — the step limit passed
to a fork's steps as an argument, so the sim reads none of them — the
neutral body color, the player's default team
color and the list for the other teams. None is a sim value; the
player's own choices live in `colors.toml` beside the programs.
