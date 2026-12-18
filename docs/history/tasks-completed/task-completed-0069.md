*Closed record — see [../README.md](../README.md). Not spec.*

# T69 — The in-game help says what `02` says

I25. Each of the thirty-eight game entries of `data/language/docs.toml`
is read against its row in `02`'s senses or actions and corrected
where it is behind. `build`'s names no model and gives the conditions
`03` gives for a buildable tile, the building that holds waste among
them (T60). A test holds that no entry lists the models, the kinds of
plan or the resources by hand where the lists are generated: an entry
that would name them says where they are, or names every one, and the
test fails when one is missing.

Completed in `ce7d1c8`, the merge of #189; the task's own commit
is `f98e7dd`. Twenty of the thirty-eight entries were behind their
rows and are corrected, `build`'s the worst: it named five of the
thirteen models a bot builds and gave the old conditions. `me` and
`tile` left out fields; `see` and `hear` did not say a stopped
building senses nothing; `plans`, `painted` and `overlaid` gave no
order or no error; the rest each lacked a clause. Sixteen agreed and
are as they were, and `pick` and `drop` were left to T72.

Two tests in `crates/sim/tests/spec_tables.rs`: an entry that names
the models a bot builds, the kinds of plan or the resources names
every one or names none; and the entry of a builtin that returns a
record names every field of it, which the task did not ask for and
which is what found `me` and `tile`. Three seeded defects in
`scripts/lib/rust-gates.mjs`.

Found and left, and in the inbox: rows of `02` that are behind the
code, for `tile`, `plans`, `move_to` and `recharge`.
