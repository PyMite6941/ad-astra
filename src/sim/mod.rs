//! The simulation library: ALL physics and engineering maths lives here.
//!
//! No rendering, no UI, no ECS. Every module is plain Rust structs + functions,
//! tested with `cargo test`. The Bevy app (src/app) only reads these results
//! and draws them. See docs/HOW-IT-WORKS.md for a guided tour.

pub mod units;
pub mod time;
pub mod bodies;
pub mod ephemeris;
pub mod orbit;
pub mod environment;
pub mod materials;
pub mod resources;
pub mod structure;
pub mod design;
pub mod power;
pub mod life_support;
pub mod farm;
pub mod craft;
pub mod base;
pub mod presets;
pub mod world;
pub mod bundle;
pub mod catalog;
pub mod bio;
pub mod optimize;
pub mod planner;
