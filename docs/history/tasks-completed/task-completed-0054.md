*Closed record — see [../README.md](../README.md). Not spec.*

# T54 — Waste in `render`

`07`'s Q69 entry. Waste on the ground as a heap that grows with its
amount; dirty water a murk that deepens with its dirt; the four
models' bodies, the keepers showing how full they are and an
incinerator when it burns; the clogged mark and the fouled mark; the
building row's four new entries; and the inspector's waste, dirt,
`clogged` and `fouled`.

Completed in `73d1f78`, the merge of #161; the task's own commit is
`f367997`. All of it is in `crates/render`, and no replay hash
moved. A heap is a lumpy dome in sixteen sizes on a curve that levels
off. Dirty water is the water sheet itself, in four steps of murk by
its dirt to a level of water, blue to teal to olive to brown, each
step a material and a mesh of its own. A landfill is a low tray with
a heap growing on its fill; a composter a slatted bin; an incinerator
a brick furnace whose grate glows and flames while its store holds
enough to burn; a purifier a pale drum with a funnel on its inlet
side and a pointed pipe on its outlet. The clogged and fouled marks
sit in a second row above power, flooded and dry, all five placed by
one function. The building row is fourteen entries. The logic is
plain functions in `waste.rs`.

It was built before anything in the sim made waste, and looked at
through a temporary hook, since removed: heaps, every step of murk,
each body empty to full, all five marks at once, the ghosts and the
inspector. None of it had been seen driven by a real match when this
closed. Left undrawn: how full a printer's or a purifier's store is,
on the map; a tank's dirt; and murk on damp ground.
