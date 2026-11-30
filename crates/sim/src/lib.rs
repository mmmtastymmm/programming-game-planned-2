//! The deterministic world simulation (`docs/02`, `docs/03`, `docs/06`).
//!
//! **Read CLAUDE.md's determinism rules before changing anything in this
//! crate.** Everything here must be bit-for-bit reproducible across
//! machines, processes and runs: no ECS, no floats, no hash-order
//! iteration, no wall clock, all input as ordered commands.
//!
//! Layout: [`data`] the tuning tables, [`map`] the rectangle and its
//! terrain, [`world`] the state, [`sense`] line of sight and vision,
//! [`moving`] pace, falls and bonks,
//! [`power`] grids and the power step, [`water`] the water on the
//! ground, [`network`] the water buildings pipe, [`waste`] the waste
//! buildings make, [`smog`] the smog they put in the air, [`records`]
//! what programs read,
//! [`host`] the game builtins as the
//! language's host, [`tick`] the nine steps and the state hash,
//! [`snapshot`] what the renderer reads, [`script`] scripted teams,
//! [`command`] the one way in, and [`fork`] a private copy of the world
//! for the debugger and a replay's playback, with entry points the match's
//! sim does not have.

pub mod command;
pub mod data;
pub mod fork;
pub mod hash;
pub mod host;
pub mod map;
pub mod moving;
pub mod network;
pub mod power;
pub mod records;
pub mod rng;
pub mod script;
pub mod sense;
pub mod smog;
pub mod snapshot;
pub mod tick;
pub mod waste;
pub mod water;
pub mod world;

pub use command::{Bundle, Command, CommandKind, PlanKind, TeamId};
pub use data::Data;
pub use fork::{Cause, Flags, Fork, Hit, Inspected, Position, Saved, Step, Stop, Timeline, Watch};
pub use map::{Map, TilePos};
pub use snapshot::Snapshot;
pub use tick::{Sim, StepReport, bundle_of, load_bundle};
pub use world::{EntityId, World};
