//! Input: the keys, and clicks that become commands (Q10). The renderer
//! submits a command and forgets it; nothing here changes what a machine
//! does. The camera is `camera.rs`.

use crate::app::{Drag, DriverResource, Tool, ViewState};
use crate::camera::{LmbGesture, cursor_tile};
use crate::debugger::{self, Action};
use crate::marks::{self, MarkRows};
use crate::palette::Frame;
use crate::view::Entities;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiContexts;
use sim::world::Plans;
use sim::{CommandKind, PlanKind};
use std::collections::BTreeMap;

const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// Keys: `B`/`P`/`O`/`C`/`T`/`G` pick a row of the mark strip and `1`–`9`
/// arm one of its first nine entries (Q37, Q67), `Escape` disarms, speed with `-`/`=`, `Shift+D` deploys,
/// `L` toggles the log, `V` steps to the next view of the map (Q70),
/// `Shift+R` resigns. While a fork is open, `F4` to `F9` are the
/// debugger's steps (`docs/07`, Stepping).
pub fn keys(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    rows: Res<MarkRows>,
    mut driver: NonSendMut<DriverResource>,
    mut state: ResMut<ViewState>,
) {
    // The steps are on keys no text box takes, so they work while a file
    // window has the keyboard.
    if driver.0.debug.session.is_some() {
        for action in Action::ALL {
            if keys.just_pressed(action.code()) {
                let done = debugger::act(&mut driver.0, action);
                state.debug.note = done.err().unwrap_or_default();
            }
        }
    }
    if contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.egui_wants_keyboard_input())
    {
        return;
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if keys.just_pressed(KeyCode::Escape) {
        if state.tool != Tool::Select {
            state.tool = Tool::Select;
        } else {
            // On a fork's map the selection is the fork's.
            let _ = driver.0.fork_select(None);
            state.selected = None;
        }
    }
    if keys.just_pressed(KeyCode::KeyL) {
        crate::ui::toggle(&mut state, "log");
    }
    if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::Equal) {
        step_speed(&mut driver.0, &mut state, keys.just_pressed(KeyCode::Equal));
    }
    // The views (`docs/07`, Views): the renderer's own, so a replay and
    // a fork's map have them too, and no command is sent.
    let chord = [
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ];
    if keys.just_pressed(KeyCode::KeyV) && !keys.any_pressed(chord) {
        let next = state.view.next();
        state.show(next);
        state.status = format!("view: {}", next.name());
    }
    // A replay sends no command (`docs/07`, The match): the mark tools,
    // deploy and resign are not offered.
    if driver.0.is_replay() {
        return;
    }
    // The mark tools rest while the map draws a fork (`docs/07`).
    let resting = driver.0.draws_fork();
    for (key, plan) in [
        (KeyCode::KeyB, PlanKind::Building),
        (KeyCode::KeyP, PlanKind::Paint),
        (KeyCode::KeyO, PlanKind::Overlay),
        // For cable: `W` pans the camera (Q62).
        (KeyCode::KeyC, PlanKind::Wire),
        // Pipe (Q67): `P` is paint.
        (KeyCode::KeyT, PlanKind::Pipe),
        // The ground (Q65): a height for bots to dig or fill to.
        (KeyCode::KeyG, PlanKind::Ground),
    ] {
        if keys.just_pressed(key) && !resting {
            state.row = Some(plan);
        }
    }
    if let Some(row) = state.row.filter(|_| !resting) {
        for (i, key) in DIGITS.iter().enumerate() {
            if keys.just_pressed(*key)
                && let Some(tool) = rows.key(row, i + 1, &state.tool)
            {
                state.tool = tool;
            }
        }
    }
    if shift && keys.just_pressed(KeyCode::KeyD) {
        deploy(&mut driver.0, &mut state);
    }
    if shift && keys.just_pressed(KeyCode::KeyR) {
        submit(&mut driver.0, &mut state, CommandKind::Resign);
    }
}

/// One step along `data/world.toml`'s speed ladder.
pub fn step_speed(driver: &mut crate::driver::Driver, state: &mut ViewState, up: bool) {
    let steps = sim::Data::load()
        .map(|d| d.world.speed_steps)
        .unwrap_or_default();
    let idx = steps.iter().position(|s| *s == driver.speed).unwrap_or(0);
    let next = if up {
        (idx + 1).min(steps.len().saturating_sub(1))
    } else {
        idx.saturating_sub(1)
    };
    let Some(s) = steps.get(next) else { return };
    if driver.is_replay() {
        // The pace is the viewer's (`docs/06`, The driver): no command.
        if driver.set_pace(*s).is_ok() {
            state.status = if *s == 0 {
                "the replay is paused".to_string()
            } else {
                format!("the replay plays at {s} ticks/s")
            };
        }
        return;
    }
    submit(driver, state, CommandKind::SetSpeed(*s));
}

/// Deploy every deployment the tree composes ahead of what runs
/// (`docs/07`, Q41).
pub fn deploy(driver: &mut crate::driver::Driver, state: &mut ViewState) {
    crate::editor::deploy_changed(driver, state);
}

/// Submit and report; `true` if the log took it.
pub fn submit(
    driver: &mut crate::driver::Driver,
    state: &mut ViewState,
    kind: CommandKind,
) -> bool {
    let label = match &kind {
        CommandKind::Deploy { deployment, .. } => format!("deploy {deployment}"),
        CommandKind::Mark { at, plan, value } => {
            format!("mark {} ({}, {}) {:?}", plan.name(), at.x, at.y, value)
        }
        CommandKind::Unmark { at, plan } => format!("unmark {} ({}, {})", plan.name(), at.x, at.y),
        CommandKind::SetSpeed(s) => format!("speed {s}"),
        CommandKind::Resign => "resign".to_string(),
    };
    match driver.submit(kind) {
        Ok(tick) => {
            state.status = format!("{label}: agreed for tick {tick}");
            state.log_lines.push(format!("> {label} (tick {tick})"));
            true
        }
        Err(e) => {
            state.status = format!("{label}: refused — {e}");
            false
        }
    }
}

/// The tile under the cursor every frame. Unarmed, a click (a left press
/// that did not become a drag) selects the machine there. Armed, the press
/// marks the tile and a drag every tile the cursor crosses, each once
/// (Q37); a press with `Shift` held instead anchors a rectangle, which
/// fills on release — or on nothing, if `Esc` disarms first (Q44).
pub fn click(
    mut contexts: EguiContexts,
    gesture: Res<LmbGesture>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    frame: Res<Frame>,
    ents: Res<Entities>,
    rows: Res<MarkRows>,
    mut driver: NonSendMut<DriverResource>,
    mut state: ResMut<ViewState>,
) {
    let over_ui = contexts
        .ctx_mut()
        .is_ok_and(|c| c.is_pointer_over_egui() || c.egui_wants_pointer_input());
    let Ok(window) = windows.single() else { return };
    let Ok((camera, cam_tf)) = cams.single() else {
        return;
    };
    let tile = if over_ui {
        None
    } else {
        cursor_tile(window, camera, cam_tf, &frame, |p| ents.top(p))
    };
    state.hover = tile;
    let tool = state.tool.clone();
    // A drag lives while the left button is held from a press on the map:
    // the camera's gesture only starts on one.
    if !buttons.pressed(MouseButton::Left) || gesture.travel.is_none() {
        if let Some(Drag {
            anchor: Some(a),
            last: Some(b),
            ..
        }) = state.drag.take()
        {
            mark_tiles(
                &mut driver.0,
                &mut state,
                &tool,
                marks::rect(a, b),
                Some(a),
                rows.height_max,
            );
        }
        if tool == Tool::Select {
            select(&gesture, tile, &mut driver, &ents, &mut state);
        }
        return;
    }
    if tool == Tool::Select {
        return;
    }
    let Some(tile) = tile else { return };
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let corner = clamp(tile, driver.0.bounds);
    let mut drag = state.drag.take().unwrap_or_else(|| Drag {
        anchor: shift.then_some(corner),
        began: Some(corner),
        ..Drag::default()
    });
    let crossed = match (drag.anchor, drag.last) {
        (Some(_), _) => vec![],
        (None, Some(last)) => marks::walk(last, tile),
        (None, None) => vec![tile],
    };
    drag.last = Some(if drag.anchor.is_some() { corner } else { tile });
    let fresh: Vec<_> = crossed
        .into_iter()
        .filter(|p| drag.done.insert(*p))
        .collect();
    mark_tiles(
        &mut driver.0,
        &mut state,
        &tool,
        fresh,
        drag.began,
        rows.height_max,
    );
    state.drag = Some(drag);
}

/// `p` moved onto the map: a rectangle's corner stops at the edge.
fn clamp(p: sim::TilePos, (min, max): (sim::TilePos, sim::TilePos)) -> sim::TilePos {
    sim::TilePos::new(p.x.clamp(min.x, max.x), p.y.clamp(min.y, max.y))
}

/// Submit what marking each of `tiles` on the map with `tool` becomes,
/// given the team's plans there as the sim last reported them. `began` is
/// the tile the stroke began on and `height_max` the highest a tile may
/// stand, which the ground row's tools go by (Q65).
fn mark_tiles(
    driver: &mut crate::driver::Driver,
    state: &mut ViewState,
    tool: &Tool,
    tiles: Vec<sim::TilePos>,
    began: Option<sim::TilePos>,
    height_max: u8,
) {
    if tiles.is_empty() {
        return;
    }
    if let Tool::Mark(PlanKind::Ground, value) = tool {
        for kind in driver.ground_commands(value.as_deref(), &tiles, began, height_max) {
            submit(driver, state, kind);
        }
        return;
    }
    let (min, max) = driver.bounds;
    let player = driver.player;
    let held: BTreeMap<sim::TilePos, Plans> = driver
        .snapshot()
        .teams
        .iter()
        .find(|t| t.id == player)
        .map(|t| t.plans.iter().cloned().collect())
        .unwrap_or_default();
    let (wired, piped) = (driver.wired(), driver.piped());
    let mut skipped = 0;
    for p in tiles {
        let on_map = (min.x..=max.x).contains(&p.x) && (min.y..=max.y).contains(&p.y);
        let Some(kind) = marks::command(tool, p, held.get(&p)).filter(|_| on_map) else {
            continue;
        };
        // Paint and overlay only on ground the team has seen (Q49): a
        // stroke over rock, water or fog marks the rest and skips those.
        if let CommandKind::Mark { at, plan, value } = &kind {
            // A wire plan, and a pipe plan, only where it would change
            // the tile (Q62, Q67): the sim would drop the rest on their
            // tick.
            let idle = marks::idle(
                *plan,
                value.is_some(),
                marks::Laid {
                    wired: wired.contains(at),
                    piped: piped.contains(at),
                    held: held.get(at),
                },
            );
            if driver.may_plan(*at, *plan).is_err() || idle {
                skipped += 1;
                continue;
            }
        }
        submit(driver, state, kind);
    }
    if skipped > 0 {
        state.status = format!(
            "skipped {skipped} tile(s): paint, overlays, wire and pipe go only on ground your team has seen, and wire and pipe only where they would change the tile"
        );
    }
}

/// Unarmed, a click selects the machine on the tile. On a fork's map
/// only the team's machines can be selected (`docs/07`, The map of a
/// fork), and the selection is the fork's.
fn select(
    gesture: &LmbGesture,
    tile: Option<sim::TilePos>,
    driver: &mut DriverResource,
    ents: &Entities,
    state: &mut ViewState,
) {
    let Some(tile) = tile else { return };
    if !gesture.clicked {
        return;
    }
    let picked = driver
        .0
        .drawn()
        .machines
        .iter()
        .filter(|m| {
            m.record.pos == tile && ents.machines.get(&m.record.id).is_some_and(|v| v.shown)
        })
        .map(|m| m.record.id)
        .next();
    if !driver.0.draws_fork() {
        state.selected = picked;
        return;
    }
    match driver.0.fork_select(picked) {
        Ok(()) => state.selected = picked,
        Err(e) => state.status = e,
    }
}
