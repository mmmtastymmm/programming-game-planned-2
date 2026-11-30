//! The Bevy app: plugins, resources, and the schedule. The driver runs once
//! per frame in `Update`, before the view reads the snapshot it published.

use crate::breakpoints::Breakpoints;
use crate::camera::{LmbGesture, orbit_camera};
use crate::debugger::DebugUi;
use crate::driver::Driver;
use crate::editor::Editor;
use crate::launch::Setup;
use crate::layout::Layout;
use crate::marks::MarkRows;
use crate::palette::{CLEAR, Interface};
use crate::screens::{self, StartScreen};
use crate::views::Shown;
use crate::{input, ui, view};
use bevy::prelude::*;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use std::path::PathBuf;

/// Which screen is up (Q36): the start screen, the match, or the end
/// screen over the frozen map. *Again* returns to the start, and entering
/// it despawns the last match's entities.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    #[default]
    Start,
    Match,
    End,
}

/// What the player is doing with the mouse (`docs/07`, Marks; Q37):
/// nothing — a click selects and a drag pans — or a mark armed until `Esc`,
/// its kind and its value (`None` is *clear*, the plan to empty the slot).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Mark(sim::PlanKind, Option<String>),
}

/// A left drag with a tool armed: where the cursor last was on the map,
/// and the tiles already marked, so each is marked once per drag (Q37).
/// A drag begun with `Shift` held has an anchor instead: it marks nothing
/// until release, then fills the rectangle from the anchor to `last` (Q44).
#[derive(Debug, Default)]
pub struct Drag {
    /// The tile the stroke began on, whose height the ground row's
    /// *level* asks of every tile of it (Q65).
    pub began: Option<sim::TilePos>,
    pub last: Option<sim::TilePos>,
    pub done: std::collections::BTreeSet<sim::TilePos>,
    pub anchor: Option<sim::TilePos>,
}

/// Renderer-side state no system shares with the sim.
#[derive(Resource)]
pub struct ViewState {
    pub tool: Tool,
    /// The strip's row `B`, `P` or `O` last picked, which `1`–`9` index.
    pub row: Option<sim::PlanKind>,
    pub drag: Option<Drag>,
    pub selected: Option<sim::EntityId>,
    /// The programs directory, re-read on `Shift+D`.
    pub programs: Option<PathBuf>,
    pub deployed: std::collections::BTreeMap<String, sim::Bundle>,
    /// Lines shown in the log window, newest last.
    pub log_lines: Vec<String>,
    /// The windows' placements (Q39), saved beside the programs.
    pub layout: Layout,
    pub layout_path: Option<PathBuf>,
    pub layout_dirty: bool,
    pub layout_saved_at: f32,
    /// The tile under the cursor, if any.
    pub hover: Option<sim::TilePos>,
    pub status: String,
    /// The working copies (`docs/07`, Q33).
    pub editor: Editor,
    /// The fault tick last logged per machine, so each record logs once.
    pub faults_seen: std::collections::HashMap<sim::EntityId, u64>,
    /// The debugger's windows (`docs/07`, Debugging).
    pub debug: DebugUi,
    /// The view of the map in use (`docs/07`, Views; Q70): the
    /// renderer's alone, kept with the layout ([`ViewState::show`]).
    pub view: Shown,
}

impl ViewState {
    /// The renderer's state for a match begun with `tree`: the layout
    /// kept in `programs`, and with it the file windows' breakpoints,
    /// which are kept with the tree (`docs/07`, Breakpoints).
    pub fn started(
        tree: &sim::script::Tree,
        programs: Option<PathBuf>,
        deployed: std::collections::BTreeMap<String, sim::Bundle>,
    ) -> ViewState {
        let layout_path = Layout::path(programs.as_deref());
        let layout = Layout::load(layout_path.as_deref());
        let mut state = ViewState {
            layout,
            layout_path,
            editor: Editor::from_tree(tree),
            programs,
            deployed,
            ..Default::default()
        };
        state.debug.breakpoints = Breakpoints::from_kept(&state.layout.breakpoints);
        let asked = std::env::var("RENDER_VIEW").ok();
        state.view = started_view(&state.layout.view, asked.as_deref());
        state
    }

    /// Look at the map in `view` (`docs/07`, Views), and keep it with
    /// the layout. It sends no command: a replay and a fork have it too.
    pub fn show(&mut self, view: Shown) {
        if self.view == view {
            return;
        }
        self.view = view;
        self.layout.view = view.name().to_string();
        self.layout_dirty = true;
    }

    /// The tiles the armed tool's ghost covers: a `Shift`+drag's rectangle
    /// so far, or else the tile under the cursor. Empty unarmed.
    pub fn preview(&self) -> Vec<sim::TilePos> {
        if self.tool == Tool::Select {
            return Vec::new();
        }
        if let Some(Drag {
            anchor: Some(a),
            last: Some(b),
            ..
        }) = &self.drag
        {
            return crate::marks::rect(*a, *b);
        }
        self.hover.into_iter().collect()
    }
}

impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            tool: Tool::Select,
            row: None,
            drag: None,
            selected: None,
            programs: None,
            deployed: Default::default(),
            log_lines: Vec::new(),
            layout: Layout::default(),
            layout_path: None,
            layout_dirty: false,
            layout_saved_at: 0.0,
            hover: None,
            status: String::new(),
            editor: Editor::default(),
            faults_seen: Default::default(),
            debug: DebugUi::default(),
            view: Shown::PLAIN,
        }
    }
}

/// The view a match begins in: the one `kept` with the layout, or the
/// one `asked` for in its place by `RENDER_VIEW=name`, a name of
/// [`crate::views::VIEWS`] — for a screenshot of a view with no person
/// at the window to press `V`. What is asked for is not kept: the
/// layout's own is left as it was. A name no view has is `plain`.
fn started_view(kept: &str, asked: Option<&str>) -> Shown {
    Shown::named(asked.unwrap_or(kept))
}

/// The driver as the app's non-send resource: the sim holds `Rc`s, so it
/// stays on the main thread, which is also where the one system that may
/// touch it runs.
pub struct DriverResource(pub Driver);

/// `RENDER_SCREENSHOT=path`: save a frame of the window to `path` once the
/// scene has settled — at frame `RENDER_SCREENSHOT_FRAME` (default 90), or
/// once the driver reaches tick `RENDER_SCREENSHOT_TICK`, which two peers
/// can share — then exit a second later: a look at the view without a
/// person at the window. `RENDER_SCREENSHOT_LOOK=x,y,distance` points the
/// camera at a tile from that far off, in place of the team's printer, and
/// `RENDER_VIEW=name` begins the match in a view of the map
/// ([`started_view`]).
fn screenshot(
    mut commands: Commands,
    driver: Option<NonSend<DriverResource>>,
    mut frames: Local<u32>,
    mut taken: Local<Option<u32>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(path) = std::env::var("RENDER_SCREENSHOT") else {
        return;
    };
    let var = |name: &str| std::env::var(name).ok().and_then(|f| f.parse::<u64>().ok());
    *frames += 1;
    let due = match var("RENDER_SCREENSHOT_TICK") {
        Some(tick) => driver.is_some_and(|d| d.0.tick >= tick),
        None => u64::from(*frames) >= var("RENDER_SCREENSHOT_FRAME").unwrap_or(90),
    };
    if due && taken.is_none() {
        *taken = Some(*frames);
        commands
            .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
            .observe(bevy::render::view::screenshot::save_to_disk(path));
    }
    if taken.is_some_and(|t| *frames == t + 60) {
        exit.write(AppExit::Success);
    }
}

/// Where `RENDER_SCREENSHOT_LOOK` points the camera: a tile and a
/// distance, or `None` unset or unreadable.
pub fn screenshot_look() -> Option<(sim::TilePos, f32)> {
    let text = std::env::var("RENDER_SCREENSHOT_LOOK").ok()?;
    let mut parts = text.split(',').map(str::trim);
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    let distance = parts.next()?.parse().ok()?;
    Some((sim::TilePos::new(x, y), distance))
}

/// Run one frame of the driver with the wall-clock delta (`docs/06`).
fn drive(time: Res<Time>, mut driver: NonSendMut<DriverResource>, mut state: ResMut<ViewState>) {
    let dt = f64::from(time.delta_secs());
    let before = driver.0.tick;
    driver.0.advance(dt);
    if driver.0.tick != before || !driver.0.events.is_empty() {
        view::collect_log(&mut driver.0, &mut state);
    }
}

/// The one camera, spawned once: the start screen draws through it before
/// any match exists, and each match points it with its `OrbitCam`.
fn camera(mut commands: Commands) {
    commands.spawn(Camera3d::default());
}

/// Open the window on the start screen, prefilled from `setup`; with
/// `autostart` the match begins at once, as a command-line flag asks.
pub fn run(setup: Setup, autostart: bool) {
    let interface = Interface::load().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let shown = in_state(Screen::Match).or_else(in_state(Screen::End));
    let in_match = in_state(Screen::Match);
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "programming game".into(),
                    resolution: (1400, 900).into(),
                    ..default()
                }),
                ..default()
            })
            // The baked textures live beside this crate, wherever the
            // binary runs from.
            .set(AssetPlugin {
                file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
                ..default()
            }),
    )
    .add_plugins(EguiPlugin::default())
    .init_state::<Screen>()
    .insert_resource(ClearColor(CLEAR))
    .insert_resource(interface)
    .insert_resource(MarkRows::load().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    }))
    .insert_resource(view::Tuning::load())
    .insert_resource(view::Entities::default())
    .insert_resource(crate::kit::Fits::default())
    .insert_resource(crate::outlines::TeamColors::default())
    .insert_resource(LmbGesture::default())
    .insert_non_send(StartScreen::new(setup, autostart))
    .add_systems(Startup, camera)
    .add_systems(Last, screenshot)
    .add_systems(OnEnter(Screen::Start), screens::teardown)
    .add_systems(
        OnEnter(Screen::Match),
        (screens::install, view::setup).chain(),
    )
    .add_systems(
        Update,
        (
            drive.run_if(in_match.clone()),
            screens::check_end.run_if(in_match.clone()),
            crate::kit::fit_models,
            view::sync_tiles,
            view::sync_tints,
            view::sync_machines,
            view::interpolate,
            view::health_bars,
            view::fault_marks,
            // Power, the water network and waste on the map (Q62, Q67,
            // Q69): one entry of the chain, since a chain takes at most
            // twenty.
            (
                view::power_marks,
                view::charge_bars,
                view::water_looks,
                view::waste_looks,
                view::pylon_lines,
            ),
            view::sounds,
            view::animate,
            orbit_camera,
            input::keys.run_if(in_match.clone()),
            input::click.run_if(in_match),
            view::cursor_ghost,
            view::markers,
            view::billboard_bars,
            view::light_digits,
            view::recolor_teams,
        )
            .chain()
            .run_if(shown.clone()),
    )
    .add_systems(
        EguiPrimaryContextPass,
        (
            screens::start_screen.run_if(in_state(Screen::Start)),
            ui::panels.run_if(shown),
            screens::banners.run_if(in_state(Screen::Match)),
            screens::end_screen.run_if(in_state(Screen::End)),
        )
            .chain(),
    );
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The view in use is the renderer's own state, kept with the layout
    /// between runs (`docs/07`, Views).
    #[test]
    fn the_view_in_use_is_kept_with_the_layout() {
        let dir = std::env::temp_dir().join(format!("view-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tree = sim::script::Tree::new();
        let mut state = ViewState {
            layout_path: Layout::path(Some(&dir)),
            ..Default::default()
        };
        assert_eq!(state.view, Shown::PLAIN, "a match starts on plain");
        // Stepping on changes the layout, which is then saved.
        let water = Shown::named("water");
        assert_ne!(water, Shown::PLAIN);
        state.show(water);
        assert_eq!((state.view, state.layout.view.as_str()), (water, "water"));
        assert!(state.layout_dirty);
        // The view already in use is no change to write.
        state.layout_dirty = false;
        state.show(water);
        assert!(!state.layout_dirty);
        state.layout_dirty = true;
        state
            .layout
            .save(state.layout_path.as_ref().unwrap())
            .unwrap();
        // The next match in that directory begins in it.
        assert_eq!(
            started_view(&Layout::load(state.layout_path.as_deref()).view, None),
            water
        );
        if std::env::var("RENDER_VIEW").is_err() {
            let next = ViewState::started(&tree, Some(dir.clone()), Default::default());
            assert_eq!(next.view, water);
            assert!(!next.layout_dirty, "nothing to write back");
        }
        // Back on plain, the next begins on plain.
        state.show(Shown::PLAIN);
        assert_eq!(state.layout.view, "plain");
        assert_eq!(started_view(&state.layout.view, None), Shown::PLAIN);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `RENDER_VIEW` begins a match in a view whatever the layout kept,
    /// and neither it nor a layout from another version can ask for a
    /// view there is not.
    #[test]
    fn a_view_asked_for_takes_the_kept_ones_place() {
        let height = Shown::named("height");
        assert_ne!(height, Shown::PLAIN);
        assert_eq!(started_view("water", Some("height")), height);
        assert_eq!(started_view("", Some("height")), height);
        assert_eq!(started_view("height", None), height);
        assert_eq!(started_view("height", Some("plain")), Shown::PLAIN);
        assert_eq!(started_view("height", Some("no such view")), Shown::PLAIN);
        assert_eq!(started_view("no such view", None), Shown::PLAIN);
        assert_eq!(started_view("", None), Shown::PLAIN);
    }
}
