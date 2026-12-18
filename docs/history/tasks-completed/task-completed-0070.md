*Closed record — see [../README.md](../README.md). Not spec.*

# T70 — The language's transcripts are written field by field

I30. `crates/lang/tests/golden.rs` and `determinism.rs` write an event
and a slice into the transcript by an explicit form of each kind, in
place of their `Debug` text, with no wildcard arm, so that a renamed
variant or field moves no pinned hash. The four pinned transcripts and
their hashes are regenerated once, and the change says that this alone
moved them. A seeded defect in `scripts/lib/rust-gates.mjs` for two
kinds of effect sharing a tag in the state hash (T63).

Completed in `ce7d1c8`, the merge of #189; the task's own commit
is `285915e`. `crates/lang/tests/common` holds an explicit form of an
event and of how a slice ended, used by `golden.rs` and
`determinism.rs`: a fixed word for the kind, then its fields by name,
with no wildcard arm and no `..` in a pattern, so a kind or a field
that is added does not compile until it has a form. A value inside an
event is written as the language writes it inside a container.

Three of the four pinned transcripts moved, by nine event lines: two
in `showcase`, four in `interrupts`, three in `low_power`. `wide`
holds no event and is byte for byte what it was. Every line that is
no event is identical at its number, and the old transcripts put
through a nine-rule rewrite of their event lines are the new ones
byte for byte. No replay hash moved.

A gate, `effect-hash`, and two seeded defects in
`scripts/lib/rust-gates.mjs`: two kinds of effect under one tag in the
state hash, and two kinds of slice written with one word. `06`'s table
of gates has a row for the first.
