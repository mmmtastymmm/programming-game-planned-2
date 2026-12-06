# Open Design Questions

**This is the only file that holds open questions, and it holds nothing else.**
Other docs may cite a number inline ("open — `Q73`") but never restate a question's
substance or its leaning; a question restated in two places gets answered in one
of them.

Answering a question empties it out of this file entirely: the ruling and its
worksheet become one new file in
[history/questions-answered/](history/questions-answered/README.md), which must
declare its **Outcome** in the spellings the checker accepts — `- **Docs:**` for
edits made in the same commit, `- **Question:**`, `- **Problem:**` or
`- **Task:**` for what it opened.
A ruling that changes nothing anywhere was not a ruling. Nothing answered stays
here. That discipline is
the whole reason this file is readable: the predecessor project let answered
material stack up and reached 166 KB, at which point everyone was reading it in
full to find the handful of things still open.

Entries are written as `**Q<n> — <short title>**` on their own line, which is how
`scripts/check-registers.mjs` finds them; a heading or any other spelling is not
an entry, and the register will not see it. Numbering is append-only — **never
renumber**, and never reuse a number after it moves to history.

Known-wrong *decided* text is not a question — it goes in
[PROBLEMS.md](PROBLEMS.md). Raw unsorted observations go in
[INBOX.md](INBOX.md).

**Status 2026-12-06.** Every question this file has issued is answered
but those under **Open** below. An answered question is a file of its own
in [history/questions-answered/](history/questions-answered/README.md),
which says what it amended and which docs it changed, and its ruling is a
`Decided` entry of the numbered doc that owns it — but for a question a
later ruling withdrew outright, which has an entry nowhere and whose
record says so. No ruling is summarized here: a paragraph that named each
one, and what it amended, went stale with every ruling after it (I23).
The spike behind Q5 is
[spikes/lang-determinism](../spikes/lang-determinism/README.md).

This block is **rewritten in place**, never stacked or archived: `git log -p
docs/QUESTIONS.md` already records every status this file has carried, dated and
attached to the commit that changed it.

**Every numbered doc is written**; the table in
[00-overview](00-overview.md#what-the-numbered-docs-will-hold) lists
them and says what each owns.

## Open

**Q64 — Should the state hash cover a team's memory by a digest kept as it changes, not a walk of the whole table?**

`06` has the state hash write every team's memory table, tile by tile,
on every tick, so that part costs teams times the tiles they know
whatever changed that tick: at a hundred teams on a 208 by 208 map it is
most of the hash (I12), and what T42 leaves of it is the 876,004 known
tiles written in full. The question is whether a team's memory may enter
the hash as a digest the sim keeps beside the table and brings up to
date wherever the vision pass changes a tile, so that the hash costs
what changed. With it come three more. What the digest is, so that it
is a function of the table and not of the order the writes came in: a
wrapping sum, or an exclusive-or, of each tile's own hash keyed by its
index. What it gives up, since FNV-1a over the whole table is one chain
and a combination of per-tile hashes is a weaker check of the same
bytes. And whether the tiles and the plans, which are walked whole too,
go the same way. Any of it moves every replay hash. *Leaning:* only if a
hundred teams is still too slow once T42 is measured; then the memory
alone, as a wrapping sum of per-tile hashes keyed by index, with a build
with debug assertions recomputing it from the table and comparing, as
the sight cache does.
