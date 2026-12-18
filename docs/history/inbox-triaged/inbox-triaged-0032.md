*Closed record — see [../README.md](../README.md). Not spec.*

# I32 — The link check does not follow `#section` anchors, and the pointers to the generated lists are anchors

`scripts/check-links.mjs` resolves the file a link names and says how many fragments it did not check (50 now). The pointers that replaced the hand-kept lists (#182) go to `machine.md#models`, `machine.md#resources`, `senses.md#kinds-of-plan` and `00-overview.md#what-the-numbered-docs-will-hold`: renaming one of those headings breaks every pointer to it and no check says so.

Triaged 2026-12-17. It holds: the check reports how many fragments
it did not follow and follows none.

## Outcome

- **Task:** [T71](../../TASKS.md) — the link check follows a fragment
  to a heading.
