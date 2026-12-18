*Closed record — see [../README.md](../README.md). Not spec.*

# I25 — The in-game help for `build` gives the old buildable conditions and five of the fourteen models

Seen building T60. `data/language/docs.toml`, `[game.build]`: the tile "must be ground with no deposit or building, and holding no waste", with no spring, sink or standing water, and nothing of a building that holds waste; and `model` is "printer", "depot", "solar", "charger" or "pylon", which stops at Q62. The hover text is hand-kept and nothing checks it against `02` or the code. The other builtins' entries there have not been read for the same.

Triaged 2026-12-17. It holds. The help is `data/language/docs.toml`,
thirty-eight game entries kept by hand; one test holds that each
builtin has an entry and none checks what an entry says. Only `build`'s
has been read against `02`.

## Outcome

- **Task:** [T69](../../TASKS.md) — every game entry of the help read
  against `02` and corrected, and `build`'s naming no model.
