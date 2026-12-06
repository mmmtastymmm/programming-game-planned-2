*Closed record — see [../README.md](../README.md). Not spec.*

# I20 — The shipped starter replay cannot be opened

`data/starter/replays/first-993-ec57f7d121fdc338.ron` records pre-Q42 `deployment: "1"` (and predates Q55/Q60 `team`, `version` and `final_hash`). `Replay::playback` (`crates/replay/src/lib.rs`) validates every command through `Fork::validate`, which rejects `"1"`, so opening the shipped starter replay from the start screen fails with an error.

Triaged 2026-12-05. The replay is not shipped. `replays/` is in
`.gitignore`, the file was never in the history, and a fresh clone has
none: it is what one machine's game wrote on 2026-10-11, before Q42
and Q60, and it stayed in that checkout. That it cannot be opened is
true and is `06`'s rule at work: a replay's commands are validated as
a submission's are, and a `Deploy` naming a deployment that no longer
exists can never apply. Q60's warning, and playing anyway, are for a
replay another version wrote whose commands are still commands.

## Outcome

- **Dropped:** the file is one checkout's leftover and no part of the
  game, and refusing a replay whose commands can never apply is
  `06`'s Validation at submission, not a defect.
