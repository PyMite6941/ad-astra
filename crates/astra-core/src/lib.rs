//! # astra-core
//!
//! The physics behind ad-astra, kept apart from Bevy so it can be tested in
//! seconds. The Bevy app (the root crate) uses this crate to move things;
//! this crate never draws anything.
//!
//! Modules:
//! - [`vec3`]: a tiny 3D vector type (f64), so we don't need glam here
//! - [`constants`]: physical constants with their sources
//! - [`body`]: planets and moons (gravity, air)
//! - [`rocket`]: a craft with thrust, fuel and drag, plus two integrators
//! - [`orbit`]: orbit formulas (circular speed, Hohmann transfer, light time)
//! - [`base`]: the moon base power and supplies model

pub mod base;
pub mod body;
pub mod constants;
pub mod orbit;
pub mod rocket;
pub mod vec3;

pub use vec3::Vec3;
