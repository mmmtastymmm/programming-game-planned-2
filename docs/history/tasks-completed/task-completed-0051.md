*Closed record — see [../README.md](../README.md). Not spec.*

# T51 — Split `02` and `07` into a doorway and parts

Both stand within two kilobytes of the size cap (I14), and Q67 had to
put the rows it adds to a machine in `09` for want of room in `02`.
Each splits as CLAUDE.md's *Splitting a doc* has it: a doorway holding
the invariants that cross its parts and a table of what each part
owns, and parts that open with their breadcrumb. `02`'s Decided
entries, attributes, senses and actions want a part each, and with
room made, the models, attributes, senses and actions Q67 listed in
`09` move back to `02`, with `09` citing them. Every link into either
doc still resolves, and the checks that read a doc's layout pass.

Completed in `d0d7f4f`, the merge of #153; the task's own commit is
`7f7a235`. `02` is a doorway and six parts — `decided`, `machine`,
`attributes`, `senses`, `actions`, `printing-and-health` — and `07` a
doorway and five — `decided`, `screen`, `editor`, `map`, `debugging` —
the largest file among them 11 KB. Text was moved and not rewritten: a
line-by-line check found 505 of `02`'s 517 non-blank lines and 562 of
`07`'s 567 as they stood, the rest being the Q67 lines and a handful
where "below" or "above" became a link to another part. Q67's rows are
in `02`'s tables, each citing `09`, and the Q67 text that had had no
room was brought up to date: the deployments, the aqueduct that runs
no program, and a tile's `pipes`. `crates/lang`'s check that every cost
row is named by the docs reads `02`'s senses and actions parts.

Left as it is: `02`'s class diagram, which lacks everything since Q65;
and the root CLAUDE.md, which says the machines' and the interface's
rulings live in the doorway files where it says "parts" of `01`.
