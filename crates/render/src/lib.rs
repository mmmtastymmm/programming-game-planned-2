//! The renderer (`docs/06`, Q15): a Bevy app that owns the sim as a
//! resource inside one driver system, builds its own entities from the
//! completed-tick snapshot the sim publishes, and turns the player's input
//! into commands it submits to the log and forgets.
//!
//! **The one crate that may hold a float or a Bevy dependency, and the one
//! nothing depends on.** The compiler keeps `sim` free of `render`; the
//! review rule in CLAUDE.md — flag any code feeding sim state from the ECS
//! side — keeps the other direction. In this crate that rule reads: only
//! [`driver::Driver`] touches [`sim::Sim`], and only through `Sim::step`
//! with a tick's command set and the team's watches, `Sim::snapshot`,
//! `Sim::state_hash` and `Sim::save`, which reads. A replay is no match:
//! [`playback::Viewer`] plays one on a fork (Q55), and [`debug`] opens the
//! debugger's fork from a saved state; neither ever reaches a match's
//! world, log or hash.
//!
//! [`driver`] is plain Rust with no Bevy type in it, so the loop `docs/06`
//! specifies — speed, the paused driver still reaching a command (Q32),
//! the peer wait (Q12) — is tested headless. [`app`], [`view`], [`input`],
//! [`camera`] and [`ui`] are the Bevy half; [`palette`] holds the meshes
//! and materials the view spawns from, wrapped in the textures `build.rs`
//! bakes from `assets/art`.

// Bevy systems take one parameter per resource they touch, and a filtered
// query type is complex by construction; neither lint earns its keep here.
// `arithmetic_side_effects` is the workspace's guard against integer
// overflow that differs between build profiles, which is a desync in `sim`
// and `lang`. This crate is the one docs/06 allows floats in: its arithmetic
// is interpolation and layout that nothing reads back, so the lint is
// allowed here and nowhere else.
#![allow(clippy::arithmetic_side_effects)]
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

pub mod air;
pub mod app;
pub mod breakpoints;
pub mod camera;
pub mod check;
pub mod debug;
pub mod debugger;
pub mod digits;
pub mod driver;
pub mod editor;
pub mod hover;
pub mod input;
pub mod kit;
pub mod launch;
pub mod layout;
pub mod lie;
pub mod marks;
pub mod motion;
pub mod outlines;
pub mod palette;
pub mod playback;
pub mod power;
pub mod programs;
pub mod screens;
pub mod ui;
pub mod view;
pub mod views;
pub mod waste;
pub mod water;
pub mod whatif;
