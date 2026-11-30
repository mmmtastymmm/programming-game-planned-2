//! The screen, as `docs/07` rules it (Q39): the map fills the window, the
//! time bar is the one fixed strip and doubles as the dock, and everything
//! else — one window per deployment's program, the inspector, the tools,
//! the log — floats over the map, dragged, resized, collapsed and closed by
//! the player, its layout remembered beside the programs. Every button
//! becomes a command the renderer submits and forgets.

use crate::air;
use crate::app::{DriverResource, Screen, Tool, ViewState};
use crate::debugger;
use crate::editor;
use crate::input::{step_speed, submit};
use crate::layout::default_placement;
use crate::marks::{self, MarkRows, ROWS};
use crate::outlines::TeamColors;
use crate::palette::{Frame, Interface, paint_color};
use crate::power;
use crate::view::{self, Entities};
use crate::views::{self, Shown};
use crate::waste;
use crate::water;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use sim::world::TileState;
use sim::{CommandKind, PlanKind};
use std::collections::BTreeSet;

/// Seconds between saves of a changed layout.
const SAVE_EVERY: f32 = 1.0;

/// Open or close a window by name; the dock and the `L` key use it.
pub fn toggle(state: &mut ViewState, name: &str) {
    if let Some(p) = state.layout.windows.get_mut(name) {
        p.open = !p.open;
        state.layout_dirty = true;
    }
}

/// The four windows that are not files.
const FIXED_WINDOWS: [&str; 4] = ["inspector", "tools", "log", debugger::WINDOW];

/// Bring a window of the layout to the front, expanded.
fn raise(ctx: &egui::Context, name: &str) {
    let id = egui::Id::new(("window", name));
    let mut fold = egui::collapsing_header::CollapsingState::load_with_default_open(
        ctx,
        id.with("collapsing"),
        true,
    );
    fold.set_open(true);
    fold.store(ctx);
    ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
}

pub fn panels(
    mut contexts: EguiContexts,
    time: Res<Time>,
    interface: Res<Interface>,
    ents: Res<Entities>,
    rows: Res<MarkRows>,
    frame: Res<Frame>,
    tuning: Res<view::Tuning>,
    cams: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut driver: NonSendMut<DriverResource>,
    mut state: ResMut<ViewState>,
    mut colors: ResMut<TeamColors>,
    mut next: ResMut<NextState<Screen>>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let ctx = ctx.clone();
    let mut root = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    editor::sync(&driver, &mut state);
    let fork_opened = debugger::sync(&mut driver.0, &mut state);

    egui::Panel::top("time").show(&mut root, |ui| {
        let d = &mut driver.0;
        // A replay (`docs/07`, The match): the tick of its last, and no
        // delay, since nothing is submitted.
        let last = d.viewer().map(|v| v.ticks());
        ui.horizontal(|ui| {
            if last.is_some() {
                ui.strong("replay");
            }
            ui.strong(&d.map_name);
            ui.separator();
            match last {
                Some(last) => ui.label(format!("tick {} of {last}", d.tick)),
                None => ui.label(format!("tick {}", d.tick)),
            };
            ui.separator();
            if ui.small_button("−").clicked() {
                step_speed(d, &mut state, false);
            }
            ui.label(if d.speed == 0 {
                "paused".to_string()
            } else {
                format!("{} ticks/s", d.speed)
            });
            if ui.small_button("+").clicked() {
                step_speed(d, &mut state, true);
            }
            ui.separator();
            if let Some(last) = last {
                // The seek: a drag asks for a tick, and the driver moves
                // the playback there over the frames it takes.
                let mut to = d.seeking.unwrap_or(d.tick);
                ui.spacing_mut().slider_width = 220.0;
                let slider = egui::Slider::new(&mut to, 0..=last).text("seek");
                if ui.add(slider).changed() {
                    let _ = d.seek(to);
                }
            } else {
                ui.label(format!("delay {}", d.delay));
            }
            ui.separator();
            ui.monospace(format!("{:016x}", d.state_hash()));
            if let Some(v) = d.viewer() {
                ui.separator();
                ui.label(if v.can_debug() {
                    format!("team {}'s", d.player.0)
                } else {
                    format!("no team recorded · team {}'s view", d.player.0)
                });
            }
            if d.is_networked() {
                ui.separator();
                let peers: Vec<String> = d
                    .remote_peers
                    .iter()
                    .map(|t| format!("team {}", t.0))
                    .collect();
                ui.label(format!(
                    "you are team {} · with {}",
                    d.player.0,
                    if peers.is_empty() {
                        "none left".to_string()
                    } else {
                        peers.join(", ")
                    }
                ));
            }
            // The banners over the map carry the detail (Q38).
            if let Some(r) = &d.desync {
                ui.separator();
                ui.colored_label(
                    egui::Color32::LIGHT_RED,
                    format!("desync at tick {}", r.tick),
                );
            }
            if let Some(s) = &d.stall {
                ui.separator();
                ui.colored_label(egui::Color32::YELLOW, format!("stalled on tick {}", s.tick));
            }
            if let Some(ended) = d.outcome() {
                ui.separator();
                ui.colored_label(
                    egui::Color32::LIGHT_GREEN,
                    match ended {
                        Some(t) => format!("match over — team {} wins", t.0),
                        None => "match over — a draw".to_string(),
                    },
                );
            }
            if last.is_some() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("leave").clicked() {
                        next.set(Screen::Start);
                    }
                });
            }
        });
        if let Some(v) = d.viewer() {
            // The playback reached the last tick on another hash (Q60).
            if let Some(report) = &v.report {
                ui.colored_label(egui::Color32::LIGHT_RED, report);
            }
            // Another version wrote the file (Q60): shown from the moment
            // it opens.
            if let Some(warning) = &v.warning {
                ui.colored_label(egui::Color32::YELLOW, warning);
            }
        }
        if !state.status.is_empty() {
            ui.small(&state.status);
        }
    });

    // The tree (Q41), fixed down the left; its foot opens the other
    // windows.
    let snap = driver.0.snapshot().clone();
    let player = driver.0.player;
    let open_now: BTreeSet<String> = state
        .layout
        .windows
        .iter()
        .filter(|(_, p)| p.open)
        .map(|(k, _)| k.clone())
        .collect();
    let mut to_open: Vec<String> = Vec::new();
    egui::Panel::left("tree")
        .exact_size(280.0)
        .show(&mut root, |ui| {
            egui::ScrollArea::vertical()
                .max_height(ui.available_height() - 40.0)
                .show(ui, |ui| {
                    for a in editor::tree_panel(ui, &mut state, &snap, player, &open_now) {
                        match a {
                            editor::TreeAction::Open(p) => to_open.push(p),
                        }
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                for name in FIXED_WINDOWS {
                    let open = open_now.contains(name);
                    if ui.selectable_label(open, name).clicked() {
                        to_open.push(name.to_string());
                    }
                }
            });
        });
    // The first run opens the bot's file and the fixed windows.
    if state.layout.windows.is_empty() {
        let first = editor::robot_path("bot");
        if state.editor.files.contains_key(&first) {
            to_open.push(first);
        }
        // The debugger's window waits for a fork, or for its label.
        let first_run = FIXED_WINDOWS.iter().filter(|s| **s != debugger::WINDOW);
        to_open.extend(first_run.map(|s| s.to_string()));
    }
    // A fork just opened (`docs/07`, A hit): the debugger window opens on
    // its machine, expanded and in front.
    if fork_opened {
        raise(&ctx, debugger::WINDOW);
        let open = state.layout.windows.get(debugger::WINDOW);
        if !open.is_some_and(|p| p.open) {
            to_open.push(debugger::WINDOW.to_string());
        }
    }
    // A definition gone to from a hover box (Q58): its file's window
    // opens, expanded and in front, and shows the line.
    if let Some((path, line)) = state.editor.goto.take()
        && state.editor.files.contains_key(&path)
    {
        raise(&ctx, &path);
        state.editor.reveal = Some(editor::Reveal {
            path: path.clone(),
            line,
            since: None,
        });
        to_open.push(path);
    }
    // A file clicked in the tree opens; a fixed window's label toggles.
    let screen = root.available_rect_before_wrap();
    let count = state.layout.windows.len();
    for (i, name) in to_open.iter().enumerate() {
        let fixed = FIXED_WINDOWS.contains(&name.as_str());
        let existed = state.layout.windows.contains_key(name);
        let p = state
            .layout
            .placement(name, || default_placement(name, count + i, screen, true));
        p.open = if fixed && existed { !p.open } else { true };
        state.layout_dirty = true;
    }

    // The windows, constrained to what the bars leave: every open file,
    // and the fixed ones.
    let names: Vec<String> = state
        .layout
        .windows
        .iter()
        .filter(|(k, p)| {
            p.open && (state.editor.files.contains_key(*k) || FIXED_WINDOWS.contains(&k.as_str()))
        })
        .map(|(k, _)| k.clone())
        .collect();
    for name in &names {
        let placement = state.layout.windows[name];
        let mut open = true;
        let is_file = state.editor.files.contains_key(name);
        let title = if is_file {
            editor::title(&state, name, &snap, player)
        } else {
            name.clone()
        };
        let shown = egui::Window::new(title)
            .id(egui::Id::new(("window", name)))
            .open(&mut open)
            .default_rect(placement.rect())
            .constrain_to(screen)
            .resizable(true)
            .collapsible(true)
            .show(&ctx, |ui| {
                if is_file {
                    editor::window_body(ui, &mut driver, &mut state, name);
                } else {
                    match name.as_str() {
                        "inspector" => {
                            inspector(ui, &interface, &tuning, &driver, &mut state, &mut colors)
                        }
                        "tools" => tools(ui, &mut driver, &mut state, &rows),
                        debugger::WINDOW => debugger::window(ui, &mut driver.0, &mut state),
                        _ => log(ui, &state),
                    }
                }
            });
        let p = state.layout.windows.get_mut(name).expect("placed above");
        if let Some(r) = shown
            && p.differs_from(r.response.rect)
        {
            p.set_rect(r.response.rect);
            state.layout_dirty = true;
        }
        if !open {
            state
                .layout
                .windows
                .get_mut(name)
                .expect("placed above")
                .open = false;
            state.layout_dirty = true;
        }
    }

    // The version windows and the fork's banner (`docs/07`, Debugging).
    debugger::overlays(&ctx, &mut driver.0, &mut state);

    // A planned overlay's label, faint over its ghost (Q37) — the player's
    // own plans, and the armed overlay's preview (Q44) — drawn on the
    // background layer under the windows.
    if let Ok((camera, cam_tf)) = cams.single() {
        let painter = ctx.layer_painter(egui::LayerId::background());
        let snap = driver.0.drawn();
        let mut labels: Vec<(sim::TilePos, String)> = snap
            .teams
            .iter()
            .find(|t| t.id == player)
            .map(|t| {
                t.plans
                    .iter()
                    .flat_map(|(p, plans)| {
                        let overlay = match &plans.overlay {
                            Some(sim::world::Plan::Set(l)) => Some((*p, l.clone())),
                            _ => None,
                        };
                        // A ground plan's label is the height it asks for,
                        // in letters the panel's font has.
                        let ground = match &plans.ground {
                            Some(sim::world::Plan::Set(h)) => Some((*p, format!("to {h}"))),
                            _ => None,
                        };
                        overlay.into_iter().chain(ground)
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The armed tool's preview: an overlay's label, and the height a
        // ground tool would plan on each tile.
        if matches!(
            &state.tool,
            Tool::Mark(PlanKind::Ground | PlanKind::Overlay, Some(_))
        ) {
            for (p, plans) in view::plannable_preview(&state, &driver.0, rows.height_max) {
                if let Some(sim::world::Plan::Set(h)) = &plans.ground {
                    // In place of the label of a plan the tile holds.
                    labels.retain(|(q, l)| *q != p || !l.starts_with("to "));
                    labels.push((p, format!("to {h}")));
                }
                if let Some(sim::world::Plan::Set(l)) = &plans.overlay {
                    labels.push((p, l.clone()));
                }
            }
        }
        let font = egui::FontId::proportional(14.0);
        for (p, label) in labels {
            let Ok(at) = camera.world_to_viewport(cam_tf, frame.tile_xyz(p, ents.top(p) + 0.4))
            else {
                continue;
            };
            let pos = egui::pos2(at.x, at.y);
            if screen.contains(pos) {
                painter.text(
                    pos,
                    egui::Align2::CENTER_CENTER,
                    label,
                    font.clone(),
                    egui::Color32::from_white_alpha(150),
                );
            }
        }
    }

    // The key of the view in use (Q70), beside the map.
    if let (Some(view), Some(ends)) = (state.view.view(), ents.view_ends) {
        let painter = ctx.layer_painter(egui::LayerId::background());
        view_key(&painter, screen, view, ends, &tuning);
    }

    // A changed layout is saved once a second, never on every drag frame.
    let now = time.elapsed_secs();
    if state.layout_dirty
        && now - state.layout_saved_at >= SAVE_EVERY
        && let Some(path) = state.layout_path.clone()
    {
        if let Err(e) = state.layout.save(&path) {
            state.status = e;
        }
        state.layout_dirty = false;
        state.layout_saved_at = now;
    }
}

/// The width of the column the strip's row heads stand in: the widest,
/// `B building`, in the strong face.
const STRIP_HEAD: f32 = 84.0;

fn tools(ui: &mut egui::Ui, driver: &mut DriverResource, state: &mut ViewState, rows: &MarkRows) {
    let d = &mut driver.0;
    if ui
        .selectable_label(state.tool == Tool::Select, "select (Esc)")
        .clicked()
    {
        state.tool = Tool::Select;
    }
    if d.is_replay() {
        // A replay sends no command (`docs/07`, The match): the mark
        // tools and resign are not offered, and none stays armed. The
        // views are, since a view sends none.
        state.tool = Tool::Select;
        ui.small("a replay sends no command: no marks, no resign");
        view_row(ui, state);
        ui.separator();
        camera_help(ui);
        ui.small("-/=: the replay's pace · the time bar seeks");
        return;
    }
    // The mark tools rest while the map draws a fork (`docs/07`, The
    // match while a fork is open): they act on a map the player is not
    // looking at. Resign still acts on the match.
    let resting = d.draws_fork();
    if resting {
        ui.small("the mark tools rest while the map shows a fork");
        ui.small("show the match in the banner brings them back");
    }
    // The strip (Q37, Q62, Q67, Q69): a row per kind from data, each
    // ending in clear; `B`/`P`/`O`/`C`/`T`/`G` pick the row the digits
    // index. A digit reaches a row's first nine entries, which carry it;
    // a click arms any, and is the only way to one past the ninth. Each
    // row's head stands in a column of its own, so a row too long for
    // the window — the building row, with thirteen models and its clear
    // — wraps under its own first entry and is not taken for the next
    // row.
    for plan in ROWS.into_iter().filter(|_| !resting) {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(STRIP_HEAD, 0.0),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    ui.set_min_width(STRIP_HEAD);
                    let head = format!("{} {}", marks::row_key(plan), plan.name());
                    let head = egui::RichText::new(head).strong();
                    if ui.selectable_label(state.row == Some(plan), head).clicked() {
                        state.row = Some(plan);
                    }
                },
            );
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, entry) in rows.entries(plan).into_iter().enumerate() {
                        let tool = Tool::Mark(plan, entry.clone());
                        let mut text = egui::RichText::new(marks::entry_label(i, entry.as_deref()));
                        if plan == PlanKind::Paint
                            && let Some(c) = &entry
                        {
                            let c = paint_color(c).to_srgba();
                            text = text.color(egui::Color32::from_rgb(
                                (c.red * 255.0) as u8,
                                (c.green * 255.0) as u8,
                                (c.blue * 255.0) as u8,
                            ));
                        }
                        if ui.selectable_label(state.tool == tool, text).clicked() {
                            state.tool = marks::toggle(&state.tool, tool);
                            state.row = Some(plan);
                        }
                    }
                });
            });
        });
    }
    // The views (Q70) are no mark tool: they are offered on a fork's
    // map too.
    view_row(ui, state);
    if !resting {
        ui.small("drag: mark every tile crossed · Shift+drag: fill a rectangle");
        ui.small("clear on a tile you planned withdraws the plan");
        ui.small("ground: lower and raise go a level a stroke · level: to where the stroke began");
    }
    ui.separator();
    if ui.button("resign (Shift+R)").clicked() {
        submit(d, state, CommandKind::Resign);
    }
    ui.separator();
    camera_help(ui);
    ui.small("-/=: speed");
}

/// The views of the map (`docs/07`, Views; Q70), as a row of the strip:
/// `V` steps through them and a click picks one. The view is the
/// renderer's own and sends no command.
fn view_row(ui: &mut egui::Ui, state: &mut ViewState) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(STRIP_HEAD, 0.0),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                ui.set_min_width(STRIP_HEAD);
                let head = egui::RichText::new("V view").strong();
                // The head steps to the next view, as `V` does.
                if ui.selectable_label(false, head).clicked() {
                    state.show(state.view.next());
                }
            },
        );
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                for shown in Shown::all() {
                    if ui
                        .selectable_label(state.view == shown, shown.name())
                        .clicked()
                    {
                        state.show(shown);
                    }
                }
            });
        });
    });
}

/// The key's width and height beside the map, and its margin.
const KEY_SIZE: egui::Vec2 = egui::vec2(260.0, 62.0);
const KEY_MARGIN: f32 = 8.0;

fn color32([r, g, b, a]: views::Rgba) -> egui::Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    egui::Color32::from_rgba_unmultiplied(byte(r), byte(g), byte(b), byte(a))
}

/// The key of the view in use (`docs/07`, Views; Q70), beside the map at
/// the foot of `screen` on the right: the view's name and what its
/// amounts are, the ramp a step at a time, the amounts at its ends
/// ([`views::key`]), and a tick at its notch. Painted under the windows,
/// as the map's labels are, so that it takes no click from the map.
fn view_key(
    painter: &egui::Painter,
    screen: egui::Rect,
    view: &views::View,
    ends: (u64, u64),
    tuning: &view::Tuning,
) {
    let key = views::key(view, ends, tuning);
    let rect = egui::Rect::from_min_size(screen.max - KEY_SIZE - egui::vec2(10.0, 10.0), KEY_SIZE);
    let white = egui::Color32::from_gray(235);
    painter.rect_filled(
        rect,
        4.0,
        egui::Color32::from_rgba_unmultiplied(12, 14, 20, 225),
    );
    let inner = rect.shrink(KEY_MARGIN);
    painter.text(
        inner.left_top(),
        egui::Align2::LEFT_TOP,
        &key.title,
        egui::FontId::proportional(13.0),
        white,
    );
    // The ramp: a swatch a step, over the ground's own green, so that a
    // step looks on the key as it does on the grass.
    let ramp = egui::Rect::from_min_max(
        egui::pos2(inner.min.x, inner.min.y + 18.0),
        egui::pos2(inner.max.x, inner.min.y + 31.0),
    );
    painter.rect_filled(ramp, 0.0, egui::Color32::from_rgb(70, 110, 60));
    let wide = ramp.width() / f32::from(views::STEPS);
    for step in 1..=views::STEPS {
        let left = ramp.min.x + wide * f32::from(step - 1);
        let swatch = egui::Rect::from_min_max(
            egui::pos2(left, ramp.min.y),
            egui::pos2(left + wide, ramp.max.y),
        );
        painter.rect_filled(swatch, 0.0, color32(views::color(view, step)));
    }
    let small = egui::FontId::proportional(11.0);
    painter.text(
        egui::pos2(ramp.min.x, ramp.max.y + 2.0),
        egui::Align2::LEFT_TOP,
        &key.low,
        small.clone(),
        white,
    );
    painter.text(
        egui::pos2(ramp.max.x, ramp.max.y + 2.0),
        egui::Align2::RIGHT_TOP,
        &key.high,
        small.clone(),
        white,
    );
    if let Some((along, label)) = &key.notch {
        let x = ramp.min.x + ramp.width() * along.clamp(0.0, 1.0);
        painter.line_segment(
            [
                egui::pos2(x, ramp.min.y - 3.0),
                egui::pos2(x, ramp.max.y + 3.0),
            ],
            egui::Stroke::new(2.0, white),
        );
        painter.text(
            inner.right_top(),
            egui::Align2::RIGHT_TOP,
            label,
            small,
            white,
        );
    }
}

fn camera_help(ui: &mut egui::Ui) {
    ui.small("left drag / middle / Shift+right: pan (unarmed)");
    ui.small("right drag: orbit · wheel: zoom");
    ui.small("WASD: pan · L: log · V: the next view");
}

fn inspector(
    ui: &mut egui::Ui,
    interface: &Interface,
    tuning: &view::Tuning,
    driver: &DriverResource,
    state: &mut ViewState,
    colors: &mut TeamColors,
) {
    let d = &driver.0;
    let player = d.player;
    // The map's own snapshot: the fork's while the map draws one.
    let snap = d.drawn();
    // The inspector keeps the size it was given and scrolls: sized to its
    // content, it grew over the cursor whenever a hovered tile added a
    // line, which unhovered the tile and shrank it again, so the hover
    // flickered on any tile just under the window.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(id) = state.selected {
                match view::machine(snap, id) {
                    Some(m) => {
                        let r = &m.record;
                        ui.colored_label(
                            colors.color32(interface, player, r.team),
                            format!(
                                "{} — {} #{} of team {}",
                                r.name,
                                r.model.name(),
                                r.id.0,
                                r.team.0
                            ),
                        );
                        ui.label(format!("at ({}, {})", r.pos.x, r.pos.y));
                        ui.label(format!("health {}", r.health.to_decimal()));
                        // Power (Q62): its charge, and whether it is out.
                        for line in power::machine_lines(r, tuning.battery_of(r.model)) {
                            ui.label(line);
                        }
                        // Water (Q67): what its tank holds, whether it
                        // is dry, its network, and which way it pours.
                        let tank = tuning.tank_of(r.model);
                        for line in water::machine_lines(r, tank, tuning.parts) {
                            ui.label(line);
                        }
                        // Waste (Q69): what its store holds against the
                        // most it can, whether it is clogged or fouled,
                        // the dirt in its tank, and which way a purifier
                        // passes water.
                        let most = tuning.waste_of(r.model);
                        for line in waste::machine_lines(r, most, tank, tuning.grains) {
                            ui.label(line);
                        }
                        // Whether a building that burns waste is
                        // burning (Q70).
                        let burns = tuning.burn_rate_of(r.model) > lang::Num::ZERO;
                        for line in air::machine_lines(r, burns) {
                            ui.label(line);
                        }
                        match r.busy {
                            Some(b) => ui.label(format!("busy: {b} ({})", r.progress)),
                            None => ui.label("idle"),
                        };
                        // Printing is not an action (Q42): a printer's own line.
                        match r.printing {
                            Some(0) => {
                                ui.label("not printing");
                            }
                            Some(t) => {
                                ui.label(format!("printing ({t})"));
                            }
                            None => {}
                        }
                        let running = r.deployment.as_ref().and_then(|dep| {
                            snap.teams
                                .iter()
                                .find(|t| t.id == r.team)
                                .and_then(|t| t.deployments.get(dep).copied().flatten())
                        });
                        // The version the machine itself runs, which a
                        // redeploy leaves behind until the machine takes it.
                        if let Some(dep) = &r.deployment {
                            match (m.runs, running) {
                                (Some(v), Some(at)) if at != v => ui.label(format!(
                                    "runs {dep} ({v:016x}) · the deployment is at {at:016x}"
                                )),
                                (Some(v), _) => ui.label(format!("runs {dep} ({v:016x})")),
                                (None, _) => ui.label(format!("runs {dep}")),
                            };
                        }
                        // The version of each file it runs (`docs/07`,
                        // Version windows): the team's own code only.
                        if d.debug_team() == Ok(r.team) {
                            let texts = state.debug.catalog.texts_of(m);
                            if !texts.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    for text in texts {
                                        if ui.small_button(text.label()).clicked() {
                                            state.debug.open(text);
                                        }
                                    }
                                });
                            }
                        }
                        if let Some(l) = &r.load {
                            ui.label(format!("load: {}", amounts(l)));
                        }
                        if let Some(s) = &r.store {
                            ui.label(format!("store: {}", amounts(s)));
                        }
                        if let Some(f) = &m.fault {
                            let version = match m.runs.or(running) {
                                Some(v) if v == f.version => "the running version".to_string(),
                                _ => format!("version {:016x}, since redeployed", f.version),
                            };
                            ui.colored_label(
                                egui::Color32::LIGHT_RED,
                                format!(
                                    "fault: {}\n  at {}:{} tick {}\n  {version}",
                                    view::fault_what(f),
                                    f.file.as_deref().unwrap_or("?"),
                                    f.line,
                                    f.tick
                                ),
                            );
                        }
                        if !m.log.is_empty() {
                            ui.separator();
                            for l in m.log.iter().rev().take(6) {
                                ui.small(format!("[{}] {}", l.level, l.text));
                            }
                        }
                    }
                    None => {
                        ui.label("gone");
                    }
                }
                ui.separator();
            }
            match state.hover {
                Some(p) => {
                    ui.label(format!("tile ({}, {})", p.x, p.y));
                    match view::tile(snap, player, p) {
                        Some(mem) if mem.state != TileState::Unknown => {
                            let seen = match mem.state {
                                TileState::Visible => "in sight".to_string(),
                                _ => format!("remembered from tick {}", mem.seen_at),
                            };
                            ui.small(format!("{} — {seen}", mem.terrain.name()));
                            // Height and water (Q65), and what brings
                            // water up or takes it down here.
                            for line in power::ground_lines(mem, tuning.parts) {
                                ui.small(line);
                            }
                            // The waste lying on it and the dirt in
                            // its water (Q69).
                            for line in waste::tile_lines(mem, tuning.grains) {
                                ui.small(line);
                            }
                            // The smog on it, and whether it would
                            // harm a bot (Q70).
                            for line in air::tile_lines(mem, tuning.smog_harm) {
                                ui.small(line);
                            }
                            if let Some(dep) = &mem.deposit {
                                ui.small(format!("deposit: {}", amounts(dep)));
                            }
                            if let Some(paint) = &mem.paint {
                                ui.small(format!("paint: {paint}"));
                            }
                            if let Some(o) = &mem.overlay {
                                ui.small(format!("overlay: {o}"));
                            }
                            if !mem.wires.is_empty() {
                                let teams: Vec<String> =
                                    mem.wires.iter().map(|t| format!("team {}", t.0)).collect();
                                ui.small(format!("wire: {}", teams.join(", ")));
                            }
                            if !mem.pipes.is_empty() {
                                let teams: Vec<String> =
                                    mem.pipes.iter().map(|t| format!("team {}", t.0)).collect();
                                ui.small(format!("pipe: {}", teams.join(", ")));
                            }
                            if let Some(b) = &mem.building {
                                ui.small(format!("{} of team {}", b.name, b.team.0));
                            }
                            let plans = snap
                                .teams
                                .iter()
                                .find(|t| t.id == player)
                                .and_then(|t| t.plans.iter().find(|(at, _)| *at == p));
                            if let Some((_, plans)) = plans {
                                ui.small(format!("your plan: {}", marks::describe(plans)));
                            }
                        }
                        _ => {
                            ui.small("unknown");
                        }
                    }
                }
                None => {
                    ui.small("hover a tile");
                }
            }
            ui.separator();
            ui.heading("Teams");
            for t in &snap.teams {
                let mine = if t.id == player { " (you)" } else { "" };
                let out = if t.out { " — out" } else { "" };
                // Each team's outline color, the player's to change (Q43).
                ui.horizontal(|ui| {
                    let mut rgb = colors.rgb(interface, player, t.id);
                    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed()
                        && let Err(e) = colors.set(t.id, rgb)
                    {
                        state.status = format!("outline colors not saved: {e}");
                    }
                    ui.colored_label(
                        colors.color32(interface, player, t.id),
                        format!(
                            "team {}{mine}: {} bots / cap {}{out}",
                            t.id.0, t.bots, t.cap
                        ),
                    );
                });
                for (name, v) in &t.deployments {
                    if let Some(v) = v {
                        ui.small(format!("  {name}: {v:016x}"));
                    }
                }
                // The player's own grids (Q62), which no other team's
                // renderer sees: each rate per second at the speed in
                // force, the renderer's own figure.
                if t.id == player {
                    for g in &t.grids {
                        ui.small(power::grid_line(g, d.shown_speed()));
                    }
                    // And its water networks (Q67), in levels.
                    for n in &t.networks {
                        ui.small(water::network_line(n, tuning.parts, d.shown_speed()));
                    }
                }
            }
        });
}

fn log(ui: &mut egui::Ui, state: &ViewState) {
    // Like the inspector, the log keeps its size as lines arrive.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            for line in state
                .log_lines
                .iter()
                .rev()
                .take(200)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                ui.monospace(line);
            }
        });
}

fn amounts(m: &std::collections::BTreeMap<String, lang::Num>) -> String {
    m.iter()
        .map(|(k, v)| format!("{k} {}", v.to_decimal()))
        .collect::<Vec<_>>()
        .join(", ")
}
