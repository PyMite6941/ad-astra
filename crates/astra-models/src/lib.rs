//! astra-models: 3D models of the moon base, built from its design numbers.
//!
//! Change a number (in Rust or in a design text file), run the exporter,
//! and every part is resized from the physics, re-checked, and written out
//! as files you can open in Blender or in the ad-astra 3D app.
//!
//! - `mesh`: triangle meshes from simple shapes, with volume and watertight checks
//! - `design`: the design numbers, with their sources
//! - `parts`: each part sized from the numbers, with its checks
//! - `lava_tube`: real lunar pits and the cave beyond one, for a base underground
//! - `shelter`: habitat wall layers, the emergency tent, wall panels with beetle joints
//! - `terrain`: craters and boulders with measured shapes and numbers
//! - `export`: `.glb` and `.obj` writers
//! - `render`: a tiny software renderer for preview pictures
//! - `report`: the Markdown spec sheet

pub mod design;
pub mod export;
pub mod lava_tube;
pub mod mesh;
pub mod parts;
pub mod render;
pub mod report;
pub mod shelter;
pub mod terrain;

pub use design::{BaseDesign, SCENARIOS};
pub use parts::{build_base, Base, Part};
