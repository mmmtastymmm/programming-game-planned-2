*Closed record — see [../README.md](../README.md). Not spec.*

# T71 — The link check follows a fragment to a heading

I32. `scripts/check-links.mjs` resolves `file.md#fragment`, and
`#fragment` within a file, to a heading of the file it names, by the
slug a renderer gives the heading, and reports one that names none.
Seeded defects in `scripts/check-checks.mjs`: a heading renamed under
a pointer to a generated list, and a fragment that never named a
heading. The count of fragments not checked goes to nothing, or to
those of a kind it says it cannot check.

Completed in `66c0054`, the merge of #188; the task's own commit
is `0d3fb26`. A fragment, on a link to another file or within its
own, is resolved to a heading of the file it names by the slug GitHub
gives the heading; a heading inside a fenced example is no heading.
All fifty fragments resolved as written, fifteen within their own
file, and none needed mending. A heading whose anchor depends on how
it is rendered — a link, an entity, inline HTML — is one the check
says it cannot vouch for, and no heading is one now. Fifteen seeded
defects and five legal inputs in `scripts/check-checks.mjs`, the two
the task names among them; the check on the checks fails if no
fragment named a heading.
