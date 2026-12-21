//! Asset bake: rasterize the SVG sources in `assets/art` into the PNG
//! textures the view loads from `assets/textures`, which is not tracked —
//! the art is the source and the bake reruns when it changes. Ported from
//! the predecessor's game crate.
//!
//! Bot and printer faces are authored once in the green master palette;
//! team variants are string-level palette swaps of the accent hexes, baked
//! into one 3x2 atlas per team (front/right/back over left/top/bottom — the
//! layout `palette::atlas_box_mesh` maps UVs to). Water and ore autotile:
//! a NESW same-neighbour bitmask picks one of 16 variants with edge art on
//! the "different" sides. Mountains bake as a pair, summit beside cliff.

// Pixel and mask arithmetic on build-time constants: nothing here runs in
// the sim, so the workspace's overflow lint has nothing to guard.
#![allow(clippy::arithmetic_side_effects)]

use resvg::{tiny_skia, usvg};
use std::fs;
use std::path::Path;

/// Pixels per face / per tile texture.
const SIZE: u32 = 256;

/// Plain single textures.
const PLAIN: &[&str] = &[
    "crate",
    "paper",
    "tile_earth",
    "tile_riverbed",
    "waste_surface",
    "solar_panel",
    "machine_metal",
    "charger_body",
    "tank_body",
    "concrete_arch",
    "landfill_wall",
    "composter_slat",
    "incinerator_brick",
    "purifier_body",
    "site_blueprint",
    "mark_power",
    "mark_flood",
    "mark_dry",
    "mark_clog",
    "mark_foul",
];

/// The fault mark (`docs/07`, Q34): three scribble frames composited onto
/// the thought bubble, baked as `scribble_error_f{frame}.png`.
const SCRIBBLES: [&str; 3] = ["scribble_error_0", "scribble_error_1", "scribble_error_2"];

/// The ground: three sway frames, no edges — it is what every other terrain
/// draws its edge against. Baked as `tile_ground_f{frame}.png`.
const GROUND: [&str; 3] = ["tile_grass", "tile_grass_sway_1", "tile_grass_sway_2"];

/// Animated autotiles: (frames, edge master, output prefix), baked as
/// `{prefix}_{mask}_f{frame}.png`.
const ANIMATED: &[([&str; 3], &str, &str)] = &[
    (
        ["tile_water", "tile_water_flow_1", "tile_water_flow_2"],
        "tile_water_bank",
        "tile_water",
    ),
    (
        ["tile_ore", "tile_ore_glint_1", "tile_ore_glint_2"],
        "tile_ore_edge",
        "tile_ore",
    ),
];

/// Atlased 6-face bodies: (svg prefix, output prefix).
const ATLASES: &[(&str, &str)] = &[("bot_face", "bot_atlas"), ("printer_face", "printer_atlas")];

/// (face, atlas column, atlas row)
const FACES: &[(&str, u32, u32)] = &[
    ("front", 0, 0),
    ("right", 1, 0),
    ("back", 2, 0),
    ("left", 0, 1),
    ("top", 1, 1),
    ("bottom", 2, 1),
];

/// Master accent palette as authored (green).
const MASTER: [&str; 3] = ["#39d98a", "#2aa86b", "#c8ffe6"];

/// The authored mark of a light, glowing in the machine's team color
/// (Q45): drawn as `LIGHT_BASE` in every atlas, and baked white on black
/// into `{out_prefix}_lights.png`, the mask the glow shines through.
const LIGHT: &str = "#ff00ff";
const LIGHT_BASE: &str = "#1c2129";

/// The authored marks of trim in the team's color (Q48): a band and its
/// darker stripe, drawn as `LIGHT_BASE` like a light but baked into the
/// mask grey, so the team glow paints them at that share of a light's
/// brightness — solid color, not another lamp.
const TRIMS: [(&str, &str); 2] = [("#00ffff", "#b3b3b3"), ("#00aaaa", "#737373")];

/// `svg` with every light and trim mark drawn as `light` and `trim`.
fn marks(svg: &str, light: &str, trim: impl Fn(&str) -> String) -> String {
    let mut s = svg.replace(LIGHT, light);
    for (mark, level) in TRIMS {
        s = s.replace(mark, &trim(level));
    }
    s
}

/// (atlas name, [accent, accent-dark, highlight]) — `palette::TEAM_PALETTES`
/// names these in the same order; "ruined" is the dead-grey swap.
const TEAMS: &[(&str, [&str; 3])] = &[
    ("green", ["#39d98a", "#2aa86b", "#c8ffe6"]),
    ("red", ["#f24c40", "#c03227", "#ffd8d3"]),
    ("blue", ["#4fa3f2", "#2f7fd1", "#d9ecff"]),
    ("yellow", ["#f2c94c", "#c9a12e", "#fff3c9"]),
    ("cyan", ["#45d4d4", "#2cadad", "#d2ffff"]),
    ("magenta", ["#e254c7", "#b13a9c", "#ffd6f6"]),
    ("orange", ["#f2913f", "#cc7122", "#ffe0c2"]),
    ("purple", ["#9b59f2", "#7a3fd1", "#e8d9ff"]),
    ("white", ["#e8e8f0", "#b9bcc9", "#ffffff"]),
    ("ruined", ["#5a5f6a", "#4a4e57", "#8a8e99"]),
];

fn render(svg: &str, px: u32) -> tiny_skia::Pixmap {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("valid SVG");
    let mut pixmap = tiny_skia::Pixmap::new(px, px).expect("pixmap alloc");
    let scale = px as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
}

/// An art's light mask: drawn with its lights white and its trim grey and
/// then all of them black, the difference kept, so antialiased edges stay
/// soft — white where a light glows, grey where trim is painted, black
/// elsewhere (Q45, Q48).
fn light_mask(svg: &str, px: u32) -> tiny_skia::Pixmap {
    let on = render(&marks(svg, "#ffffff", |level| level.to_string()), px);
    let off = render(&marks(svg, "#000000", |_| "#000000".to_string()), px);
    let mut mask = tiny_skia::Pixmap::new(px, px).expect("mask alloc");
    for ((dst, a), b) in mask
        .pixels_mut()
        .iter_mut()
        .zip(on.pixels())
        .zip(off.pixels())
    {
        let d = [
            a.red().abs_diff(b.red()),
            a.green().abs_diff(b.green()),
            a.blue().abs_diff(b.blue()),
        ]
        .into_iter()
        .max()
        .unwrap_or(0);
        *dst = tiny_skia::PremultipliedColorU8::from_rgba(d, d, d, 255).expect("opaque");
    }
    mask
}

fn main() {
    println!("cargo:rerun-if-changed=assets/art");

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let art = root.join("assets/art");
    let out = root.join("assets/textures");
    fs::create_dir_all(&out).expect("create textures dir");
    let read = |name: &str| -> String {
        fs::read_to_string(art.join(format!("{name}.svg")))
            .unwrap_or_else(|e| panic!("assets/art/{name}.svg: {e}"))
    };

    for name in PLAIN {
        let svg = read(name);
        render(&marks(&svg, LIGHT_BASE, |_| LIGHT_BASE.to_string()), SIZE)
            .save_png(out.join(format!("{name}.png")))
            .expect("save png");
        if svg.contains(LIGHT) || TRIMS.iter().any(|(mark, _)| svg.contains(mark)) {
            light_mask(&svg, SIZE)
                .save_png(out.join(format!("{name}_lights.png")))
                .expect("save light mask png");
        }
    }
    for (f, name) in GROUND.iter().enumerate() {
        render(&read(name), SIZE)
            .save_png(out.join(format!("tile_ground_f{f}.png")))
            .expect("save ground png");
    }
    // The icon shrinks into the bubble's body; the tail hangs bottom-left.
    let bubble_svg = read("scribble_bubble");
    for (f, name) in SCRIBBLES.iter().enumerate() {
        let icon = render(&read(name), SIZE);
        let mut base = render(&bubble_svg, SIZE);
        let scale = 0.58;
        let tx = SIZE as f32 * (1.0 - scale) / 2.0;
        let ty = tx - SIZE as f32 * 0.075;
        base.draw_pixmap(
            0,
            0,
            icon.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, tx, ty),
            None,
        );
        base.save_png(out.join(format!("scribble_error_f{f}.png")))
            .expect("save scribble png");
    }

    // Bit order matches the view's mask computation: 0 = N, 1 = E, 2 = S,
    // 3 = W, image-up = north. An unset bit gets the edge overlay, rotated
    // from its north-edge master.
    let autotile = |base: &str, edge: &str| -> Vec<tiny_skia::Pixmap> {
        let base_svg = read(base);
        let edge_px = render(&read(edge), SIZE);
        (0..16u32)
            .map(|mask| {
                let mut px = render(&base_svg, SIZE);
                for bit in 0..4 {
                    if mask & (1 << bit) == 0 {
                        let half = SIZE as f32 / 2.0;
                        px.draw_pixmap(
                            0,
                            0,
                            edge_px.as_ref(),
                            &tiny_skia::PixmapPaint::default(),
                            tiny_skia::Transform::from_rotate_at(90.0 * bit as f32, half, half),
                            None,
                        );
                    }
                }
                px
            })
            .collect()
    };
    for (frames, edge, prefix) in ANIMATED {
        for (f, base) in frames.iter().enumerate() {
            for (mask, px) in autotile(base, edge).iter().enumerate() {
                px.save_png(out.join(format!("{prefix}_{mask}_f{f}.png")))
                    .expect("save autotile png");
            }
        }
    }

    // Rock: the summit autotiles against its rim; each variant ships as an
    // atlas pair with the cliff face (the layout `palette::block_mesh` maps).
    let rock = render(&read("rock_face"), SIZE);
    for (mask, top) in autotile("tile_mountain", "tile_mountain_rim")
        .iter()
        .enumerate()
    {
        let mut pair = tiny_skia::Pixmap::new(SIZE * 2, SIZE).expect("pair alloc");
        for (i, px) in [top, &rock].into_iter().enumerate() {
            pair.draw_pixmap(
                (i as u32 * SIZE) as i32,
                0,
                px.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
        }
        pair.save_png(out.join(format!("rock_atlas_{mask}.png")))
            .expect("save rock atlas");
    }

    // Shoreline foam overlay for wet tiles: transparent base with crisp
    // scalloped foam rotated onto whichever NESW sides border dry ground.
    let foam_edge = render(&read("water_foam_edge"), SIZE);
    for mask in 0..16u32 {
        let mut px = tiny_skia::Pixmap::new(SIZE, SIZE).expect("foam alloc");
        for bit in 0..4 {
            if mask & (1 << bit) == 0 {
                let half = SIZE as f32 / 2.0;
                px.draw_pixmap(
                    0,
                    0,
                    foam_edge.as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    tiny_skia::Transform::from_rotate_at(90.0 * bit as f32, half, half),
                    None,
                );
            }
        }
        px.save_png(out.join(format!("water_foam_{mask}.png")))
            .expect("save water foam png");
    }

    for (svg_prefix, out_prefix) in ATLASES {
        // The light mask, face by face (`light_mask`).
        let mut mask = tiny_skia::Pixmap::new(SIZE * 3, SIZE * 2).expect("mask alloc");
        for (face, col, row) in FACES {
            let face_px = light_mask(&read(&format!("{svg_prefix}_{face}")), SIZE);
            mask.draw_pixmap(
                (col * SIZE) as i32,
                (row * SIZE) as i32,
                face_px.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
        }
        mask.save_png(out.join(format!("{out_prefix}_lights.png")))
            .expect("save light mask png");
        for (team, colors) in TEAMS {
            let mut atlas = tiny_skia::Pixmap::new(SIZE * 3, SIZE * 2).expect("atlas alloc");
            for (face, col, row) in FACES {
                let mut svg = marks(&read(&format!("{svg_prefix}_{face}")), LIGHT_BASE, |_| {
                    LIGHT_BASE.to_string()
                });
                for (master, team_color) in MASTER.iter().zip(colors) {
                    svg = svg.replace(master, team_color);
                }
                let face_px = render(&svg, SIZE);
                atlas.draw_pixmap(
                    (col * SIZE) as i32,
                    (row * SIZE) as i32,
                    face_px.as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
            atlas
                .save_png(out.join(format!("{out_prefix}_{team}.png")))
                .expect("save atlas png");
        }
    }
}
