//! How a tile's ground lies (`docs/07`; Q71): level at its centre, and
//! rising or falling to each side to meet the ground beside it halfway,
//! so that a step of one level is one slope from the middle of the lower
//! tile to the middle of the higher and the map reads as one surface.
//!
//! A tile's top is a fan of eight triangles about its centre, to the
//! middle of each side and to each corner — its rim. The centre stays at
//! the tile's own height, which is where a machine stands; each point of
//! the rim is some way above or below it ([`Lie`]). Two tiles a bot may
//! step between share the edge between them: its middle lies halfway
//! between the two, and each end where the tiles round that corner that
//! are joined to one another put it. A cliff is not joined, and keeps its
//! face.
//!
//! Everything here is plain arithmetic and meshes; the view decides which
//! tiles there are.

use crate::palette::LEVEL_RISE;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// How many parts of a level a rim's offset is counted in: every mean of
/// two, three or four whole heights is a whole number of them.
pub const PARTS: i32 = 12;

/// The most levels apart two tiles side by side may stand and still be
/// one slope: a step, and no cliff (`docs/03`).
pub const STEP: i32 = 1;

/// Where the rim's eight points are on a tile a unit wide, from the
/// north going round by the east: north is -Z and east is +X, as
/// `Frame` has it.
pub const RIM: [(f32, f32); 8] = [
    (0.0, -0.5),
    (0.5, -0.5),
    (0.5, 0.0),
    (0.5, 0.5),
    (0.0, 0.5),
    (-0.5, 0.5),
    (-0.5, 0.0),
    (-0.5, -0.5),
];

/// The tile a rim's point looks toward, as east and north: the tile
/// beside it for the middle of a side, the tile across the corner for a
/// corner.
const TOWARD: [(i32, i32); 8] = [
    (0, 1),
    (1, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
    (-1, 0),
    (-1, 1),
];

/// How a tile's ground lies: how far each point of its rim stands above
/// its centre, in [`PARTS`] of a level, from the north going round by the
/// east. Level ground is all nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Lie(pub [i8; 8]);

impl Lie {
    pub const FLAT: Lie = Lie([0; 8]);

    pub fn is_flat(&self) -> bool {
        *self == Lie::FLAT
    }

    /// How a tile lies among the tiles round it. `level(east, north)` is
    /// the height in levels of the ground that far from the tile, and
    /// none where there is no ground to join: off the map, rock, a tile
    /// never seen. `level(0, 0)` is the tile's own.
    ///
    /// The middle of a side lies halfway to the tile beside it, if the
    /// two are a step apart or less. A corner is shared by four tiles,
    /// and lies at the mean height of those of them joined to this one
    /// round the corner, each to the next by a step or less: so every
    /// tile of such a group puts the corner in one place, and tiles that
    /// share a slope share its edge from end to end.
    pub fn among(level: impl Fn(i32, i32) -> Option<i32>) -> Lie {
        let Some(own) = level(0, 0) else {
            return Lie::FLAT;
        };
        let joined = |a: Option<i32>, b: Option<i32>| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() <= STEP,
            _ => false,
        };
        let mut rim = [0i8; 8];
        for i in 0..8 {
            let (east, north) = TOWARD[i];
            if i % 2 == 0 {
                let beside = level(east, north);
                if joined(Some(own), beside) {
                    rim[i] = ((beside.unwrap_or(own) - own) * PARTS / 2) as i8;
                }
                continue;
            }
            // The four tiles round this corner, in a ring from this one:
            // the tile before the corner, the one across it, the one
            // after it.
            let ring = [
                Some(own),
                level(TOWARD[i - 1].0, TOWARD[i - 1].1),
                level(east, north),
                level(TOWARD[(i + 1) % 8].0, TOWARD[(i + 1) % 8].1),
            ];
            // Out from this tile both ways round the ring, as far as
            // each tile is joined to the last.
            let mut with = [true, false, false, false];
            for at in [1, 2, 3] {
                with[at] = with[at - 1] && joined(ring[at - 1], ring[at]);
            }
            let mut back = [true, false, false, false];
            for at in [3, 2, 1] {
                back[at] = back[(at + 1) % 4] && joined(ring[(at + 1) % 4], ring[at]);
            }
            let (mut sum, mut count) = (0, 0);
            for at in 0..4 {
                if (with[at] || back[at])
                    && let Some(h) = ring[at]
                {
                    sum += h - own;
                    count += 1;
                }
            }
            rim[i] = (sum * PARTS / count.max(1)) as i8;
        }
        Lie(rim)
    }

    /// How far above the tile's centre its ground stands at a point of
    /// it, in levels: `x` east and `z` south of the centre, in tiles, as
    /// a mesh on the tile has them. Beyond the tile's edge it goes on as
    /// the nearest part of it lies.
    pub fn at(&self, x: f32, z: f32) -> f32 {
        if self.is_flat() || (x == 0.0 && z == 0.0) {
            return 0.0;
        }
        // The triangle of the fan the point is in: the one whose two
        // rim points it lies between.
        let mut best = (f32::MIN, 0.0);
        for (i, a) in RIM.into_iter().enumerate() {
            let j = (i + 1) % 8;
            let b = RIM[j];
            let det = a.0 * b.1 - b.0 * a.1;
            let u = (x * b.1 - b.0 * z) / det;
            let v = (a.0 * z - x * a.1) / det;
            let inside = u.min(v);
            if inside > best.0 {
                best = (inside, u * f32::from(self.0[i]) + v * f32::from(self.0[j]));
            }
        }
        best.1 / PARTS as f32
    }

    /// The same in the scene's units ([`LEVEL_RISE`] a level).
    pub fn rise(&self, x: f32, z: f32) -> f32 {
        self.at(x, z) * LEVEL_RISE
    }
}

fn mesh_of(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>) -> Mesh {
    let indices = (0..positions.len() as u32).collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// A sheet lying on a tile's ground as the ground lies: `half` its
/// extent east and south of the tile's centre, `lift` above the ground
/// everywhere. The fan the ground itself is, drawn in to `half`, so it
/// lies on the ground exactly; seen from above only. Its art is laid as
/// a flat sheet's would be, east to the right and north up.
pub fn sheet(lie: Lie, half: (f32, f32), lift: f32) -> Mesh {
    let point = |i: usize| {
        let (x, z) = (RIM[i].0 * 2.0 * half.0, RIM[i].1 * 2.0 * half.1);
        Vec3::new(x, lie.rise(x, z) + lift, z)
    };
    let uv = |p: Vec3| [p.x / (2.0 * half.0) + 0.5, p.z / (2.0 * half.1) + 0.5];
    let centre = Vec3::new(0.0, lift, 0.0);
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..8 {
        // Counter-clockwise seen from above: going round by the east is
        // clockwise from there, so the later point comes first.
        let (a, b) = (point((i + 1) % 8), point(i));
        let normal = (a - centre).cross(b - centre).normalize();
        for p in [centre, a, b] {
            positions.push(p.to_array());
            normals.push(normal.to_array());
            uvs.push(uv(p));
        }
    }
    mesh_of(positions, normals, uvs)
}

/// The earth under a tile's ground: a wall down each side from the rim,
/// `half` out from the centre, to `depth` below the centre, so that a
/// cliff shows a face that follows the ground at its top. Its origin is
/// the tile's centre on its ground.
pub fn walls(lie: Lie, half: f32, depth: f32) -> Mesh {
    let top = |i: usize| {
        let (x, z) = (RIM[i].0 * 2.0 * half, RIM[i].1 * 2.0 * half);
        Vec3::new(x, lie.rise(x, z), z)
    };
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    // Each side runs from a corner through the side's middle to the next
    // corner: rim points 7-0-1 on the north, 1-2-3 on the east, and on.
    for side in 0..4 {
        let middle = side * 2;
        let outward = Vec3::new(RIM[middle].0 * 2.0, 0.0, RIM[middle].1 * 2.0);
        for (from, to) in [((middle + 7) % 8, middle), (middle, (middle + 1) % 8)] {
            let (a, b) = (top(from), top(to));
            let (a0, b0) = (Vec3::new(a.x, -depth, a.z), Vec3::new(b.x, -depth, b.z));
            // Going round by the east with the outside on the left hand
            // is counter-clockwise seen from outside.
            for p in [a, b0, a0, a, b, b0] {
                positions.push(p.to_array());
                normals.push(outward.to_array());
                uvs.push([
                    (p.x + p.z).rem_euclid(1.0),
                    (p.y / LEVEL_RISE).rem_euclid(1.0),
                ]);
            }
        }
    }
    mesh_of(positions, normals, uvs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A map of heights by (east, north), and each tile's lie on it.
    fn lies(heights: &[((i32, i32), i32)]) -> HashMap<(i32, i32), Lie> {
        let map: HashMap<(i32, i32), i32> = heights.iter().copied().collect();
        map.keys()
            .map(|&(x, y)| {
                (
                    (x, y),
                    Lie::among(|east, north| map.get(&(x + east, y + north)).copied()),
                )
            })
            .collect()
    }

    fn grid(rows: &[&[i32]]) -> Vec<((i32, i32), i32)> {
        // The first row is the northmost.
        let tall = rows.len() as i32;
        rows.iter()
            .enumerate()
            .flat_map(|(r, row)| {
                row.iter()
                    .enumerate()
                    .filter(|(_, h)| **h >= 0)
                    .map(move |(c, h)| ((c as i32, tall - 1 - r as i32), *h))
            })
            .collect()
    }

    #[test]
    fn level_ground_is_flat() {
        let all = lies(&grid(&[&[2, 2, 2], &[2, 2, 2], &[2, 2, 2]]));
        assert!(all.values().all(Lie::is_flat));
        assert_eq!(Lie::FLAT.at(0.3, -0.2), 0.0);
        // And a tile with no ground of its own.
        assert!(Lie::among(|_, _| None).is_flat());
    }

    #[test]
    fn a_step_is_one_slope_from_centre_to_centre() {
        // Low ground to the south, a level higher to the north.
        let all = lies(&grid(&[&[1, 1, 1], &[0, 0, 0]]));
        let (low, high) = (all[&(1, 0)], all[&(1, 1)]);
        // The low tile rises half a level to its north side, the whole
        // side of it, and the high one falls half a level to its south.
        assert_eq!(low.0[0], 6);
        assert_eq!((low.0[7], low.0[1]), (6, 6));
        assert_eq!(high.0[4], -6);
        assert_eq!((high.0[3], high.0[5]), (-6, -6));
        // And nothing else moves.
        assert_eq!((low.0[4], low.0[2], low.0[6]), (0, 0, 0));
        assert_eq!((high.0[0], high.0[2], high.0[6]), (0, 0, 0));
        // Halfway from the low centre to the edge is a quarter of a
        // level up; the edge is the same height from either side.
        assert!((low.at(0.0, -0.25) - 0.25).abs() < 1e-6);
        assert!((low.at(0.0, -0.5) - 0.5).abs() < 1e-6);
        assert!((1.0 + high.at(0.0, 0.5) - 0.5).abs() < 1e-6);
        // Away from the step the low tile is level.
        assert_eq!(low.at(0.0, 0.4), 0.0);
    }

    /// Wherever two tiles are a step apart or less, they put the whole
    /// edge between them in one place: its middle and both its ends.
    #[test]
    fn tiles_that_share_a_slope_share_its_edge() {
        let maps: [&[&[i32]]; 4] = [
            &[&[0, 1, 2], &[1, 1, 3], &[0, 2, 2]],
            &[&[0, 0, 0], &[0, 1, 0], &[0, 0, 0]],
            &[&[0, 1], &[3, 2]],
            &[&[5, 4, -1], &[4, 0, 1], &[-1, 1, 1]],
        ];
        for rows in maps {
            let heights = grid(rows);
            let all = lies(&heights);
            let map: HashMap<(i32, i32), i32> = heights.iter().copied().collect();
            for (&(x, y), &h) in &map {
                // East: this tile's east side against that one's west.
                if let Some(&e) = map.get(&(x + 1, y))
                    && (e - h).abs() <= STEP
                {
                    let (a, b) = (all[&(x, y)].0, all[&(x + 1, y)].0);
                    for (mine, theirs) in [(1, 7), (2, 6), (3, 5)] {
                        assert_eq!(
                            h * PARTS + i32::from(a[mine]),
                            e * PARTS + i32::from(b[theirs]),
                            "{rows:?} at {x},{y} east"
                        );
                    }
                }
                // North: this tile's north side against that one's south.
                if let Some(&n) = map.get(&(x, y + 1))
                    && (n - h).abs() <= STEP
                {
                    let (a, b) = (all[&(x, y)].0, all[&(x, y + 1)].0);
                    for (mine, theirs) in [(7, 5), (0, 4), (1, 3)] {
                        assert_eq!(
                            h * PARTS + i32::from(a[mine]),
                            n * PARTS + i32::from(b[theirs]),
                            "{rows:?} at {x},{y} north"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_cliff_keeps_its_edge() {
        // Two levels apart is no step: neither tile's side moves.
        let all = lies(&grid(&[&[2, 2, 2], &[0, 0, 0]]));
        assert!(all.values().all(Lie::is_flat));
        // Nor does ground lean on what is not ground beside it.
        let alone = Lie::among(|east, north| (east == 0 && north == 0).then_some(4));
        assert!(alone.is_flat());
    }

    #[test]
    fn a_lone_hill_falls_away_on_every_side() {
        let all = lies(&grid(&[&[0, 0, 0], &[0, 1, 0], &[0, 0, 0]]));
        let hill = all[&(1, 1)];
        // Half a level down to each side, and three quarters to each
        // corner, which three tiles of the low ground share with it.
        assert_eq!(hill.0, [-6, -9, -6, -9, -6, -9, -6, -9]);
        // The tile to its north rises to meet it along its south side.
        assert_eq!(all[&(1, 2)].0, [0, 0, 0, 3, 6, 3, 0, 0]);
        // And the one across the corner lifts only that corner.
        assert_eq!(all[&(2, 2)].0, [0, 0, 0, 0, 0, 3, 0, 0]);
    }

    #[test]
    fn the_ground_is_measured_anywhere_on_the_tile() {
        let lie = Lie([6, 6, 0, 0, 0, 0, 0, 6]);
        // On each point of the rim, what the rim says.
        for (i, (x, z)) in RIM.into_iter().enumerate() {
            let want = f32::from(lie.0[i]) / PARTS as f32;
            assert!((lie.at(x, z) - want).abs() < 1e-6, "{i}");
        }
        assert_eq!(lie.at(0.0, 0.0), 0.0);
        // Between the centre and the north-east corner.
        assert!((lie.at(0.25, -0.25) - 0.25).abs() < 1e-6);
    }

    fn triangles(mesh: &Mesh) -> Vec<[Vec3; 3]> {
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        p.chunks(3)
            .map(|t| [Vec3::from(t[0]), Vec3::from(t[1]), Vec3::from(t[2])])
            .collect()
    }

    /// A sheet lies on the ground it is laid on at every corner of it,
    /// and faces up, or it would be culled from above.
    #[test]
    fn a_sheet_lies_on_its_ground_and_faces_up() {
        let lie = Lie([6, 3, 0, -9, -6, -6, 0, 3]);
        for half in [(0.48, 0.48), (0.27, 0.27), (0.35, 0.07)] {
            let mesh = sheet(lie, half, 0.02);
            let all = triangles(&mesh);
            assert_eq!(all.len(), 8);
            for t in all {
                for p in t {
                    assert!((p.y - lie.rise(p.x, p.z) - 0.02).abs() < 1e-5, "{p}");
                    assert!(p.x.abs() <= half.0 + 1e-6 && p.z.abs() <= half.1 + 1e-6);
                }
                assert!((t[1] - t[0]).cross(t[2] - t[0]).y > 0.0, "{t:?}");
            }
        }
    }

    /// The walls stand under the rim, reach down to their foot, and
    /// each faces out from the tile.
    #[test]
    fn the_walls_follow_the_rim_and_face_outward() {
        let lie = Lie([6, 6, 0, -6, -6, -6, 0, 6]);
        let mesh = walls(lie, 0.48, 0.9);
        let all = triangles(&mesh);
        assert_eq!(all.len(), 16);
        for t in all {
            for p in t {
                assert!(p.x.abs().max(p.z.abs()) > 0.48 - 1e-6, "on the rim: {p}");
                let top = lie.rise(p.x, p.z);
                assert!((p.y - top).abs() < 1e-5 || (p.y + 0.9).abs() < 1e-6, "{p}");
            }
            let out = (t[1] - t[0]).cross(t[2] - t[0]);
            let middle = (t[0] + t[1] + t[2]) / 3.0;
            assert!(out.dot(Vec3::new(middle.x, 0.0, middle.z)) > 0.0, "{t:?}");
        }
    }
}
