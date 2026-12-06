*Closed record — see [../README.md](../README.md). Not spec.*

# T63 — An action's effect enters the state hash in the canonical encoding

[P19](../problems-fixed/problem-fixed-0019.md). Each kind of effect is written as a tag and its
fields in `06`'s encoding, in place of its `Debug` text; a test that
fails when a kind of effect is added and not encoded. Every hash of a
tick with an action in progress moves, and the golden replay is
regenerated for that reason alone.

Completed in `cd4961f`, the merge of #180; the task's own commit
is `2d9be60`. An effect enters the hash as a tag for its
kind, a literal number from 0 to 17, and then its fields in `06`'s
encoding; no match over the kinds has a wildcard arm. Two tests in
`crates/sim/tests/effect_hash.rs`, and thirteen defects seeded in the
encoder all failed them.

Every hash of the golden replay moved, all 590, since every tick of it
ends with a machine in an action. Nothing else did: the stored fixture
still matched with the new encoder in place and the old line still
called, the test of the replay's world passes unchanged, and the
fixture regenerated with T60, T61, T64 and T65 merged is the one
regenerated on this change alone. `06` now says how an action is
encoded.

Found and left: `crates/lang`'s golden fixtures build their
transcripts from the debug text of two enums.
