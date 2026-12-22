//! Command-line screenshot mode, used to check the visuals automatically:
//!
//!   ad-astra --screenshot out.png [--view solar|builder|earth|moon|mars|base]
//!            [--frames 90] [--warp 1000] [--select N] [--follow N]
//!
//! Waits `frames` frames (so textures load and the sim runs), saves the window
//! to `out.png`, then exits.

use super::{SimWorld, View, ViewState};
use ad_astra::sim::bodies::BodyId;
use ad_astra::sim::world::Object;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

#[derive(Resource, Clone)]
pub struct ShotConfig {
    pub path: String,
    pub view: String,
    pub frames: u32,
    pub warp: f64,
    pub select: Option<u32>,
    pub follow: Option<u32>,
    pub diagram: bool,
    pub settings: bool,
    pub materials: bool,
    pub transfer: bool,
    /// Export a bundle (everything) to ./exports/NAME.astra.json halfway through.
    pub export_as: Option<String>,
    /// Open a bundle in the import window at start-up...
    pub import_file: Option<String>,
    /// ...and import it with the default choices.
    pub apply_import: bool,
}

impl ShotConfig {
    pub fn from_args() -> Option<ShotConfig> {
        let args: Vec<String> = std::env::args().collect();
        let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
        let path = get("--screenshot")?;
        Some(ShotConfig {
            path,
            view: get("--view").unwrap_or_else(|| "solar".into()),
            frames: get("--frames").and_then(|s| s.parse().ok()).unwrap_or(90),
            warp: get("--warp").and_then(|s| s.parse().ok()).unwrap_or(1.0),
            select: get("--select").and_then(|s| s.parse().ok()),
            follow: get("--follow").and_then(|s| s.parse().ok()),
            diagram: args.iter().any(|a| a == "--diagram"),
            settings: args.iter().any(|a| a == "--settings"),
            materials: args.iter().any(|a| a == "--materials"),
            transfer: args.iter().any(|a| a == "--transfer"),
            export_as: get("--export-as"),
            import_file: get("--import-file"),
            apply_import: args.iter().any(|a| a == "--apply-import"),
        })
    }
}

#[allow(clippy::too_many_arguments)]
pub fn screenshot_driver(
    mut commands: Commands,
    cfg: Res<ShotConfig>,
    mut frame: Local<u32>,
    mut seen_at: Local<Option<u32>>,
    mut vs: ResMut<ViewState>,
    mut world: ResMut<SimWorld>,
    mut exit: MessageWriter<AppExit>,
    mut windows: ResMut<super::settings::Windows>,
    mut transfer: ResMut<super::transfer::TransferState>,
    mut settings: ResMut<super::settings::Settings>,
    editor: Res<super::Editor>,
) {
    *frame += 1;
    if *frame == 1 {
        // Remove an old file so "the file exists" really means this run wrote it.
        let _ = std::fs::remove_file(&cfg.path);
    }
    if *frame == 2 {
        world.warp = cfg.warp;
        vs.selected_object = cfg.select;
        vs.follow = cfg.follow;
        let view = match cfg.view.as_str() {
            "builder" => View::Builder,
            "earth" => View::Local(BodyId::Earth),
            "moon" => View::Local(BodyId::Moon),
            "mars" => View::Local(BodyId::Mars),
            "saturn" => View::Local(BodyId::Saturn),
            "jupiter" => View::Local(BodyId::Jupiter),
            "base" => world
                .objects
                .iter()
                .find_map(|o| if let Object::Base(b) = o { Some(View::Base(b.id)) } else { None })
                .unwrap_or(View::Solar),
            _ => View::Solar,
        };
        vs.set_view(view);
        windows.diagram = cfg.diagram;
        windows.settings = cfg.settings;
        windows.materials = cfg.materials;
        windows.transfer = cfg.transfer;
    }
    if *frame == 3 && let Some(p) = &cfg.import_file {
        transfer.open(std::path::Path::new(p));
        if cfg.apply_import {
            super::transfer::import_now(&mut transfer, &mut settings, &mut world, &mut vs);
        }
        info!("import: {:?}", transfer.import_msg);
    }
    if *frame == cfg.frames / 2 && let Some(n) = &cfg.export_as {
        transfer.name = n.clone();
        super::transfer::export_now(&mut transfer, &settings, &world, &editor.design);
        info!("export: {}", transfer.export_msg);
    }
    if *frame == cfg.frames {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(cfg.path.clone()));
    }
    // Exit once the PNG is on disk (the capture finishes a few frames later, longer
    // on a first launch while shaders compile). The file can appear before it is
    // fully written, so wait 10 more frames after it shows up. Give up after ~600.
    if *frame > cfg.frames && seen_at.is_none() && std::path::Path::new(&cfg.path).exists() {
        *seen_at = Some(*frame);
    }
    if seen_at.is_some_and(|s| *frame >= s + 10) {
        exit.write(AppExit::Success);
    } else if *frame > cfg.frames + 600 {
        error!("screenshot {} was not written", cfg.path);
        exit.write(AppExit::Success);
    }
}
