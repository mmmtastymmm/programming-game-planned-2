//! The view: entities built from the completed-tick snapshot, never shared
//! with the sim (Q15). Tiles are textured slabs rebuilt when their look
//! changes; machines are atlas boxes diffed by entity id; positions
//! interpolate between the last two snapshots in floats nothing reads back,
//! a bot's along the move, the fall or the bonk the sim has it in
//! ([`crate::motion`]).
//! The look is the predecessor's: fog as an opaque cover over the unknown
//! and a cold, unlit twin of every material for the remembered.

use crate::air;
use crate::app::{DriverResource, Screen, Tool, ViewState};
use crate::camera::{OrbitCam, orbit_transform};
use crate::driver::Driver;
use crate::lie::Lie;
use crate::motion::{self, Pose};
use crate::outlines::{TeamColors, TeamMats};
use crate::palette::Drape;
use crate::palette::{
    AQUEDUCT_DECK, AQUEDUCT_LEGS, BOT_HALF, COMPOSTER_FLOOR, COMPOSTER_HALF, COMPOSTER_POST,
    FLAME_HALF, Frame, HAZE_MIDDLE, INCINERATOR_BLOCK, INCINERATOR_STACK_AT,
    INCINERATOR_STACK_HALF, INCINERATOR_STACK_RISE, Interface, LANDFILL_FLOOR, LANDFILL_HALF,
    LANDFILL_WALL, LENS_BARREL_Z, LENS_GLASS_Z, LENS_Y, LEVEL_RISE, MARK_HALF, PURIFIER_FUNNEL,
    PURIFIER_HALF, PURIFIER_HEAD, PURIFIER_RADIUS, Palette, ROCK_HEIGHT, SLAB_HALF, SPOUT_ARM,
    SPOUT_POST, TANK_HALF, TANK_RIM, WATER_SINK, block_y_off, body_half, tint,
};
use crate::power::{self, WireLook};
use crate::views::{self, Shown, Tint};
use crate::waste;
use crate::water::{self, PipeLook};
use bevy::prelude::*;
use sim::map::Terrain;
use sim::snapshot::{MachineSnapshot, Snapshot};
use sim::world::{Model, Plan, Plans, TileMemory, TileState};
use sim::{EntityId, TilePos};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};

/// What a tile looked like when its entities were last built.
#[derive(Clone, PartialEq, Eq)]
pub struct TileLook {
    pub state: TileState,
    pub terrain: Terrain,
    /// Its height in levels, and the parts of water on it (Q65).
    pub height: u8,
    pub water: u32,
    /// Whether that water counts (`docs/09`): drawn as a sheet at its
    /// surface.
    pub wet: bool,
    /// Whether a spring is here, or a sink (`docs/09`).
    pub spring: bool,
    pub sink: bool,
    /// How its ground lies among the ground the team knows round it
    /// (Q71): sloping to meet each tile a step above or below it, and
    /// level under a building.
    pub lie: Lie,
    /// How the water's surface slopes across the tile, in parts a tile:
    /// up to the east, and up to the north (`docs/07`: moving water shows
    /// its slope).
    pub slope: (i32, i32),
    pub ore: bool,
    pub mask: u8,
    /// NESW bitmask of wet neighbours for shoreline foam (`0b1111` when none).
    pub water_mask: u8,
    pub paint: Option<String>,
    pub overlay: Option<String>,
    /// The player's team's plans here, drawn as their effect (Q37).
    pub plans: Option<Plans>,
    /// Every team's wire the player's team knows of here (Q62).
    pub wires: Vec<WireLook>,
    /// Every team's pipe the player's team knows of here (Q67).
    pub pipes: Vec<PipeLook>,
    /// The size of the heap the waste lying here is drawn as, none for
    /// no waste, and how murky its water is drawn, none for clean (Q69;
    /// [`waste::heap_step`], [`waste::murk`]). Steps, and not the
    /// amounts, so that a tile is rebuilt when its look changes and not
    /// with every grain that breaks down.
    pub heap: u8,
    pub murk: u8,
}

pub struct TileView {
    pub look: TileLook,
    pub entities: Vec<Entity>,
}

#[derive(Component)]
pub struct FogCover;

#[derive(Component)]
pub struct MachineBody(pub EntityId);

/// A bar that always faces the camera.
#[derive(Component)]
pub struct BillboardBar;

#[derive(Component)]
pub struct SoundRing {
    pub age: f32,
}

#[derive(Component)]
pub struct SelectMarker;

/// The scribble over a faulting machine (`docs/07`, Q34).
#[derive(Component)]
pub struct FaultMark;

#[derive(Component)]
pub struct HoverMarker;

/// The struck-through bolt over a flat bot and a dark building (`docs/07`,
/// Power; Q62).
#[derive(Component)]
pub struct PowerMark;

/// The waves over a flooded machine (`docs/07`; Q65), beside the power
/// mark's place.
#[derive(Component)]
pub struct FloodMark;

/// The struck-through drop over a dry building (`docs/07`; Q67), on the
/// power mark's other side.
#[derive(Component)]
pub struct DryMark;

/// The heaped bin over a clogged building and the dirty drop over a
/// fouled one (`docs/07`; Q69), in a row over the power mark's.
#[derive(Component)]
pub struct ClogMark;

#[derive(Component)]
pub struct FoulMark;

/// What a landfill, a composter and an incinerator are drawn holding
/// (Q69): a fill that rises with the waste in the store, and, in a
/// landfill's tray, the heap standing on it.
#[derive(Component)]
pub struct StoreFill;

#[derive(Component)]
pub struct StoreHeap;

/// An incinerator's fire (Q69), shown while it burns: the glow of its
/// grate and its flames, each of which stands on `foot` and flickers
/// about `half` its height.
#[derive(Component)]
pub struct Burn;

#[derive(Component)]
pub struct Flame {
    pub foot: f32,
    pub half: f32,
}

/// A purifier's pipes (Q69): the funnel it takes water in by and the
/// pointed pipe it lets it out by, turned the way it passes water, and
/// away while it passes none.
#[derive(Component)]
pub struct PurifierArm;

/// The sleeve a tank's fill is drawn as (Q67), which rises with its
/// water.
#[derive(Component)]
pub struct TankFill;

/// A spout's arm (Q67): out over the tile it pours onto while it pours,
/// and away while it is shut. And the water that falls from its end.
#[derive(Component)]
pub struct SpoutArm;

#[derive(Component)]
pub struct SpoutStream;

/// A machine's charge bar, under its health bar, and what fills it; a
/// charger's gauge fills the same way.
#[derive(Component)]
pub struct ChargeBar;

#[derive(Component)]
pub struct ChargeFill;

pub struct MachineView {
    pub body: Entity,
    pub model: Model,
    pub live_mat: Handle<StandardMaterial>,
    pub dimmed: bool,
    pub shown: bool,
    pub health_seen: lang::Num,
    pub health_age: f32,
    pub bar_root: Entity,
    pub bar_fill: Entity,
    pub mark: Entity,
    pub power_mark: Entity,
    pub flood_mark: Entity,
    pub dry_mark: Entity,
    pub clog_mark: Entity,
    pub foul_mark: Entity,
    pub charge_root: Entity,
    pub charge_fill: Entity,
    /// A charger's gauge, which fills with its charge.
    pub gauge: Option<Entity>,
    /// A tank's fill, which rises with its water (Q67).
    pub tank_fill: Option<Entity>,
    /// A spout's arm and the water falling from it (Q67).
    pub spout: Option<(Entity, Entity)>,
    /// The fill of a building that shows how full of waste it is (Q69),
    /// and the heap on a landfill's.
    pub store_fill: Option<Entity>,
    pub store_heap: Option<Entity>,
    /// An incinerator's fire and its flames (Q69).
    pub burn: Option<(Entity, [Entity; 2])>,
    /// A purifier's pipes (Q69).
    pub purifier: Option<Entity>,
    pub yaw: f32,
    pub yaw_prev: f32,
    /// The move or the bonk `yaw` was last turned to face, as the tile it
    /// was from and the tile it was toward ([`motion::Leg::heading`]);
    /// `None` once the body has come to rest.
    pub heading: Option<(TilePos, TilePos)>,
    /// The bot's `color` as last drawn (Q43); `None` on a building.
    pub color_seen: Option<Option<String>>,
}

/// The renderer's own index from snapshot ids to its entities.
#[derive(Resource, Default)]
pub struct Entities {
    pub tiles: HashMap<TilePos, TileView>,
    pub covers: HashMap<TilePos, Entity>,
    pub machines: HashMap<EntityId, MachineView>,
    /// The render height of each tile's top as the player knows it.
    pub tops: HashMap<TilePos, f32>,
    /// Where the ground of a tile never seen is taken to be
    /// ([`Tuning::unknown_top`]).
    pub unknown_top: f32,
    /// The stamp of what the map drew when the tiles last synced
    /// ([`crate::driver::Driver::drawn_stamp`]): a tick of the match, or
    /// a fork and where it stood.
    pub synced_tick: Option<(u64, u64, u64)>,
    /// What the rings last sounded for: the match or which fork, and its
    /// tick. A fork's steps inside one tick do not ring it again.
    pub sounds_tick: Option<(u64, u64)>,
    /// The armed tool's ghost: the plans it shows, tile by tile — on the
    /// one under the cursor, or over a `Shift`+drag's rectangle (Q44).
    pub cursor: Vec<(TilePos, Plans)>,
    pub cursor_entities: Vec<Entity>,
    /// The lines pylons draw (Q62): which pairs they were last built for,
    /// at which stamp of the map, and their entities.
    pub lines_seen: Vec<(sim::TeamId, TilePos, TilePos)>,
    /// The lines aqueducts draw (Q67), which are rebuilt with the pylons'
    /// and kept among their entities.
    pub joins_seen: Vec<(sim::TeamId, TilePos, TilePos)>,
    pub lines_tick: Option<(u64, u64, u64)>,
    pub lines: Vec<Entity>,
    /// The tints of the view in use (Q70; [`sync_tints`]): each tinted
    /// tile's, as it was last drawn, and its entity; the stamp of the
    /// map and the view they were worked out for; and the ends of the
    /// view's ramp on this map, which the key beside the map gives.
    pub tints: HashMap<TilePos, (TintSeen, Entity)>,
    pub tints_seen: Option<((u64, u64, u64), Shown)>,
    pub view_ends: Option<(u64, u64)>,
    /// The haze over each tile whose smog would harm a bot (Q70), as it
    /// was last drawn, and its entity: worked out with the tints.
    pub haze: HashMap<TilePos, (HazeSeen, Entity)>,
}

impl Entities {
    pub fn top(&self, p: TilePos) -> f32 {
        self.tops.get(&p).copied().unwrap_or(self.unknown_top)
    }
}

/// Each model's full health, for the bars; from `data/machines.toml`.
#[derive(Resource)]
pub struct Tuning {
    pub max_health: HashMap<&'static str, f32>,
    /// Each model's battery, for the charge bars; none where it has none.
    pub battery: HashMap<&'static str, lang::Num>,
    /// How far a pylon joins, in tiles (`docs/08`).
    pub span: i64,
    /// Each model's tank, in parts of water, for a tank's fill and the
    /// inspector; none where it has none (`docs/09`). And how far an
    /// aqueduct joins, in tiles.
    pub tank: HashMap<&'static str, u32>,
    pub aqueduct_span: i64,
    /// From how many parts of water a tile is wet, and how many parts
    /// stand a level deep (`docs/09`).
    pub wet: u32,
    pub parts: u32,
    /// The most waste each model's store holds, none where it has no
    /// store for it; the waste a tick each model burns, where it burns
    /// any; and how many grains of dirt are a unit of waste (`docs/10`).
    pub waste: HashMap<&'static str, lang::Num>,
    pub burn_rate: HashMap<&'static str, lang::Num>,
    pub grains: u32,
    /// The smog on a tile from which a bot standing on it is harmed
    /// (`docs/11`): where the haze begins, and the notch on the smog
    /// view's key.
    pub smog_harm: u32,
    /// Where the ground of a tile the team has never seen is drawn: at
    /// the height a map gives a tile it names none for.
    pub unknown_top: f32,
    /// How much lower than a bot's tile the top of the next must be drawn
    /// for a move onto it to be a fall and no step (`docs/03`, A drop):
    /// half a level more than `height.step`.
    pub drop: f32,
}

impl Tuning {
    pub fn load() -> Tuning {
        let mut max_health = HashMap::new();
        let mut battery = HashMap::new();
        let mut span = 0;
        let mut tank = HashMap::new();
        let mut aqueduct_span = 0;
        let mut wet = u32::MAX;
        let mut parts = 1;
        let mut waste = HashMap::new();
        let mut burn_rate = HashMap::new();
        let mut grains = 1;
        let mut smog_harm = u32::MAX;
        let mut unknown_top = 0.0;
        let mut drop = 1.5 * LEVEL_RISE;
        if let Ok(d) = sim::Data::load() {
            drop = (f32::from(d.world.height.step) + 0.5) * LEVEL_RISE;
            wet = d.world.water.wet;
            parts = d.world.water.parts.max(1);
            grains = d.world.waste.grains.max(1);
            smog_harm = d.world.smog.harm;
            unknown_top = f32::from(d.world.height.default) * LEVEL_RISE;
            for m in Model::ALL {
                if let Some(md) = d.machines.models.get(m.name()) {
                    max_health.insert(m.name(), num_f32(md.health).max(1.0));
                    if md.battery > lang::Num::ZERO {
                        battery.insert(m.name(), md.battery);
                    }
                    if md.tank > 0 {
                        tank.insert(m.name(), md.tank);
                    }
                    if let Some(most) = md.store.get(waste::WASTE)
                        && *most > lang::Num::ZERO
                    {
                        waste.insert(m.name(), *most);
                    }
                    if md.burn_rate > lang::Num::ZERO {
                        burn_rate.insert(m.name(), md.burn_rate);
                    }
                }
            }
            span = d.model("pylon").span;
            aqueduct_span = d.model("aqueduct").span;
        }
        Tuning {
            max_health,
            battery,
            span,
            tank,
            aqueduct_span,
            wet,
            parts,
            waste,
            burn_rate,
            grains,
            smog_harm,
            unknown_top,
            drop,
        }
    }

    /// How full a machine's battery is, or `None` if its model has none.
    pub fn charge_fraction(&self, m: &MachineSnapshot) -> Option<f32> {
        let battery = self.battery_of(m.record.model)?;
        Some((num_f32(m.record.charge) / num_f32(battery)).clamp(0.0, 1.0))
    }

    /// A model's battery, or `None` if it has none.
    pub fn battery_of(&self, model: Model) -> Option<lang::Num> {
        self.battery.get(model.name()).copied()
    }

    /// The most a model's tank holds, in parts, or `None` if it has none.
    pub fn tank_of(&self, model: Model) -> Option<u32> {
        self.tank.get(model.name()).copied()
    }

    /// The most waste a model's store holds, or `None` if it has no
    /// store for it.
    pub fn waste_of(&self, model: Model) -> Option<lang::Num> {
        self.waste.get(model.name()).copied()
    }

    /// How full of waste a building's store is, from nothing to one.
    pub fn waste_fraction(&self, r: &sim::world::MachineRecord) -> f32 {
        waste::fullness(
            waste::stored(r),
            self.waste_of(r.model).unwrap_or(lang::Num::ZERO),
        )
    }

    /// The waste a model burns a tick, nothing where it burns none.
    pub fn burn_rate_of(&self, model: Model) -> lang::Num {
        self.burn_rate
            .get(model.name())
            .copied()
            .unwrap_or(lang::Num::ZERO)
    }

    pub fn fraction(&self, m: &MachineSnapshot) -> f32 {
        let max = self
            .max_health
            .get(m.record.model.name())
            .copied()
            .unwrap_or(10.0);
        (num_f32(m.record.health) / max).clamp(0.0, 1.0)
    }
}

/// A `num` as a float, for display only.
pub fn num_f32(n: lang::Num) -> f32 {
    (n.raw() as f64 / 1e12) as f32
}

/// How high a model's body centre sits above its tile's top.
fn body_lift(model: Model) -> f32 {
    match model {
        Model::Bot => BOT_HALF,
        Model::Printer => 0.25,
        Model::Depot => 0.15,
        // Each stands on its tile's slab, none of it sunk in it, so a
        // panel's low foot and a plan's small ghost still show; Q69's
        // four as Q62's and Q67's, an incinerator on its furnace's foot.
        Model::Solar
        | Model::Charger
        | Model::Pylon
        | Model::Pump
        | Model::Tank
        | Model::Spout
        | Model::Landfill
        | Model::Composter
        | Model::Incinerator
        | Model::Purifier => SLAB_HALF + body_half(model).y,
        // Its body is its trough, up on its legs (Q67).
        Model::Aqueduct => SLAB_HALF + AQUEDUCT_LEGS + AQUEDUCT_DECK.y,
        Model::Site => 0.35,
    }
}

/// How far above a body's centre its health bar rides.
fn bar_height(model: Model) -> f32 {
    match model {
        Model::Bot => 0.85,
        Model::Printer => 0.75,
        Model::Depot => 0.6,
        Model::Solar => 0.7,
        Model::Charger => 0.65,
        Model::Pylon => 0.8,
        // Q67: over the pump's handle, the tank's lid, the spout's lamp
        // and the aqueduct's trough.
        Model::Pump => 0.85,
        // Q69: over a full landfill's heap, the composter's lamp, the
        // flame on the incinerator's stack and the purifier's lamp.
        Model::Landfill => 0.65,
        Model::Composter => 0.7,
        Model::Incinerator => 1.0,
        Model::Purifier => 0.6,
        Model::Tank => 0.75,
        Model::Spout => 0.65,
        Model::Aqueduct => 0.5,
        Model::Site => 0.85,
    }
}

/// A wire's height over its tile's face: clear of paint, under a plan and
/// under the hover marker. And how far from its tile's centre each team's
/// wire lies, so that two on one tile lie side by side, each in line with
/// its own on the next tile.
const WIRE_LIFT: f32 = 2.0 * MARK_HALF + 0.012;
const WIRE_LANES: [f32; 4] = [-0.08, 0.08, -0.24, 0.24];

fn wire_lane(team: u32) -> f32 {
    WIRE_LANES[team as usize % WIRE_LANES.len()]
}

/// A pipe's height over its tile's face (Q67): just clear of a wire, which
/// it crosses wherever the two turn on one tile, and under a plan. And
/// each team's lane, which are the gaps between the wires' lanes, so that
/// a wire and a pipe on one tile lie side by side and both read.
const PIPE_LIFT: f32 = WIRE_LIFT + 0.011;
const PIPE_LANES: [f32; 4] = [0.0, 0.16, -0.16, 0.32];

fn pipe_lane(team: u32) -> f32 {
    PIPE_LANES[team as usize % PIPE_LANES.len()]
}

/// How far a pylon's lamp sits above its mast's centre: just over its
/// head.
const PYLON_LAMP: f32 = 0.5;
/// How far a panel's plate sits above its foot's centre, and its tilt
/// toward the default camera.
const PANEL_RISE: f32 = 0.2;
const PANEL_TILT: f32 = 0.45;

/// Where a pylon's line meets a machine, above its tile's top: a pylon's
/// lamp at its head, a panel's plate, any other building's top face.
fn tie_height(model: Model) -> f32 {
    match model {
        Model::Pylon => body_lift(model) + PYLON_LAMP,
        Model::Solar => body_lift(model) + PANEL_RISE,
        // The lamp over its trough, clear of the water's own lines.
        Model::Aqueduct => body_lift(model) + AQUEDUCT_LAMP,
        _ => body_lift(model) + body_half(model).y,
    }
}

/// How far an aqueduct's lamp sits above its trough's centre, and the
/// water in its trough.
const AQUEDUCT_LAMP: f32 = 0.16;
const AQUEDUCT_WATER: f32 = AQUEDUCT_DECK.y + 0.015;

/// Where an aqueduct's line meets a machine, above its tile's top (Q67):
/// the water in an aqueduct's trough, and a little under where a pylon's
/// line meets any other building, so that a pylon and an aqueduct that
/// both join one building draw two lines and not one over the other.
fn water_tie_height(model: Model) -> f32 {
    match model {
        Model::Aqueduct => body_lift(model) + AQUEDUCT_WATER,
        _ => tie_height(model) - 0.1,
    }
}

/// Spawn the palette, the lights, the camera, the fog covers and the
/// markers; the tiles and machines follow from the first snapshot.
pub fn setup(
    mut commands: Commands,
    driver: NonSend<DriverResource>,
    frame: Res<Frame>,
    tuning: Res<Tuning>,
    mut ents: ResMut<Entities>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    cameras: Query<Entity, With<Camera3d>>,
) {
    let palette = Palette::build(&mut meshes, &mut materials, &assets);
    ents.unknown_top = tuning.unknown_top;
    let snap = driver.0.snapshot();
    let player = driver.0.player;
    if let Some(team) = snap.teams.iter().find(|t| t.id == player) {
        for (p, _) in &team.tiles {
            let col = p.x.rem_euclid(4) as usize;
            let row = (-p.y).rem_euclid(4) as usize;
            let mesh = palette.cover_slices[row * 4 + col].clone();
            let e = commands
                .spawn((
                    FogCover,
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(mesh),
                    MeshMaterial3d(palette.unknown_mat.clone()),
                    Transform::from_translation(frame.tile_xyz(*p, tuning.unknown_top + 0.04)),
                ))
                .id();
            ents.covers.insert(*p, e);
        }
    }
    for (marker, mesh, mat) in [
        (
            true,
            palette.select_quad.clone(),
            palette.select_mat.clone(),
        ),
        (false, palette.hover_quad.clone(), palette.hover_mat.clone()),
    ] {
        let mut e = commands.spawn((
            DespawnOnEnter(Screen::Start),
            // See-through over paint ([`Palette::hatch_quad`]).
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, 0.0, 0.0),
            Visibility::Hidden,
        ));
        if marker {
            e.insert(SelectMarker);
        } else {
            e.insert(HoverMarker);
        }
    }
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.78, 0.84, 0.95),
        brightness: 380.0,
        ..default()
    });
    // Warm sunlit key light casting crisp diorama shadows.
    commands.spawn((
        DespawnOnEnter(Screen::Start),
        DirectionalLight {
            color: Color::srgb(1.0, 0.96, 0.89),
            illuminance: 16_500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(7.0, 15.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Soft cool sky-blue fill from the opposite azimuth so shaded slopes and
    // machine housings keep crisp readable form without double shadows.
    commands.spawn((
        DespawnOnEnter(Screen::Start),
        DirectionalLight {
            color: Color::srgb(0.68, 0.82, 1.0),
            illuminance: 3_200.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-8.0, 10.0, -7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Start over the player's printer.
    let home = snap
        .machines
        .iter()
        .find(|m| m.record.team == player && m.record.model == Model::Printer)
        .map(|m| frame.tile_xyz(m.record.pos, 0.0))
        .unwrap_or(Vec3::ZERO);
    let look = crate::app::screenshot_look();
    let cam = OrbitCam {
        focus: look.map_or(home, |(p, _)| frame.tile_xyz(p, 0.0)),
        distance: look.map_or(22.0, |(_, d)| d),
        yaw: 0.0,
        pitch: 0.85,
    };
    if let Ok(e) = cameras.single() {
        commands.entity(e).insert((orbit_transform(&cam), cam));
    }
    commands.insert_resource(palette);
}

fn look_of(
    p: TilePos,
    mem: &TileMemory,
    memory: &HashMap<TilePos, &TileMemory>,
    plans: Option<Plans>,
    player: sim::TeamId,
    live: &HashMap<TilePos, bool>,
    piped: &HashMap<TilePos, bool>,
    wet_from: u32,
    parts: u32,
    grains: u32,
) -> TileLook {
    let ore = mem.deposit.is_some();
    let wet = mem.terrain == Terrain::Ground && mem.water >= wet_from;
    // The four tiles beside it, north first, as the team knows them.
    let beside = [(0, 1), (1, 0), (0, -1), (-1, 0)].map(|(dx, dy)| {
        memory
            .get(&TilePos::new(p.x.wrapping_add(dx), p.y.wrapping_add(dy)))
            .copied()
            .filter(|m| m.state != TileState::Unknown && m.terrain == Terrain::Ground)
    });
    // How the ground lies (Q71): toward each tile of ground the team
    // knows round it. Rock stands as a block and ground under a building
    // is levelled for it, so neither slopes; the ground beside a
    // building's still slopes toward it, and ends in a low bank.
    let lie = if mem.terrain == Terrain::Ground && mem.building.is_none() {
        Lie::among(|east, north| {
            let at = if (east, north) == (0, 0) {
                Some(mem)
            } else {
                memory
                    .get(&TilePos::new(
                        p.x.wrapping_add(east),
                        p.y.wrapping_add(north),
                    ))
                    .copied()
                    .filter(|m| m.state != TileState::Unknown && m.terrain == Terrain::Ground)
            };
            at.map(|m| i32::from(m.height.level()))
        })
    } else {
        Lie::FLAT
    };
    // The water's slope: from the wet tiles either side, or from the one
    // there is and this tile; held to under half a level a tile, so the
    // sheet at the lip of a fall tips and does not stand on end.
    let surface =
        |m: &TileMemory| i64::from(m.height.level()) * i64::from(parts) + i64::from(m.water);
    let own = surface(mem);
    let wet_beside = beside.map(|n| n.filter(|n| n.water >= wet_from).map(surface));
    let along = |up: Option<i64>, down: Option<i64>| -> i32 {
        let rise = match (up, down) {
            (Some(a), Some(b)) => (a - b) / 2,
            (Some(a), None) => a - own,
            (None, Some(b)) => own - b,
            (None, None) => 0,
        };
        let most = i64::from(parts) * 2 / 5;
        rise.clamp(-most, most) as i32
    };
    let slope = if wet {
        (
            along(wet_beside[1], wet_beside[3]),
            along(wet_beside[0], wet_beside[2]),
        )
    } else {
        (0, 0)
    };
    // A NESW same-neighbour mask (bit 0 = N … bit 3 = W); off the map or
    // unknown counts as same, so the art runs off clean and gives nothing
    // away.
    let same = |n: TilePos| -> bool {
        match memory.get(&n) {
            None => true,
            Some(m) if m.state == TileState::Unknown => true,
            Some(m) => match mem.terrain {
                Terrain::Ground => !ore || m.deposit.is_some(),
                t => m.terrain == t,
            },
        }
    };
    let mut mask = 0u8;
    for (bit, (dx, dy)) in [(0, 1), (1, 0), (0, -1), (-1, 0)].into_iter().enumerate() {
        if same(TilePos::new(p.x.wrapping_add(dx), p.y.wrapping_add(dy))) {
            mask |= 1 << bit;
        }
    }
    let mut water_mask = 0u8;
    for (bit, neighbour) in wet_beside.iter().enumerate() {
        if neighbour.is_some() {
            water_mask |= 1 << bit;
        }
    }
    TileLook {
        state: mem.state,
        terrain: mem.terrain,
        height: mem.height.level(),
        water: mem.water,
        wet,
        spring: mem.spring.is_some(),
        sink: mem.sink.is_some(),
        lie,
        slope,
        ore,
        mask,
        water_mask,
        paint: mem.paint.clone(),
        overlay: mem.overlay.clone(),
        plans,
        wires: power::wires_on(p, mem, memory, player, live),
        pipes: water::pipes_on(p, mem, memory, player, piped),
        // Only ground holds waste (`docs/10`), and only a sheet of
        // water is there to murk.
        heap: if mem.terrain == Terrain::Ground {
            waste::heap_step(mem.waste)
        } else {
            0
        },
        murk: if wet {
            waste::murk(mem.dirt, mem.water, grains, parts)
        } else {
            0
        },
    }
}

/// Where a tile's ground is drawn: its height, a level at a time (Q65).
fn ground_of(look: &TileLook) -> f32 {
    f32::from(look.height) * LEVEL_RISE
}

/// Where a machine on the tile stands, and what a body's lift is measured
/// from.
fn top_of(look: &TileLook) -> f32 {
    ground_of(look)
        + match look.terrain {
            Terrain::Rock => ROCK_HEIGHT,
            Terrain::Ground => 0.0,
        }
}

/// The height of a tile's upper face, which a flat mark must clear to be
/// seen: a rock block's summit, or a slab's top, half its thickness above
/// where the slab is spawned.
fn surface_of(look: &TileLook) -> f32 {
    ground_of(look)
        + match look.terrain {
            Terrain::Rock => ROCK_HEIGHT,
            Terrain::Ground => SLAB_HALF,
        }
}

/// The face a flat marker on `p` must clear, as drawn now: the tile's own
/// surface, or the fog cover's top, which is a slab's, on an unknown tile.
fn surface_at(ents: &Entities, p: TilePos) -> f32 {
    ents.tiles
        .get(&p)
        .filter(|t| t.look.state != TileState::Unknown)
        .map_or(ents.unknown_top + SLAB_HALF, |t| surface_of(&t.look))
}

/// How the ground of `p` lies, as drawn now (Q71): level where the tile
/// is unknown, under its cover.
fn lie_at(ents: &Entities, p: TilePos) -> Lie {
    ents.tiles
        .get(&p)
        .filter(|t| t.look.state != TileState::Unknown)
        .map_or(Lie::FLAT, |t| t.look.lie)
}

/// How a wire's or a pipe's line from its tile's centre to an edge lies
/// on ground that slopes (Q71): tipped about the line's own cross axis,
/// stretched to still reach the edge, and lifted by half its rise. The
/// line's mesh runs along Z, and `toward` is the edge it runs to, as
/// east (+X) and south (+Z); `lane` is how far from the centre its lane
/// is, both ways.
fn line_lie(lie: Lie, lane: f32, toward: (f32, f32)) -> (Quat, f32, f32) {
    let from = lie.rise(lane, lane);
    let to = lie.rise(lane + toward.0 * 0.5, lane + toward.1 * 0.5);
    let rise = to - from;
    // A turn about X by a positive angle lowers the mesh's +Z end. The
    // line is turned about Y before this for east and west, which
    // carries its +Z end to +X: so its far end is +Z for south and
    // east, and -Z for north and west.
    let far = if toward.0 + toward.1 > 0.0 { 1.0 } else { -1.0 };
    let angle = (rise / 0.5).atan();
    (
        Quat::from_rotation_x(-far * angle),
        1.0 / angle.cos(),
        rise / 2.0,
    )
}

/// Rebuild every tile whose look changed since the last snapshot (Q21):
/// unknown under the cover, remembered in the cold twin, visible live.
pub fn sync_tiles(
    mut commands: Commands,
    driver: NonSend<DriverResource>,
    frame: Res<Frame>,
    interface: Res<Interface>,
    tuning: Res<Tuning>,
    mut colors: ResMut<TeamColors>,
    mut palette: ResMut<Palette>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ents: ResMut<Entities>,
    mut covers: Query<&mut Visibility, With<FogCover>>,
) {
    let snap = driver.0.drawn();
    let stamp = driver.0.drawn_stamp();
    if ents.synced_tick == Some(stamp) {
        return;
    }
    ents.synced_tick = Some(stamp);
    let player = driver.0.player;
    let Some(team) = snap.teams.iter().find(|t| t.id == player) else {
        return;
    };
    let memory: HashMap<TilePos, &TileMemory> = team.tiles.iter().map(|(p, m)| (*p, m)).collect();
    let plans: HashMap<TilePos, &Plans> = team.plans.iter().map(|(p, x)| (*p, x)).collect();
    // The player's own wire tiles, and whether each is part of a grid.
    let live: HashMap<TilePos, bool> = team.wires.iter().copied().collect();
    // And its own pipe tiles, and whether each is part of a network.
    let piped: HashMap<TilePos, bool> = team.pipes.iter().copied().collect();
    let mut wire_mats: WireMats = HashMap::new();
    let own_wire = team_mats(
        &mut colors,
        &interface,
        player,
        player,
        &palette,
        &mut materials,
    )
    .wire;
    for (p, mem) in &team.tiles {
        let look = look_of(
            *p,
            mem,
            &memory,
            plans.get(p).map(|x| (*x).clone()),
            player,
            &live,
            &piped,
            tuning.wet,
            tuning.parts,
            tuning.grains,
        );
        for w in &look.wires {
            wire_mats.entry(w.team).or_insert_with(|| {
                let m = team_mats(
                    &mut colors,
                    &interface,
                    player,
                    sim::TeamId(w.team),
                    &palette,
                    &mut materials,
                );
                (m.wire, m.wire_off)
            });
        }
        if let Some(&c) = ents.covers.get(p)
            && let Ok(mut v) = covers.get_mut(c)
        {
            *v = if look.state == TileState::Unknown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        ents.tops.insert(
            *p,
            if look.state == TileState::Unknown {
                tuning.unknown_top
            } else {
                top_of(&look)
            },
        );
        if ents.tiles.get(p).is_some_and(|t| t.look == look) {
            continue;
        }
        if let Some(old) = ents.tiles.remove(p) {
            for e in old.entities {
                commands.entity(e).despawn();
            }
        }
        let entities = spawn_tile(
            &mut commands,
            &frame,
            &mut palette,
            &mut materials,
            &mut meshes,
            *p,
            &look,
            &wire_mats,
            &own_wire,
            tuning.parts,
        );
        ents.tiles.insert(*p, TileView { look, entities });
    }
}

/// How far over a tile's upper face a view's tint lies (Q70): clear of
/// the top of the paint on it, and under a wire, a pipe, every plan and
/// the hover and selection markers, which are drawn over a view as over
/// the plain map. And how far over the water sheet's middle on a wet
/// tile, where the sheet is the upper face.
const TINT_LIFT: f32 = 2.0 * MARK_HALF + 0.008;
const TINT_OVER_SHEET: f32 = 0.014;

/// A tile's tint as it was last drawn: of which view, in which step and
/// whether dimmed, and where — how high, and tipped to which slope of
/// the water it lies on, or lying as the ground under it lies (Q71).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TintSeen {
    pub view: usize,
    pub tint: Tint,
    pub y: f32,
    pub slope: (i32, i32),
    pub lie: Lie,
}

/// A tile's haze as it was last drawn: whether dimmed, and how high its
/// middle lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HazeSeen {
    pub remembered: bool,
    pub y: f32,
}

/// Where the middle of a tile's haze lies (Q70): [`HAZE_MIDDLE`] over
/// the tile's upper face — a rock's summit as much as the ground — or
/// over its water where a sheet of it stands on the tile.
fn haze_place(look: &TileLook, water_parts: u32) -> f32 {
    let depth = if look.wet && look.terrain == Terrain::Ground {
        look.water as f32 / water_parts.max(1) as f32 * LEVEL_RISE
    } else {
        0.0
    };
    surface_of(look) + depth + HAZE_MIDDLE
}

/// Bring a layer of one entity a tile to what it should be: what is
/// drawn as `want` has it stays, the rest goes, and what is left of
/// `want` is drawn afresh by `spawn`.
fn redraw<S: PartialEq + Copy>(
    commands: &mut Commands,
    drawn: &mut HashMap<TilePos, (S, Entity)>,
    mut want: HashMap<TilePos, S>,
    mut spawn: impl FnMut(&mut Commands, TilePos, S) -> Option<Entity>,
) {
    drawn.retain(|p, (seen, entity)| {
        if want.get(p) == Some(&*seen) {
            want.remove(p);
            true
        } else {
            commands.entity(*entity).despawn();
            false
        }
    });
    for (p, seen) in want {
        if let Some(entity) = spawn(commands, p, seen) {
            drawn.insert(p, (seen, entity));
        }
    }
}

/// Where a view's tint lies on a tile: over the water sheet where the
/// tile is wet, tipped as the sheet is, and over the ground and its
/// paint where it is not, lying as the ground lies.
fn tint_place(look: &TileLook, water_parts: u32) -> (f32, (i32, i32), Lie) {
    if look.wet && look.terrain == Terrain::Ground {
        let depth = look.water as f32 / water_parts.max(1) as f32 * LEVEL_RISE;
        (
            surface_of(look) + depth + TINT_OVER_SHEET,
            look.slope,
            Lie::FLAT,
        )
    } else {
        (surface_of(look) + TINT_LIFT, (0, 0), look.lie)
    }
}

/// How the water sheet on a tile is tipped to its slope, and stretched
/// to still cover the tile: up to the east about Z, and up to the north,
/// which is -Z, about X. `slope` is in parts of water a tile.
fn sheet_tilt(slope: (i32, i32), water_parts: u32) -> (Quat, Vec3) {
    let rise = |parts: i32| parts as f32 / water_parts.max(1) as f32 * LEVEL_RISE;
    let (east, north) = (rise(slope.0).atan(), rise(slope.1).atan());
    (
        Quat::from_rotation_z(east) * Quat::from_rotation_x(north),
        Vec3::new(1.0 / east.cos(), 1.0, 1.0 / north.cos()),
    )
}

/// The tint of the view in use (`docs/07`, Views; Q70): over each tile
/// the team knows that holds any of what the view shows, a see-through
/// quad in the step of the view's ramp its amount falls in
/// ([`views::read`]), dimmed on a remembered tile. Rebuilt for the tiles
/// whose tint changed when the map does, or the view. The quads follow
/// the see-through mesh rule ([`Tint::quad`]); they lie over the ground,
/// its paint and its water, and under everything else, which is drawn
/// as on the plain map.
///
/// And the haze of the plain map (Q70; [`air::haze`]): over each known
/// tile whose smog would harm a bot, layers of see-through wisps about
/// the height of a bot, with a mesh of their own and another for a
/// remembered tile's. No view has it, so a tint and a haze never lie on
/// one tile.
pub fn sync_tints(
    mut commands: Commands,
    driver: NonSend<DriverResource>,
    state: Res<ViewState>,
    frame: Res<Frame>,
    tuning: Res<Tuning>,
    mut palette: ResMut<Palette>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ents: ResMut<Entities>,
) {
    let seen = (driver.0.drawn_stamp(), state.view);
    if ents.tints_seen == Some(seen) {
        return;
    }
    let ents = &mut *ents;
    ents.tints_seen = Some(seen);
    let snap = driver.0.drawn();
    let player = driver.0.player;
    let reading = state
        .view
        .view()
        .zip(state.view.index())
        .and_then(|(view, index)| {
            let team = snap.teams.iter().find(|t| t.id == player)?;
            let tiles = team.tiles.iter().map(|(p, mem)| (*p, mem));
            Some((index, views::read(view, tiles, &tuning)))
        });
    ents.view_ends = reading.as_ref().map(|(_, r)| r.ends);
    let mut want: HashMap<TilePos, TintSeen> = HashMap::new();
    if let Some((view, reading)) = reading {
        for (p, tint) in reading.tints {
            let Some(tile) = ents.tiles.get(&p) else {
                continue;
            };
            let (y, slope, lie) = tint_place(&tile.look, tuning.parts);
            want.insert(
                p,
                TintSeen {
                    view,
                    tint,
                    y,
                    slope,
                    lie,
                },
            );
        }
    }
    redraw(&mut commands, &mut ents.tints, want, |commands, p, seen| {
        let (flat, live) = palette.tint(seen.view, seen.tint)?;
        // A mesh for each step on each lie, as there is one for each
        // step on level ground (`crates/render/CLAUDE.md`).
        let mesh = palette.lay(&mut meshes, Drape::Tint(seen.tint.quad()), seen.lie, &flat);
        let material = if seen.tint.remembered {
            palette.dim(&mut materials, &live)
        } else {
            live
        };
        let (turn, stretch) = sheet_tilt(seen.slope, tuning.parts);
        let entity = commands.spawn((
            DespawnOnEnter(Screen::Start),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_translation(frame.tile_xyz(p, seen.y))
                .with_rotation(turn)
                .with_scale(stretch),
            bevy::light::NotShadowCaster,
        ));
        Some(entity.id())
    });
    // The haze, on the plain map.
    let mut hazy: HashMap<TilePos, HazeSeen> = HashMap::new();
    if let Some(team) = snap.teams.iter().find(|t| t.id == player) {
        let tiles = team.tiles.iter().map(|(p, mem)| (*p, mem));
        for (p, remembered) in air::haze(state.view, tiles, tuning.smog_harm) {
            let Some(tile) = ents.tiles.get(&p) else {
                continue;
            };
            let y = haze_place(&tile.look, tuning.parts);
            hazy.insert(p, HazeSeen { remembered, y });
        }
    }
    redraw(&mut commands, &mut ents.haze, hazy, |commands, p, seen| {
        let (mesh, live) = palette.haze(seen.remembered);
        let material = if seen.remembered {
            palette.dim(&mut materials, &live)
        } else {
            live
        };
        let entity = commands.spawn((
            DespawnOnEnter(Screen::Start),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_translation(frame.tile_xyz(p, seen.y)),
            bevy::light::NotShadowCaster,
        ));
        Some(entity.id())
    });
}

/// A tile's plans as a translucent version of their effect — the paint's
/// color, the overlay's marker, the building — and a plan to clear a slot
/// as that slot hatched (Q37). The overlay's label is painted over the map
/// by the UI. `surface` is the tile's upper face ([`surface_of`]); the
/// paint plan sits just above any applied paint there.
/// How much smaller than the real thing a plan's preview is (Q50).
const PLAN_SCALE: f32 = 0.6;

/// Each team's wire material and its dimmed twin, by team number.
type WireMats = HashMap<u32, (Handle<StandardMaterial>, Handle<StandardMaterial>)>;

#[allow(clippy::too_many_arguments)]
fn spawn_plans(
    commands: &mut Commands,
    frame: &Frame,
    palette: &mut Palette,
    materials: &mut Assets<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
    p: TilePos,
    top: f32,
    surface: f32,
    lie: Lie,
    plans: &Plans,
    own_wire: &Handle<StandardMaterial>,
) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut spawn = |mesh: Handle<Mesh>, mat: Handle<StandardMaterial>, t: Transform| {
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(mesh),
                    MeshMaterial3d(mat),
                    t,
                ))
                .id(),
        );
    };
    if let Some(plan) = &plans.paint {
        // Clear of the paint's top by a margin depth can always resolve.
        let at = Transform::from_translation(frame.tile_xyz(p, surface + MARK_HALF + 0.025));
        let (mesh, mat, t) = match plan {
            // A smaller version of the paint it plans (Q50): the new color
            // in a square inset from the tile's edge, so any paint already
            // there shows round it rather than mixing with it.
            Plan::Set(c) => {
                let live = palette
                    .paint_mats
                    .get(c)
                    .cloned()
                    .unwrap_or_else(|| palette.paint_mats["white"].clone());
                // On ground that slopes, the square is made at its size
                // as the ground lies, and is not scaled.
                let (mesh, at) = if lie.is_flat() {
                    (
                        palette.mark_quad.clone(),
                        at.with_scale(Vec3::new(PLAN_SCALE, 1.0, PLAN_SCALE)),
                    )
                } else {
                    let flat = palette.mark_quad.clone();
                    (palette.lay(meshes, Drape::PaintPlan, lie, &flat), at)
                };
                (mesh, palette.solid(materials, &live), at)
            }
            // See-through over paint, so a mesh of its own
            // ([`Palette::hatch_quad`]).
            Plan::Clear => {
                let flat = palette.hatch_quad.clone();
                (
                    palette.lay(meshes, Drape::PaintHatch, lie, &flat),
                    palette.hatch_mat.clone(),
                    at,
                )
            }
        };
        spawn(mesh, mat, t);
    }
    if let Some(plan) = &plans.overlay {
        let mat = match plan {
            Plan::Set(_) => {
                let live = palette.overlay_mat.clone();
                palette.ghost(materials, &live)
            }
            Plan::Clear => palette.hatch_mat.clone(),
        };
        // A smaller version of the marker it plans (Q50); a plan to clear
        // hatches the marker full size.
        let scale = if matches!(plan, Plan::Set(_)) {
            PLAN_SCALE
        } else {
            1.0
        };
        spawn(
            palette.overlay_cube.clone(),
            mat,
            Transform::from_translation(frame.tile_xyz(p, top + 0.16))
                .with_rotation(Quat::from_rotation_y(0.6))
                .with_scale(Vec3::splat(scale)),
        );
    }
    if let Some(plan) = &plans.building {
        let model = match plan {
            Plan::Set(m) => Model::from_name(m).unwrap_or(Model::Depot),
            Plan::Clear => Model::Depot,
        };
        // A smaller, translucent version of the building it plans (Q50),
        // standing on the tile.
        let (mesh, live) = match model {
            Model::Site => (palette.site_cube.clone(), palette.site_mat.clone()),
            Model::Printer => (palette.printer_box.clone(), palette.printer_mat.clone()),
            Model::Solar => (palette.panel_plate.clone(), palette.panel_mat.clone()),
            Model::Charger => (palette.charger_block.clone(), palette.charger_mat.clone()),
            Model::Pylon => (palette.pylon_mast.clone(), palette.neutral_mat.clone()),
            // Q67's four, each as its own body: the pump's drum, the
            // tank's, the spout's post and the aqueduct's arch.
            Model::Pump => (palette.pump_drum.clone(), palette.neutral_mat.clone()),
            // In the neutral body, and not the drum's own dark one, which
            // see-through reads as a shadow on the tile.
            Model::Tank => (palette.tank_drum.clone(), palette.neutral_mat.clone()),
            Model::Spout => (palette.spout_post.clone(), palette.neutral_mat.clone()),
            Model::Aqueduct => (palette.aqueduct_arch.clone(), palette.aqueduct_mat.clone()),
            // Q69's four, each as its own body: the landfill's tray, in
            // the neutral body as the tank's drum is and for its reason,
            // the composter's bin, the incinerator's furnace and stack,
            // and the purifier's drum.
            Model::Landfill => (palette.landfill_tray.clone(), palette.neutral_mat.clone()),
            Model::Composter => (palette.composter_bin.clone(), palette.composter_mat.clone()),
            Model::Incinerator => (
                palette.incinerator_block.clone(),
                palette.furnace_mat.clone(),
            ),
            Model::Purifier => (palette.purifier_drum.clone(), palette.filter_mat.clone()),
            Model::Depot | Model::Bot => (palette.crate_box.clone(), palette.crate_mat.clone()),
        };
        let (mat, scale) = match plan {
            Plan::Set(_) => (palette.ghost(materials, &live), PLAN_SCALE),
            Plan::Clear => (palette.hatch_mat.clone(), 1.0),
        };
        // A panel's ghost is its plate, raised and tilted as the panel's
        // own is; the others stand as their bodies do.
        let at = match (plan, model) {
            (Plan::Set(_), Model::Solar) => {
                Transform::from_translation(frame.tile_xyz(p, top + SLAB_HALF + PANEL_RISE * scale))
                    .with_rotation(Quat::from_rotation_x(PANEL_TILT))
            }
            _ => Transform::from_translation(frame.tile_xyz(p, top + body_lift(model) * scale)),
        };
        spawn(mesh, mat, at.with_scale(Vec3::splat(scale)));
    }
    if let Some(plan) = &plans.ground {
        // A ground plan (Q65): the tile's outline at the planned height,
        // with that height as a label over it. Above the tile, the frame
        // floats there on a see-through block of the earth to be added.
        // Below it, where the planned height is under the ground and no
        // frame there could be seen, the frame lies on the tile and the
        // ground to be taken away is hatched, as a clear plan's slot is.
        let lift = WIRE_LIFT + 0.04;
        let planned = match plan {
            Plan::Set(v) => v.parse::<u8>().ok(),
            Plan::Clear => None,
        }
        .map(|level| f32::from(level) * LEVEL_RISE + SLAB_HALF);
        match planned.filter(|at| *at > surface + 0.01) {
            Some(at) => {
                spawn(
                    palette.ground_plan_frame.clone(),
                    palette.ground_plan_mat.clone(),
                    Transform::from_translation(frame.tile_xyz(p, at + lift)),
                );
                spawn(
                    palette.ground_plan_block.clone(),
                    palette.ground_ghost_mat.clone(),
                    Transform::from_translation(frame.tile_xyz(p, (surface + at) / 2.0 + lift))
                        .with_scale(Vec3::new(1.0, at - surface, 1.0)),
                );
            }
            None => {
                let (frame_flat, hatch_flat) = (
                    palette.ground_plan_frame.clone(),
                    palette.ground_hatch_quad.clone(),
                );
                spawn(
                    palette.lay(meshes, Drape::GroundFrame, lie, &frame_flat),
                    palette.ground_plan_mat.clone(),
                    Transform::from_translation(frame.tile_xyz(p, surface + lift)),
                );
                spawn(
                    palette.lay(meshes, Drape::GroundHatch, lie, &hatch_flat),
                    palette.hatch_mat.clone(),
                    Transform::from_translation(frame.tile_xyz(p, surface + lift + 0.02)),
                );
            }
        }
    }
    if let Some(plan) = &plans.wire {
        // A see-through line across the tile in the team's color for a
        // wire to lay, and the same line hatched for one to take up (Q62).
        // Both lie over paint and may lie over a paint plan's hatch, so
        // each has a mesh of its own (`crates/render/CLAUDE.md`).
        let (layer, flat, mat) = match plan {
            Plan::Set(_) => (
                Drape::WirePlan,
                palette.wire_plan_bar.clone(),
                palette.ghost(materials, own_wire),
            ),
            Plan::Clear => (
                Drape::WireHatch,
                palette.wire_hatch_bar.clone(),
                palette.hatch_mat.clone(),
            ),
        };
        let mesh = palette.lay(meshes, layer, lie, &flat);
        spawn(
            mesh,
            mat,
            Transform::from_translation(frame.tile_xyz(p, surface + WIRE_LIFT + 0.02)),
        );
    }
    if let Some(plan) = &plans.pipe {
        // A pipe plan (Q67), as a wire's: a see-through line in water's
        // color for a pipe to lay, and the same line hatched for one to
        // take up. It lies across a wire plan's line and a little over
        // it, so that a tile planned for both shows both; and each is a
        // mesh of its own, since it lies over paint and may lie over a
        // wire plan (`crates/render/CLAUDE.md`).
        let (layer, flat, mat) = match plan {
            Plan::Set(_) => {
                let live = palette.pipe_mat.clone();
                (
                    Drape::PipePlan,
                    palette.pipe_plan_bar.clone(),
                    palette.ghost(materials, &live),
                )
            }
            Plan::Clear => (
                Drape::PipeHatch,
                palette.pipe_hatch_bar.clone(),
                palette.hatch_mat.clone(),
            ),
        };
        let mesh = palette.lay(meshes, layer, lie, &flat);
        spawn(
            mesh,
            mat,
            Transform::from_translation(frame.tile_xyz(p, surface + WIRE_LIFT + 0.034)),
        );
    }
    out
}

/// The armed tool's ghost under the cursor, or over a `Shift`+drag's
/// rectangle: what marking there would plan (Q37, Q44), rebuilt when the
/// tool or the tiles change.
/// The tiles the armed tool's ghost covers ([`ViewState::preview`]) that
/// it can plan: a paint or overlay tool none that is rock, water or still
/// unknown to the team (Q49).
pub fn plannable_preview(
    state: &ViewState,
    driver: &Driver,
    height_max: u8,
) -> Vec<(TilePos, Plans)> {
    let mut tiles = state.preview();
    // A ground tool's ghost is the plan it would leave on each tile
    // (Q65): the height it asks for there, and only where it asks one.
    if let Tool::Mark(sim::PlanKind::Ground, value) = &state.tool {
        let began = state.drag.as_ref().and_then(|d| d.began);
        return driver
            .ground_commands(value.as_deref(), &tiles, began, height_max)
            .iter()
            .filter_map(|c| match c {
                sim::CommandKind::Mark { at, .. } => {
                    crate::marks::ground_ghost(c).map(|g| (*at, g))
                }
                _ => None,
            })
            .collect();
    }
    let (Tool::Mark(plan, _), Some(ghost)) = (&state.tool, crate::marks::ghost_of(&state.tool))
    else {
        return Vec::new();
    };
    let snap = driver.snapshot();
    let held: HashMap<TilePos, &Plans> = snap
        .teams
        .iter()
        .find(|t| t.id == driver.player)
        .map(|t| t.plans.iter().map(|(p, x)| (*p, x)).collect())
        .unwrap_or_default();
    let wanted = crate::marks::slot(&ghost, *plan);
    let (wired, piped) = (driver.wired(), driver.piped());
    tiles.retain(|p| {
        // A tile already carrying exactly this plan shows it: a second,
        // identical ghost on top would fight it and blink.
        let already = held
            .get(p)
            .is_some_and(|h| crate::marks::slot(h, *plan) == wanted);
        // A wire plan, and a pipe plan, only where it would change the
        // tile (Q62, Q67).
        let idle = crate::marks::idle(
            *plan,
            matches!(wanted, Some(Plan::Set(_))),
            crate::marks::Laid {
                wired: wired.contains(p),
                piped: piped.contains(p),
                held: held.get(p).copied(),
            },
        );
        !already && !idle && driver.may_plan(*p, *plan).is_ok()
    });
    tiles.into_iter().map(|p| (p, ghost.clone())).collect()
}

pub fn cursor_ghost(
    mut commands: Commands,
    driver: NonSend<DriverResource>,
    state: Res<ViewState>,
    frame: Res<Frame>,
    interface: Res<Interface>,
    mut colors: ResMut<TeamColors>,
    mut palette: ResMut<Palette>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ents: ResMut<Entities>,
    rows: Res<crate::marks::MarkRows>,
) {
    let want = plannable_preview(&state, &driver.0, rows.height_max);
    if ents.cursor == want {
        return;
    }
    for e in std::mem::take(&mut ents.cursor_entities) {
        commands.entity(e).despawn();
    }
    if !want.is_empty() {
        let player = driver.0.player;
        let own_wire = team_mats(
            &mut colors,
            &interface,
            player,
            player,
            &palette,
            &mut materials,
        )
        .wire;
        for (p, plans) in &want {
            let top = ents.top(*p);
            let surface = surface_at(&ents, *p);
            let lie = lie_at(&ents, *p);
            let spawned = spawn_plans(
                &mut commands,
                &frame,
                &mut palette,
                &mut materials,
                &mut meshes,
                *p,
                top,
                surface,
                lie,
                plans,
                &own_wire,
            );
            ents.cursor_entities.extend(spawned);
        }
    }
    ents.cursor = want;
}

#[allow(clippy::too_many_arguments)]
fn spawn_tile(
    commands: &mut Commands,
    frame: &Frame,
    palette: &mut Palette,
    materials: &mut Assets<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
    p: TilePos,
    look: &TileLook,
    wire_mats: &WireMats,
    own_wire: &Handle<StandardMaterial>,
    water_parts: u32,
) -> Vec<Entity> {
    let mut out = Vec::new();
    if look.state == TileState::Unknown {
        return out;
    }
    let remembered = look.state == TileState::Remembered;
    // The live handle is cloned before the palette is borrowed for its twin.
    let mut mat = |palette: &mut Palette, live: Handle<StandardMaterial>| {
        if remembered {
            palette.dim(materials, &live)
        } else {
            live
        }
    };
    let mask = look.mask as usize;
    // The tile stands at its height (Q65), on a column of earth down to
    // the lowest level, so that a cliff shows a face and not a gap.
    let ground = ground_of(look);
    let (mesh, live, y) = match look.terrain {
        Terrain::Rock => (
            palette.rock_block.clone(),
            palette.rock_mats[mask].clone(),
            block_y_off(ROCK_HEIGHT) + WATER_SINK,
        ),
        Terrain::Ground if look.ore => (
            palette.tile_slab.clone(),
            palette.ore_mats[mask].clone(),
            0.0,
        ),
        // Ground with any water on it is darker (Q65): damp, or the bed
        // under a sheet.
        Terrain::Ground if look.water > 0 => {
            (palette.tile_slab.clone(), palette.damp_mat.clone(), 0.0)
        }
        Terrain::Ground => (palette.tile_slab.clone(), palette.ground_mat.clone(), 0.0),
    };
    let material = mat(palette, live);
    let lie = look.lie;
    if lie.is_flat() {
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::from_translation(frame.tile_xyz(p, ground + y)),
                ))
                .id(),
        );
    } else {
        // Ground that slopes to meet the ground beside it (Q71): its
        // face as it lies, in the tile's own art, and the earth under
        // its rim, which is the face a cliff beside it shows.
        let earth = mat(palette, palette.earth_mat.clone());
        for (mesh, material) in [
            (palette.slope(meshes, lie), material),
            (palette.bank(meshes, lie, look.height), earth),
        ] {
            out.push(
                commands
                    .spawn((
                        DespawnOnEnter(Screen::Start),
                        Mesh3d(mesh),
                        MeshMaterial3d(material),
                        Transform::from_translation(frame.tile_xyz(p, ground + SLAB_HALF)),
                    ))
                    .id(),
            );
        }
    }
    if look.height > 0 && lie.is_flat() {
        let earth = mat(palette, palette.earth_mat.clone());
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(palette.segment.clone()),
                    MeshMaterial3d(earth),
                    Transform::from_translation(frame.tile_xyz(p, ground / 2.0 - SLAB_HALF))
                        .with_scale(Vec3::new(0.99, ground, 0.99)),
                ))
                .id(),
        );
    }
    // Water (Q65): a see-through sheet at its surface, over everything
    // that lies on the ground; a mesh of its own, since it covers paint,
    // plans and markers that are see-through too.
    let depth = look.water as f32 / water_parts.max(1) as f32 * LEVEL_RISE;
    // A spring and a sink (Q65): a machined stone/steel wellhead collar on the
    // riverbed, a glowing ring inside it, and a cone floating over the water's
    // surface — point up for a spring, point down for a sink.
    if look.spring || look.sink {
        let live = if look.spring {
            palette.spring_mat.clone()
        } else {
            palette.sink_mat.clone()
        };
        let marker = mat(palette, live);
        let collar_mat = mat(palette, palette.trim_dark_mat.clone());
        let rim_mat = mat(palette, palette.neutral_mat.clone());
        let turn = if look.spring {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_x(std::f32::consts::PI)
        };
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(palette.unit_cylinder.clone()),
                    MeshMaterial3d(rim_mat),
                    Transform::from_translation(frame.tile_xyz(p, ground + SLAB_HALF + 0.02))
                        .with_scale(Vec3::new(0.76, 0.04, 0.76)),
                ))
                .id(),
        );
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(palette.unit_cylinder.clone()),
                    MeshMaterial3d(collar_mat),
                    Transform::from_translation(frame.tile_xyz(p, ground + SLAB_HALF + 0.032))
                        .with_scale(Vec3::new(0.58, 0.03, 0.58)),
                ))
                .id(),
        );
        for (mesh, y, rotation) in [
            (
                palette.source_ring.clone(),
                ground + SLAB_HALF + depth.max(0.04) + 0.015,
                Quat::IDENTITY,
            ),
            (
                palette.source_cone.clone(),
                ground + SLAB_HALF + depth + 0.30,
                turn,
            ),
        ] {
            out.push(
                commands
                    .spawn((
                        DespawnOnEnter(Screen::Start),
                        Mesh3d(mesh),
                        MeshMaterial3d(marker.clone()),
                        Transform::from_translation(frame.tile_xyz(p, y)).with_rotation(rotation),
                    ))
                    .id(),
            );
        }
    }
    // Waste lying on the ground (Q69): a heap at the tile's height, the
    // size of what lies there, under any water that stands on it and
    // through a shallow sheet of it. Turned by its tile, so that heaps
    // side by side are not one stamp.
    if let Some(heap) = waste::heap(look.heap) {
        let material = mat(palette, palette.waste_mat.clone());
        let turn = p.x.wrapping_mul(7).wrapping_add(p.y.wrapping_mul(13)) as f32;
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(palette.waste_heap.clone()),
                    MeshMaterial3d(material),
                    Transform::from_translation(frame.tile_xyz(p, ground + SLAB_HALF))
                        .with_rotation(Quat::from_rotation_y(turn))
                        .with_scale(Vec3::new(heap.radius, heap.height, heap.radius)),
                ))
                .id(),
        );
    }
    if look.wet && look.terrain == Terrain::Ground {
        // Dirty water (Q69) is the sheet itself gone murky, a step for
        // each strength of its dirt, and no layer over it: each step a
        // material, and a mesh of its own (`crates/render/CLAUDE.md`).
        let (sheet_mesh, live) = palette.sheet(look.murk);
        let sheet = mat(palette, live);
        // Tipped to the water's slope, so that a stream reads as one
        // surface and not a stair, and stretched to still cover the
        // tile ([`sheet_tilt`]).
        let (turn, stretch) = sheet_tilt(look.slope, water_parts);
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(sheet_mesh),
                    MeshMaterial3d(sheet),
                    Transform::from_translation(frame.tile_xyz(p, ground + SLAB_HALF + depth))
                        .with_rotation(turn)
                        .with_scale(stretch),
                ))
                .id(),
        );
        // Crisp alpha-tested shoreline foam along every side that meets dry
        // ground or rock (skipped for interior lake tiles where mask == 0b1111).
        if look.water_mask != 0b1111 && look.murk < 3 {
            let foam_live = palette.water_foam_mats[look.water_mask as usize].clone();
            let foam = mat(palette, foam_live);
            out.push(
                commands
                    .spawn((
                        DespawnOnEnter(Screen::Start),
                        Mesh3d(palette.water_foam_quad.clone()),
                        MeshMaterial3d(foam),
                        Transform::from_translation(
                            frame.tile_xyz(p, ground + SLAB_HALF + depth + 0.011),
                        )
                        .with_rotation(turn)
                        .with_scale(stretch),
                        bevy::light::NotShadowCaster,
                    ))
                    .id(),
            );
        }
    }
    let top = top_of(look);
    let surface = surface_of(look);
    if let Some(paint) = &look.paint {
        let live = palette
            .paint_mats
            .get(paint)
            .cloned()
            .unwrap_or_else(|| palette.paint_mats["white"].clone());
        let material = mat(palette, live);
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(palette.lay(meshes, Drape::Paint, lie, &palette.mark_quad.clone())),
                    MeshMaterial3d(material),
                    Transform::from_translation(frame.tile_xyz(p, surface + MARK_HALF + 0.005)),
                ))
                .id(),
        );
    }
    if look.overlay.is_some() {
        let material = mat(palette, palette.overlay_mat.clone());
        out.push(
            commands
                .spawn((
                    DespawnOnEnter(Screen::Start),
                    Mesh3d(palette.overlay_cube.clone()),
                    MeshMaterial3d(material),
                    Transform::from_translation(frame.tile_xyz(p, top + 0.16))
                        .with_rotation(Quat::from_rotation_y(0.6)),
                ))
                .id(),
        );
    }
    // Wires (Q62): on the ground above paint and under machines. A short
    // bar across the tile's centre in the team's color, and a thin line
    // toward each neighbour that carries the same team's wire or one of
    // its buildings, so a lone wire still shows; two teams' side by side.
    for w in &look.wires {
        let Some((on, off)) = wire_mats.get(&w.team) else {
            continue;
        };
        let material = mat(palette, if w.dim { off.clone() } else { on.clone() });
        let lane = wire_lane(w.team);
        let centre = frame.tile_xyz(p, surface + WIRE_LIFT + lie.rise(lane, lane))
            + Vec3::new(lane, 0.0, lane);
        let mut piece = |mesh: Handle<Mesh>, t: Transform| {
            out.push(
                commands
                    .spawn((
                        DespawnOnEnter(Screen::Start),
                        Mesh3d(mesh),
                        MeshMaterial3d(material.clone()),
                        t,
                    ))
                    .id(),
            );
        };
        piece(
            palette.wire_node.clone(),
            Transform::from_translation(centre),
        );
        // North is -Z and east is +X (`Frame`); the line's mesh runs
        // along Z, half a tile long, from the centre to the edge.
        for (bit, (dx, dz)) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]
            .into_iter()
            .enumerate()
        {
            if w.mask & (1 << bit) == 0 {
                continue;
            }
            let turn = if dx != 0.0 {
                Quat::from_rotation_y(FRAC_PI_2)
            } else {
                Quat::IDENTITY
            };
            // Along the ground, where that slopes to the tile's edge.
            let (tip, stretch, lift) = line_lie(lie, lane, (dx, dz));
            piece(
                palette.wire_line.clone(),
                Transform::from_translation(centre + Vec3::new(dx * 0.25, lift, dz * 0.25))
                    .with_rotation(turn * tip)
                    .with_scale(Vec3::new(1.0, 1.0, stretch)),
            );
        }
    }
    // Pipes (Q67): as wires are, in water's color whichever team's they
    // are, wider, and each in a lane between the wires', so that a wire
    // and a pipe on one tile lie side by side. A square joint at the
    // centre, so a lone pipe still shows, and a line toward each
    // neighbour that carries the same team's pipe or one of its buildings.
    for w in &look.pipes {
        let live = if w.dim {
            palette.pipe_off_mat.clone()
        } else {
            palette.pipe_mat.clone()
        };
        let material = mat(palette, live);
        let lane = pipe_lane(w.team);
        let centre = frame.tile_xyz(p, surface + PIPE_LIFT + lie.rise(lane, lane))
            + Vec3::new(lane, 0.0, lane);
        let mut piece = |mesh: Handle<Mesh>, t: Transform| {
            out.push(
                commands
                    .spawn((
                        DespawnOnEnter(Screen::Start),
                        Mesh3d(mesh),
                        MeshMaterial3d(material.clone()),
                        t,
                    ))
                    .id(),
            );
        };
        piece(
            palette.pipe_node.clone(),
            Transform::from_translation(centre),
        );
        for (bit, (dx, dz)) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]
            .into_iter()
            .enumerate()
        {
            if w.mask & (1 << bit) == 0 {
                continue;
            }
            let turn = if dx != 0.0 {
                Quat::from_rotation_y(FRAC_PI_2)
            } else {
                Quat::IDENTITY
            };
            // Along the ground, where that slopes to the tile's edge.
            let (tip, stretch, lift) = line_lie(lie, lane, (dx, dz));
            piece(
                palette.pipe_line.clone(),
                Transform::from_translation(centre + Vec3::new(dx * 0.25, lift, dz * 0.25))
                    .with_rotation(turn * tip)
                    .with_scale(Vec3::new(1.0, 1.0, stretch)),
            );
        }
    }
    if let Some(plans) = &look.plans {
        out.extend(spawn_plans(
            commands, frame, palette, materials, meshes, p, top, surface, lie, plans, own_wire,
        ));
    }
    out
}

/// Whether the player's team sees the machine: its own always; another
/// team's while its tile is visible, or remembered with that building on
/// it. The snapshot holds every machine for the replay tool, so the fog is
/// the renderer's to honour (Q21).
fn visibility(snap: &Snapshot, player: sim::TeamId, m: &MachineSnapshot) -> Option<TileState> {
    if m.record.team == player {
        return Some(TileState::Visible);
    }
    let team = snap.teams.iter().find(|t| t.id == player)?;
    let (_, mem) = team.tiles.iter().find(|(p, _)| *p == m.record.pos)?;
    match mem.state {
        TileState::Visible => Some(TileState::Visible),
        TileState::Remembered
            if m.record.model != Model::Bot
                && mem.building.as_ref().is_some_and(|b| b.id == m.record.id) =>
        {
            Some(TileState::Remembered)
        }
        _ => None,
    }
}

/// Diff the machines: spawn new, despawn gone, fog and face the rest.
pub fn sync_machines(
    mut commands: Commands,
    driver: NonSend<DriverResource>,
    frame: Res<Frame>,
    interface: Res<Interface>,
    mut colors: ResMut<TeamColors>,
    mut palette: ResMut<Palette>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ents: ResMut<Entities>,
    mut bodies: Query<(&mut Visibility, &mut MeshMaterial3d<StandardMaterial>), With<MachineBody>>,
) {
    let snap = driver.0.drawn();
    let player = driver.0.player;
    let seen: Vec<EntityId> = snap.machines.iter().map(|m| m.record.id).collect();
    for m in &snap.machines {
        let state = visibility(snap, player, m);
        let shown = state.is_some();
        let dimmed = state == Some(TileState::Remembered);
        let id = m.record.id;
        if let Some(view) = ents.machines.get_mut(&id) {
            if let Ok((mut vis, mut mat)) = bodies.get_mut(view.body) {
                // A bot repainted by its program (Q43) wears its new color.
                if m.record.color != view.color_seen {
                    view.live_mat =
                        body_mat(&palette, &interface, &mut colors, &mut materials, player, m);
                    view.color_seen = m.record.color.clone();
                    mat.0 = if dimmed {
                        palette.dim(&mut materials, &view.live_mat)
                    } else {
                        view.live_mat.clone()
                    };
                    view.dimmed = dimmed;
                }
                if view.shown != shown {
                    *vis = if shown {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    view.shown = shown;
                }
                if view.dimmed != dimmed {
                    mat.0 = if dimmed {
                        palette.dim(&mut materials, &view.live_mat)
                    } else {
                        view.live_mat.clone()
                    };
                    view.dimmed = dimmed;
                }
            }
            if m.record.health != view.health_seen {
                view.health_seen = m.record.health;
                view.health_age = 0.0;
            }
            continue;
        }
        let view = spawn_machine(
            &mut commands,
            &frame,
            &interface,
            &mut colors,
            player,
            &mut palette,
            &mut materials,
            &ents,
            m,
            shown,
            dimmed,
        );
        ents.machines.insert(id, view);
    }
    let gone: Vec<EntityId> = ents
        .machines
        .keys()
        .filter(|id| !seen.contains(id))
        .copied()
        .collect();
    for id in gone {
        if let Some(v) = ents.machines.remove(&id) {
            commands.entity(v.body).despawn();
        }
    }
}

/// A machine's body material, its lights glowing in its team's color: a
/// bot's atlas in its `color`, or the neutral one while it has none (Q43,
/// Q45); a printer's and a depot's own neutral art (Q47). A site, which
/// has no lights, is its own translucent material, outlined instead.
fn body_mat(
    palette: &Palette,
    interface: &Interface,
    colors: &mut TeamColors,
    materials: &mut Assets<StandardMaterial>,
    player: sim::TeamId,
    m: &MachineSnapshot,
) -> Handle<StandardMaterial> {
    let (key, base, lights, rough) = match m.record.model {
        Model::Bot => {
            let color = m.record.color.as_ref().and_then(|c| c.as_deref());
            let atlas = color
                .filter(|c| palette.bot_textures.contains_key(*c))
                .unwrap_or(&interface.bodies.neutral)
                .to_string();
            let base = palette.bot_textures[&atlas].clone();
            (
                format!("bot_{atlas}"),
                base,
                palette.bot_lights.clone(),
                0.5,
            )
        }
        Model::Printer => (
            "printer".to_string(),
            palette.printer_texture.clone(),
            palette.printer_lights.clone(),
            0.5,
        ),
        Model::Depot => (
            "depot".to_string(),
            palette.crate_texture.clone(),
            palette.crate_lights.clone(),
            0.9,
        ),
        // A neutral body; its team is its lamp (Q62, Q67).
        Model::Solar | Model::Pylon | Model::Pump | Model::Spout => {
            return palette.neutral_mat.clone();
        }
        Model::Charger => return palette.charger_mat.clone(),
        Model::Aqueduct => return palette.aqueduct_mat.clone(),
        // Q69's four, each in a color of its own, its team its lamp: a
        // landfill's dark liner, a composter's green, an incinerator's
        // brick and a purifier's pale drum.
        Model::Landfill => return palette.landfill_mat.clone(),
        Model::Composter => return palette.composter_mat.clone(),
        Model::Incinerator => return palette.furnace_mat.clone(),
        Model::Purifier => return palette.filter_mat.clone(),
        // A tank's drum is dark, so that its fill shows against it.
        Model::Tank => return palette.tank_mat.clone(),
        Model::Site => return palette.site_mat.clone(),
    };
    let team = m.record.team;
    if let Some(h) = colors.bodies.get(&(team.0, key.clone())) {
        return h.clone();
    }
    let glow = colors.color(interface, player, team);
    let h = materials.add(StandardMaterial {
        base_color_texture: Some(base),
        emissive: glow_of(glow),
        emissive_texture: Some(lights),
        metallic: 0.1,
        perceptual_roughness: rough,
        ..default()
    });
    colors.bodies.insert((team.0, key), h.clone());
    h
}

/// How brightly a team's lights glow: its color, past white so it reads as
/// lit under any light.
fn glow_of(color: Color) -> LinearRgba {
    color.to_linear() * GLOW
}

const GLOW: f32 = 2.0;

/// The team's outline, lens-glass and lit-segment materials, shared by
/// all its machines and recolored in place when the player changes its
/// color.
fn team_mats(
    colors: &mut TeamColors,
    interface: &Interface,
    player: sim::TeamId,
    team: sim::TeamId,
    palette: &Palette,
    materials: &mut Assets<StandardMaterial>,
) -> TeamMats {
    if let Some(m) = colors.mats.get(&team.0) {
        return m.clone();
    }
    let color = colors.color(interface, player, team);
    let glass = match materials.get(&palette.lens_glass_mat) {
        Some(base) => materials.add(tint(base, color)),
        None => palette.lens_glass_mat.clone(),
    };
    let m = TeamMats {
        outline: materials.add(outline_material(color)),
        glass,
        segment: materials.add(segment_material(color)),
        wire: materials.add(wire_material(color, false)),
        wire_off: materials.add(wire_material(color, true)),
    };
    colors.mats.insert(team.0, m.clone());
    m
}

/// A team's wire and a pylon's lines (Q62): its color, flat and opaque, so
/// it is no see-through layer over paint; `off` is the dimmed one for the
/// player's own wire that is part of no grid.
fn wire_material(color: Color, off: bool) -> StandardMaterial {
    let c = color.to_linear();
    let k = if off { 0.3 } else { 1.0 };
    StandardMaterial {
        base_color: LinearRgba::new(c.red * k, c.green * k, c.blue * k, 1.0).into(),
        unlit: true,
        ..default()
    }
}

/// A lit segment: the team's color, glowing like the bot's lights.
fn segment_material(color: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        emissive: glow_of(color),
        ..default()
    }
}

/// Where the number's display sits on a bot's top face, in the art's
/// 64-unit square (`assets/art/bot_face_top.svg`, image up = the bot's
/// front): the bezel's center, and its cell, so the lattice's five cells
/// fill the bezel's forty units (Q46).
const DISPLAY_AT: (f32, f32) = (32.0, 41.0);
const CELL: f32 = 8.0;
/// A segment's thickness, and how much shorter than its cell it is so
/// neighbours do not touch, in art units.
const SEGMENT: (f32, f32) = (2.0, 2.6);

/// A bot's number: the fixed segments on its lid, and which turn of the
/// number they last showed (Q46).
#[derive(Component)]
pub struct BotDigits {
    pub id: u32,
    pub lit: Handle<StandardMaterial>,
    /// One per `digits::lattice()` edge, in its order.
    pub segments: Vec<Entity>,
    pub quarter: Option<u8>,
}

fn spawn_digits(
    parent: &mut bevy::ecs::relationship::RelatedSpawnerCommands<ChildOf>,
    palette: &Palette,
    lit: &Handle<StandardMaterial>,
    id: u32,
) {
    let unit = 2.0 * BOT_HALF / 64.0;
    let (t, short) = SEGMENT;
    let at = Vec3::new(
        (DISPLAY_AT.0 - 32.0) * unit,
        BOT_HALF + 0.003,
        (DISPLAY_AT.1 - 32.0) * unit,
    );
    let mut segments = Vec::new();
    parent
        .spawn((Transform::from_translation(at), Visibility::Inherited))
        .with_children(|display| {
            for ((x0, y0), (x1, y1)) in crate::digits::lattice() {
                // Cells to art units about the display's center; the
                // lattice's y is the bot's front, which is -Z.
                let mid = |a: i32, b: i32, c: f32| ((a + b) as f32 / 2.0 - c) * CELL;
                let x = mid(x0, x1, crate::digits::CENTER.0);
                let y = mid(y0, y1, crate::digits::CENTER.1);
                let (sx, sz) = if y0 == y1 {
                    (CELL - short, t)
                } else {
                    (t, CELL - short)
                };
                segments.push(
                    display
                        .spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.segment_off_mat.clone()),
                            Transform::from_xyz(x * unit, 0.0, -y * unit).with_scale(Vec3::new(
                                sx * unit,
                                0.004,
                                sz * unit,
                            )),
                        ))
                        .id(),
                );
            }
        })
        .insert(BotDigits {
            id,
            lit: lit.clone(),
            segments,
            quarter: None,
        });
}

/// Light each bot's number for the turn that reads upright from the
/// camera: the segments stay where they are on the lid and only switch on
/// and off, as the bot turns or the camera orbits past halfway (Q46).
pub fn light_digits(
    cams: Query<&OrbitCam>,
    palette: Res<Palette>,
    bodies: Query<&Transform, With<MachineBody>>,
    mut displays: Query<(&mut BotDigits, &ChildOf)>,
    mut segments: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let Ok(cam) = cams.single() else { return };
    let lattice = crate::digits::lattice();
    for (mut d, child_of) in &mut displays {
        let Ok(body) = bodies.get(child_of.parent()) else {
            continue;
        };
        let (bot_yaw, _, _) = body.rotation.to_euler(EulerRot::YXZ);
        let quarter = crate::digits::quarter_for(cam.yaw - bot_yaw);
        if d.quarter == Some(quarter) {
            continue;
        }
        d.quarter = Some(quarter);
        let on = crate::digits::lit(&lattice, d.id, quarter);
        for (e, lit_here) in d.segments.iter().zip(on) {
            if let Ok(mut m) = segments.get_mut(*e) {
                m.0 = if lit_here {
                    d.lit.clone()
                } else {
                    palette.segment_off_mat.clone()
                };
            }
        }
    }
}

/// An inverted hull: drawn only from behind and a little larger than the
/// body, so it shows as a rim round the body's silhouette.
fn outline_material(color: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        unlit: true,
        cull_mode: Some(bevy::render::render_resource::Face::Front),
        ..default()
    }
}

/// The outline's thickness, in tiles, round every side of a body.
const OUTLINE: f32 = 0.05;

/// Recolor every team's lights, outline and lens glass after the player
/// changes a color (Q43, Q45).
pub fn recolor_teams(
    driver: NonSend<DriverResource>,
    interface: Res<Interface>,
    palette: Res<Palette>,
    mut colors: ResMut<TeamColors>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !colors.dirty {
        return;
    }
    colors.dirty = false;
    let player = driver.0.player;
    let base = materials.get(&palette.lens_glass_mat).cloned();
    for ((team, _), body) in &colors.bodies {
        let color = colors.color(&interface, player, sim::TeamId(*team));
        if let Some(mut m) = materials.get_mut(body) {
            m.emissive = glow_of(color);
        }
    }
    for (team, m) in &colors.mats {
        let color = colors.color(&interface, player, sim::TeamId(*team));
        if let Some(mut o) = materials.get_mut(&m.outline) {
            o.base_color = color;
        }
        if let (Some(base), Some(mut g)) = (&base, materials.get_mut(&m.glass)) {
            *g = tint(base, color);
        }
        if let Some(mut seg) = materials.get_mut(&m.segment) {
            *seg = segment_material(color);
        }
        if let Some(mut w) = materials.get_mut(&m.wire) {
            *w = wire_material(color, false);
        }
        if let Some(mut w) = materials.get_mut(&m.wire_off) {
            *w = wire_material(color, true);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_machine(
    commands: &mut Commands,
    frame: &Frame,
    interface: &Interface,
    colors: &mut TeamColors,
    player: sim::TeamId,
    palette: &mut Palette,
    materials: &mut Assets<StandardMaterial>,
    ents: &Entities,
    m: &MachineSnapshot,
    shown: bool,
    dimmed: bool,
) -> MachineView {
    let model = m.record.model;
    let team = m.record.team;
    let mesh = match model {
        Model::Bot => palette.bot_cube.clone(),
        Model::Printer => palette.printer_box.clone(),
        Model::Depot => palette.crate_box.clone(),
        // Q62: a panel's foot under its plate, a charger's block, a
        // pylon's mast.
        Model::Solar => palette.panel_foot.clone(),
        Model::Charger => palette.charger_block.clone(),
        Model::Pylon => palette.pylon_mast.clone(),
        // Q67: a pump's low drum, a tank's tall one, a spout's post and
        // an aqueduct's arch.
        Model::Pump => palette.pump_drum.clone(),
        Model::Tank => palette.tank_drum.clone(),
        Model::Spout => palette.spout_post.clone(),
        Model::Aqueduct => palette.aqueduct_arch.clone(),
        // Q69: a landfill's tray, a composter's bin, an incinerator's
        // furnace and stack, and a purifier's drum.
        Model::Landfill => palette.landfill_tray.clone(),
        Model::Composter => palette.composter_bin.clone(),
        Model::Incinerator => palette.incinerator_block.clone(),
        Model::Purifier => palette.purifier_drum.clone(),
        Model::Site => palette.site_cube.clone(),
    };
    let live_mat = body_mat(palette, interface, colors, materials, player, m);
    let TeamMats {
        outline: outline_mat,
        glass: glass_mat,
        segment: segment_mat,
        ..
    } = team_mats(colors, interface, player, team, palette, materials);
    let half = body_half(model);
    let outline_scale = (half + Vec3::splat(OUTLINE)) / half;
    let mat = if dimmed {
        palette.dim(materials, &live_mat)
    } else {
        live_mat.clone()
    };
    let start = frame.tile_xyz(m.record.pos, ents.top(m.record.pos) + body_lift(model));
    // Printers face the default camera (the atlas front is -Z).
    let yaw = if model == Model::Printer { PI } else { 0.0 };
    let mut bar_root = Entity::PLACEHOLDER;
    let mut bar_fill = Entity::PLACEHOLDER;
    let mut mark = Entity::PLACEHOLDER;
    let mut power_mark = Entity::PLACEHOLDER;
    let mut flood_mark = Entity::PLACEHOLDER;
    let mut dry_mark = Entity::PLACEHOLDER;
    let mut clog_mark = Entity::PLACEHOLDER;
    let mut foul_mark = Entity::PLACEHOLDER;
    let mut tank_fill = None;
    let mut spout = None;
    let mut store_fill = None;
    let mut store_heap = None;
    let mut burn = None;
    let mut purifier = None;
    let mut charge_root = Entity::PLACEHOLDER;
    let mut charge_fill = Entity::PLACEHOLDER;
    let mut gauge = None;
    let lamp_mat = segment_mat.clone();
    let mesh_for_outline = mesh.clone();
    let body = commands
        .spawn((
            MachineBody(m.record.id),
            DespawnOnEnter(Screen::Start),
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(start).with_rotation(Quat::from_rotation_y(yaw)),
            if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ))
        .with_children(|parent| {
            match model {
                Model::Bot => {
                    // The lens on the -Z face; cylinders are Y-up, so tip
                    // them along Z.
                    let tip = Quat::from_rotation_x(FRAC_PI_2);
                    parent.spawn((
                        Mesh3d(palette.lens_barrel.clone()),
                        MeshMaterial3d(palette.lens_barrel_mat.clone()),
                        Transform::from_xyz(0.0, LENS_Y, LENS_BARREL_Z).with_rotation(tip),
                    ));
                    parent.spawn((
                        Mesh3d(palette.lens_glass.clone()),
                        MeshMaterial3d(glass_mat),
                        Transform::from_xyz(0.0, LENS_Y, LENS_GLASS_Z).with_rotation(tip),
                    ));
                    spawn_digits(parent, palette, &segment_mat, m.record.id.0);
                }
                Model::Printer => {
                    parent.spawn((
                        Mesh3d(palette.paper_sheet.clone()),
                        MeshMaterial3d(palette.paper_mat.clone()),
                        Transform::from_xyz(0.0, 0.33, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.06)),
                    ));
                }
                Model::Solar => {
                    // A low plate tilted toward the default camera, on a
                    // dark alloy mounting strut, and a lamp at its foot.
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, PANEL_RISE * 0.5, -0.06)
                            .with_scale(Vec3::new(0.11, PANEL_RISE, 0.11)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, PANEL_RISE - 0.025, -0.04)
                            .with_rotation(Quat::from_rotation_x(PANEL_TILT))
                            .with_scale(Vec3::new(0.84, 0.035, 0.66)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.panel_plate.clone()),
                        MeshMaterial3d(palette.panel_mat.clone()),
                        Transform::from_xyz(0.0, PANEL_RISE, -0.04)
                            .with_rotation(Quat::from_rotation_x(PANEL_TILT)),
                    ));
                    // On the slab, in front of the plate's lower edge.
                    spawn_lamp(parent, palette, &lamp_mat, Vec3::new(0.32, 0.01, 0.4));
                }
                Model::Charger => {
                    // Dark machined plinth, top cooling cap, recessed gauge
                    // bezel, live charge gauge and team beacon on top.
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, -0.17, 0.0)
                            .with_scale(Vec3::new(0.65, 0.07, 0.65)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, 0.21, 0.0)
                            .with_scale(Vec3::new(0.52, 0.035, 0.52)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, 0.0, 0.299)
                            .with_scale(Vec3::new(0.24, 0.36, 0.012)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.gauge_bg_mat.clone()),
                        Transform::from_xyz(0.0, 0.0, 0.305).with_scale(Vec3::new(0.2, 0.32, 0.01)),
                    ));
                    gauge = Some(
                        parent
                            .spawn((
                                ChargeFill,
                                Mesh3d(palette.segment.clone()),
                                MeshMaterial3d(palette.gauge_fill_mat.clone()),
                                Transform::from_xyz(0.0, -GAUGE_HALF, 0.312)
                                    .with_scale(Vec3::new(0.14, 0.004, 0.012)),
                            ))
                            .id(),
                    );
                    spawn_lamp(parent, palette, &lamp_mat, Vec3::new(0.0, 0.26, 0.0));
                }
                Model::Pylon => {
                    // Flanged steel footing, cross-arm with twin ceramic
                    // insulators, and a team beacon at the head.
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, -0.41, 0.0)
                            .with_scale(Vec3::new(0.28, 0.08, 0.28)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.neutral_mat.clone()),
                        Transform::from_xyz(0.0, -0.25, 0.0)
                            .with_scale(Vec3::new(0.16, 0.26, 0.16)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, 0.32, 0.0)
                            .with_scale(Vec3::new(0.42, 0.045, 0.055)),
                    ));
                    for side in [-0.18, 0.18] {
                        parent.spawn((
                            Mesh3d(palette.unit_cylinder.clone()),
                            MeshMaterial3d(palette.filter_mat.clone()),
                            Transform::from_xyz(side, 0.36, 0.0)
                                .with_scale(Vec3::new(0.065, 0.075, 0.065)),
                        ));
                    }
                    spawn_lamp(parent, palette, &lamp_mat, Vec3::new(0.0, PYLON_LAMP, 0.0));
                }
                Model::Pump => {
                    // A low flanged drum with a collared riser of water,
                    // a cross valve wheel across the head and a team lamp.
                    let top = body_half(model).y;
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, -top + 0.03, 0.0)
                            .with_scale(Vec3::new(0.64, 0.06, 0.64)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, top + 0.02, 0.0)
                            .with_scale(Vec3::new(0.32, 0.05, 0.32)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.pump_riser.clone()),
                        MeshMaterial3d(palette.pipe_mat.clone()),
                        Transform::from_xyz(0.0, top + 0.11, 0.0),
                    ));
                    for rot in [0.0, FRAC_PI_2] {
                        parent.spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.lens_barrel_mat.clone()),
                            Transform::from_xyz(0.0, top + 0.24, 0.0)
                                .with_rotation(Quat::from_rotation_y(rot))
                                .with_scale(Vec3::new(0.44, 0.04, 0.065)),
                        ));
                    }
                    spawn_lamp(parent, palette, &lamp_mat, Vec3::new(0.0, top + 0.31, 0.0));
                }
                Model::Tank => {
                    // A tall dark graduated drum between heavy flanged caps,
                    // a rising sleeve of water, top hatch and team lamp.
                    for at in [TANK_HALF, TANK_RIM / 2.0 - TANK_HALF] {
                        parent.spawn((
                            Mesh3d(palette.tank_rim.clone()),
                            MeshMaterial3d(palette.neutral_mat.clone()),
                            Transform::from_xyz(0.0, at, 0.0),
                        ));
                    }
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, TANK_HALF + TANK_RIM * 0.55, 0.0)
                            .with_scale(Vec3::new(0.36, 0.035, 0.36)),
                    ));
                    tank_fill = Some(
                        parent
                            .spawn((
                                TankFill,
                                Mesh3d(palette.tank_sleeve.clone()),
                                MeshMaterial3d(palette.pipe_mat.clone()),
                                Transform::from_xyz(0.0, TANK_FILL_MID - TANK_FILL_HALF, 0.0)
                                    .with_scale(Vec3::new(1.0, 0.004, 1.0)),
                            ))
                            .id(),
                    );
                    spawn_lamp(
                        parent,
                        palette,
                        &lamp_mat,
                        Vec3::new(0.0, TANK_HALF + TANK_RIM / 2.0 + 0.06, 0.0),
                    );
                }
                Model::Spout => {
                    // Flanged post with a blue pressure collar, swinging
                    // discharge arm + stream and top team lamp.
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, -SPOUT_POST.y + 0.03, 0.0)
                            .with_scale(Vec3::new(0.34, 0.06, 0.34)),
                    ));
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.pipe_mat.clone()),
                        Transform::from_xyz(0.0, SPOUT_ARM, 0.0)
                            .with_scale(Vec3::new(0.3, 0.1, 0.3)),
                    ));
                    spawn_lamp(
                        parent,
                        palette,
                        &lamp_mat,
                        Vec3::new(0.0, SPOUT_POST.y + 0.05, 0.0),
                    );
                    let mut stream = Entity::PLACEHOLDER;
                    let arm = parent
                        .spawn((
                            SpoutArm,
                            Transform::from_xyz(0.0, SPOUT_ARM, 0.0),
                            Visibility::Hidden,
                        ))
                        .with_children(|arm| {
                            // Out along -Z, which is north until the arm
                            // is turned, from the collar past the edge.
                            let reach = SPOUT_REACH - 0.15;
                            arm.spawn((
                                Mesh3d(palette.segment.clone()),
                                MeshMaterial3d(palette.neutral_mat.clone()),
                                Transform::from_xyz(0.0, 0.0, -0.15 - reach / 2.0)
                                    .with_scale(Vec3::new(0.1, 0.08, reach)),
                            ));
                            arm.spawn((
                                Mesh3d(palette.unit_cylinder.clone()),
                                MeshMaterial3d(palette.trim_dark_mat.clone()),
                                Transform::from_xyz(0.0, -0.02, -SPOUT_REACH + 0.04)
                                    .with_scale(Vec3::new(0.13, 0.09, 0.13)),
                            ));
                            stream = arm
                                .spawn((
                                    SpoutStream,
                                    Mesh3d(palette.segment.clone()),
                                    MeshMaterial3d(palette.pipe_mat.clone()),
                                    Transform::from_xyz(0.0, -0.1, -SPOUT_REACH + 0.04)
                                        .with_scale(Vec3::new(0.07, 0.2, 0.07)),
                                ))
                                .id();
                        })
                        .id();
                    spout = Some((arm, stream));
                }
                Model::Aqueduct => {
                    // Stone-and-steel channel parapets, pier footings, water
                    // along the trough, and a team lamp over it (Q67).
                    for z in [-0.125, 0.125] {
                        parent.spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.trim_dark_mat.clone()),
                            Transform::from_xyz(0.0, AQUEDUCT_DECK.y + 0.025, z)
                                .with_scale(Vec3::new(2.0 * AQUEDUCT_DECK.x, 0.05, 0.04)),
                        ));
                    }
                    for side in [-1.0, 1.0] {
                        parent.spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.trim_dark_mat.clone()),
                            Transform::from_xyz(
                                side * (AQUEDUCT_DECK.x - 0.08),
                                -AQUEDUCT_DECK.y - AQUEDUCT_LEGS + 0.035,
                                0.0,
                            )
                            .with_scale(Vec3::new(0.16, 0.07, 0.3)),
                        ));
                    }
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.pipe_mat.clone()),
                        Transform::from_xyz(0.0, AQUEDUCT_WATER, 0.0).with_scale(Vec3::new(
                            2.0 * AQUEDUCT_DECK.x,
                            0.03,
                            0.18,
                        )),
                    ));
                    spawn_lamp(
                        parent,
                        palette,
                        &lamp_mat,
                        Vec3::new(0.0, AQUEDUCT_LAMP - 0.05, 0.0),
                    );
                }
                Model::Landfill => {
                    // Containment tray, corner bollards, rising waste fill +
                    // textured mound, and corner team lamp (Q69).
                    let inner = 2.0 * (LANDFILL_HALF.x - LANDFILL_WALL) - 0.01;
                    store_fill = Some(
                        parent
                            .spawn((
                                StoreFill,
                                Mesh3d(palette.segment.clone()),
                                MeshMaterial3d(palette.waste_mat.clone()),
                                Transform::from_xyz(0.0, STORE_SPAN_LANDFILL.0, 0.0)
                                    .with_scale(Vec3::new(inner, 0.004, inner)),
                                Visibility::Hidden,
                            ))
                            .id(),
                    );
                    store_heap = Some(
                        parent
                            .spawn((
                                StoreHeap,
                                Mesh3d(palette.waste_heap.clone()),
                                MeshMaterial3d(palette.waste_mat.clone()),
                                Transform::from_xyz(0.0, STORE_SPAN_LANDFILL.0, 0.0)
                                    .with_rotation(Quat::from_rotation_y(m.record.id.0 as f32)),
                                Visibility::Hidden,
                            ))
                            .id(),
                    );
                    let corner = LANDFILL_HALF.x - LANDFILL_WALL / 2.0;
                    for (cx, cz) in [(-corner, -corner), (corner, -corner), (-corner, corner)] {
                        parent.spawn((
                            Mesh3d(palette.unit_cylinder.clone()),
                            MeshMaterial3d(palette.trim_dark_mat.clone()),
                            Transform::from_xyz(cx, LANDFILL_HALF.y + 0.03, cz)
                                .with_scale(Vec3::new(0.07, 0.06, 0.07)),
                        ));
                    }
                    spawn_lamp(
                        parent,
                        palette,
                        &lamp_mat,
                        Vec3::new(corner, LANDFILL_HALF.y + 0.05, corner),
                    );
                }
                Model::Composter => {
                    // Slatted green-steel bin with top reinforcing steel rim,
                    // rising waste fill inside, and corner team lamp (Q69).
                    let inner = 2.0 * (COMPOSTER_HALF.x - 0.045);
                    store_fill = Some(
                        parent
                            .spawn((
                                StoreFill,
                                Mesh3d(palette.segment.clone()),
                                MeshMaterial3d(palette.waste_mat.clone()),
                                Transform::from_xyz(0.0, STORE_SPAN_COMPOSTER.0, 0.0)
                                    .with_scale(Vec3::new(inner, 0.004, inner)),
                                Visibility::Hidden,
                            ))
                            .id(),
                    );
                    let rim_y = COMPOSTER_HALF.y + 0.012;
                    let rim_at = COMPOSTER_HALF.x - 0.025;
                    for side in [-1.0, 1.0] {
                        parent.spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.trim_dark_mat.clone()),
                            Transform::from_xyz(0.0, rim_y, side * rim_at).with_scale(Vec3::new(
                                2.0 * COMPOSTER_HALF.x,
                                0.028,
                                0.045,
                            )),
                        ));
                        parent.spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.trim_dark_mat.clone()),
                            Transform::from_xyz(side * rim_at, rim_y, 0.0).with_scale(Vec3::new(
                                0.045,
                                0.028,
                                2.0 * COMPOSTER_HALF.z,
                            )),
                        ));
                    }
                    let corner = COMPOSTER_HALF.x - COMPOSTER_POST / 2.0;
                    spawn_lamp(
                        parent,
                        palette,
                        &lamp_mat,
                        Vec3::new(corner, COMPOSTER_HALF.y + 0.06, corner),
                    );
                }
                Model::Incinerator => {
                    // Refractory firebrick kiln with cast-iron stack cap,
                    // hearth grate, rising waste fill, animated flames & lamp.
                    let top = INCINERATOR_BLOCK.y;
                    store_fill = Some(
                        parent
                            .spawn((
                                StoreFill,
                                Mesh3d(palette.segment.clone()),
                                MeshMaterial3d(palette.waste_mat.clone()),
                                Transform::from_xyz(0.0, STORE_SPAN_INCINERATOR.0, 0.0).with_scale(
                                    Vec3::new(
                                        2.0 * INCINERATOR_BLOCK.x + 0.024,
                                        0.004,
                                        2.0 * INCINERATOR_BLOCK.z + 0.024,
                                    ),
                                ),
                                Visibility::Hidden,
                            ))
                            .id(),
                    );
                    // Cast-iron chimney cap collar & furnace front door.
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(
                            INCINERATOR_STACK_AT.x,
                            top + INCINERATOR_STACK_RISE - 0.015,
                            INCINERATOR_STACK_AT.y,
                        )
                        .with_scale(Vec3::new(
                            2.0 * INCINERATOR_STACK_HALF + 0.04,
                            0.045,
                            2.0 * INCINERATOR_STACK_HALF + 0.04,
                        )),
                    ));
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, -0.05, INCINERATOR_BLOCK.z + 0.006)
                            .with_scale(Vec3::new(0.24, 0.22, 0.018)),
                    ));
                    let grate = Vec3::new(INCINERATOR_GRATE.x, top, INCINERATOR_GRATE.y);
                    parent.spawn((
                        Mesh3d(palette.segment.clone()),
                        MeshMaterial3d(palette.tank_mat.clone()),
                        Transform::from_translation(grate + 0.01 * Vec3::Y)
                            .with_scale(Vec3::new(0.24, 0.02, 0.24)),
                    ));
                    let mut flames = [Entity::PLACEHOLDER; 2];
                    let stack = Vec3::new(
                        INCINERATOR_STACK_AT.x,
                        top + INCINERATOR_STACK_RISE,
                        INCINERATOR_STACK_AT.y,
                    );
                    let fire = parent
                        .spawn((Burn, Transform::default(), Visibility::Hidden))
                        .with_children(|fire| {
                            fire.spawn((
                                Mesh3d(palette.segment.clone()),
                                MeshMaterial3d(palette.ember_mat.clone()),
                                Transform::from_translation(grate + 0.022 * Vec3::Y)
                                    .with_scale(Vec3::new(0.2, 0.02, 0.2)),
                            ));
                            // The flame's mesh is the tall one on the
                            // stack; the grate's is that at half size.
                            for (i, (at, size, mat)) in [
                                (stack, 1.0, palette.flame_mat.clone()),
                                (grate + 0.03 * Vec3::Y, 0.5, palette.ember_mat.clone()),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let half = FLAME_HALF * size;
                                flames[i] = fire
                                    .spawn((
                                        Flame { foot: at.y, half },
                                        Mesh3d(palette.flame_cone.clone()),
                                        MeshMaterial3d(mat),
                                        Transform::from_xyz(at.x, at.y + half, at.z)
                                            .with_scale(Vec3::splat(size)),
                                    ))
                                    .id();
                            }
                        })
                        .id();
                    burn = Some((fire, flames));
                    spawn_lamp(
                        parent,
                        palette,
                        &lamp_mat,
                        Vec3::new(-0.18, top + 0.05, 0.18),
                    );
                }
                Model::Purifier => {
                    // Ceramic filtration drum with bolted steel clamp band,
                    // base flange, top filter dome cap, team lamp & pipes.
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::from_xyz(0.0, -PURIFIER_HALF + 0.025, 0.0).with_scale(
                            Vec3::new(
                                2.0 * PURIFIER_RADIUS + 0.08,
                                0.05,
                                2.0 * PURIFIER_RADIUS + 0.08,
                            ),
                        ),
                    ));
                    parent.spawn((
                        Mesh3d(palette.unit_cylinder.clone()),
                        MeshMaterial3d(palette.neutral_mat.clone()),
                        Transform::from_xyz(0.0, PURIFIER_HALF + 0.02, 0.0).with_scale(Vec3::new(
                            2.0 * PURIFIER_RADIUS - 0.04,
                            0.04,
                            2.0 * PURIFIER_RADIUS - 0.04,
                        )),
                    ));
                    parent.spawn((
                        Mesh3d(palette.purifier_band.clone()),
                        MeshMaterial3d(palette.trim_dark_mat.clone()),
                        Transform::default(),
                    ));
                    spawn_lamp(
                        parent,
                        palette,
                        &lamp_mat,
                        Vec3::new(0.0, PURIFIER_HALF + 0.075, 0.0),
                    );
                    // Built passing north, which is -Z: cones point up
                    // as they are made, so each is tipped to point there.
                    let north = Quat::from_rotation_x(-FRAC_PI_2);
                    let pipe = PURIFIER_PIPE;
                    purifier = Some(
                        parent
                            .spawn((PurifierArm, Transform::default(), Visibility::Hidden))
                            .with_children(|arm| {
                                arm.spawn((
                                    Mesh3d(palette.segment.clone()),
                                    MeshMaterial3d(palette.pipe_mat.clone()),
                                    Transform::from_xyz(0.0, 0.0, -PURIFIER_RADIUS - pipe / 2.0)
                                        .with_scale(Vec3::new(0.1, 0.1, pipe)),
                                ));
                                arm.spawn((
                                    Mesh3d(palette.purifier_head.clone()),
                                    MeshMaterial3d(palette.pipe_mat.clone()),
                                    Transform::from_xyz(
                                        0.0,
                                        0.0,
                                        -PURIFIER_RADIUS - pipe - PURIFIER_HEAD.y / 2.0,
                                    )
                                    .with_rotation(north),
                                ));
                                arm.spawn((
                                    Mesh3d(palette.purifier_funnel.clone()),
                                    MeshMaterial3d(palette.waste_mat.clone()),
                                    Transform::from_xyz(
                                        0.0,
                                        0.0,
                                        PURIFIER_RADIUS + PURIFIER_FUNNEL.y / 2.0,
                                    )
                                    .with_rotation(north),
                                ));
                            })
                            .id(),
                    );
                }
                Model::Depot => {
                    // Four corner steel bumper lugs grounding the cargo bay.
                    let c = body_half(Model::Depot).x - 0.03;
                    for (x, z) in [(-c, -c), (c, -c), (-c, c), (c, c)] {
                        parent.spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.trim_dark_mat.clone()),
                            Transform::from_xyz(x, 0.02, z).with_scale(Vec3::new(0.08, 0.34, 0.08)),
                        ));
                    }
                }
                Model::Site => {
                    // Four vertical alloy scaffold posts framing the blueprint core.
                    let c = body_half(Model::Site).x - 0.025;
                    let h = 2.0 * body_half(Model::Site).y;
                    for (x, z) in [(-c, -c), (c, -c), (-c, c), (c, c)] {
                        parent.spawn((
                            Mesh3d(palette.segment.clone()),
                            MeshMaterial3d(palette.trim_dark_mat.clone()),
                            Transform::from_xyz(x, 0.0, z).with_scale(Vec3::new(0.055, h, 0.055)),
                        ));
                    }
                }
            }
            // A site's team is its outline (Q43): the body's own mesh, a
            // little larger. Every other machine's is its lights (Q45, Q47).
            if model == Model::Site {
                parent.spawn((
                    Mesh3d(mesh_for_outline),
                    MeshMaterial3d(outline_mat),
                    Transform::from_scale(outline_scale),
                ));
            }
            mark = parent
                .spawn((
                    FaultMark,
                    BillboardBar,
                    Mesh3d(palette.scribble_quad.clone()),
                    MeshMaterial3d(palette.scribble_mats[0].clone()),
                    Transform::from_xyz(0.0, bar_height(model) + 0.55, 0.0),
                    Visibility::Hidden,
                ))
                .id();
            // The power mark (Q62), beside where the fault mark shows.
            power_mark = parent
                .spawn((
                    PowerMark,
                    BillboardBar,
                    Mesh3d(palette.power_quad.clone()),
                    MeshMaterial3d(palette.bolt_mat.clone()),
                    Transform::from_xyz(0.0, bar_height(model) + 0.3, 0.0),
                    Visibility::Hidden,
                ))
                .id();
            // The flooded mark (Q65), beside the power mark: its quad is
            // set off to one side, and the two face the camera together.
            flood_mark = parent
                .spawn((
                    FloodMark,
                    BillboardBar,
                    Mesh3d(palette.flood_quad.clone()),
                    MeshMaterial3d(palette.flood_mat.clone()),
                    Transform::from_xyz(0.0, bar_height(model) + 0.3, 0.0),
                    Visibility::Hidden,
                ))
                .id();
            // The dry mark (Q67), on the power mark's other side: all
            // three face the camera together.
            dry_mark = parent
                .spawn((
                    DryMark,
                    BillboardBar,
                    Mesh3d(palette.dry_quad.clone()),
                    MeshMaterial3d(palette.dry_mat.clone()),
                    Transform::from_xyz(0.0, bar_height(model) + 0.3, 0.0),
                    Visibility::Hidden,
                ))
                .id();
            // The clogged mark and the fouled mark (Q69), in a row of
            // their own over those three: all five face the camera
            // together from the one place.
            clog_mark = parent
                .spawn((
                    ClogMark,
                    BillboardBar,
                    Mesh3d(palette.clog_quad.clone()),
                    MeshMaterial3d(palette.clog_mat.clone()),
                    Transform::from_xyz(0.0, bar_height(model) + 0.3, 0.0),
                    Visibility::Hidden,
                ))
                .id();
            foul_mark = parent
                .spawn((
                    FoulMark,
                    BillboardBar,
                    Mesh3d(palette.foul_quad.clone()),
                    MeshMaterial3d(palette.foul_mat.clone()),
                    Transform::from_xyz(0.0, bar_height(model) + 0.3, 0.0),
                    Visibility::Hidden,
                ))
                .id();
            // The charge bar, under the health bar (Q62).
            charge_root = parent
                .spawn((
                    ChargeBar,
                    BillboardBar,
                    Transform::from_xyz(0.0, bar_height(model) - 0.15, 0.0),
                    Visibility::Hidden,
                ))
                .with_children(|bar| {
                    bar.spawn((
                        Mesh3d(palette.bar.clone()),
                        MeshMaterial3d(palette.bar_bg_mat.clone()),
                        Transform::default().with_scale(Vec3::new(0.8, 0.7, 1.0)),
                    ));
                    charge_fill = bar
                        .spawn((
                            ChargeFill,
                            Mesh3d(palette.bar.clone()),
                            MeshMaterial3d(palette.charge_fill_mat.clone()),
                            Transform::from_xyz(0.0, 0.0, 0.0105)
                                .with_scale(Vec3::new(0.8, 0.5, 1.0)),
                        ))
                        .id();
                })
                .id();
            bar_root = parent
                .spawn((
                    BillboardBar,
                    Transform::from_xyz(0.0, bar_height(model), 0.0),
                    Visibility::Hidden,
                ))
                .with_children(|bar| {
                    bar.spawn((
                        Mesh3d(palette.bar.clone()),
                        MeshMaterial3d(palette.bar_bg_mat.clone()),
                        Transform::default().with_scale(Vec3::new(0.8, 0.7, 1.0)),
                    ));
                    bar_fill = bar
                        .spawn((
                            Mesh3d(palette.bar.clone()),
                            MeshMaterial3d(palette.bar_fill_mat.clone()),
                            Transform::from_xyz(0.0, 0.0, 0.0105)
                                .with_scale(Vec3::new(0.8, 0.5, 1.0)),
                        ))
                        .id();
                })
                .id();
        })
        .id();
    MachineView {
        body,
        model,
        live_mat,
        dimmed,
        shown,
        health_seen: m.record.health,
        health_age: f32::MAX,
        bar_root,
        bar_fill,
        mark,
        power_mark,
        flood_mark,
        dry_mark,
        clog_mark,
        foul_mark,
        charge_root,
        charge_fill,
        gauge,
        tank_fill,
        spout,
        store_fill,
        store_heap,
        burn,
        purifier,
        yaw,
        yaw_prev: yaw,
        heading: None,
        color_seen: m.record.color.clone(),
    }
}

/// Half the height a charger's gauge fills to.
const GAUGE_HALF: f32 = 0.14;

/// The stretch of a tank's drum its fill rises through, between its foot,
/// which stands inside the drum's end, and its lid, which stands half
/// over it: half its height, and where its middle is.
const TANK_FILL_HALF: f32 = TANK_HALF - 0.75 * TANK_RIM;
const TANK_FILL_MID: f32 = 0.25 * TANK_RIM;

/// How far from its post's centre a spout's arm ends: just over the edge
/// of the tile it pours onto.
const SPOUT_REACH: f32 = 0.6;

/// Where a building's fill of waste rises from and to, about its body's
/// centre (Q69): in a landfill's tray from its floor to just under its
/// brim, in a composter's bin from its floor to under its top slat's
/// edge, and round an incinerator's furnace from its foot to under its
/// top. None for a model that does not show how full it is.
const STORE_SPAN_LANDFILL: (f32, f32) = (LANDFILL_FLOOR - LANDFILL_HALF.y, LANDFILL_HALF.y - 0.015);
const STORE_SPAN_COMPOSTER: (f32, f32) =
    (COMPOSTER_FLOOR - COMPOSTER_HALF.y, COMPOSTER_HALF.y - 0.03);
const STORE_SPAN_INCINERATOR: (f32, f32) = (0.02 - INCINERATOR_BLOCK.y, INCINERATOR_BLOCK.y - 0.06);

fn store_span(model: Model) -> Option<(f32, f32)> {
    match model {
        Model::Landfill => Some(STORE_SPAN_LANDFILL),
        Model::Composter => Some(STORE_SPAN_COMPOSTER),
        Model::Incinerator => Some(STORE_SPAN_INCINERATOR),
        _ => None,
    }
}

/// Where on an incinerator's top its grate lies, across from its stack;
/// and how far a purifier's outlet pipe runs from its drum before its
/// point, which ends just over the edge of the tile it passes water to,
/// as a spout's arm does.
const INCINERATOR_GRATE: Vec2 = Vec2::new(0.11, 0.11);
const PURIFIER_PIPE: f32 = 0.2;

/// The turn about Y that points a part built toward north, which is -Z,
/// the way `dir` is; east is +X.
fn turned(dir: sim::map::Dir) -> Quat {
    Quat::from_rotation_y(match dir {
        sim::map::Dir::N => 0.0,
        sim::map::Dir::E => -FRAC_PI_2,
        sim::map::Dir::S => PI,
        sim::map::Dir::W => FRAC_PI_2,
    })
}

/// A small team-colored beacon set in a dark machined collar, on a
/// panel, a charger, a pylon or any other building with a lamp.
fn spawn_lamp(
    parent: &mut bevy::ecs::relationship::RelatedSpawnerCommands<ChildOf>,
    palette: &Palette,
    lit: &Handle<StandardMaterial>,
    at: Vec3,
) {
    parent.spawn((
        Mesh3d(palette.unit_cylinder.clone()),
        MeshMaterial3d(palette.trim_dark_mat.clone()),
        Transform::from_translation(at - Vec3::Y * 0.03).with_scale(Vec3::new(0.145, 0.045, 0.145)),
    ));
    parent.spawn((
        Mesh3d(palette.unit_cylinder.clone()),
        MeshMaterial3d(lit.clone()),
        Transform::from_translation(at + Vec3::Y * 0.01).with_scale(Vec3::new(0.105, 0.075, 0.105)),
    ));
}

/// The power mark (`docs/07`, Power; Q62): over a flat bot, and over a
/// dark building, while the snapshot says so. Lights are not dimmed, so
/// friend and foe still read at a glance.
pub fn power_marks(
    driver: NonSend<DriverResource>,
    ents: Res<Entities>,
    mut marks: Query<&mut Visibility, With<PowerMark>>,
    mut floods: Query<&mut Visibility, (With<FloodMark>, Without<PowerMark>)>,
    mut dries: Query<&mut Visibility, (With<DryMark>, Without<PowerMark>, Without<FloodMark>)>,
) {
    let snap = driver.0.drawn();
    for m in &snap.machines {
        let Some(view) = ents.machines.get(&m.record.id) else {
            continue;
        };
        // The dry mark (Q67), while the snapshot says so: a building the
        // last network step left dry, and never a site.
        if let Ok(mut vis) = dries.get_mut(view.dry_mark) {
            let want = if water::dry(&m.record) && view.shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if *vis != want {
                *vis = want;
            }
        }
        // The flooded mark (Q65), while the snapshot says so: a bot, a
        // building or a site.
        if let Ok(mut vis) = floods.get_mut(view.flood_mark) {
            let want = if m.record.flooded && view.shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if *vis != want {
                *vis = want;
            }
        }
        let Ok(mut vis) = marks.get_mut(view.power_mark) else {
            continue;
        };
        let out = m.record.flat == Some(true)
            || (m.record.powered == Some(false) && m.record.model != Model::Site);
        let want = if out && view.shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
    }
}

/// A selected or hovered machine with a battery shows its charge as a
/// second bar under its health (Q62), and a charger's gauge fills with its
/// charge whether it is looked at or not.
pub fn charge_bars(
    state: Res<ViewState>,
    driver: NonSend<DriverResource>,
    tuning: Res<Tuning>,
    ents: Res<Entities>,
    mut roots: Query<&mut Visibility, With<ChargeBar>>,
    mut fills: Query<&mut Transform, With<ChargeFill>>,
) {
    let snap = driver.0.drawn();
    for m in &snap.machines {
        let Some(view) = ents.machines.get(&m.record.id) else {
            continue;
        };
        let frac = tuning.charge_fraction(m);
        let looked_at = state.selected == Some(m.record.id) || state.hover == Some(m.record.pos);
        let show = view.shown && looked_at && frac.is_some();
        if let Ok(mut v) = roots.get_mut(view.charge_root) {
            let want = if show {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if *v != want {
                *v = want;
            }
        }
        let Some(frac) = frac else { continue };
        if show && let Ok(mut t) = fills.get_mut(view.charge_fill) {
            let shown = frac.max(0.02);
            t.scale = Vec3::new(shown * 0.8, 0.5, 1.0);
            t.translation.x = -(0.9 * 0.8 * (1.0 - shown)) / 2.0;
        }
        if let Some(g) = view.gauge
            && let Ok(mut t) = fills.get_mut(g)
        {
            // Filling from the bottom: the bar's height, and its centre.
            t.scale.y = (2.0 * GAUGE_HALF * frac).max(0.004);
            t.translation.y = -GAUGE_HALF + GAUGE_HALF * frac;
        }
    }
}

/// A tank shows how full it is and a spout which way it pours (`docs/07`;
/// Q67), whether looked at or not: the tank's sleeve of water rises from
/// its foot with its `water` against its model's `tank`, and the spout's
/// arm swings out over the tile it is `pouring` onto, water falling from
/// its end to that tile's ground, and is away while the spout is shut.
pub fn water_looks(
    driver: NonSend<DriverResource>,
    tuning: Res<Tuning>,
    ents: Res<Entities>,
    mut fills: Query<&mut Transform, With<TankFill>>,
    mut arms: Query<(&mut Transform, &mut Visibility), (With<SpoutArm>, Without<TankFill>)>,
    mut streams: Query<&mut Transform, (With<SpoutStream>, Without<SpoutArm>, Without<TankFill>)>,
) {
    let snap = driver.0.drawn();
    for m in &snap.machines {
        let Some(view) = ents.machines.get(&m.record.id) else {
            continue;
        };
        if let Some(fill) = view.tank_fill
            && let Ok(mut t) = fills.get_mut(fill)
        {
            let full = water::fill(m.record.water, tuning.tank_of(m.record.model).unwrap_or(0));
            // Rising from the foot: the sleeve's height, and its centre.
            let (height, centre) = (
                (2.0 * TANK_FILL_HALF * full).max(0.004),
                TANK_FILL_MID - TANK_FILL_HALF + TANK_FILL_HALF * full,
            );
            if t.scale.y != height {
                t.scale.y = height;
                t.translation.y = centre;
            }
        }
        let Some((arm, stream)) = view.spout else {
            continue;
        };
        let Ok((mut t, mut vis)) = arms.get_mut(arm) else {
            continue;
        };
        let pouring = m.record.pouring.flatten();
        let want = if pouring.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
        let Some(dir) = pouring else { continue };
        let turn = turned(dir);
        if t.rotation != turn {
            t.rotation = turn;
        }
        // The water falls from the arm to the ground of the tile it
        // pours onto, at whatever height that is.
        let from = ents.top(m.record.pos) + body_lift(Model::Spout) + SPOUT_ARM;
        let to = ents.top(dir.of(m.record.pos)) + SLAB_HALF;
        let fall = (from - to).max(0.04);
        if let Ok(mut s) = streams.get_mut(stream)
            && s.scale.y != fall
        {
            s.scale.y = fall;
            s.translation.y = -fall / 2.0;
        }
    }
}

/// Waste on the machines (`docs/07`; Q69), whether looked at or not: the
/// clogged mark and the fouled mark while the snapshot says so; the fill
/// of a landfill, a composter and an incinerator, risen to the waste in
/// its store against its model's capacity, with the heap on a landfill's;
/// an incinerator's fire, flickering, in any tick its store holds what
/// it burns; and a purifier's pipes, turned the way it passes water and
/// away while it passes none.
pub fn waste_looks(
    time: Res<Time>,
    driver: NonSend<DriverResource>,
    tuning: Res<Tuning>,
    ents: Res<Entities>,
    mut shown: Query<
        &mut Visibility,
        Or<(
            With<ClogMark>,
            With<FoulMark>,
            With<StoreFill>,
            With<StoreHeap>,
            With<Burn>,
            With<PurifierArm>,
        )>,
    >,
    mut placed: Query<
        (&mut Transform, Option<&Flame>),
        Or<(
            With<StoreFill>,
            With<StoreHeap>,
            With<Flame>,
            With<PurifierArm>,
        )>,
    >,
) {
    let snap = driver.0.drawn();
    let now = time.elapsed_secs();
    let mut show = |e: Entity, on: bool| {
        if let Ok(mut vis) = shown.get_mut(e) {
            let want = if on {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
            if *vis != want {
                *vis = want;
            }
        }
    };
    for m in &snap.machines {
        let Some(view) = ents.machines.get(&m.record.id) else {
            continue;
        };
        let r = &m.record;
        show(view.clog_mark, waste::clogged(r) && view.shown);
        show(view.foul_mark, waste::fouled(r) && view.shown);
        if let (Some(fill), Some((foot, brim))) = (view.store_fill, store_span(r.model)) {
            // An empty one shows its bare floor, and no sliver of waste.
            let full = tuning.waste_fraction(r);
            let (height, middle) = waste::rise(foot, brim, full);
            show(fill, full > 0.0);
            if let Ok((mut t, _)) = placed.get_mut(fill)
                && t.scale.y != height
            {
                t.scale.y = height;
                t.translation.y = middle;
            }
            // A landfill's heap stands on its fill, and is not there
            // while it holds nothing.
            if let Some(heap) = view.store_heap {
                let mound = waste::mound(full);
                show(heap, mound.is_some());
                if let (Some(mound), Ok((mut t, _))) = (mound, placed.get_mut(heap)) {
                    let scale = Vec3::new(mound.radius, mound.height, mound.radius);
                    if t.scale != scale {
                        t.scale = scale;
                        t.translation.y = foot + height - 0.002;
                    }
                }
            }
        }
        if let Some((fire, flames)) = view.burn {
            // The fire follows the record's `burning` (Q70).
            let burning = waste::burning(r);
            show(fire, burning);
            if burning {
                // Each flame stretches and thins by turns, standing on
                // its foot, and no two incinerators in step.
                for (i, flame) in flames.into_iter().enumerate() {
                    let Ok((mut t, Some(Flame { foot, half }))) = placed.get_mut(flame) else {
                        continue;
                    };
                    let beat = now * 11.0 + r.id.0 as f32 * 1.7 + i as f32 * 2.3;
                    let stretch = 1.0 + 0.22 * beat.sin() + 0.1 * (beat * 2.7).sin();
                    let size = half / FLAME_HALF;
                    t.scale = Vec3::new(size * (1.15 - 0.15 * stretch), size * stretch, size);
                    t.translation.y = foot + half * stretch;
                }
            }
        }
        if let Some(arm) = view.purifier {
            let passing = r.pouring.flatten();
            show(arm, passing.is_some());
            if let (Some(dir), Ok((mut t, _))) = (passing, placed.get_mut(arm)) {
                let turn = turned(dir);
                if t.rotation != turn {
                    t.rotation = turn;
                }
            }
        }
    }
}

/// A pylon's lines (`docs/07`, Pylons; Q62): from the head of each pylon
/// the map draws to the head of every pylon, and the top of every other
/// building, of its team within its span that the map also draws, in its
/// team's color, above the bots that pass under them. Rebuilt when the
/// pairs change.
#[allow(clippy::too_many_arguments)]
pub fn pylon_lines(
    mut commands: Commands,
    driver: NonSend<DriverResource>,
    frame: Res<Frame>,
    interface: Res<Interface>,
    tuning: Res<Tuning>,
    palette: Res<Palette>,
    mut colors: ResMut<TeamColors>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ents: ResMut<Entities>,
) {
    let stamp = driver.0.drawn_stamp();
    if ents.lines_tick == Some(stamp) {
        return;
    }
    ents.lines_tick = Some(stamp);
    let snap = driver.0.drawn();
    let player = driver.0.player;
    let shown: Vec<(sim::TeamId, Model, TilePos)> = snap
        .machines
        .iter()
        .filter(|m| m.record.model != Model::Bot && visibility(snap, player, m).is_some())
        .map(|m| (m.record.team, m.record.model, m.record.pos))
        .collect();
    let pairs = power::pylon_pairs(&shown, tuning.span);
    // An aqueduct's joins (Q67), drawn as a pylon's lines are, in water's
    // color and a little thicker, from the water in its trough.
    let joins = water::aqueduct_pairs(&shown, tuning.aqueduct_span);
    if pairs == ents.lines_seen && joins == ents.joins_seen {
        return;
    }
    let models: HashMap<TilePos, Model> = shown.iter().map(|(_, m, p)| (*p, *m)).collect();
    let tie = |p: TilePos, of_water: bool| {
        let model = models.get(&p).copied().unwrap_or(Model::Pylon);
        let height = if of_water {
            water_tie_height(model)
        } else {
            tie_height(model)
        };
        frame.tile_xyz(p, ents.top(p) + height)
    };
    // Each line's ends, its material's team or none for water's, and its
    // thickness.
    let lines: Vec<(Vec3, Vec3, Option<sim::TeamId>, f32)> = pairs
        .iter()
        .map(|(team, a, b)| (tie(*a, false), tie(*b, false), Some(*team), 0.03))
        .chain(
            joins
                .iter()
                .map(|(_, a, b)| (tie(*a, true), tie(*b, true), None, 0.045)),
        )
        .collect();
    for e in std::mem::take(&mut ents.lines) {
        commands.entity(e).despawn();
    }
    for (from, to, team, thick) in lines {
        let mat = match team {
            Some(team) => {
                team_mats(
                    &mut colors,
                    &interface,
                    player,
                    team,
                    &palette,
                    &mut materials,
                )
                .wire
            }
            None => palette.pipe_mat.clone(),
        };
        let along = to - from;
        let length = along.length();
        if length <= f32::EPSILON {
            continue;
        }
        // The unit cube, stretched from one end to the other.
        let e = commands
            .spawn((
                DespawnOnEnter(Screen::Start),
                Mesh3d(palette.segment.clone()),
                MeshMaterial3d(mat),
                Transform::from_translation((from + to) / 2.0)
                    .with_rotation(Quat::from_rotation_arc(Vec3::X, along / length))
                    .with_scale(Vec3::new(length, thick, thick)),
            ))
            .id();
        ents.lines.push(e);
    }
    ents.lines_seen = pairs;
    ents.joins_seen = joins;
}

/// The fault mark shows for `fault_mark_ticks` after the record's tick
/// (`docs/07`, Q34), cycling its frames.
pub fn fault_marks(
    time: Res<Time>,
    driver: NonSend<DriverResource>,
    interface: Res<Interface>,
    palette: Res<Palette>,
    ents: Res<Entities>,
    mut marks: Query<(&mut Visibility, &mut MeshMaterial3d<StandardMaterial>), With<FaultMark>>,
) {
    let snap = driver.0.drawn();
    let frame = ((time.elapsed_secs() * 4.0) as usize) % palette.scribble_mats.len();
    for m in &snap.machines {
        let Some(view) = ents.machines.get(&m.record.id) else {
            continue;
        };
        let Ok((mut vis, mut mat)) = marks.get_mut(view.mark) else {
            continue;
        };
        let fresh = m
            .fault
            .as_ref()
            .is_some_and(|f| snap.tick.saturating_sub(f.tick) < interface.faults.fault_mark_ticks);
        *vis = if fresh && view.shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if fresh && mat.0 != palette.scribble_mats[frame] {
            mat.0 = palette.scribble_mats[frame].clone();
        }
    }
}

/// Draw each machine where the fraction of the tick elapsed has it (Q6):
/// a building on its tile, and a bot on the move, the fall or the bonk the
/// two snapshots either side of the tick show it in (`docs/03`, Moving;
/// [`crate::motion`]), so that a move is seen over the whole of its ticks.
/// It turns the shortest way round in the tick its move begins and holds
/// its heading otherwise.
pub fn interpolate(
    driver: NonSend<DriverResource>,
    frame: Res<Frame>,
    tuning: Res<Tuning>,
    mut ents: ResMut<Entities>,
    mut bodies: Query<&mut Transform, With<MachineBody>>,
) {
    // What the map draws: the fork's snapshots while one is open, moving
    // at its run's speed.
    let shown = driver.0.shown();
    let f = shown.fraction(driver.0.shown_speed());
    let before = shown.prev.iter().flat_map(|s| &s.machines);
    let prev: HashMap<EntityId, Pose> =
        before.clone().map(|m| (m.record.id, Pose::of(m))).collect();
    // The bonks in progress as the tick began, by the bot each was on: the
    // tile of the bot that bonked, and the tile it bonked onto.
    let bonks: HashMap<EntityId, (TilePos, TilePos)> = before
        .filter_map(|m| {
            let a = m.moving.as_ref()?;
            Some((a.bonk?, (m.record.pos, a.to)))
        })
        .collect();
    for m in &shown.cur.machines {
        let id = m.record.id;
        let Some(view) = ents.machines.get(&id) else {
            continue;
        };
        let Ok(mut t) = bodies.get_mut(view.body) else {
            continue;
        };
        let (cur, was) = (Pose::of(m), prev.get(&id).copied());
        let hit =
            was.is_some_and(|was| motion::shoved(bonks.get(&id).copied(), was, cur, m.record.pace));
        let leg = motion::leg(was, cur, hit);
        let (a, b) = leg.tiles();
        let spot = leg.spot(
            f,
            standing_top(&ents, a, b),
            standing_top(&ents, b, a),
            tuning.drop,
            body_half(view.model).x,
        );
        let (from, to) = (frame.tile_xyz(a, 0.0), frame.tile_xyz(b, 0.0));
        let mut at = from.lerp(to, spot.along);
        at.y = spot.top + spot.hop + body_lift(view.model);
        t.translation = at;
        // Face the move as it begins, not as it lands. A body at rest, and
        // one a bonk shoved, keeps the heading it had; reading it changes
        // nothing, so the view is marked changed only on a turn.
        let heading = leg.heading();
        if view.heading != heading
            && let Some(view) = ents.machines.get_mut(&id)
        {
            if heading.is_some() {
                let d = to - from;
                view.yaw_prev = view.yaw;
                // The face is on -Z; lead with it.
                view.yaw = (-d.x).atan2(-d.z);
            }
            view.heading = heading;
        }
        let Some(view) = ents.machines.get(&id) else {
            continue;
        };
        // Turn only in the tick the move began: the heading changes only
        // then, so a machine standing still after a turn, or still on a
        // long move, would otherwise replay that turn every tick.
        let yaw = Quat::from_rotation_y(view.yaw);
        let facing = if leg.begins() {
            Quat::from_rotation_y(view.yaw_prev).slerp(yaw, f)
        } else {
            yaw
        };
        // A shoved bot rocks back from the way it was sent.
        let back = (to - from).cross(Vec3::Y).normalize_or_zero();
        t.rotation = if spot.tilt != 0.0 && back != Vec3::ZERO {
            Quat::from_axis_angle(back, spot.tilt) * facing
        } else {
            facing
        };
    }
}

/// The top of tile `p` for a body moving between it and `other`: as the
/// player knows it, or, where they have never seen it, the other tile's —
/// a bot leaving into the unknown neither climbs nor falls toward a guess.
fn standing_top(ents: &Entities, p: TilePos, other: TilePos) -> f32 {
    let known = |p: TilePos| {
        ents.tiles
            .get(&p)
            .is_some_and(|t| t.look.state != TileState::Unknown)
    };
    if known(p) || !known(other) {
        ents.top(p)
    } else {
        ents.top(other)
    }
}

/// Health bars show for a few seconds after any change, the fill the
/// fraction of the model's full health.
pub fn health_bars(
    time: Res<Time>,
    driver: NonSend<DriverResource>,
    tuning: Res<Tuning>,
    mut ents: ResMut<Entities>,
    mut roots: Query<&mut Visibility, With<BillboardBar>>,
    mut fills: Query<&mut Transform, Without<BillboardBar>>,
) {
    let dt = time.delta_secs();
    let snap = driver.0.drawn();
    for m in &snap.machines {
        let Some(view) = ents.machines.get_mut(&m.record.id) else {
            continue;
        };
        view.health_age = (view.health_age + dt).min(f32::MAX);
        let show = view.shown && view.health_age < 4.0;
        if let Ok(mut v) = roots.get_mut(view.bar_root) {
            *v = if show {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
        if show && let Ok(mut t) = fills.get_mut(view.bar_fill) {
            let frac = tuning.fraction(m).max(0.02);
            t.scale = Vec3::new(frac * 0.8, 0.5, 1.0);
            t.translation.x = -(0.9 * 0.8 * (1.0 - frac)) / 2.0;
        }
    }
}

/// Bars face the camera: world rotation = parent * local, so local is the
/// parent's inverse times the camera's.
pub fn billboard_bars(
    cams: Query<&Transform, (With<Camera3d>, Without<BillboardBar>)>,
    parents: Query<&Transform, (Without<BillboardBar>, Without<Camera3d>)>,
    mut bars: Query<(&mut Transform, Option<&ChildOf>), With<BillboardBar>>,
) {
    let Ok(cam) = cams.single() else { return };
    for (mut bar, child_of) in &mut bars {
        let parent_rotation = child_of
            .and_then(|c| parents.get(c.parent()).ok())
            .map(|t| t.rotation)
            .unwrap_or(Quat::IDENTITY);
        bar.rotation = parent_rotation.inverse() * cam.rotation;
    }
}

/// The hover and selection markers ride their tiles, on the tile's face
/// above any paint (`+0.005`) or plan (`+0.01`), so neither hides them and
/// they do not fight the slab's top.
pub fn markers(
    state: Res<ViewState>,
    driver: NonSend<DriverResource>,
    frame: Res<Frame>,
    ents: Res<Entities>,
    mut palette: ResMut<Palette>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut hover: Query<
        (&mut Transform, &mut Visibility, &mut Mesh3d),
        (With<HoverMarker>, Without<SelectMarker>),
    >,
    mut select: Query<
        (&mut Transform, &mut Visibility, &mut Mesh3d),
        (With<SelectMarker>, Without<HoverMarker>),
    >,
) {
    // Each lies as the ground of its tile does (Q71), in a mesh of its
    // own on every lie as on level ground.
    let mut lay = |layer: Drape, p: TilePos, mesh: &mut Mesh3d| {
        let flat = match layer {
            Drape::Hover => palette.hover_quad.clone(),
            _ => palette.select_quad.clone(),
        };
        let want = palette.lay(&mut meshes, layer, lie_at(&ents, p), &flat);
        if mesh.0 != want {
            mesh.0 = want;
        }
    };
    if let Ok((mut t, mut v, mut mesh)) = hover.single_mut() {
        match state.hover {
            Some(p) => {
                t.translation = frame.tile_xyz(p, surface_at(&ents, p) + MARK_HALF + 0.04);
                lay(Drape::Hover, p, &mut mesh);
                *v = Visibility::Inherited;
            }
            None => *v = Visibility::Hidden,
        }
    }
    if let Ok((mut t, mut v, mut mesh)) = select.single_mut() {
        let at = state
            .selected
            .and_then(|id| machine(driver.0.drawn(), id))
            .map(|m| m.record.pos);
        match at {
            Some(p) => {
                t.translation = frame.tile_xyz(p, surface_at(&ents, p) + MARK_HALF + 0.045);
                lay(Drape::Select, p, &mut mesh);
                *v = Visibility::Inherited;
            }
            None => *v = Visibility::Hidden,
        }
    }
}

/// A ring for every sound the player's team heard this tick, growing and
/// fading out.
pub fn sounds(
    mut commands: Commands,
    time: Res<Time>,
    driver: NonSend<DriverResource>,
    frame: Res<Frame>,
    palette: Res<Palette>,
    mut ents: ResMut<Entities>,
    mut rings: Query<(
        Entity,
        &mut SoundRing,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Transform,
    )>,
) {
    let snap = driver.0.drawn();
    let (which, _, tick) = driver.0.drawn_stamp();
    if ents.sounds_tick != Some((which, tick)) {
        ents.sounds_tick = Some((which, tick));
        for s in &snap.sounds {
            commands.spawn((
                SoundRing { age: 0.0 },
                DespawnOnEnter(Screen::Start),
                Mesh3d(palette.ring.clone()),
                MeshMaterial3d(palette.ring_mats[0].clone()),
                Transform::from_translation(frame.tile_xyz(s.pos, ents.top(s.pos) + 0.06))
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
            ));
        }
    }
    let dt = time.delta_secs();
    for (e, mut ring, mut mat, mut t) in &mut rings {
        ring.age += dt;
        let life = 0.7;
        if ring.age >= life {
            commands.entity(e).despawn();
            continue;
        }
        let k = ring.age / life;
        let step = ((k * palette.ring_mats.len() as f32) as usize).min(palette.ring_mats.len() - 1);
        mat.0 = palette.ring_mats[step].clone();
        t.scale = Vec3::splat(1.0 + 2.5 * k);
    }
}

/// Grass sways, water flows and ore glints: the frames rotate through the
/// materials.
pub fn animate(
    time: Res<Time>,
    palette: Res<Palette>,
    ents: Res<Entities>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut clock: Local<f32>,
    mut frame: Local<usize>,
) {
    // The haze drifts (Q70), while there is any: the live one, and not
    // a remembered tile's, which is as the team last saw it.
    let now = time.elapsed_secs();
    if !ents.haze.is_empty()
        && let Some(mut m) = materials.get_mut(&palette.haze_mat)
    {
        let drift = crate::palette::haze_drift(now);
        m.uv_transform = bevy::math::Affine2::from_translation(drift);
    }
    // Live water caustic ripples flow continuously across lakes, rivers, pipes
    // and tanks; remembered water twins stay frozen as last seen.
    let water_drift = crate::palette::water_drift(now);
    let water_uv = bevy::math::Affine2::from_translation(water_drift);
    for mat_h in std::iter::once(&palette.water_mat)
        .chain(std::iter::once(&palette.pipe_mat))
        .chain(&palette.murk_mats)
    {
        if let Some(mut m) = materials.get_mut(mat_h) {
            m.uv_transform = water_uv;
        }
    }
    // Unexplored fog-of-war cloud banks drift serenely across the frontier.
    if let Some(mut m) = materials.get_mut(&palette.unknown_mat) {
        m.uv_transform = bevy::math::Affine2::from_translation(crate::palette::fog_drift(now));
    }
    *clock += time.delta_secs();
    if *clock < 0.45 {
        return;
    }
    *clock = 0.0;
    *frame = (*frame + 1) % 3;
    if let Some(mut m) = materials.get_mut(&palette.ground_mat) {
        m.base_color_texture = Some(palette.ground_frames[*frame].clone());
    }
    for (mats, frames) in [
        (&palette.water_mats, &palette.water_frames),
        (&palette.ore_mats, &palette.ore_frames),
    ] {
        for (mask, mat) in mats.iter().enumerate() {
            if let Some(mut m) = materials.get_mut(mat) {
                let image = frames[*frame][mask].clone();
                if m.emissive_texture.is_some() {
                    m.emissive_texture = Some(image.clone());
                }
                m.base_color_texture = Some(image);
            }
        }
    }
}

/// Append this tick's diagnostic log lines, faults and exchange events to
/// the panel.
pub fn collect_log(d: &mut Driver, state: &mut ViewState) {
    for e in d.events.drain(..) {
        state.log_lines.push(format!("t{} net: {e}", d.tick));
    }
    let snap = d.snapshot();
    for m in &snap.machines {
        for l in &m.log {
            state.log_lines.push(format!(
                "t{} {} [{}] {}",
                l.tick, m.record.name, l.level, l.text
            ));
        }
        // One line per new fault record (Q34).
        if let Some(f) = &m.fault
            && state.faults_seen.get(&m.record.id) != Some(&f.tick)
        {
            state.faults_seen.insert(m.record.id, f.tick);
            state.log_lines.push(format!(
                "t{} {} faulted: {} at {}:{}",
                f.tick,
                m.record.name,
                fault_what(f),
                f.file.as_deref().unwrap_or("?"),
                f.line
            ));
        }
    }
    for ev in &d.last_report.dropped {
        state
            .log_lines
            .push(format!("t{} dropped: {:?}", snap.tick, ev.kind));
    }
    if let Some(ended) = d.ended {
        state.log_lines.push(match ended {
            Some(t) => format!("t{} match over: team {} wins", snap.tick, t.0),
            None => format!("t{} match over: a draw", snap.tick),
        });
    }
    let keep = 400;
    if state.log_lines.len() > keep {
        let drop = state.log_lines.len() - keep;
        state.log_lines.drain(..drop);
    }
}

/// What a fault record says went wrong.
pub fn fault_what(f: &lang::FaultRecord) -> String {
    f.exception
        .as_ref()
        .map(|e| e.display())
        .unwrap_or_else(|| format!("hook budget exhausted ({:?})", f.exhausted))
}

/// The snapshot's machine record, for the inspector.
pub fn machine(snap: &Snapshot, id: EntityId) -> Option<&MachineSnapshot> {
    snap.machines.iter().find(|m| m.record.id == id)
}

/// The player's memory of a tile, for the inspector.
pub fn tile(snap: &Snapshot, player: sim::TeamId, p: TilePos) -> Option<&TileMemory> {
    snap.teams
        .iter()
        .find(|t| t.id == player)?
        .tiles
        .iter()
        .find(|(q, _)| *q == p)
        .map(|(_, m)| m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::map::Height;
    use std::collections::BTreeSet;

    /// Ground the team sees, at `height` with `water` parts on it.
    fn ground(height: u8, water: u32) -> TileMemory {
        TileMemory {
            state: TileState::Visible,
            seen_at: 1,
            terrain: Terrain::Ground,
            height: Height::new(height, 9).unwrap(),
            water,
            spring: None,
            sink: None,
            head: None,
            sill: None,
            deposit: None,
            paint: None,
            overlay: None,
            wires: BTreeSet::new(),
            pipes: BTreeSet::new(),
            waste: lang::Num::ZERO,
            dirt: 0,
            smog: 0,
            building: None,
        }
    }

    /// The look of the tile at the origin among `tiles`, at a hundred
    /// parts to a level and wet from ten.
    fn look(tiles: &[((i32, i32), TileMemory)]) -> TileLook {
        let memory: HashMap<TilePos, &TileMemory> = tiles
            .iter()
            .map(|((x, y), m)| (TilePos::new(*x, *y), m))
            .collect();
        let at = TilePos::new(0, 0);
        look_of(
            at,
            memory[&at],
            &memory,
            None,
            sim::TeamId(0),
            &HashMap::new(),
            &HashMap::new(),
            10,
            100,
            1000,
        )
    }

    /// A wire and a pipe on one tile both read (Q67): no team's pipe
    /// lies in any team's wire's lane or over its line, and no two teams'
    /// pipes share a lane.
    #[test]
    fn a_pipe_lies_in_a_lane_clear_of_every_wire() {
        use crate::palette::{PIPE_WIDTH, WIRE_WIDTH};
        for team in 0..4 {
            for other in 0..4 {
                let apart = (pipe_lane(team) - wire_lane(other)).abs();
                assert!(
                    apart >= (PIPE_WIDTH + WIRE_WIDTH) / 2.0,
                    "team {team}'s pipe over team {other}'s wire"
                );
                if team != other {
                    let apart = (pipe_lane(team) - pipe_lane(other)).abs();
                    assert!(apart >= PIPE_WIDTH, "teams {team} and {other} share a lane");
                }
            }
            // On its tile, clear of the edge, and over a wire where the
            // two cross.
            assert!(pipe_lane(team).abs() + PIPE_WIDTH / 2.0 < 0.5);
        }
        const { assert!(PIPE_LIFT > WIRE_LIFT) };
        // The tile's look carries both, each by its own rule.
        let mut here = ground(4, 0);
        here.wires.insert(sim::TeamId(0));
        here.pipes.insert(sim::TeamId(0));
        let mut east = ground(4, 0);
        east.pipes.insert(sim::TeamId(0));
        let both = look(&[((0, 0), here), ((1, 0), east)]);
        assert_eq!(both.wires.len(), 1);
        assert_eq!(both.wires[0].mask, 0, "no wire beside it");
        assert_eq!(both.pipes.len(), 1);
        assert_eq!(both.pipes[0].mask, 0b0010, "the pipe to the east");
        assert!(look(&[((0, 0), ground(4, 0))]).pipes.is_empty());
    }

    /// A pylon's line and an aqueduct's to one building meet it at two
    /// heights, so that neither is drawn over the other (Q67); and each
    /// of the four bodies stands on its tile, none of it sunk in it.
    #[test]
    fn an_aqueducts_line_meets_a_building_under_a_pylons() {
        for model in Model::ALL {
            if matches!(model, Model::Bot | Model::Site) {
                continue;
            }
            let (power, water) = (tie_height(model), water_tie_height(model));
            assert!(
                power - water >= 0.05,
                "{}: {power} and {water}",
                model.name()
            );
            assert!(water > SLAB_HALF, "{}: under the ground", model.name());
        }
        for (model, foot) in [
            (Model::Pump, body_half(Model::Pump).y),
            (Model::Tank, TANK_HALF),
            (Model::Spout, SPOUT_POST.y),
            (Model::Aqueduct, AQUEDUCT_DECK.y + AQUEDUCT_LEGS),
        ] {
            assert!(
                (body_lift(model) - foot - SLAB_HALF).abs() < 1e-6,
                "{}",
                model.name()
            );
        }
        // A tank's fill stays between its foot and its lid.
        assert!((TANK_FILL_MID - TANK_FILL_HALF + TANK_HALF - TANK_RIM).abs() < 1e-6);
        assert!((TANK_FILL_MID + TANK_FILL_HALF - (TANK_HALF - TANK_RIM / 2.0)).abs() < 1e-6);
        // A spout's arm ends over the tile it pours onto.
        const { assert!(SPOUT_REACH > 0.5 && SPOUT_REACH < 0.65) };
    }

    /// Q69's four bodies stand on their tiles, none of it sunk in it;
    /// what each holds rises inside it; and its bars and marks ride
    /// clear of the highest of it.
    #[test]
    fn the_four_waste_bodies_stand_on_their_tiles_and_fill_inside_themselves() {
        for (model, foot) in [
            (Model::Landfill, LANDFILL_HALF.y),
            (Model::Composter, COMPOSTER_HALF.y),
            (Model::Incinerator, INCINERATOR_BLOCK.y),
            (Model::Purifier, PURIFIER_HALF),
        ] {
            assert!(
                (body_lift(model) - foot - SLAB_HALF).abs() < 1e-6,
                "{}",
                model.name()
            );
        }
        // The three keepers show how full they are, and no other model.
        for model in Model::ALL {
            let keeps = matches!(
                model,
                Model::Landfill | Model::Composter | Model::Incinerator
            );
            assert_eq!(store_span(model).is_some(), keeps, "{}", model.name());
            let Some((foot, brim)) = store_span(model) else {
                continue;
            };
            let half = body_half(model).y;
            assert!(
                -half < foot && foot < brim && brim < half,
                "{}",
                model.name()
            );
        }
        // A landfill's fill lies on its floor, and its heap, at its
        // greatest, inside its walls and under its bar.
        assert!((STORE_SPAN_LANDFILL.0 + LANDFILL_HALF.y - LANDFILL_FLOOR).abs() < 1e-6);
        let mound = waste::mound(1.0).unwrap();
        assert!(mound.radius * 1.21 < LANDFILL_HALF.x - LANDFILL_WALL);
        assert!(STORE_SPAN_LANDFILL.1 + mound.height < bar_height(Model::Landfill) - 0.1);
        // An incinerator's flame, stretched as far as it flickers, is
        // under its bar; and its grate lies on its top beside its stack.
        let flame = INCINERATOR_BLOCK.y + INCINERATOR_STACK_RISE + 2.0 * FLAME_HALF * 1.32;
        assert!(flame < bar_height(Model::Incinerator), "{flame}");
        const { assert!(INCINERATOR_GRATE.x + 0.12 < INCINERATOR_BLOCK.x) };
        const { assert!(INCINERATOR_GRATE.x - 0.12 > INCINERATOR_STACK_AT.x + 0.08) };
        // A purifier's funnel and its pipe's point are no wider than
        // its drum is high, so neither is sunk in the ground; the funnel
        // stays on its tile, and the point ends just over the edge, on
        // the tile the water goes to.
        const { assert!(PURIFIER_FUNNEL.x <= PURIFIER_HALF && PURIFIER_HEAD.x <= PURIFIER_HALF) };
        const { assert!(PURIFIER_RADIUS + PURIFIER_FUNNEL.y < 0.5) };
        let reach = PURIFIER_RADIUS + PURIFIER_PIPE + PURIFIER_HEAD.y;
        assert!(reach > 0.5 && reach < 0.65, "{reach}");
        // The way it passes is the way its pipes are turned: a part
        // built toward north points east when it passes east.
        let east = turned(sim::map::Dir::E) * Vec3::NEG_Z;
        assert!((east - Vec3::X).length() < 1e-6, "{east}");
        let south = turned(sim::map::Dir::S) * Vec3::NEG_Z;
        assert!((south - Vec3::Z).length() < 1e-6, "{south}");
        let west = turned(sim::map::Dir::W) * Vec3::NEG_Z;
        assert!((west - Vec3::NEG_X).length() < 1e-6, "{west}");
        assert_eq!(turned(sim::map::Dir::N) * Vec3::NEG_Z, Vec3::NEG_Z);
    }

    /// A tile's look carries the size of its heap and the murk of its
    /// water (Q69), and neither changes with every grain.
    #[test]
    fn a_tiles_look_carries_its_heap_and_its_murk() {
        let num = |text: &str| lang::Num::parse_num_str(text).unwrap();
        let clean = look(&[((0, 0), ground(4, 0))]);
        assert_eq!((clean.heap, clean.murk), (0, 0));
        // Waste on the ground: a heap, the larger for more.
        let mut dumped = ground(4, 0);
        dumped.waste = num("4");
        let small = look(&[((0, 0), dumped.clone())]);
        assert_eq!(small.heap, waste::heap_step(num("4")));
        dumped.waste = num("40");
        let large = look(&[((0, 0), dumped.clone())]);
        assert!(large.heap > small.heap && small.heap > 0);
        assert!(small != clean && large != small, "the tile is rebuilt");
        // It lies under water too, whatever stands on it.
        dumped.water = 50;
        assert_eq!(look(&[((0, 0), dumped.clone())]).heap, large.heap);
        // Rock holds none.
        dumped.terrain = Terrain::Rock;
        assert_eq!(look(&[((0, 0), dumped)]).heap, 0);
        // Dirt in a sheet of water: a hundred parts to a level here and
        // a thousand grains to the unit, so 250 grains in half a level
        // is half a unit a level.
        let mut lake = ground(4, 50);
        lake.dirt = 250;
        let murky = look(&[((0, 0), lake.clone())]);
        assert_eq!(murky.murk, waste::murk(250, 50, 1000, 100));
        assert_eq!(murky.murk, 3);
        assert!(murky.wet && murky != look(&[((0, 0), ground(4, 50))]));
        // A grain breaking down is no new look, and so no rebuilt tile.
        lake.dirt = 249;
        assert!(
            look(&[((0, 0), lake.clone())])
                == look(&[((0, 0), {
                    let mut l = lake.clone();
                    l.dirt = 248;
                    l
                })])
        );
        // Damp ground has no sheet to murk.
        let mut damp = ground(4, 5);
        damp.dirt = 50;
        assert_eq!(look(&[((0, 0), damp)]).murk, 0);
    }

    #[test]
    fn ground_slopes_to_meet_the_ground_a_step_from_it() {
        // North a level up, east two up, south level, west a level down.
        let mut tiles = vec![
            ((0, 0), ground(4, 0)),
            ((0, 1), ground(5, 0)),
            ((1, 0), ground(6, 0)),
            ((0, -1), ground(4, 0)),
            ((-1, 0), ground(3, 0)),
        ];
        // Half a level up to the north side and half down to the west;
        // the east is a cliff, and its side stays where it is.
        let rim = look(&tiles).lie.0;
        assert_eq!((rim[0], rim[2], rim[4], rim[6]), (6, 0, 0, -6));
        // A tile the team has not seen, and rock, are not sloped to.
        tiles[1].1.state = TileState::Unknown;
        assert_eq!(look(&tiles).lie.0[0], 0);
        tiles[1].1.state = TileState::Remembered;
        assert_eq!(look(&tiles).lie.0[0], 6);
        tiles[1].1.terrain = Terrain::Rock;
        assert_eq!(look(&tiles).lie.0[0], 0);
        // Level ground is flat, and so is rock whatever stands by it.
        let level = vec![((0, 0), ground(2, 0)), ((0, 1), ground(2, 0))];
        assert!(look(&level).lie.is_flat());
        let mut rock = vec![((0, 0), ground(2, 0)), ((0, 1), ground(3, 0))];
        assert!(!look(&rock).lie.is_flat());
        rock[0].1.terrain = Terrain::Rock;
        assert!(look(&rock).lie.is_flat());
    }

    #[test]
    fn a_water_sheet_tips_to_the_slope_of_the_water_beside_it() {
        // Level water: a flat sheet.
        let level = vec![
            ((0, 0), ground(4, 50)),
            ((1, 0), ground(4, 50)),
            ((-1, 0), ground(4, 50)),
        ];
        assert_eq!(look(&level).slope, (0, 0));
        // Higher to the east and lower to the west: half the difference
        // between them, a tile.
        let stream = vec![
            ((0, 0), ground(4, 50)),
            ((1, 0), ground(4, 70)),
            ((-1, 0), ground(4, 40)),
            ((0, 1), ground(4, 20)),
        ];
        assert_eq!(look(&stream).slope, (15, -30));
        // Height counts: the surface is what slopes, not the depth.
        let bed = vec![
            ((0, 0), ground(4, 50)),
            ((1, 0), ground(3, 130)),
            ((-1, 0), ground(5, 0)),
        ];
        assert_eq!(look(&bed).slope, (-20, 0), "a dry bank is no surface");
        // At a fall the slope is held to two fifths of a level.
        let fall = vec![((0, 0), ground(4, 50)), ((1, 0), ground(1, 50))];
        assert_eq!(look(&fall).slope, (-40, 0));
        // Damp ground has no sheet to tip.
        let damp = vec![((0, 0), ground(4, 5)), ((1, 0), ground(4, 90))];
        assert_eq!(look(&damp).slope, (0, 0));
        assert!(!look(&damp).wet);
    }

    /// A view's tint (Q70) lies over the ground and the paint on it and
    /// under what is drawn over a view as over the plain map; on a wet
    /// tile it lies on the water, tipped as the sheet is.
    /// A wire's line from the centre to an edge lies on ground that
    /// slopes: its near end at the centre and its far end on the rim,
    /// whichever edge it runs to and whichever way the ground goes.
    #[test]
    fn a_line_to_the_edge_follows_the_ground() {
        // Up half a level to the north and the east, down to the south
        // and the west.
        let lie = Lie([6, 6, 6, 0, -6, -6, -6, 0]);
        for (dx, dz) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
            let (tip, stretch, lift) = line_lie(lie, 0.0, (dx, dz));
            let turn = if dx != 0.0 {
                Quat::from_rotation_y(FRAC_PI_2)
            } else {
                Quat::IDENTITY
            };
            let at = Transform::from_translation(Vec3::new(dx * 0.25, lift, dz * 0.25))
                .with_rotation(turn * tip)
                .with_scale(Vec3::new(1.0, 1.0, stretch));
            // The mesh runs from -0.25 to 0.25 along Z.
            let ends = [-0.25, 0.25].map(|z| at.transform_point(Vec3::new(0.0, 0.0, z)));
            let (near, far) = if ends[0].length() < ends[1].length() {
                (ends[0], ends[1])
            } else {
                (ends[1], ends[0])
            };
            assert!(near.length() < 1e-5, "{dx},{dz}: {near}");
            let want = Vec3::new(dx * 0.5, lie.rise(dx * 0.5, dz * 0.5), dz * 0.5);
            assert!((far - want).length() < 1e-5, "{dx},{dz}: {far} for {want}");
        }
        // On level ground it is not tipped, stretched or lifted.
        let (tip, stretch, lift) = line_lie(Lie::FLAT, 0.1, (1.0, 0.0));
        assert_eq!((tip, stretch, lift), (Quat::IDENTITY, 1.0, 0.0));
    }

    #[test]
    fn a_tint_lies_over_paint_and_water_and_under_wires_and_plans() {
        // Paint is a slab [`MARK_HALF`] thick about a middle 0.005 over
        // that: the tint clears its top, and is under a wire, a pipe and
        // the plans and markers, the lowest of which is a paint plan's
        // square, its middle 0.025 over [`MARK_HALF`].
        let paint_top = 2.0 * MARK_HALF + 0.005;
        assert!(TINT_LIFT > paint_top);
        for over in [WIRE_LIFT, PIPE_LIFT, MARK_HALF + 0.025] {
            assert!(TINT_LIFT < over, "{over}");
        }
        // Dry ground, and damp: on the tile's face, level.
        let dry = look(&[((0, 0), ground(4, 0))]);
        assert_eq!(
            tint_place(&dry, 100),
            (surface_of(&dry) + TINT_LIFT, (0, 0), Lie::FLAT)
        );
        // On a slope it lies as the ground does.
        let slope = look(&[((0, 0), ground(4, 0)), ((0, 1), ground(5, 0))]);
        assert_eq!(tint_place(&slope, 100).2, slope.lie);
        assert!(!slope.lie.is_flat());
        let damp = look(&[((0, 0), ground(4, 5))]);
        assert_eq!(tint_place(&damp, 100).0, surface_of(&damp) + TINT_LIFT);
        // A wet tile: over the sheet at the water's surface, however
        // deep it stands, and tipped to its slope.
        let stream = look(&[
            ((0, 0), ground(4, 50)),
            ((1, 0), ground(4, 70)),
            ((-1, 0), ground(4, 40)),
        ]);
        let (y, slope, lie) = tint_place(&stream, 100);
        assert!(lie.is_flat(), "a tint on water lies on the sheet");
        let sheet = surface_of(&stream) + 0.5 * LEVEL_RISE;
        assert!((y - sheet - TINT_OVER_SHEET).abs() < 1e-6);
        assert_eq!(slope, stream.slope);
        assert_ne!(slope, (0, 0));
        // The sheet is 0.012 thick: the tint clears it, and at the
        // shallowest a sheet lies it is still over the paint.
        const { assert!(TINT_OVER_SHEET > 0.006) };
        let shallow = look(&[((0, 0), ground(4, 10))]);
        assert!(shallow.wet);
        assert!(tint_place(&shallow, 100).0 > surface_of(&shallow) + TINT_LIFT);
        // Rock: on the block's summit.
        let mut rock = ground(2, 0);
        rock.terrain = Terrain::Rock;
        let rock = look(&[((0, 0), rock)]);
        assert_eq!(tint_place(&rock, 100).0, surface_of(&rock) + TINT_LIFT);
        // The haze of the plain map (Q70) lies the same height over a
        // rock's summit as over the ground, and over the water where a
        // sheet stands, so that it is about a bot wherever one could
        // be; and well over a tint's place, though no tile has both.
        assert_eq!(haze_place(&dry, 100), surface_of(&dry) + HAZE_MIDDLE);
        assert_eq!(haze_place(&damp, 100), surface_of(&damp) + HAZE_MIDDLE);
        assert_eq!(haze_place(&rock, 100), surface_of(&rock) + HAZE_MIDDLE);
        assert!((haze_place(&stream, 100) - sheet - HAZE_MIDDLE).abs() < 1e-6);
        assert!(haze_place(&dry, 100) > tint_place(&dry, 100).0 + 0.1);
        // A level sheet is neither turned nor stretched, and a sloping
        // one is stretched to still cover its tile.
        let (turn, stretch) = sheet_tilt((0, 0), 100);
        assert_eq!((turn, stretch), (Quat::IDENTITY, Vec3::ONE));
        let (turn, stretch) = sheet_tilt((40, 0), 100);
        assert!(turn != Quat::IDENTITY && stretch.x > 1.0 && stretch.z == 1.0);
    }
}
