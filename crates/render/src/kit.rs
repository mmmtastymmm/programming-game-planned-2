//! SPIKE, not for merging: every building, the bot and rock drawn from
//! Kenney's kits (CC0), to see what a whole base would look like.
//!
//! Each model is loaded from its GLB, its parts merged into one mesh,
//! and that mesh scaled and moved to stand where the body built in code
//! stands. It is then put into the mesh handle the view already uses for
//! that body, so the outline, a plan's ghost and a remembered tile's
//! dimmed twin follow without knowing. Four kits are used, which share a
//! look: Factory, City Industrial, City Roads and Space Station; each
//! has one small color map all its models are laid out on.

use crate::palette::{Palette, ROCK_HEIGHT, SLAB_HALF};
use bevy::prelude::*;
use sim::world::Model;

/// A kit's model, and how it is fitted.
pub struct Pick {
    /// The folder under `assets/models/kenney`, and the file's stem.
    pub kit: &'static str,
    pub file: &'static str,
    /// How many meshes the file holds, each of one part, all merged.
    pub meshes: usize,
    /// The model's own bounds.
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// How wide it is made on its wider side, in tiles, and how tall if
    /// it is to be stretched to a height.
    pub wide: f32,
    pub tall: Option<f32>,
    /// A turn about Y, in quarter turns, before it is placed.
    pub quarters: i32,
}

const fn pick(
    kit: &'static str,
    file: &'static str,
    meshes: usize,
    lo: [f32; 3],
    hi: [f32; 3],
    wide: f32,
) -> Pick {
    Pick {
        kit,
        file,
        meshes,
        lo,
        hi,
        wide,
        tall: None,
        quarters: 0,
    }
}

/// The model that stands in for a machine.
pub fn of(model: Model) -> Pick {
    match model {
        Model::Bot => Pick {
            quarters: 2,
            ..pick(
                "factory",
                "oopi",
                1,
                [-0.72, 0.02, 0.24],
                [-0.30, 0.59, 0.77],
                0.55,
            )
        },
        Model::Printer => pick(
            "factory",
            "machine",
            1,
            [-0.6, 0.0, -0.75],
            [0.6, 1.3, 0.75],
            0.9,
        ),
        Model::Depot => pick(
            "factory",
            "box-large",
            1,
            [-0.55, 0.0, -0.5],
            [0.55, 0.55, 0.5],
            0.7,
        ),
        Model::Solar => pick(
            "city",
            "solar-panel-landscape",
            1,
            [-0.5, 0.0, -0.32],
            [0.21, 0.26, 0.07],
            0.8,
        ),
        Model::Charger => pick(
            "station",
            "computer-system",
            1,
            [-0.45, 0.0, -0.37],
            [0.45, 0.6, 0.32],
            0.7,
        ),
        Model::Pylon => Pick {
            tall: Some(1.0),
            ..pick(
                "roads",
                "electricity-pole-single",
                1,
                [-0.05, 0.0, -0.11],
                [0.03, 0.52, 0.11],
                0.36,
            )
        },
        Model::Pump => pick(
            "factory",
            "piston-round",
            3,
            [-0.5, 0.0, -0.5],
            [0.5, 1.0, 0.5],
            0.6,
        ),
        Model::Tank => pick(
            "city",
            "detail-tank-large",
            1,
            [-0.754, 0.0, -0.894],
            [0.754, 0.962, 0.754],
            0.88,
        ),
        Model::Spout => pick(
            "station",
            "pipe-end-colored",
            1,
            [-0.17, 0.0, -0.2],
            [0.17, 0.5, 0.2],
            0.3,
        ),
        Model::Aqueduct => Pick {
            quarters: 1,
            ..pick(
                "factory",
                "scanner-low",
                1,
                [-0.35, 0.0, -0.8],
                [0.35, 1.07, 0.8],
                0.9,
            )
        },
        Model::Landfill => pick(
            "station",
            "skip",
            1,
            [-0.35, 0.0, -0.6],
            [0.35, 0.5, 0.6],
            0.9,
        ),
        Model::Composter => pick(
            "factory",
            "hopper-square",
            1,
            [-0.56, 0.0, -0.56],
            [0.56, 1.0, 0.56],
            0.7,
        ),
        Model::Incinerator => pick(
            "city",
            "chimney-large",
            1,
            [-0.54, 0.0, -0.54],
            [0.54, 1.7, 0.54],
            0.7,
        ),
        Model::Purifier => pick(
            "city",
            "detail-tank",
            1,
            [-0.42, 0.0, -0.26],
            [0.42, 0.42, 0.26],
            0.9,
        ),
        Model::Site => pick(
            "factory",
            "cone",
            1,
            [-0.15, 0.0, -0.15],
            [0.15, 0.31, 0.15],
            0.45,
        ),
    }
}

/// Rock: a heap of the station kit's rocks, stretched to a rock's height.
pub fn rock() -> Pick {
    Pick {
        tall: Some(ROCK_HEIGHT - SLAB_HALF),
        ..pick(
            "station",
            "rocks",
            1,
            [-1.11, 0.0, 0.01],
            [0.0, 0.35, 1.02],
            0.94,
        )
    }
}

impl Pick {
    fn scale(&self) -> Vec3 {
        let across = (self.hi[0] - self.lo[0]).max(self.hi[2] - self.lo[2]);
        let s = self.wide / across;
        let up = self.tall.map_or(s, |tall| tall / (self.hi[1] - self.lo[1]));
        Vec3::new(s, up, s)
    }

    /// How tall it stands once fitted.
    pub fn height(&self) -> f32 {
        (self.hi[1] - self.lo[1]) * self.scale().y
    }

    /// The fitted mesh: centred on its footprint, turned, scaled, and
    /// its foot `foot` above the body's centre.
    fn fit(&self, mesh: Mesh, foot: f32) -> Mesh {
        let centre = Vec3::new(
            (self.lo[0] + self.hi[0]) / 2.0,
            self.lo[1],
            (self.lo[2] + self.hi[2]) / 2.0,
        );
        mesh.translated_by(-centre)
            .rotated_by(Quat::from_rotation_y(
                self.quarters as f32 * std::f32::consts::FRAC_PI_2,
            ))
            .scaled_by(self.scale())
            .translated_by(Vec3::new(0.0, foot, 0.0))
    }

    fn path(&self) -> String {
        format!("models/kenney/{}/{}.glb", self.kit, self.file)
    }
}

/// Where a machine's model has its foot, from its body's centre: on the
/// tile's face.
pub fn foot(model: Model) -> f32 {
    SLAB_HALF - crate::view::body_lift(model)
}

/// The top of a machine's model, from its body's centre.
pub fn top(model: Model) -> f32 {
    foot(model) + of(model).height()
}

/// The kits' color maps, a material each.
pub const KITS: [&str; 4] = ["factory", "city", "station", "roads"];

struct Pending {
    sources: Vec<Handle<Mesh>>,
    target: Handle<Mesh>,
    pick: Pick,
    foot: f32,
}

/// The models still to be fitted.
#[derive(Resource, Default)]
pub struct Fits {
    started: bool,
    pending: Vec<Pending>,
}

/// Load every model, and as each arrives put it, fitted, into the mesh
/// its body is drawn with.
pub fn fit_models(
    mut fits: ResMut<Fits>,
    mut palette: ResMut<Palette>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
) {
    if !fits.started {
        fits.started = true;
        let ask = |pick: Pick, target: Handle<Mesh>, foot: f32| {
            let sources = (0..pick.meshes)
                .map(|mesh| {
                    assets.load(
                        bevy::gltf::GltfAssetLabel::Primitive { mesh, primitive: 0 }
                            .from_asset(pick.path()),
                    )
                })
                .collect();
            Pending {
                sources,
                target,
                pick,
                foot,
            }
        };
        let targets = [
            (Model::Bot, palette.bot_cube.clone()),
            (Model::Printer, palette.printer_box.clone()),
            (Model::Depot, palette.crate_box.clone()),
            (Model::Solar, palette.panel_foot.clone()),
            (Model::Charger, palette.charger_block.clone()),
            (Model::Pylon, palette.pylon_mast.clone()),
            (Model::Pump, palette.pump_drum.clone()),
            (Model::Tank, palette.tank_drum.clone()),
            (Model::Spout, palette.spout_post.clone()),
            (Model::Aqueduct, palette.aqueduct_arch.clone()),
            (Model::Landfill, palette.landfill_tray.clone()),
            (Model::Composter, palette.composter_bin.clone()),
            (Model::Incinerator, palette.incinerator_block.clone()),
            (Model::Purifier, palette.purifier_drum.clone()),
            (Model::Site, palette.site_cube.clone()),
        ];
        let mut pending: Vec<Pending> = targets
            .into_iter()
            .map(|(model, target)| ask(of(model), target, foot(model)))
            .collect();
        // A rock block is centred between the water's level and its
        // summit; its model stands on the tile's face.
        let block = crate::palette::block_y_off(ROCK_HEIGHT);
        pending.push(ask(
            rock(),
            palette.rock_block.clone(),
            SLAB_HALF - block - crate::palette::WATER_SINK,
        ));
        fits.pending = pending;
        // Rock in the station kit's colors, whatever stands beside it.
        let stone = palette.kit_mats["station"].clone();
        for m in palette.rock_mats.iter_mut() {
            *m = stone.clone();
        }
        // The ground in flat color, as the kits' own scenes have it.
        let flat = [
            (palette.ground_mat.clone(), Color::srgb(0.47, 0.70, 0.48)),
            (palette.damp_mat.clone(), Color::srgb(0.36, 0.55, 0.47)),
            (palette.earth_mat.clone(), Color::srgb(0.42, 0.36, 0.40)),
        ];
        let ore = palette.ore_mats.clone();
        for (handle, color) in flat
            .into_iter()
            .chain(ore.into_iter().map(|h| (h, Color::srgb(0.93, 0.72, 0.35))))
        {
            if let Some(mut m) = materials.get_mut(&handle) {
                m.base_color = color;
                m.base_color_texture = None;
                m.emissive_texture = None;
                m.emissive = LinearRgba::BLACK;
                m.perceptual_roughness = 0.9;
            }
        }
    }
    fits.pending.retain(|p| {
        let mut parts = Vec::new();
        for source in &p.sources {
            match meshes.get(source) {
                Some(mesh) => parts.push(mesh.clone()),
                None => return true,
            }
        }
        let mut whole = parts.remove(0);
        for part in &parts {
            let _ = whole.merge(part);
        }
        let _ = meshes.insert(p.target.id(), p.pick.fit(whole, p.foot));
        false
    });
}
