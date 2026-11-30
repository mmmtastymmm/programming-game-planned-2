# The render crate

Rendering traps found the hard way. The root [CLAUDE.md](../../CLAUDE.md)
still applies; this file adds what is particular to drawing with Bevy.

## See-through meshes that overlap must not share a mesh

Two translucent (`AlphaMode::Blend`) layers that can cover each other, such
as a plan or a marker over paint, each need a **mesh asset of their own**,
even an identical copy, or the layer must be opaque.

**Why.** After its distance sort, Bevy merges consecutive see-through items
into one indirect draw when they share a mesh, a pipeline and a material bind
group. Here all three match more often than they seem to:

- `StandardMaterial` is bindless, so every one of them shares a bind group.
- `unlit` is a per-material flag, not part of the pipeline key, so lit and
  unlit materials share a pipeline.

Inside a merged draw, the GPU culling pass gives each instance its slot with
`atomicAdd` (`bevy_pbr`'s `mesh_preprocess.wesl`). Once there are more
instances than one 64-thread workgroup, that order changes every frame, and
so does which layer blends on top. The sort was right all along.

**Symptom.** Over a large area, whole rows of tiles flicker frame to frame
between the top layer's look and the one beneath. A few tiles never show it,
because a single workgroup happens to keep its order.

**What does not fix it:**

- `depth_bias`. Bevy truncates it to an integer for the pipeline key, so
  anything below 1 changes nothing, and the sort it biases was already
  correct.
- `NoIndirectDrawing` on the camera. On this Mac (Metal) nothing 3D drew at
  all, and nothing was logged, so it is no way to make see-through instance
  order deterministic either (I4).

**Where it applies now.** `Palette::hatch_quad`, `hover_quad` and
`select_quad` are copies of `mark_quad` for exactly this reason, and a paint
plan's square is opaque (Q54). A wire plan's line and the hatched line that
takes one up are `wire_plan_bar` and `wire_hatch_bar`, a mesh each, and a
laid wire and a pylon's line are opaque (Q62). The ground and water
(Q65) add four more, a mesh each: `water_sheet`, `ground_plan_frame`,
`ground_plan_block` under a plan to raise a tile, and
`ground_hatch_quad` over one to lower it. A pipe plan (Q67) adds two, as a
wire plan did: `pipe_plan_bar` and `pipe_hatch_bar`, which lie across a
wire plan's line on a tile planned for both; a laid pipe and an aqueduct's
line are opaque, as a wire and a pylon's line are. Dirty water (Q69) is
the water sheet itself in a murkier material, a step for each strength of
its dirt, and no layer over it; each step has a mesh of its own among
`murk_sheets`, since a murky sheet and a clean one can cover each other
on the screen where one pond stands above another, and sharing
`water_sheet` would merge the two into one draw. Waste on the ground and
everything a waste building shows is opaque. A view's tint (Q70) lies
over the water sheet and paint and under plans and markers, and two
tints can cover each other on the screen where a tile stands above
another: `tint_quads` holds a mesh for each step of the ramp and another
for each step on a remembered tile, shared with no other layer, so that
two tints share a mesh only when they share a material, and then they
blend the same in either order. The haze over a tile whose smog would
harm a bot (Q70) is `haze_layers`, three wispy layers in one mesh, and
`haze_layers_kept` for a remembered tile's, which is another material;
two hazes do cover each other on the screen and do share a mesh, which
is sound only because the haze is one color throughout and its texture
varies its alpha alone: two layers of one color blend the same in
either order, and two of different colors would not. A new translucent
layer over paint, or over any other translucent mesh, follows the same
rule.

Ground that slopes (Q71) keeps the rule a layer at a time. A flat layer
on a tile whose ground is not level is drawn as the ground lies, in a
mesh made for that layer on that shape of tile (`Palette::lay`, keyed by
`Drape` and `Lie`): each `Drape` is one of the layers above, a tint's
one for each of `tint_quads`, so two layers never share a draped mesh
any more than they share a flat one. A new layer that lies on the
ground needs a `Drape` of its own, and must not borrow another's.

**Reproducing it.** It takes scale: paint most of the screen, put the layer
over all of it, and compare a burst of consecutive frames. A three-tile test
passes either way.
