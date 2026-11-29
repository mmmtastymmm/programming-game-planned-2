*Closed record — see [../README.md](../README.md). Not spec.*

# T49 — The water network in `render`

`07`'s Q67 entry. Pipes drawn as wire is, in water's color, and an
aqueduct's joins as lines; the four models' bodies, a tank that shows
how full it is and a spout that shows which way it pours; the dry
mark; the pipe tool and its clear on `T`, its ghost and its plan; the
building row's entries past the ninth; and the inspector's lines for a
machine's water and the team's networks.

Completed in `0e5b9c1`, the merge of #154; the task's own commit is
`dca1b8c`. All of it is in `crates/render`, and no replay hash moved.
The four bodies carry water-blue trim: a pump, a low drum with a
riser; a tank whose sleeve rises with what it holds; a spout whose arm
swings the way it pours, with a stream falling to the tile; an
aqueduct, a trough on two legs. Pipes lie in lanes between the wire's,
wider and blue, dimmed on no network, and an aqueduct's joins meet a
building a little below a pylon's. The dry mark is a drop struck
through, on the other side from the flooded mark. The pipe tool is a
row on `T` through the code the wire tool uses. The building row's
tenth entry is armed by a click. The inspector prints water in exact
levels, since a printer's need is two thousandths of one. The wire's
and the pylon's rules are shared with the pipe's and the aqueduct's,
and the new logic is plain functions in `water.rs`.

Seen in screenshots: the golden replay's pump, tank, pipe beside wire
and spout pouring into its hollow, a built aqueduct, the ghosts and
plans, and the dry mark, forced, since no building is dry on today's
numbers. Not tried by hand: a drag with the pipe tool and a click on
the tenth entry. Every team's pipe is the one blue, as `07` has it,
and a rival's default color is near it. The default layout moved the
inspector below the taller tools window.
