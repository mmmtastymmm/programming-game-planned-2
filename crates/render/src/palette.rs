//! Meshes, materials and the frame of the 3D view: the tile grid in world
//! units, the atlas boxes the bake's textures wrap, and the team palettes.
//! Ported from the predecessor's `palette.rs`; nothing here is read back
//! by the sim.

use crate::lie::{self, Lie};
use crate::views::{self, QUADS, STEPS, Tint, VIEWS};
use crate::waste::{MARK_SIDE, MURK_STEPS, Mark};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim::world::Model;
use sim::{TeamId, TilePos};
use std::collections::HashMap;

pub const CLEAR: Color = Color::srgb(0.06, 0.08, 0.11);
/// Half-extent of a bot's cube.
pub const BOT_HALF: f32 = 0.35;
/// How far a rock tile's summit stands above its ground.
pub const ROCK_HEIGHT: f32 = 0.55;
/// How far one level of a tile's height (`docs/03`, Q65) lifts it, and how
/// deep one level of water stands.
pub const LEVEL_RISE: f32 = 0.3;
/// Water sits a little below the plane so it reads as a depression.
pub const WATER_SINK: f32 = -0.05;
/// Half the thickness of a ground or water slab: its upper face sits this
/// far above where it is spawned.
pub const SLAB_HALF: f32 = 0.05;
/// Half the thickness of the flat quad paint and paint plans draw with.
pub const MARK_HALF: f32 = 0.01;

// The lens on a bot's front face: a barrel half-sunk into the face and a
// team-accent glass at its tip.
pub const LENS_Y: f32 = 0.044;
pub const LENS_BARREL_RADIUS: f32 = 0.115;
pub const LENS_BARREL_LEN: f32 = 0.24;
pub const LENS_BARREL_Z: f32 = -BOT_HALF;
pub const LENS_GLASS_RADIUS: f32 = 0.08;
pub const LENS_GLASS_LEN: f32 = 0.02;
pub const LENS_GLASS_Z: f32 = LENS_BARREL_Z - LENS_BARREL_LEN / 2.0 - LENS_GLASS_LEN / 4.0;

/// The atlas names `build.rs` bakes and the renderer loads by name: the
/// eight paint colors of `data/machines.toml`, which a bot's `color` is
/// drawn in (Q43), and `white`, the default neutral body
/// (`data/interface.toml`'s `bodies.neutral`). `build.rs` also bakes
/// `ruined`, the dead-grey swap, which is loaded by its own path and is not
/// in this list.
pub const ATLASES: [&str; 9] = [
    "green", "red", "blue", "yellow", "cyan", "magenta", "orange", "purple", "white",
];

/// `data/interface.toml` (`docs/07`, Costs): the renderer's tuning. Nothing
/// here reaches a hash.
#[derive(Resource, Debug, Clone, serde::Deserialize)]
pub struct Interface {
    pub faults: InterfaceFaults,
    pub debugging: Debugging,
    pub teams: InterfaceTeams,
    pub bodies: InterfaceBodies,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct InterfaceFaults {
    pub fault_mark_ticks: u64,
}

/// The debugger's and a replay's tuning (Q55; `docs/07`, Debugging).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
pub struct Debugging {
    /// A state is saved at every tick that is a multiple of this.
    pub debug_checkpoint_ticks: u64,
    /// How many saved states are kept beside the pinned ones.
    pub debug_checkpoints_kept: usize,
    /// The tick limit every step but run is passed.
    pub debug_step_max_ticks: u64,
    /// How many further hits are listed.
    pub debug_hits_kept: usize,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct InterfaceTeams {
    /// The player's own default outline (Q43), as `#rrggbb`.
    pub player: String,
    /// Default outlines for the teams that are not the player's, in team
    /// order skipping the player's, as `#rrggbb`.
    pub outlines: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct InterfaceBodies {
    /// The atlas a bot with no `color` wears (Q43), one of [`ATLASES`].
    pub neutral: String,
}

pub const INTERFACE_TOML: &str = include_str!("../../../data/interface.toml");

impl Interface {
    pub fn load() -> Result<Interface, String> {
        Interface::parse(INTERFACE_TOML)
    }

    pub fn parse(text: &str) -> Result<Interface, String> {
        let i: Interface = toml::from_str(text).map_err(|e| format!("interface.toml: {e}"))?;
        let d = &i.debugging;
        if d.debug_checkpoint_ticks == 0 || d.debug_checkpoints_kept < 2 {
            return Err(
                "interface.toml: debug_checkpoint_ticks must be at least 1 and debug_checkpoints_kept at least 2"
                    .into(),
            );
        }
        if d.debug_step_max_ticks == 0 || d.debug_hits_kept == 0 {
            return Err(
                "interface.toml: debug_step_max_ticks and debug_hits_kept must be at least 1"
                    .into(),
            );
        }
        if i.teams.outlines.is_empty() {
            return Err("interface.toml: teams.outlines is empty".into());
        }
        for c in std::iter::once(&i.teams.player).chain(&i.teams.outlines) {
            if crate::outlines::parse_hex(c).is_none() {
                return Err(format!("interface.toml: `{c}` is not #rrggbb"));
            }
        }
        if !ATLASES.contains(&i.bodies.neutral.as_str()) {
            return Err(format!(
                "interface.toml: bodies.neutral `{}` is not one of {ATLASES:?}",
                i.bodies.neutral
            ));
        }
        Ok(i)
    }

    /// The team's default outline (Q43): the player's own, or every other
    /// team's from the list in team order skipping the player's.
    pub fn default_outline(&self, player: TeamId, team: TeamId) -> [u8; 3] {
        let hex = if team == player {
            &self.teams.player
        } else {
            let i = if team.0 < player.0 {
                team.0
            } else {
                team.0.saturating_sub(1)
            } as usize;
            &self.teams.outlines[i % self.teams.outlines.len()]
        };
        crate::outlines::parse_hex(hex).unwrap_or([255, 255, 255])
    }
}

/// How wide a wire's line is drawn on its tile, and a pipe's, which is
/// the wider (Q62, Q67): the view lays each in a lane clear of the other.
pub const WIRE_WIDTH: f32 = 0.05;
pub const PIPE_WIDTH: f32 = 0.09;

/// Water's color where the network carries it (Q67): brighter than the
/// sheet a lake is drawn as, so that a pipe reads on wet ground too.
pub const PIPE_COLOR: Color = Color::srgb(0.2, 0.6, 1.0);

/// Waste's color wherever it shows (Q69): a heap on the ground, what a
/// landfill, a composter and an incinerator hold, and the side a purifier
/// takes dirty water in by. A sour mustard that is neither the ground's
/// green, the earth's brown nor water's blue.
pub const WASTE_COLOR: Color = Color::srgb(0.36, 0.32, 0.04);

/// The water sheet's color (Q65), and what it is in the murkiest water
/// there is (Q69): waste's own color gone dark, and nearly opaque, so
/// that the bed of a fouled lake is lost under it.
pub const WATER_COLOR: Color = Color::srgba(0.28, 0.74, 0.94, 0.58);
pub const MURK_COLOR: Color = Color::srgba(0.24, 0.17, 0.03, 0.94);

/// The haze over a tile whose smog would harm a bot (Q70): a foul
/// yellow-brown, which is neither the grass's green, water's blue nor
/// the cold shade of a remembered tile, and lighter than waste's own
/// mustard.
pub const HAZE_COLOR: Color = Color::srgb(0.58, 0.47, 0.22);

/// How high over a tile's upper face the middle of its haze lies, and
/// where its layers lie from there: the lowest about a bot's knees, the
/// next at its shoulders and the last over its head, so that a bot in
/// bad air stands in it to see, and is not hidden by it.
pub const HAZE_MIDDLE: f32 = 0.52;
pub const HAZE_LAYERS: [f32; 3] = [-0.3, 0.0, 0.3];

/// How solid the haze is at its thinnest and at its thickest, a layer:
/// all but clear between its wisps, so that what is on the tile shows
/// through them, and thick enough in them to be seen for smoke.
const HAZE_THIN: f32 = 0.02;
const HAZE_THICK: f32 = 0.55;

/// How solid a layer of the haze is at a point of its tile, `u` and `v`
/// each from nothing at one edge to one at the other: wisps, and the
/// same at a tile's opposite edges, so that they run on from tile to
/// tile and a plume is one haze and not a board of squares.
pub fn haze_alpha(u: f32, v: f32) -> f32 {
    use std::f32::consts::TAU;
    let across = (TAU * (u + 0.18 * (TAU * v).sin())).sin();
    let along = (TAU * (2.0 * v + 0.15 * (TAU * u).sin()) + 1.3).sin();
    // Drawn up into wisps with clear air between them.
    let t = ((0.2 + 0.3 * across + 0.2 * along) / 0.5).clamp(0.0, 1.0);
    let wisp = t * t * (3.0 - 2.0 * t);
    HAZE_THIN + (HAZE_THICK - HAZE_THIN) * wisp
}

/// A layer of the haze: white, which the material colors, and as solid
/// at each point as [`haze_alpha`] says. One color throughout, so that
/// two layers blend the same whichever is drawn first
/// (`crates/render/CLAUDE.md`).
fn haze_image() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    let mut image = glyph(|p| {
        let alpha = haze_alpha(p.x / 32.0, p.y / 32.0);
        [255, 255, 255, (alpha * 255.0).round() as u8]
    });
    // It repeats, so that it can drift ([`haze_drift`]).
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// How far the haze's wisps have drifted across their tile `now`
/// seconds in, each way, in tiles: slowly, so that the haze reads as
/// air and not as a mark on the ground. The wisps repeat a tile on, so
/// only the part of a tile counts, and a plume stays one haze as they
/// go. Each layer is turned a quarter from the last, so each drifts
/// its own way.
pub fn haze_drift(now: f32) -> Vec2 {
    Vec2::new((now * 0.045).fract(), (now * 0.028).fract())
}

/// How far the water's caustic ripples have drifted across a tile `now`
/// seconds in: smooth continuous flow, repeating cleanly every tile.
pub fn water_drift(now: f32) -> Vec2 {
    Vec2::new((now * 0.065).fract(), (now * 0.042).fract())
}

/// How far the fog-of-war cloud banks have drifted `now` seconds in: slow,
/// serene mist gliding across unexplored tiles.
pub fn fog_drift(now: f32) -> Vec2 {
    Vec2::new((now * 0.011).fract(), (now * 0.007).fract())
}

/// A seamless 256x256 stylized fog-of-war cloud-bank texture for unexplored
/// tiles (`FogCover`): periodic domain-warped multi-octave mist in cool
/// slate-blue tones so unexplored map tiles read clearly against both the
/// pitch-dark off-map void and explored/remembered terrain.
fn fog_of_war_image() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    const SIZE: u32 = 256;

    // Deterministic periodic value noise on an integer `period x period` torus.
    let hash = |ix: i32, iy: i32, seed: u32| -> f32 {
        let mut h = (ix as u32)
            .wrapping_mul(374_761_393)
            .wrapping_add((iy as u32).wrapping_mul(668_265_263))
            .wrapping_add(seed.wrapping_mul(1_442_695_041));
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
    };
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let periodic_noise = |u: f32, v: f32, period: i32, seed: u32| -> f32 {
        let x = u.rem_euclid(1.0) * period as f32;
        let y = v.rem_euclid(1.0) * period as f32;
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let tx = smooth(x - x0 as f32);
        let ty = smooth(y - y0 as f32);
        let x1 = (x0 + 1).rem_euclid(period);
        let y1 = (y0 + 1).rem_euclid(period);
        let x0 = x0.rem_euclid(period);
        let y0 = y0.rem_euclid(period);
        let n00 = hash(x0, y0, seed);
        let n10 = hash(x1, y0, seed);
        let n01 = hash(x0, y1, seed);
        let n11 = hash(x1, y1, seed);
        let nx0 = n00 + (n10 - n00) * tx;
        let nx1 = n01 + (n11 - n01) * tx;
        nx0 + (nx1 - nx0) * ty
    };
    let fbm = |u: f32, v: f32, seed: u32| -> f32 {
        0.50 * periodic_noise(u, v, 3, seed)
            + 0.28 * periodic_noise(u, v, 6, seed + 17)
            + 0.14 * periodic_noise(u, v, 12, seed + 37)
            + 0.08 * periodic_noise(u, v, 24, seed + 71)
    };

    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        let v = y as f32 / SIZE as f32;
        for x in 0..SIZE {
            let u = x as f32 / SIZE as f32;
            // Domain warp for soft billowing cloud swirls.
            let wx = fbm(u + 0.13, v + 0.29, 11) - 0.5;
            let wy = fbm(u + 0.61, v + 0.43, 29) - 0.5;
            let cloud = fbm(u + 0.18 * wx, v + 0.18 * wy, 53);
            // Soft S-curve for billowy cloud puffs over misty slate troughs.
            let t = ((cloud - 0.22) / 0.58).clamp(0.0, 1.0);
            let billow = smooth(t);
            let wisp = (billow * billow).clamp(0.0, 1.0);
            // Cool dusky slate-blue troughs (#1c2736) to soft misty cloud tops (#4c627b).
            let r = ((0.11 + 0.19 * billow + 0.05 * wisp) * 255.0).round() as u8;
            let g = ((0.15 + 0.23 * billow + 0.06 * wisp) * 255.0).round() as u8;
            let b = ((0.21 + 0.26 * billow + 0.07 * wisp) * 255.0).round() as u8;
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let mut image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// A seamless toroidal Voronoi caustic texture (128x128): crisp interlocking
/// sunlit cellular caustic webs over deeper crystal-teal troughs, wrapping
/// mathematically across `[0, 1)` so adjacent tiles of a lake or river flow as
/// one continuous surface. Tinted by `WATER_COLOR` (clean) or `murk_color`
/// (dirty).
fn water_surface_image() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
    const SIZE: u32 = 128;
    // Fourteen well-spaced deterministic Voronoi seeds on the unit torus.
    const SEEDS: [(f32, f32); 14] = [
        (0.08, 0.14),
        (0.36, 0.09),
        (0.67, 0.16),
        (0.91, 0.24),
        (0.21, 0.37),
        (0.51, 0.34),
        (0.79, 0.44),
        (0.06, 0.58),
        (0.33, 0.62),
        (0.60, 0.59),
        (0.88, 0.69),
        (0.17, 0.85),
        (0.47, 0.87),
        (0.74, 0.89),
    ];
    let voronoi_ridge = |u: f32, v: f32, shift_x: f32, shift_y: f32, width: f32| -> f32 {
        let mut d1 = f32::MAX;
        let mut d2 = f32::MAX;
        for (sx, sy) in SEEDS {
            let mut dx = (u - (sx + shift_x).rem_euclid(1.0)).abs();
            if dx > 0.5 {
                dx = 1.0 - dx;
            }
            let mut dy = (v - (sy + shift_y).rem_euclid(1.0)).abs();
            if dy > 0.5 {
                dy = 1.0 - dy;
            }
            let d = (dx * dx + dy * dy).sqrt();
            if d < d1 {
                d2 = d1;
                d1 = d;
            } else if d < d2 {
                d2 = d;
            }
        }
        let edge = (d2 - d1).max(0.0);
        (1.0 - (edge / width).min(1.0)).powi(2)
    };
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        let v = y as f32 / SIZE as f32;
        for x in 0..SIZE {
            let u = x as f32 / SIZE as f32;
            // Gentle 1-periodic domain warp so caustic webs undulate like
            // liquid ripples instead of straight-edged geometric polygons.
            let tau = std::f32::consts::TAU;
            let wu = (u + 0.032 * (tau * v).sin() + 0.018 * (tau * (u + v)).cos()).rem_euclid(1.0);
            let wv = (v + 0.032 * (tau * u).cos() - 0.018 * (tau * (u - v)).sin()).rem_euclid(1.0);
            let primary = voronoi_ridge(wu, wv, 0.0, 0.0, 0.048);
            let secondary = voronoi_ridge(wu, wv, 0.37, 0.53, 0.040);
            let caustic = (primary + 0.36 * secondary).clamp(0.0, 1.0);
            // Bright sunlit turquoise troughs vs. sparkling aqua-white webs.
            let r = ((0.54 + 0.46 * caustic) * 255.0).round() as u8;
            let g = ((0.80 + 0.20 * caustic) * 255.0).round() as u8;
            let b = ((0.92 + 0.08 * caustic) * 255.0).round() as u8;
            // Clearer inside cells so the sunlit pebbled riverbed peeks through;
            // denser along luminous sunlit caustic ridges.
            let a = ((0.66 + 0.34 * caustic) * 255.0).round() as u8;
            data.extend_from_slice(&[r, g, b, a]);
        }
    }
    let mut image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// The haze over a tile (Q70): flat layers a tile wide, one over
/// another about the origin ([`HAZE_LAYERS`]), each turned a quarter
/// from the last so that their wisps cross, the lowest first so that
/// they blend upward as the camera sees them.
pub fn haze_mesh() -> Mesh {
    let mut all: Option<Mesh> = None;
    for (i, y) in HAZE_LAYERS.into_iter().enumerate() {
        let layer = Plane3d::default()
            .mesh()
            .size(1.0, 1.0)
            .build()
            .rotated_by(Quat::from_rotation_y(
                std::f32::consts::FRAC_PI_2 * i as f32,
            ))
            .translated_by(Vec3::Y * y);
        match &mut all {
            Some(mesh) => mesh.merge(&layer).expect("layers merge"),
            None => all = Some(layer),
        }
    }
    all.expect("at least one layer")
}

/// The side of the quad a view's tint is drawn on (Q70): the tile's own
/// slab's, so that the grid still shows between two tints.
pub const TINT_SIDE: f32 = 0.96;

/// The sheet's color at each murk between the two: out of water's blue
/// by way of a dull teal and a dark olive, darker at every step. A
/// straight mix of blue and brown is a grey that reads as shade and not
/// as dirt, and a bright green on the way is the grass's.
const MURKS: [Color; 3] = [
    Color::srgba(0.18, 0.48, 0.64, 0.72),
    Color::srgba(0.16, 0.33, 0.36, 0.80),
    Color::srgba(0.21, 0.23, 0.11, 0.88),
];

/// The sheet's color at a murk (`crate::waste::murk`): clean water at
/// none, and at each step greener, then browner, and harder to see
/// through, to [`MURK_COLOR`] at the last.
pub fn murk_color(step: u8) -> Color {
    match usize::from(step) {
        0 => WATER_COLOR,
        i if i <= MURKS.len() => MURKS[i - 1],
        _ => MURK_COLOR,
    }
}

/// A paint colour by its name in `data/machines.toml`.
pub fn paint_color(name: &str) -> Color {
    match name {
        "red" => Color::srgb(0.85, 0.22, 0.20),
        "blue" => Color::srgb(0.25, 0.45, 0.90),
        "green" => Color::srgb(0.25, 0.75, 0.35),
        "yellow" => Color::srgb(0.90, 0.80, 0.25),
        "purple" => Color::srgb(0.60, 0.30, 0.85),
        "orange" => Color::srgb(0.95, 0.55, 0.15),
        "cyan" => Color::srgb(0.25, 0.80, 0.80),
        "magenta" => Color::srgb(0.85, 0.30, 0.75),
        "white" => Color::srgb(0.90, 0.90, 0.90),
        "black" => Color::srgb(0.10, 0.10, 0.12),
        _ => Color::srgb(0.70, 0.70, 0.50),
    }
}

/// Diagonal stripes on clear: what a plan to empty a slot draws (Q37).
fn hatch_image() -> Image {
    const SIZE: u32 = 32;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let on = (x + y) % 8 < 3;
            data.extend_from_slice(if on {
                &[235, 235, 225, 190]
            } else {
                &[20, 20, 24, 40]
            });
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// A mark drawn here, pixel by pixel, each fully there or not at all: 32
/// to a side, `pixel` giving the color at a pixel's middle.
fn glyph(pixel: impl Fn(Vec2) -> [u8; 4]) -> Image {
    const SIZE: u32 = 32;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            data.extend_from_slice(&pixel(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)));
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// A mark's quad (`docs/07`): a square set off from where every mark of
/// a machine faces the camera, each to its own place ([`Mark::offset`]),
/// so that all of them show together.
pub fn mark_mesh(mark: Mark) -> Mesh {
    let (x, y) = mark.offset();
    Mesh::from(Rectangle::new(MARK_SIDE, MARK_SIDE)).translated_by(Vec3::new(x, y, 0.0))
}

/// Boxes as one mesh, each by its size and where its centre is. Boxes of
/// one primitive carry the same attributes, so there is nothing for the
/// merge to refuse.
fn boxes(parts: &[(Vec3, Vec3)]) -> Mesh {
    let mut all: Option<Mesh> = None;
    for (size, at) in parts {
        let part = Mesh::from(Cuboid::from_size(*size)).translated_by(*at);
        match &mut all {
            Some(mesh) => mesh.merge(&part).expect("boxes merge"),
            None => all = Some(part),
        }
    }
    all.expect("at least one box")
}

/// The heap waste lies in (Q69): a lumpy dome a unit in radius and a unit
/// high, give or take its lumps, standing on its origin, which the view
/// scales to the heap's size ([`crate::waste::heap`]). No lump reaches
/// further out than a fifth past the unit, and it has no underside,
/// which is never seen.
pub fn heap_mesh() -> Mesh {
    use std::f32::consts::{FRAC_PI_2, TAU};
    const RINGS: usize = 6;
    const SIDES: usize = 16;
    // The dome at an angle down from its top and one round it: a sphere
    // with three broad lumps round its foot and five small ones up its
    // sides, both gone by the top.
    let at = |down: f32, round: f32| -> Vec3 {
        let lump = 1.0
            + 0.14 * down.sin() * (3.0 * round + 0.7).sin()
            + 0.07 * (2.0 * down).sin() * (5.0 * round).cos();
        lump * Vec3::new(
            down.sin() * round.cos(),
            down.cos(),
            down.sin() * round.sin(),
        )
    };
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    for ring in 0..=RINGS {
        let down = ring as f32 / RINGS as f32 * FRAC_PI_2;
        for side in 0..=SIDES {
            let round = side as f32 / SIDES as f32 * TAU;
            let mut p = at(down, round);
            if ring == RINGS {
                p.y = 0.0;
            }
            let normal = if ring == 0 {
                Vec3::Y
            } else {
                let e = 1e-3;
                let along = at(down, round + e) - at(down, round - e);
                let fall = at(down + e, round) - at(down - e, round);
                along.cross(fall).normalize()
            };
            positions.push(p.to_array());
            normals.push(normal.to_array());
            uvs.push([p.x / 2.4 + 0.5, p.z / 2.4 + 0.5]);
        }
    }
    let mut indices = Vec::new();
    let row = (SIDES + 1) as u32;
    for ring in 0..RINGS as u32 {
        for side in 0..SIDES as u32 {
            let (a, b) = (ring * row + side, (ring + 1) * row + side);
            // Counter-clockwise seen from outside; at the top the first
            // of the two is a point and is left out.
            if ring > 0 {
                indices.extend([a, a + 1, b + 1]);
            }
            indices.extend([a, b + 1, b]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// A landfill's tray as half extents, and how thick its walls and its
/// floor are (Q69): a wide, low pit, open to the sky, in which its waste
/// lies heaped.
pub const LANDFILL_HALF: Vec3 = Vec3::new(0.44, 0.08, 0.44);
pub const LANDFILL_WALL: f32 = 0.06;
pub const LANDFILL_FLOOR: f32 = 0.03;

/// A landfill's body (Q69): four low walls round a floor.
pub fn landfill_mesh() -> Mesh {
    let (h, wall, floor) = (LANDFILL_HALF, LANDFILL_WALL, LANDFILL_FLOOR);
    let inner = 2.0 * (h.x - wall);
    let edge = h.x - wall / 2.0;
    boxes(&[
        (
            Vec3::new(inner, floor, inner),
            Vec3::new(0.0, floor / 2.0 - h.y, 0.0),
        ),
        (
            Vec3::new(2.0 * h.x, 2.0 * h.y, wall),
            Vec3::new(0.0, 0.0, -edge),
        ),
        (
            Vec3::new(2.0 * h.x, 2.0 * h.y, wall),
            Vec3::new(0.0, 0.0, edge),
        ),
        (
            Vec3::new(wall, 2.0 * h.y, inner),
            Vec3::new(-edge, 0.0, 0.0),
        ),
        (Vec3::new(wall, 2.0 * h.y, inner), Vec3::new(edge, 0.0, 0.0)),
    ])
}

/// A composter's bin as half extents, how thick its corner posts are,
/// how high each of the slats between them is, and how thick its floor
/// (Q69): a tall bin of slats, open at the top, so that what it holds
/// shows between them and from above.
pub const COMPOSTER_HALF: Vec3 = Vec3::new(0.3, 0.24, 0.3);
pub const COMPOSTER_POST: f32 = 0.07;
pub const COMPOSTER_SLAT: f32 = 0.08;
pub const COMPOSTER_FLOOR: f32 = 0.03;

/// A composter's body (Q69): four posts, three slats a side between
/// them with gaps between the slats, and a floor.
pub fn composter_mesh() -> Mesh {
    let (h, post, slat, floor) = (
        COMPOSTER_HALF,
        COMPOSTER_POST,
        COMPOSTER_SLAT,
        COMPOSTER_FLOOR,
    );
    let span = 2.0 * (h.x - post);
    let mut parts = vec![(
        Vec3::new(span, floor, span),
        Vec3::new(0.0, floor / 2.0 - h.y, 0.0),
    )];
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        parts.push((
            Vec3::new(post, 2.0 * h.y, post),
            Vec3::new(x * (h.x - post / 2.0), 0.0, z * (h.z - post / 2.0)),
        ));
    }
    // The slats stand a little in from the posts' faces.
    let (thick, face) = (0.03, h.x - 0.025);
    for level in [-1.0, 0.0, 1.0] {
        let y = level * (h.y - slat / 2.0 - 0.03);
        for side in [-1.0, 1.0] {
            parts.push((Vec3::new(span, slat, thick), Vec3::new(0.0, y, side * face)));
            parts.push((Vec3::new(thick, slat, span), Vec3::new(side * face, y, 0.0)));
        }
    }
    boxes(&parts)
}

/// An incinerator's furnace as half extents, and the stack that stands
/// on it: where on the furnace's top it is, half its width, and how far
/// it rises (Q69).
pub const INCINERATOR_BLOCK: Vec3 = Vec3::new(0.27, 0.22, 0.27);
pub const INCINERATOR_STACK_AT: Vec2 = Vec2::new(-0.13, -0.13);
pub const INCINERATOR_STACK_HALF: f32 = 0.08;
pub const INCINERATOR_STACK_RISE: f32 = 0.28;

/// An incinerator's body (Q69): a furnace with a square stack on one
/// corner of it, which a charger's bare block is not taken for. Its
/// origin is the furnace's centre.
pub fn incinerator_mesh() -> Mesh {
    let (block, rise) = (INCINERATOR_BLOCK, INCINERATOR_STACK_RISE);
    boxes(&[
        (2.0 * block, Vec3::ZERO),
        (
            Vec3::new(
                2.0 * INCINERATOR_STACK_HALF,
                rise,
                2.0 * INCINERATOR_STACK_HALF,
            ),
            Vec3::new(
                INCINERATOR_STACK_AT.x,
                block.y + rise / 2.0,
                INCINERATOR_STACK_AT.y,
            ),
        ),
    ])
}

/// Half the height of the flame that stands on an incinerator's stack
/// while it burns (Q69).
pub const FLAME_HALF: f32 = 0.16;

/// A purifier's drum as a radius and a half height (Q69); and, each as
/// a radius and a length, the funnel it takes water in by and the point
/// of the pipe it lets it out by.
pub const PURIFIER_RADIUS: f32 = 0.22;
pub const PURIFIER_HALF: f32 = 0.18;
pub const PURIFIER_FUNNEL: Vec2 = Vec2::new(0.15, 0.26);
pub const PURIFIER_HEAD: Vec2 = Vec2::new(0.11, 0.16);

/// An aqueduct's trough as half extents, and how far its two legs reach
/// down from under it to the ground (Q67).
pub const AQUEDUCT_DECK: Vec3 = Vec3::new(0.42, 0.05, 0.15);
pub const AQUEDUCT_LEGS: f32 = 0.7;

/// An aqueduct's body (Q67): a trough carried on two legs, an arch a
/// pylon's thin mast is not taken for. Its origin is the trough's centre,
/// and its feet are [`AQUEDUCT_LEGS`] below the trough's underside.
pub fn aqueduct_mesh() -> Mesh {
    let mut arch = Mesh::from(Cuboid::from_size(2.0 * AQUEDUCT_DECK));
    let leg = Cuboid::new(0.1, AQUEDUCT_LEGS, 2.0 * AQUEDUCT_DECK.z - 0.04);
    for side in [-1.0, 1.0] {
        let at = Vec3::new(
            side * (AQUEDUCT_DECK.x - 0.08),
            -AQUEDUCT_DECK.y - AQUEDUCT_LEGS / 2.0,
            0.0,
        );
        // Three boxes of one primitive carry the same attributes, so
        // there is nothing for the merge to refuse.
        arch.merge(&Mesh::from(leg).translated_by(at))
            .expect("boxes merge");
    }
    arch
}

/// A tank's drum as a radius and a half height, and how far its lid and
/// its foot each stand in from an end, between which its fill shows
/// (Q67).
pub const TANK_RADIUS: f32 = 0.36;
pub const TANK_HALF: f32 = 0.3;
pub const TANK_RIM: f32 = 0.05;

/// A spout's post as half extents, and how far above the post's centre
/// its arm swings out (Q67).
pub const SPOUT_POST: Vec3 = Vec3::new(0.11, 0.22, 0.11);
pub const SPOUT_ARM: f32 = 0.16;

/// A flat layer that lies on a tile's ground, and is drawn as the ground
/// lies where that is not level (`docs/07`; Q71; [`lie::sheet`]). Each
/// names a mesh of its own on every lie, since most are see-through and
/// can cover one another (`crates/render/CLAUDE.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drape {
    Paint,
    PaintPlan,
    PaintHatch,
    GroundFrame,
    GroundHatch,
    WirePlan,
    WireHatch,
    PipePlan,
    PipeHatch,
    Hover,
    Select,
    /// A view's tint, by the mesh it takes among `tint_quads`.
    Tint(usize),
}

impl Drape {
    /// Half the layer's extent east and south, and how far its face
    /// lies over where it is placed: what its flat mesh has.
    pub fn shape(self) -> ((f32, f32), f32) {
        match self {
            Drape::Paint | Drape::PaintHatch | Drape::Hover | Drape::Select => {
                ((0.45, 0.45), MARK_HALF)
            }
            Drape::PaintPlan => ((0.45 * 0.6, 0.45 * 0.6), MARK_HALF),
            Drape::GroundFrame => ((0.43, 0.43), 0.007),
            Drape::GroundHatch => ((0.4, 0.4), MARK_HALF),
            Drape::WirePlan | Drape::WireHatch => ((0.35, 0.07), 0.006),
            Drape::PipePlan | Drape::PipeHatch => ((0.1, 0.35), 0.006),
            Drape::Tint(_) => ((TINT_SIDE / 2.0, TINT_SIDE / 2.0), 0.0),
        }
    }
}

/// A machine's body as half extents: its mesh, and the outline drawn round
/// it (Q43).
pub fn body_half(model: Model) -> Vec3 {
    match model {
        Model::Bot => Vec3::splat(BOT_HALF),
        Model::Printer => Vec3::new(0.45, 0.25, 0.45),
        Model::Depot => Vec3::new(0.39, 0.15, 0.39),
        // Q62: the panel's foot, under its tilted plate; the charger, a
        // squat block; the pylon, a thin mast.
        Model::Solar => Vec3::new(0.25, 0.04, 0.15),
        Model::Charger => Vec3::new(0.3, 0.2, 0.3),
        Model::Pylon => Vec3::new(0.05, 0.45, 0.05),
        // Q67: the pump, a low drum; the tank, a tall one; the spout, a
        // post; the aqueduct, the trough its legs carry.
        Model::Pump => Vec3::new(0.28, 0.15, 0.28),
        Model::Tank => Vec3::new(TANK_RADIUS, TANK_HALF, TANK_RADIUS),
        Model::Spout => SPOUT_POST,
        Model::Aqueduct => AQUEDUCT_DECK,
        // Q69: the landfill, a wide low tray; the composter, a tall
        // bin; the incinerator, the furnace under its stack; the
        // purifier, a drum.
        Model::Landfill => LANDFILL_HALF,
        Model::Composter => COMPOSTER_HALF,
        Model::Incinerator => INCINERATOR_BLOCK,
        Model::Purifier => Vec3::new(PURIFIER_RADIUS, PURIFIER_HALF, PURIFIER_RADIUS),
        Model::Site => Vec3::splat(0.35),
    }
}

/// `base` in `color`: its base color, and its emissive if it glows,
/// multiplied by `color` — the lens glass in its team's outline color.
pub fn tint(base: &StandardMaterial, color: Color) -> StandardMaterial {
    let mut m = base.clone();
    let c = color.to_linear();
    let b = m.base_color.to_linear();
    m.base_color =
        LinearRgba::new(b.red * c.red, b.green * c.green, b.blue * c.blue, b.alpha).into();
    let e = m.emissive;
    m.emissive = LinearRgba::new(e.red * c.red, e.green * c.green, e.blue * c.blue, e.alpha);
    m
}

/// The frame: tile `(x, y)` sits at world `(x - cx, _, -(y - cy))`, so north
/// (`+y` on the map) is `-Z`, the way the default camera looks.
#[derive(Resource, Clone, Copy)]
pub struct Frame {
    pub min: TilePos,
    pub max: TilePos,
}

impl Frame {
    pub fn centre(&self) -> Vec2 {
        Vec2::new(
            (self.min.x + self.max.x) as f32 / 2.0,
            (self.min.y + self.max.y) as f32 / 2.0,
        )
    }

    pub fn tile_xyz(&self, pos: TilePos, y: f32) -> Vec3 {
        let c = self.centre();
        Vec3::new(pos.x as f32 - c.x, y, -(pos.y as f32 - c.y))
    }

    /// The tile under a world point on the ground plane.
    pub fn tile_at(&self, x: f32, z: f32) -> TilePos {
        let c = self.centre();
        TilePos::new((x + c.x).round() as i32, (c.y - z).round() as i32)
    }

    pub fn contains(&self, p: TilePos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }
}

/// Axis-aligned box with an explicit UV rectangle `[u0, v0, u1, v1]` per
/// face, ordered [front(-Z), right(+X), back(+Z), left(-X), top(+Y),
/// bottom(-Y)]. Front is -Z so it matches the lens child and the facing
/// math in the view; image-up on the top face is the machine's forward.
pub fn box_with_face_uvs(half: Vec3, face_uvs: [[f32; 4]; 6]) -> Mesh {
    // (outward normal, texture-right, texture-up), chosen so r x u = n.
    const AXES: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
    ];
    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for ((n, r, u), [u0, v0, u1, v1]) in AXES.into_iter().zip(face_uvs) {
        let center = n * n.abs().dot(half);
        let rv = r * r.abs().dot(half);
        let uv = u * u.abs().dot(half);
        let base = positions.len() as u32;
        for (p, tex) in [
            (center - rv - uv, [u0, v1]),
            (center + rv - uv, [u1, v1]),
            (center + rv + uv, [u1, v0]),
            (center - rv + uv, [u0, v0]),
        ] {
            positions.push(p.to_array());
            normals.push(n.to_array());
            uvs.push(tex);
        }
        indices.extend([base, base + 1, base + 2, base + 2, base + 3, base]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// A body box (bot, printer): each face samples its cell of a 3x2 atlas
/// (front/right/back over left/top/bottom — the layout the bake emits).
pub fn atlas_box_mesh(half: Vec3) -> Mesh {
    let cell = |c: f32, r: f32| [c / 3.0, r / 2.0, (c + 1.0) / 3.0, (r + 1.0) / 2.0];
    box_with_face_uvs(
        half,
        [
            cell(0.0, 0.0),
            cell(1.0, 0.0),
            cell(2.0, 0.0),
            cell(0.0, 1.0),
            cell(1.0, 1.0),
            cell(2.0, 1.0),
        ],
    )
}

/// Textured slab (terrain tile, depot pad): the full texture on top
/// (image-up = north); sides and bottom sample a sliver of the texture's
/// border so they read as dark trim.
pub fn textured_slab_mesh(half: Vec3) -> Mesh {
    const EDGE: [f32; 4] = [0.005, 0.45, 0.02, 0.55];
    box_with_face_uvs(half, [EDGE, EDGE, EDGE, EDGE, [0.0, 0.0, 1.0, 1.0], EDGE])
}

/// A raised rock block mapped into a 2-cell atlas (autotiled summit in the
/// left cell, cliff face in the right). It spans `WATER_SINK..height` when
/// spawned at [`block_y_off`], so the cliff reaches the plane.
pub fn block_mesh(height: f32) -> Mesh {
    const TOP: [f32; 4] = [0.0, 0.0, 0.5, 1.0];
    const SIDE: [f32; 4] = [0.5, 0.0, 1.0, 1.0];
    const EDGE: [f32; 4] = [0.51, 0.45, 0.53, 0.55];
    box_with_face_uvs(
        Vec3::new(0.495, block_y_off(height), 0.495),
        [SIDE, SIDE, SIDE, SIDE, TOP, EDGE],
    )
}

pub fn block_y_off(height: f32) -> f32 {
    (height - WATER_SINK) / 2.0
}

/// Everything the view spawns from, built once at startup.
#[derive(Resource)]
pub struct Palette {
    pub tile_slab: Handle<Mesh>,
    pub rock_block: Handle<Mesh>,
    pub bot_cube: Handle<Mesh>,
    pub printer_box: Handle<Mesh>,
    pub paper_sheet: Handle<Mesh>,
    pub crate_box: Handle<Mesh>,
    pub site_cube: Handle<Mesh>,
    pub cover_quad: Handle<Mesh>,
    /// 4x4 macro-tiled fog-of-war cover meshes so billowy unexplored cloud
    /// banks span four tiles seamlessly while subtle 0.494 slab seams still
    /// show the unexplored tile grid.
    pub cover_slices: Vec<Handle<Mesh>>,
    pub mark_quad: Handle<Mesh>,
    /// Copies of `mark_quad` for the see-through layers drawn over paint:
    /// a clear plan's hatch, and the hover and selection markers. Bevy
    /// merges see-through meshes that share a mesh, a pipeline and the
    /// bindless bind group into one draw whose instance order the GPU's
    /// culling pass decides afresh each frame, so a layer sharing the
    /// paint's mesh drew under it in some frames and over it in others.
    /// A mesh of its own keeps each layer in a draw of its own, in the
    /// order the distance sort gives. The hover and selection markers can
    /// lie on one tile, so they get one each.
    pub hatch_quad: Handle<Mesh>,
    pub hover_quad: Handle<Mesh>,
    pub select_quad: Handle<Mesh>,
    pub overlay_cube: Handle<Mesh>,
    pub ring: Handle<Mesh>,
    pub scribble_quad: Handle<Mesh>,
    pub bar: Handle<Mesh>,
    pub lens_barrel: Handle<Mesh>,
    pub lens_glass: Handle<Mesh>,
    /// A unit cube, scaled into each segment of a bot's number (Q46), a
    /// pylon's line, a lamp and a charger's gauge (Q62).
    pub segment: Handle<Mesh>,
    /// Shared architectural hardware: cylindrical bezel/collar/cap primitive
    /// (radius 0.5, height 1.0) scaled into lamp housings, flanges, footings
    /// and insulator collars.
    pub unit_cylinder: Handle<Mesh>,
    /// A wire on its tile (Q62): the short bar across the centre, and the
    /// line from the centre to an edge, turned toward each neighbour.
    pub wire_node: Handle<Mesh>,
    pub wire_line: Handle<Mesh>,
    /// A wire plan's see-through line and a plan to clear one, hatched:
    /// a mesh each, and neither shared with anything else that can lie
    /// over paint or over the other (`crates/render/CLAUDE.md`).
    pub wire_plan_bar: Handle<Mesh>,
    pub wire_hatch_bar: Handle<Mesh>,
    /// A solar panel's foot and tilted plate, a charger's block and a
    /// pylon's mast (Q62).
    pub panel_foot: Handle<Mesh>,
    pub panel_plate: Handle<Mesh>,
    pub charger_block: Handle<Mesh>,
    pub pylon_mast: Handle<Mesh>,
    /// A pipe on its tile (Q67), as a wire is, and wider: the joint at the
    /// centre, and the line from the centre to an edge.
    pub pipe_node: Handle<Mesh>,
    pub pipe_line: Handle<Mesh>,
    /// A pipe plan's see-through line and a plan to clear one, hatched:
    /// a mesh each, as a wire plan's are, since either may lie over
    /// paint, over the other kind's plan and over a wire plan
    /// (`crates/render/CLAUDE.md`). They lie across a wire plan's line.
    pub pipe_plan_bar: Handle<Mesh>,
    pub pipe_hatch_bar: Handle<Mesh>,
    /// The water network's bodies (Q67): a pump's low drum, the riser on
    /// it and its handle; a tank's drum, its lid and foot, and the sleeve
    /// its fill is drawn as; a spout's post; an aqueduct's arch.
    pub pump_drum: Handle<Mesh>,
    pub pump_riser: Handle<Mesh>,
    pub tank_drum: Handle<Mesh>,
    pub tank_rim: Handle<Mesh>,
    pub tank_sleeve: Handle<Mesh>,
    pub spout_post: Handle<Mesh>,
    pub aqueduct_arch: Handle<Mesh>,
    /// The heap waste lies in (Q69), a unit in size and scaled to the
    /// heap's: on a tile, and in a landfill's tray. Opaque.
    pub waste_heap: Handle<Mesh>,
    /// Q69's four bodies: a landfill's tray; a composter's bin of
    /// slats; an incinerator's furnace and stack, and the flame that
    /// stands on the stack while it burns; a purifier's drum, the band
    /// round it, the funnel it takes water in by and the head of the
    /// pipe it lets it out by.
    pub landfill_tray: Handle<Mesh>,
    pub composter_bin: Handle<Mesh>,
    pub incinerator_block: Handle<Mesh>,
    pub flame_cone: Handle<Mesh>,
    pub purifier_drum: Handle<Mesh>,
    pub purifier_band: Handle<Mesh>,
    pub purifier_funnel: Handle<Mesh>,
    pub purifier_head: Handle<Mesh>,
    /// The clogged mark's quad and the fouled mark's (Q69): a row of
    /// their own over the power mark's three ([`Mark::offset`]).
    pub clog_quad: Handle<Mesh>,
    pub foul_quad: Handle<Mesh>,
    /// The quad the power mark is drawn on.
    pub power_quad: Handle<Mesh>,
    /// The dry mark's quad (Q67): the power mark's, set off to the other
    /// side from the flooded mark's, so that all three show together.
    pub dry_quad: Handle<Mesh>,
    /// The flooded mark's quad (Q65): the power mark's, set off to one
    /// side of the machine as the screen has it, so the two show together
    /// over a flooded building, which is dark too.
    pub flood_quad: Handle<Mesh>,
    /// The sheet water is drawn as, at its surface (Q65). See-through, and
    /// over paint, plans and markers, so a mesh of its own
    /// (`crates/render/CLAUDE.md`).
    pub water_sheet: Handle<Mesh>,
    /// Crisp alpha-tested shoreline foam quad laid on wet tiles that border
    /// dry ground (`AlphaMode::Mask`, so it sits in the opaque pass and never
    /// conflicts with translucent sheets).
    pub water_foam_quad: Handle<Mesh>,
    pub water_foam_mats: Vec<Handle<StandardMaterial>>,
    /// The sheet dirty water is drawn as (Q69), a copy for each murk
    /// past clean: a murky sheet and a clean one can lie one over the
    /// other on the screen, where a pond stands above another, and two
    /// see-through layers that share a mesh blend in an order that
    /// changes from frame to frame (`crates/render/CLAUDE.md`).
    pub murk_sheets: Vec<Handle<Mesh>>,
    /// A spring's and a sink's marker (Q65): a cone that floats at the
    /// water's surface, point up for a spring and down for a sink, over
    /// a ring on the ground.
    pub source_cone: Handle<Mesh>,
    pub source_ring: Handle<Mesh>,
    /// A ground plan's frame on its tile (Q65): see-through, over paint
    /// and other plans, so a mesh of its own.
    pub ground_plan_frame: Handle<Mesh>,
    /// The earth a plan to raise a tile would add, as a see-through block
    /// from the ground to the planned height, and the hatch over ground a
    /// plan would take away: each see-through over other see-through
    /// layers, so a mesh each.
    pub ground_plan_block: Handle<Mesh>,
    pub ground_hatch_quad: Handle<Mesh>,
    /// The ground of a tile that is not level (Q71): its top by how it
    /// lies, the earth under it by that and how many levels high it
    /// stands, and each flat layer laid on it; made as they are first
    /// wanted.
    pub slopes: HashMap<Lie, Handle<Mesh>>,
    pub banks: HashMap<(Lie, u8), Handle<Mesh>>,
    pub draped: HashMap<(Drape, Lie), Handle<Mesh>>,
    /// The tint a view of the map lays over a tile (Q70), a flat quad
    /// facing up: a copy for each step of the ramp, and another for
    /// each step on a remembered tile ([`Tint::quad`]). See-through,
    /// over the water sheet and paint and under plans and markers, so
    /// none is shared with any other layer; and two tints can lie one
    /// over the other on the screen, where a tile stands above another,
    /// so two that differ in material differ in mesh
    /// (`crates/render/CLAUDE.md`).
    pub tint_quads: Vec<Handle<Mesh>>,
    /// The haze over a tile whose smog would harm a bot (Q70;
    /// [`haze_mesh`]), and a copy for a remembered tile's. See-through
    /// over everything on its tile, so neither is shared with any other
    /// layer; and a remembered tile's haze is another material, so it
    /// is another mesh (`crates/render/CLAUDE.md`).
    pub haze_layers: Handle<Mesh>,
    pub haze_layers_kept: Handle<Mesh>,

    pub ground_mat: Handle<StandardMaterial>,
    /// Ground with water on it (Q65): the same art, darker. Animated
    /// with `ground_mat`.
    pub damp_mat: Handle<StandardMaterial>,
    pub ground_frames: Vec<Handle<Image>>,
    /// Per autotile mask, its material; the frames rotate through them.
    pub water_mats: Vec<Handle<StandardMaterial>>,
    pub water_frames: Vec<Vec<Handle<Image>>>,
    pub ore_mats: Vec<Handle<StandardMaterial>>,
    pub ore_frames: Vec<Vec<Handle<Image>>>,
    pub rock_mats: Vec<Handle<StandardMaterial>>,
    /// Bot atlases by color name, `white` the neutral body (Q43).
    /// Each bot atlas by name, and the mask its lights glow through in the
    /// team's color (Q45): a bot's material is made per color and team.
    pub bot_textures: HashMap<String, Handle<Image>>,
    pub bot_lights: Handle<Image>,
    /// The printer's and the depot's art and the masks their lights glow
    /// through (Q47).
    pub printer_texture: Handle<Image>,
    pub printer_lights: Handle<Image>,
    pub crate_texture: Handle<Image>,
    pub crate_lights: Handle<Image>,
    /// The white printer atlas, tinted per team on demand.
    pub printer_mat: Handle<StandardMaterial>,
    pub printer_ruined_mat: Handle<StandardMaterial>,
    pub lens_barrel_mat: Handle<StandardMaterial>,
    pub scribble_mats: Vec<Handle<StandardMaterial>>,
    pub paper_mat: Handle<StandardMaterial>,
    pub crate_mat: Handle<StandardMaterial>,
    pub site_mat: Handle<StandardMaterial>,
    pub unknown_mat: Handle<StandardMaterial>,
    pub paint_mats: HashMap<String, Handle<StandardMaterial>>,
    pub overlay_mat: Handle<StandardMaterial>,
    /// A plan to clear a slot: the slot hatched (Q37).
    pub hatch_mat: Handle<StandardMaterial>,
    pub select_mat: Handle<StandardMaterial>,
    pub hover_mat: Handle<StandardMaterial>,
    pub ring_mats: Vec<Handle<StandardMaterial>>,
    pub bar_bg_mat: Handle<StandardMaterial>,
    pub bar_fill_mat: Handle<StandardMaterial>,
    /// Memory twins: the live material's id to its darkened, unlit copy.
    pub dim: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
    /// Plan ghosts: the live material's id to its translucent copy.
    pub ghosts: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
    /// Solid copies, for a paint plan's square.
    pub solids: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
    pub lens_glass_mat: Handle<StandardMaterial>,
    /// An unlit segment of a bot's number (Q46).
    pub segment_off_mat: Handle<StandardMaterial>,
    /// The neutral body of a solar panel's foot, a charger and a pylon,
    /// and the panel's plate (Q62). Their team is their lamp.
    pub neutral_mat: Handle<StandardMaterial>,
    pub trim_dark_mat: Handle<StandardMaterial>,
    pub charger_mat: Handle<StandardMaterial>,
    pub aqueduct_mat: Handle<StandardMaterial>,
    pub panel_mat: Handle<StandardMaterial>,
    /// A charger's gauge, behind and filled; and a charge bar's fill.
    pub gauge_bg_mat: Handle<StandardMaterial>,
    pub gauge_fill_mat: Handle<StandardMaterial>,
    pub charge_fill_mat: Handle<StandardMaterial>,
    /// Water's color where the network carries it (Q67): a pipe, an
    /// aqueduct's lines, and the water each of the four bodies shows.
    /// Flat and opaque, as a wire's is, so it is no see-through layer over
    /// paint; `pipe_off_mat` is the dimmed one for the player's own pipe
    /// that is part of no network.
    pub pipe_mat: Handle<StandardMaterial>,
    pub pipe_off_mat: Handle<StandardMaterial>,
    /// A tank's drum, dark, so that its fill shows against it.
    pub tank_mat: Handle<StandardMaterial>,
    /// Waste (Q69), wherever it lies: flat in color, rough and opaque.
    pub waste_mat: Handle<StandardMaterial>,
    /// The water sheet at each murk past clean (Q69), the first the
    /// faintest: `water_mat` on its way to waste's color, and ever
    /// harder to see through.
    pub murk_mats: Vec<Handle<StandardMaterial>>,
    /// Q69's four bodies: a landfill's dark liner, a composter's green
    /// bin, an incinerator's brick and a purifier's pale drum. Their
    /// team is their lamp, as a charger's is.
    pub landfill_mat: Handle<StandardMaterial>,
    pub composter_mat: Handle<StandardMaterial>,
    pub furnace_mat: Handle<StandardMaterial>,
    pub filter_mat: Handle<StandardMaterial>,
    /// An incinerator's fire: its grate while it burns, and the flame on
    /// its stack. Unlit, so they glow in the dark of a remembered tile's
    /// neighbour as a lamp does.
    pub ember_mat: Handle<StandardMaterial>,
    pub flame_mat: Handle<StandardMaterial>,
    /// The heaped bin over a clogged building, and the dirty drop over a
    /// fouled one.
    pub clog_mat: Handle<StandardMaterial>,
    pub foul_mat: Handle<StandardMaterial>,
    /// The struck-through bolt over a flat bot and a dark building.
    pub bolt_mat: Handle<StandardMaterial>,
    /// The struck-through drop over a dry building.
    pub dry_mat: Handle<StandardMaterial>,
    /// The waves over a flooded machine.
    pub flood_mat: Handle<StandardMaterial>,
    /// The earth under a raised tile, and water (Q65).
    pub earth_mat: Handle<StandardMaterial>,
    pub water_mat: Handle<StandardMaterial>,
    /// A spring's marker, pale and bright, and a sink's, amber: neither
    /// is water's blue, and each glows, so that it reads under water.
    pub spring_mat: Handle<StandardMaterial>,
    pub sink_mat: Handle<StandardMaterial>,
    /// A ground plan: the color of earth, see-through.
    pub ground_plan_mat: Handle<StandardMaterial>,
    /// The earth a plan to raise a tile would add: earth, see-through.
    pub ground_ghost_mat: Handle<StandardMaterial>,
    /// Each view's ramp (Q70): for each entry of [`VIEWS`], in its
    /// order, a material for each step, the first the low end. Unlit,
    /// so that a tint is the key's color in shade and in sun; a
    /// remembered tile's is its memory twin ([`Palette::dim`]).
    pub tint_mats: Vec<Vec<Handle<StandardMaterial>>>,
    /// The haze (Q70): one color, in wisps ([`haze_alpha`]). Unlit, as
    /// a tint is; a remembered tile's is its memory twin.
    pub haze_mat: Handle<StandardMaterial>,
}

impl Palette {
    pub fn build(
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        assets: &AssetServer,
    ) -> Palette {
        let tex = |materials: &mut Assets<StandardMaterial>, image: Handle<Image>, rough: f32| {
            materials.add(StandardMaterial {
                base_color_texture: Some(image),
                perceptual_roughness: rough,
                ..default()
            })
        };
        let atlas = |materials: &mut Assets<StandardMaterial>, image: Handle<Image>| {
            materials.add(StandardMaterial {
                base_color_texture: Some(image.clone()),
                emissive: LinearRgba::new(0.35, 0.35, 0.35, 1.0),
                emissive_texture: Some(image),
                metallic: 0.1,
                perceptual_roughness: 0.5,
                ..default()
            })
        };
        let plain = |materials: &mut Assets<StandardMaterial>, c: Color, unlit: bool| {
            let mut m = StandardMaterial::from(c);
            m.unlit = unlit;
            if c.alpha() < 1.0 {
                m.alpha_mode = AlphaMode::Blend;
            }
            materials.add(m)
        };
        let frames = |prefix: &str| -> Vec<Vec<Handle<Image>>> {
            (0..3)
                .map(|f| {
                    (0..16)
                        .map(|mask| assets.load(format!("textures/{prefix}_{mask}_f{f}.png")))
                        .collect()
                })
                .collect()
        };
        let ground_frames: Vec<Handle<Image>> = (0..3)
            .map(|f| assets.load(format!("textures/tile_ground_f{f}.png")))
            .collect();
        let water_frames = frames("tile_water");
        let ore_frames = frames("tile_ore");
        let water_mats = water_frames[0]
            .iter()
            .map(|h| tex(materials, h.clone(), 0.25))
            .collect();
        let ore_mats = ore_frames[0]
            .iter()
            .map(|h| {
                materials.add(StandardMaterial {
                    base_color_texture: Some(h.clone()),
                    emissive: LinearRgba::new(0.25, 0.18, 0.05, 1.0),
                    emissive_texture: Some(h.clone()),
                    metallic: 0.2,
                    perceptual_roughness: 0.6,
                    ..default()
                })
            })
            .collect();
        let rock_mats = (0..16)
            .map(|mask| {
                tex(
                    materials,
                    assets.load(format!("textures/rock_atlas_{mask}.png")),
                    0.9,
                )
            })
            .collect();
        let bot_textures = ATLASES
            .iter()
            .map(|t| {
                (
                    t.to_string(),
                    assets.load(format!("textures/bot_atlas_{t}.png")),
                )
            })
            .collect();
        let printer_mat = atlas(materials, assets.load("textures/printer_atlas_white.png"));
        let scribble_mats = (0..3)
            .map(|f| {
                materials.add(StandardMaterial {
                    base_color_texture: Some(
                        assets.load(format!("textures/scribble_error_f{f}.png")),
                    ),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })
            })
            .collect();
        let paper_tex: Handle<Image> = assets.load("textures/paper.png");
        let paint_mats = [
            "red", "blue", "green", "yellow", "purple", "orange", "cyan", "magenta", "white",
            "black",
        ]
        .into_iter()
        .map(|n| {
            (
                n.to_string(),
                plain(materials, paint_color(n).with_alpha(0.55), false),
            )
        })
        .collect();
        let ring_mats = (0..6)
            .map(|i| {
                plain(
                    materials,
                    Color::srgba(1.0, 0.95, 0.8, 0.6 * (1.0 - i as f32 / 6.0)),
                    true,
                )
            })
            .collect();
        let water_surface = assets.add(water_surface_image());
        let fog_of_war = assets.add(fog_of_war_image());
        let water_foam_mats = (0..16)
            .map(|mask| {
                let tex: Handle<Image> = assets.load(format!("textures/water_foam_{mask}.png"));
                materials.add(StandardMaterial {
                    base_color: Color::srgb(0.92, 0.98, 1.0),
                    base_color_texture: Some(tex.clone()),
                    alpha_mode: AlphaMode::Mask(0.42),
                    emissive: LinearRgba::new(0.08, 0.16, 0.20, 1.0),
                    emissive_texture: Some(tex),
                    perceptual_roughness: 0.40,
                    ..default()
                })
            })
            .collect();
        let cover_slices = (0..16)
            .map(|idx| {
                let col = (idx % 4) as f32;
                let row = (idx / 4) as f32;
                let top = [col / 4.0, row / 4.0, (col + 1.0) / 4.0, (row + 1.0) / 4.0];
                let edge = [top[0], top[1], top[0] + 0.01, top[1] + 0.01];
                meshes.add(box_with_face_uvs(
                    Vec3::new(0.494, 0.01, 0.494),
                    [edge, edge, edge, edge, top, edge],
                ))
            })
            .collect();
        Palette {
            tile_slab: meshes.add(textured_slab_mesh(Vec3::new(0.495, SLAB_HALF, 0.495))),
            rock_block: meshes.add(block_mesh(ROCK_HEIGHT)),
            bot_cube: meshes.add(atlas_box_mesh(body_half(Model::Bot))),
            printer_box: meshes.add(atlas_box_mesh(body_half(Model::Printer))),
            paper_sheet: meshes.add(Cuboid::new(0.36, 0.26, 0.02)),
            crate_box: meshes.add(textured_slab_mesh(body_half(Model::Depot))),
            site_cube: meshes.add(Cuboid::from_size(2.0 * body_half(Model::Site))),
            cover_quad: meshes.add(Cuboid::new(0.988, 0.02, 0.988)),
            cover_slices,
            mark_quad: meshes.add(Cuboid::new(0.9, 2.0 * MARK_HALF, 0.9)),
            hatch_quad: meshes.add(Cuboid::new(0.9, 2.0 * MARK_HALF, 0.9)),
            hover_quad: meshes.add(Cuboid::new(0.9, 2.0 * MARK_HALF, 0.9)),
            select_quad: meshes.add(Cuboid::new(0.9, 2.0 * MARK_HALF, 0.9)),
            overlay_cube: meshes.add(Cuboid::new(0.22, 0.22, 0.22)),
            ring: meshes.add(Annulus::new(0.36, 0.44)),
            scribble_quad: meshes.add(Rectangle::new(1.05, 0.85)),
            bar: meshes.add(Cuboid::new(0.9, 0.12, 0.01)),
            lens_barrel: meshes.add(Cylinder::new(LENS_BARREL_RADIUS, LENS_BARREL_LEN)),
            lens_glass: meshes.add(Cylinder::new(LENS_GLASS_RADIUS, LENS_GLASS_LEN)),
            segment: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
            unit_cylinder: meshes.add(Cylinder::new(0.5, 1.0)),
            wire_node: meshes.add(Cuboid::new(0.26, 0.012, 0.1)),
            wire_line: meshes.add(Cuboid::new(WIRE_WIDTH, 0.012, 0.5)),
            wire_plan_bar: meshes.add(Cuboid::new(0.7, 0.012, 0.14)),
            wire_hatch_bar: meshes.add(Cuboid::new(0.7, 0.012, 0.14)),
            panel_foot: meshes.add(Cuboid::from_size(2.0 * body_half(Model::Solar))),
            panel_plate: meshes.add(Cuboid::new(0.8, 0.04, 0.62)),
            charger_block: meshes.add(Cuboid::from_size(2.0 * body_half(Model::Charger))),
            pylon_mast: meshes.add(Cylinder::new(0.05, 0.9)),
            pipe_node: meshes.add(Cuboid::new(0.14, 0.006, 0.14)),
            pipe_line: meshes.add(Cuboid::new(PIPE_WIDTH, 0.006, 0.5)),
            pipe_plan_bar: meshes.add(Cuboid::new(0.2, 0.012, 0.7)),
            pipe_hatch_bar: meshes.add(Cuboid::new(0.2, 0.012, 0.7)),
            pump_drum: meshes.add(Cylinder::new(
                body_half(Model::Pump).x,
                2.0 * body_half(Model::Pump).y,
            )),
            pump_riser: meshes.add(Cylinder::new(0.11, 0.22)),
            tank_drum: meshes.add(Cylinder::new(TANK_RADIUS, 2.0 * TANK_HALF)),
            tank_rim: meshes.add(Cylinder::new(TANK_RADIUS + 0.035, TANK_RIM)),
            // A unit high, scaled to the fill; just proud of the drum.
            tank_sleeve: meshes.add(Cylinder::new(TANK_RADIUS + 0.012, 1.0)),
            spout_post: meshes.add(Cuboid::from_size(2.0 * SPOUT_POST)),
            aqueduct_arch: meshes.add(aqueduct_mesh()),
            waste_heap: meshes.add(heap_mesh()),
            landfill_tray: meshes.add(landfill_mesh()),
            composter_bin: meshes.add(composter_mesh()),
            incinerator_block: meshes.add(incinerator_mesh()),
            flame_cone: meshes.add(Cone::new(0.085, 2.0 * FLAME_HALF)),
            purifier_drum: meshes.add(Cylinder::new(PURIFIER_RADIUS, 2.0 * PURIFIER_HALF)),
            purifier_band: meshes.add(Cylinder::new(PURIFIER_RADIUS + 0.02, 0.1)),
            purifier_funnel: meshes.add(Cone::new(PURIFIER_FUNNEL.x, PURIFIER_FUNNEL.y)),
            purifier_head: meshes.add(Cone::new(PURIFIER_HEAD.x, PURIFIER_HEAD.y)),
            clog_quad: meshes.add(mark_mesh(Mark::Clogged)),
            foul_quad: meshes.add(mark_mesh(Mark::Fouled)),
            power_quad: meshes.add(mark_mesh(Mark::Power)),
            dry_quad: meshes.add(mark_mesh(Mark::Dry)),
            flood_quad: meshes.add(mark_mesh(Mark::Flooded)),
            water_sheet: meshes.add(Cuboid::new(1.0, 0.012, 1.0)),
            water_foam_quad: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)),
            water_foam_mats,
            murk_sheets: (0..MURK_STEPS)
                .map(|_| meshes.add(Cuboid::new(1.0, 0.012, 1.0)))
                .collect(),
            source_cone: meshes.add(Cone::new(0.2, 0.34)),
            source_ring: meshes.add(Torus::new(0.3, 0.38)),
            ground_plan_frame: meshes.add(Cuboid::new(0.86, 0.014, 0.86)),
            ground_plan_block: meshes.add(Cuboid::new(0.8, 1.0, 0.8)),
            ground_hatch_quad: meshes.add(Cuboid::new(0.8, 2.0 * MARK_HALF, 0.8)),
            slopes: HashMap::new(),
            banks: HashMap::new(),
            draped: HashMap::new(),
            haze_layers: meshes.add(haze_mesh()),
            haze_layers_kept: meshes.add(haze_mesh()),
            tint_quads: (0..QUADS)
                .map(|_| meshes.add(Plane3d::default().mesh().size(TINT_SIDE, TINT_SIDE)))
                .collect(),
            ground_mat: tex(materials, ground_frames[0].clone(), 0.92),
            damp_mat: {
                let mut m = StandardMaterial::from(Color::srgb(0.86, 0.90, 0.94));
                m.base_color_texture = Some(assets.load("textures/tile_riverbed.png"));
                m.perceptual_roughness = 0.42;
                materials.add(m)
            },
            ground_frames,
            water_mats,
            water_frames,
            ore_mats,
            ore_frames,
            rock_mats,
            bot_textures,
            bot_lights: assets.load("textures/bot_atlas_lights.png"),
            printer_texture: assets.load("textures/printer_atlas_white.png"),
            printer_lights: assets.load("textures/printer_atlas_lights.png"),
            crate_texture: assets.load("textures/crate.png"),
            crate_lights: assets.load("textures/crate_lights.png"),
            printer_mat,
            printer_ruined_mat: atlas(materials, assets.load("textures/printer_atlas_ruined.png")),
            lens_barrel_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.11, 0.14, 0.18),
                metallic: 0.7,
                perceptual_roughness: 0.35,
                ..default()
            }),
            scribble_mats,
            // Just lighter than the bezel (#14181f), so the dark lattice
            // shows and the lit number reads as segments switching on.
            segment_off_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.105, 0.12, 0.15),
                perceptual_roughness: 0.9,
                ..default()
            }),
            lens_glass_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.08, 0.1, 0.12),
                emissive: LinearRgba::new(1.6, 1.6, 1.6, 1.0),
                metallic: 0.3,
                perceptual_roughness: 0.15,
                ..default()
            }),
            paper_mat: materials.add(StandardMaterial {
                base_color_texture: Some(paper_tex.clone()),
                emissive: LinearRgba::new(0.25, 0.25, 0.25, 1.0),
                emissive_texture: Some(paper_tex),
                perceptual_roughness: 0.9,
                ..default()
            }),
            crate_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/crate.png")),
                metallic: 0.3,
                perceptual_roughness: 0.55,
                ..default()
            }),
            site_mat: materials.add(StandardMaterial {
                base_color: Color::srgba(0.88, 0.96, 1.0, 0.62),
                base_color_texture: Some(assets.load("textures/site_blueprint.png")),
                alpha_mode: AlphaMode::Blend,
                emissive: LinearRgba::new(0.08, 0.22, 0.34, 1.0),
                perceptual_roughness: 0.35,
                ..default()
            }),
            unknown_mat: materials.add(StandardMaterial {
                base_color_texture: Some(fog_of_war),
                unlit: true,
                ..default()
            }),
            paint_mats,
            overlay_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.95, 0.95, 0.9),
                emissive: LinearRgba::new(0.6, 0.6, 0.5, 1.0),
                ..default()
            }),
            hatch_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.add(hatch_image())),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            }),
            select_mat: plain(materials, Color::srgba(0.4, 0.85, 0.95, 0.5), true),
            hover_mat: plain(materials, Color::srgba(1.0, 1.0, 1.0, 0.18), true),
            ring_mats,
            bar_bg_mat: plain(materials, Color::srgb(0.05, 0.05, 0.06), true),
            bar_fill_mat: plain(materials, Color::srgb(0.9, 0.2, 0.15), true),
            neutral_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/machine_metal.png")),
                metallic: 0.35,
                perceptual_roughness: 0.52,
                ..default()
            }),
            trim_dark_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.14, 0.17, 0.22),
                metallic: 0.55,
                perceptual_roughness: 0.38,
                ..default()
            }),
            charger_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/charger_body.png")),
                metallic: 0.3,
                perceptual_roughness: 0.48,
                ..default()
            }),
            aqueduct_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/concrete_arch.png")),
                metallic: 0.05,
                perceptual_roughness: 0.85,
                ..default()
            }),
            panel_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/solar_panel.png")),
                metallic: 0.5,
                perceptual_roughness: 0.22,
                ..default()
            }),
            gauge_bg_mat: plain(materials, Color::srgb(0.05, 0.05, 0.06), true),
            gauge_fill_mat: plain(materials, Color::srgb(0.95, 0.85, 0.25), true),
            charge_fill_mat: plain(materials, Color::srgb(0.95, 0.8, 0.2), true),
            earth_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/tile_earth.png")),
                perceptual_roughness: 0.95,
                ..default()
            }),
            water_mat: materials.add(StandardMaterial {
                base_color: WATER_COLOR,
                base_color_texture: Some(water_surface.clone()),
                emissive: LinearRgba::new(0.14, 0.40, 0.52, 1.0),
                emissive_texture: Some(water_surface.clone()),
                alpha_mode: AlphaMode::Blend,
                metallic: 0.12,
                reflectance: 0.85,
                perceptual_roughness: 0.08,
                ..default()
            }),
            murk_mats: (1..=MURK_STEPS)
                .map(|step| {
                    materials.add(StandardMaterial {
                        base_color: murk_color(step),
                        base_color_texture: Some(water_surface.clone()),
                        alpha_mode: AlphaMode::Blend,
                        // Dirt takes the shine off it, too.
                        perceptual_roughness: 0.12 + 0.65 * f32::from(step) / f32::from(MURK_STEPS),
                        ..default()
                    })
                })
                .collect(),
            waste_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/waste_surface.png")),
                perceptual_roughness: 0.92,
                ..default()
            }),
            landfill_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/landfill_wall.png")),
                perceptual_roughness: 0.85,
                ..default()
            }),
            composter_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/composter_slat.png")),
                metallic: 0.15,
                perceptual_roughness: 0.65,
                ..default()
            }),
            furnace_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/incinerator_brick.png")),
                perceptual_roughness: 0.88,
                ..default()
            }),
            filter_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/purifier_body.png")),
                metallic: 0.15,
                perceptual_roughness: 0.35,
                ..default()
            }),
            ember_mat: plain(materials, Color::srgb(1.0, 0.4, 0.08), true),
            flame_mat: plain(materials, Color::srgb(1.0, 0.78, 0.2), true),
            clog_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/mark_clog.png")),
                alpha_mode: AlphaMode::Mask(0.5),
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            foul_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/mark_foul.png")),
                alpha_mode: AlphaMode::Mask(0.5),
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            spring_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.65, 0.98, 0.96),
                emissive: LinearRgba::new(0.45, 1.4, 1.35, 1.0),
                perceptual_roughness: 0.2,
                ..default()
            }),
            ground_plan_mat: materials.add(StandardMaterial {
                base_color: Color::srgba(0.95, 0.75, 0.35, 0.55),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            }),
            ground_ghost_mat: materials.add(StandardMaterial {
                base_color: Color::srgba(0.5, 0.38, 0.26, 0.5),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            }),
            sink_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.58, 0.15),
                emissive: LinearRgba::new(1.3, 0.55, 0.1, 1.0),
                perceptual_roughness: 0.25,
                ..default()
            }),
            flood_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/mark_flood.png")),
                alpha_mode: AlphaMode::Mask(0.5),
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            pipe_mat: materials.add(StandardMaterial {
                base_color: PIPE_COLOR,
                base_color_texture: Some(water_surface.clone()),
                emissive: LinearRgba::new(0.08, 0.28, 0.46, 1.0),
                emissive_texture: Some(water_surface),
                perceptual_roughness: 0.22,
                ..default()
            }),
            pipe_off_mat: plain(
                materials,
                (PIPE_COLOR.to_linear() * 0.3).with_alpha(1.0).into(),
                true,
            ),
            tank_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/tank_body.png")),
                metallic: 0.35,
                perceptual_roughness: 0.45,
                ..default()
            }),
            dry_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/mark_dry.png")),
                alpha_mode: AlphaMode::Mask(0.5),
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            bolt_mat: materials.add(StandardMaterial {
                base_color_texture: Some(assets.load("textures/mark_power.png")),
                alpha_mode: AlphaMode::Mask(0.5),
                unlit: true,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
            haze_mat: materials.add(StandardMaterial {
                base_color: HAZE_COLOR,
                base_color_texture: Some(assets.add(haze_image())),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            }),
            tint_mats: VIEWS
                .iter()
                .map(|view| {
                    (1..=STEPS)
                        .map(|step| {
                            let [r, g, b, a] = views::color(view, step);
                            plain(materials, Color::srgba(r, g, b, a), true)
                        })
                        .collect()
                })
                .collect(),
            dim: HashMap::new(),
            ghosts: HashMap::new(),
            solids: HashMap::new(),
        }
    }

    /// What the haze over a tile is drawn with (Q70): the mesh of its
    /// state, and the live material, whose memory twin a remembered
    /// tile takes.
    pub fn haze(&self, remembered: bool) -> (Handle<Mesh>, Handle<StandardMaterial>) {
        let mesh = if remembered {
            &self.haze_layers_kept
        } else {
            &self.haze_layers
        };
        (mesh.clone(), self.haze_mat.clone())
    }

    /// What a view's tint on a tile is drawn with (Q70): the mesh of
    /// its step and state, and the live material of its step, whose
    /// memory twin a remembered tile takes. `view` is the entry's place
    /// in [`VIEWS`].
    pub fn tint(
        &self,
        view: usize,
        tint: Tint,
    ) -> Option<(Handle<Mesh>, Handle<StandardMaterial>)> {
        let step = usize::from(tint.step.clamp(1, STEPS)) - 1;
        let mesh = self.tint_quads.get(tint.quad())?;
        let mat = self.tint_mats.get(view)?.get(step)?;
        Some((mesh.clone(), mat.clone()))
    }

    /// The top of a ground tile that lies as `lie` (Q71): the tile's
    /// face, as wide as a level tile's slab, with the ground's art laid
    /// on it as on the slab's. Its origin is the tile's centre on its
    /// face.
    pub fn slope(&mut self, meshes: &mut Assets<Mesh>, lie: Lie) -> Handle<Mesh> {
        self.slopes
            .entry(lie)
            .or_insert_with(|| meshes.add(lie::sheet(lie, (0.495, 0.495), 0.0)))
            .clone()
    }

    /// The earth under such a tile `level` levels high: walls from its
    /// rim down to the foot of the lowest ground.
    pub fn bank(&mut self, meshes: &mut Assets<Mesh>, lie: Lie, level: u8) -> Handle<Mesh> {
        self.banks
            .entry((lie, level))
            .or_insert_with(|| {
                let depth = f32::from(level) * LEVEL_RISE + 2.0 * SLAB_HALF;
                meshes.add(lie::walls(lie, 0.495, depth))
            })
            .clone()
    }

    /// The mesh of a flat layer on a tile that lies as `lie`: `flat`,
    /// the layer's own, on level ground, and elsewhere the layer drawn
    /// as the ground lies, placed where the flat one would be.
    pub fn lay(
        &mut self,
        meshes: &mut Assets<Mesh>,
        layer: Drape,
        lie: Lie,
        flat: &Handle<Mesh>,
    ) -> Handle<Mesh> {
        if lie.is_flat() {
            return flat.clone();
        }
        self.draped
            .entry((layer, lie))
            .or_insert_with(|| {
                let (half, lift) = layer.shape();
                meshes.add(lie::sheet(lie, half, lift))
            })
            .clone()
    }

    /// The sheet a tile's water is drawn as at a murk
    /// (`crate::waste::murk`): its mesh and its live material. Clean
    /// water's own at none, and a mesh and a material of its own for
    /// each step past that.
    pub fn sheet(&self, murk: u8) -> (Handle<Mesh>, Handle<StandardMaterial>) {
        match usize::from(murk.min(MURK_STEPS)).checked_sub(1) {
            Some(i) => (self.murk_sheets[i].clone(), self.murk_mats[i].clone()),
            None => (self.water_sheet.clone(), self.water_mat.clone()),
        }
    }

    /// The memory twin of a live material: darkened, blue-shifted, unlit.
    /// The translucent copy of `live` a plan previews its effect with
    /// (Q37): the same look at half alpha, unlit so it reads as a ghost.
    pub fn ghost(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        live: &Handle<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        if let Some(g) = self.ghosts.get(&live.id()) {
            return g.clone();
        }
        let Some(src) = materials.get(live) else {
            return live.clone();
        };
        let mut m = src.clone();
        let c = m.base_color.to_linear();
        m.base_color = LinearRgba::new(c.red, c.green, c.blue, 0.45).into();
        m.alpha_mode = AlphaMode::Blend;
        m.unlit = true;
        let g = materials.add(m);
        self.ghosts.insert(live.id(), g.clone());
        g
    }

    /// A solid, unlit copy of `live`: a paint plan's smaller square
    /// (Q50), which a translucent ghost over paint already there would mix
    /// with into mud (Q49).
    pub fn solid(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        live: &Handle<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        if let Some(g) = self.solids.get(&live.id()) {
            return g.clone();
        }
        let Some(src) = materials.get(live) else {
            return live.clone();
        };
        let mut m = src.clone();
        // Opaque, not nearly so: the paint under it is translucent, and two
        // translucent layers this close drew in either order from frame to
        // frame over a large painted area, so whole rows flickered. Opaque,
        // the square writes depth and the paint cannot draw over it.
        let c = m.base_color.to_linear();
        m.base_color = LinearRgba::new(c.red, c.green, c.blue, 1.0).into();
        m.alpha_mode = AlphaMode::Opaque;
        m.unlit = true;
        let g = materials.add(m);
        self.solids.insert(live.id(), g.clone());
        g
    }

    pub fn dim(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        live: &Handle<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        if let Some(d) = self.dim.get(&live.id()) {
            return d.clone();
        }
        let Some(src) = materials.get(live) else {
            return live.clone();
        };
        let mut m = src.clone();
        let c = m.base_color.to_linear();
        m.base_color = LinearRgba::new(c.red * 0.14, c.green * 0.15, c.blue * 0.21, c.alpha).into();
        m.unlit = true;
        m.emissive = LinearRgba::BLACK;
        m.emissive_texture = None;
        let d = materials.add(m);
        self.dim.insert(live.id(), d.clone());
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two bots on adjacent tiles staring at each other must not touch:
    /// everything past the face plane has to fit in half the inter-face
    /// gap with daylight to spare.
    /// An aqueduct's arch is its trough and two legs, standing on feet
    /// [`AQUEDUCT_LEGS`] under the trough and no wider than its tile.
    #[test]
    fn the_aqueduct_is_a_trough_on_two_legs() {
        let mesh = aqueduct_mesh();
        let positions: Vec<Vec3> = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .unwrap()
            .iter()
            .map(|p| Vec3::from_array(*p))
            .collect();
        assert_eq!(positions.len(), 3 * 24, "three boxes");
        let low = positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let high = positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!(
            (low + AQUEDUCT_DECK.y + AQUEDUCT_LEGS).abs() < 1e-6,
            "{low}"
        );
        assert!((high - AQUEDUCT_DECK.y).abs() < 1e-6, "{high}");
        assert!(
            positions
                .iter()
                .all(|p| p.x.abs() <= 0.5 && p.z.abs() <= 0.5)
        );
        // Nothing but the two legs under the trough: the way through is
        // open, which is what makes it an arch.
        assert!(
            positions
                .iter()
                .filter(|p| p.y < -AQUEDUCT_DECK.y - 1e-6)
                .all(|p| p.x.abs() > 0.2)
        );
    }

    /// Each of Q67's four and of Q69's has a body of its own: no two of
    /// the buildings a team builds share one's extents.
    #[test]
    fn every_building_has_a_body_of_its_own() {
        let built: Vec<Model> = Model::ALL
            .into_iter()
            .filter(|m| !matches!(m, Model::Bot | Model::Site))
            .collect();
        for (i, a) in built.iter().enumerate() {
            for b in &built[i + 1..] {
                assert_ne!(
                    body_half(*a),
                    body_half(*b),
                    "{} and {}",
                    a.name(),
                    b.name()
                );
            }
        }
        // And each stays on its tile.
        for m in built {
            let half = body_half(m);
            assert!(half.x <= 0.5 && half.z <= 0.5, "{}", m.name());
        }
    }

    fn positions(mesh: &Mesh) -> Vec<Vec3> {
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .unwrap()
            .iter()
            .map(|p| Vec3::from_array(*p))
            .collect()
    }

    /// The reach of a mesh: its least corner and its greatest.
    fn reach(mesh: &Mesh) -> (Vec3, Vec3) {
        let points = positions(mesh);
        (
            points.iter().copied().fold(Vec3::MAX, Vec3::min),
            points.iter().copied().fold(Vec3::MIN, Vec3::max),
        )
    }

    /// The heap is a dome standing on the ground, every face of it
    /// turned outward, or it would show hollow; and no lump of it is
    /// further out than the view allows for when it sizes one.
    #[test]
    fn the_heap_is_a_lumpy_dome_wound_outward() {
        let mesh = heap_mesh();
        let points = positions(&mesh);
        let normals: Vec<Vec3> = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .and_then(|a| a.as_float3())
            .unwrap()
            .iter()
            .map(|n| Vec3::from_array(*n))
            .collect();
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("no indices");
        };
        assert_eq!(indices.len() % 3, 0);
        for tri in indices.chunks(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| points[i as usize]);
            let facing = (b - a).cross(c - a);
            assert!(facing.length() > 1e-6, "a face of no size: {a} {b} {c}");
            let facing = facing.normalize();
            assert!(facing.dot(a + b + c) > 0.0, "{a} {b} {c} faces inward");
            for i in tri {
                assert!(facing.dot(normals[*i as usize]) > 0.5, "{a} {b} {c}");
            }
        }
        let (low, high) = reach(&mesh);
        assert_eq!(low.y, 0.0, "it stands on the ground");
        assert!((1.0..1.05).contains(&high.y), "a unit high: {}", high.y);
        let furthest = points
            .iter()
            .map(|p| Vec2::new(p.x, p.z).length())
            .fold(0.0, f32::max);
        assert!(furthest > 1.0 && furthest <= 1.21, "{furthest}");
        // Lumpy: its foot is no circle.
        let foot: Vec<f32> = points
            .iter()
            .filter(|p| p.y == 0.0)
            .map(|p| Vec2::new(p.x, p.z).length())
            .collect();
        let (least, most) = (
            foot.iter().copied().fold(f32::MAX, f32::min),
            foot.iter().copied().fold(0.0, f32::max),
        );
        assert!(most - least > 0.2, "{least}..{most}");
    }

    /// Each of Q69's four bodies fills the extents the view stands it
    /// by and no more, and is a shape of its own: the landfill a tray
    /// open to the sky, the composter a bin with gaps between its slats,
    /// the incinerator a furnace with a stack on it.
    #[test]
    fn the_four_waste_bodies_are_the_shapes_they_are_said_to_be() {
        let tray = landfill_mesh();
        let (low, high) = reach(&tray);
        assert!((low + LANDFILL_HALF).length() < 1e-6, "{low}");
        assert!((high - LANDFILL_HALF).length() < 1e-6, "{high}");
        // Open: a floor and four walls, and nothing over the floor but
        // the walls round it.
        assert_eq!(positions(&tray).len(), 5 * 24);
        let (inside, floor) = (
            LANDFILL_HALF.x - LANDFILL_WALL,
            LANDFILL_FLOOR - LANDFILL_HALF.y,
        );
        assert!(
            positions(&tray)
                .iter()
                .filter(|p| p.y > floor + 1e-6)
                .all(|p| p.x.abs().max(p.z.abs()) >= inside - 1e-6)
        );
        let bin = composter_mesh();
        let (low, high) = reach(&bin);
        assert!((low + COMPOSTER_HALF).length() < 1e-6, "{low}");
        assert!((high - COMPOSTER_HALF).length() < 1e-6, "{high}");
        assert_eq!(positions(&bin).len(), (1 + 4 + 12) * 24, "its boxes");
        // Between one slat and the next there is a gap to see in by.
        const { assert!(3.0 * COMPOSTER_SLAT < 2.0 * COMPOSTER_HALF.y - 0.15) };
        let furnace = incinerator_mesh();
        let (low, high) = reach(&furnace);
        assert!((low + INCINERATOR_BLOCK).length() < 1e-6, "{low}");
        assert!((high.y - INCINERATOR_BLOCK.y - INCINERATOR_STACK_RISE).abs() < 1e-6);
        // The stack stands on the furnace, within its top.
        let over: Vec<Vec3> = positions(&furnace)
            .into_iter()
            .filter(|p| p.y > INCINERATOR_BLOCK.y + 1e-6)
            .collect();
        assert_eq!(over.len(), 12, "the stack's head and three to a corner");
        assert!(
            over.iter()
                .all(|p| p.x.abs() < INCINERATOR_BLOCK.x && p.z.abs() < INCINERATOR_BLOCK.z)
        );
    }

    /// The haze is layers a tile wide, the lowest first, that a bot
    /// stands in: one under its top and one over it. It is see-through
    /// everywhere and never gone, and its wisps run on from a tile to
    /// the next.
    #[test]
    fn the_haze_is_wisps_in_layers_about_a_bot() {
        let mesh = haze_mesh();
        let (low, high) = reach(&mesh);
        assert!((low - Vec3::new(-0.5, HAZE_LAYERS[0], -0.5)).length() < 1e-6);
        assert!((high - Vec3::new(0.5, HAZE_LAYERS[2], 0.5)).length() < 1e-6);
        let heights: Vec<f32> = positions(&mesh).chunks(4).map(|quad| quad[0].y).collect();
        assert_eq!(heights, HAZE_LAYERS, "a layer a quad, the lowest first");
        assert!(
            positions(&mesh)
                .chunks(4)
                .all(|q| q.iter().all(|p| p.y == q[0].y))
        );
        // Over the ground and whatever lies on it, and about a bot's
        // top, which stands `2 * BOT_HALF` over its tile.
        const BOT_TOP: f32 = 2.0 * BOT_HALF;
        const {
            assert!(HAZE_MIDDLE + HAZE_LAYERS[0] > 0.15);
            assert!(HAZE_MIDDLE + HAZE_LAYERS[1] < BOT_TOP);
            assert!(HAZE_MIDDLE + HAZE_LAYERS[2] > BOT_TOP);
        }
        // Wisps: thick in places and all but clear in others, never
        // solid and never nothing, so that what is on the tile shows
        // between them through all three layers.
        let grid: Vec<f32> = (0..32).map(|i| (i as f32 + 0.5) / 32.0).collect();
        let alphas: Vec<f32> = grid
            .iter()
            .flat_map(|u| grid.iter().map(|v| haze_alpha(*u, *v)))
            .collect();
        let (least, most) = alphas
            .iter()
            .fold((1.0f32, 0.0f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!((HAZE_THIN..0.05).contains(&least), "{least}");
        assert!(most <= HAZE_THICK && most > 0.5, "{most}");
        let mean = alphas.iter().sum::<f32>() / alphas.len() as f32;
        assert!(1.0 - (1.0 - mean).powi(3) < 0.6, "{mean}");
        let clear = alphas.iter().filter(|a| **a < 0.1).count();
        assert!(clear * 3 > alphas.len(), "a third of a layer is clear");
        // The same at a tile's opposite edges, each way: so they run
        // on across tiles, and wherever they have drifted to.
        for t in &grid {
            assert!((haze_alpha(0.0, *t) - haze_alpha(1.0, *t)).abs() < 1e-4);
            assert!((haze_alpha(*t, 0.0) - haze_alpha(*t, 1.0)).abs() < 1e-4);
        }
        // They drift slowly, a tile in some twenty seconds and more,
        // and never by more than a tile, the wisps being the same a
        // tile on.
        assert_eq!(haze_drift(0.0), Vec2::ZERO);
        let (a, b) = (haze_drift(10.0), haze_drift(10.1));
        assert!(a != b && (b - a).length() < 0.01);
        for now in [0.3, 21.9, 22.3, 35.8, 4000.7] {
            let d = haze_drift(now);
            assert!((0.0..1.0).contains(&d.x) && (0.0..1.0).contains(&d.y));
        }
    }

    /// The water sheet goes from clean to murk a step at a time, each
    /// step further from water's blue and harder to see through, and
    /// there is a sheet and a material for every step.
    #[test]
    fn the_water_sheet_murks_a_step_at_a_time() {
        assert_eq!(murk_color(0), WATER_COLOR);
        let steps: Vec<Srgba> = (0..=MURK_STEPS).map(|s| murk_color(s).to_srgba()).collect();
        for w in steps.windows(2) {
            assert!(w[1].alpha > w[0].alpha + 0.05, "harder to see through");
            assert!(w[1].blue < w[0].blue - 0.05, "and less blue");
        }
        // From water's blue to waste's brown.
        assert!(steps[0].blue > steps[0].red && steps[4].red > steps[4].blue);
        assert_eq!(murk_color(MURK_STEPS), MURK_COLOR);
        assert_eq!(murk_color(MURK_STEPS + 3), MURK_COLOR, "held to the last");
        assert_eq!(MURKS.len() + 1, usize::from(MURK_STEPS), "a color a step");
    }

    /// A mark's quad is a square where its mark stands.
    #[test]
    fn a_marks_quad_is_set_off_to_its_own_place() {
        for mark in Mark::ALL {
            let (low, high) = reach(&mark_mesh(mark));
            let (x, y) = mark.offset();
            let middle = (low + high) / 2.0;
            assert!((middle - Vec3::new(x, y, 0.0)).length() < 1e-6, "{mark:?}");
            assert!((high.x - low.x - MARK_SIDE).abs() < 1e-6);
            assert!((high.y - low.y - MARK_SIDE).abs() < 1e-6);
        }
    }

    #[test]
    fn facing_lenses_never_clip() {
        let tip = LENS_GLASS_Z - LENS_GLASS_LEN / 2.0;
        let protrusion = -tip - BOT_HALF;
        let gap = 1.0 - 2.0 * BOT_HALF;
        assert!(protrusion * 2.0 < gap * 0.9, "{protrusion} vs {gap}");
    }

    #[test]
    fn frame_round_trips_a_tile() {
        let f = Frame {
            min: TilePos::new(-12, -8),
            max: TilePos::new(11, 7),
        };
        for p in [
            TilePos::new(-12, -8),
            TilePos::new(0, 0),
            TilePos::new(11, 7),
        ] {
            let w = f.tile_xyz(p, 0.0);
            assert_eq!(f.tile_at(w.x, w.z), p);
        }
        // North is -Z.
        assert!(f.tile_xyz(TilePos::new(0, 5), 0.0).z < f.tile_xyz(TilePos::new(0, 0), 0.0).z);
    }

    #[test]
    fn the_shipped_table_carries_the_debugging_constants() {
        let d = Interface::load().unwrap().debugging;
        assert!(d.debug_checkpoint_ticks >= 1 && d.debug_checkpoints_kept >= 2);
        assert!(d.debug_step_max_ticks >= 1 && d.debug_hits_kept >= 1);
        assert_eq!(
            d,
            Debugging {
                debug_checkpoint_ticks: 50,
                debug_checkpoints_kept: 16,
                debug_step_max_ticks: 600,
                debug_hits_kept: 20,
            },
            "a retune changes this line and nothing else"
        );
    }

    #[test]
    fn a_debugging_constant_the_saved_states_cannot_work_with_is_refused() {
        let with = |name: &str, value: u64| {
            let was = INTERFACE_TOML
                .lines()
                .find(|l| l.starts_with(&format!("{name} = ")))
                .unwrap_or_else(|| panic!("no `{name}` row"));
            INTERFACE_TOML.replace(was, &format!("{name} = {value}"))
        };
        assert!(Interface::parse(&with("debug_checkpoint_ticks", 1)).is_ok());
        assert!(Interface::parse(&with("debug_checkpoints_kept", 2)).is_ok());
        for (name, value) in [
            // An interval of no ticks never comes round.
            ("debug_checkpoint_ticks", 0),
            // Halving one state leaves none to seek from.
            ("debug_checkpoints_kept", 1),
            ("debug_step_max_ticks", 0),
            ("debug_hits_kept", 0),
        ] {
            let error = Interface::parse(&with(name, value)).expect_err(name);
            assert!(error.contains(name), "{name}: {error}");
        }
        let error = Interface::parse("faults = 3").expect_err("parsed");
        assert!(error.starts_with("interface.toml: "), "{error}");
    }
}
