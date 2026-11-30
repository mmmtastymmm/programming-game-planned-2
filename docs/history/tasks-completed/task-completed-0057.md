*Closed record — see [../README.md](../README.md). Not spec.*

# T57 — Views of the map in `render`

`07`'s Q70 entry and its Views section. The view switcher: `V` and a
row in the tools window, the view in use kept with the layout; the
tint over each known tile on a ramp, with a key beside the map; the
views `smog`, `water`, `dirt`, `waste` and `height`; machines, marks,
plans and the armed tool drawn over a view as over the plain map;
remembered tiles dimmed and unseen ones bare. The haze over a tile
whose smog would harm a bot, on the plain map. The inspector's smog
on a tile and `burning` on a building, and an incinerator's flames
following `burning`.

Completed in `94619b8`, the merge of #169, which finished it; the
first part merged as `7e13ae3`, #167, before the sim had smog. The
task's own commits are `97bf89d` and `1f94c3c`. All of it is in
`crates/render`, and no replay hash moved.

`views.rs` holds the views as a table, one entry each, and the tint as
one flat see-through quad over each tinted tile on a ramp of eight
steps, with a mesh for each step and another for each step remembered,
so two tints share a mesh only when they share a material. `water`
goes by depth, to the most on the map and never less than a level;
`dirt` by dirt to a level of water, to a fixed two; `waste` by what
lies on the tile; `height` from the lowest known to the highest, the
one view that tints every known tile; and `smog`, first after plain,
on the one ramp with no hue, its top the thickest smog on the map and
never under twice the level that harms a bot, so that level's notch on
the key is always on the ramp. `RENDER_VIEW=name` picks a view for a
run. `air.rs` holds the haze: three flat layers of yellow-brown wisps
over each known tile whose smog would harm a bot, on the plain map
only, so a tint and a haze never share a tile.

Seen in screenshots of the golden replay and the falls map: each view,
the key, the haze with what stands in it still readable, and flames
only while the incinerator burns. Not seen: a fork's map, a press of
`V` or a click on the row, a remembered tile's haze, the haze's drift,
and a plume at its full size. Left as they are: ramp wedges rise
through the tint and show as chips of the ground's own colour in the
height view, and the haze's edge is square, a tile at a time.
