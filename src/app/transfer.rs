//! Materials editor + export/import between devices.
//!
//! * `materials.json` (user data folder) holds YOUR materials; loaded at start-up,
//!   rewritten whenever you save/delete one in the Materials window.
//! * `exports/*.astra.json` are bundles (see sim::bundle for the format and the
//!   import rules). Put one on the other device (USB stick, e-mail, or just let
//!   OneDrive sync the `exports/` folder) and open it in Export / Import there.
//! * Dropping a `.json` file onto the window opens it: a bundle goes to the
//!   import preview, a single design file opens in the builder.

use super::settings::{Action, Settings, Windows};
use super::{Editor, SimWorld, View, ViewState};
use ad_astra::sim::bundle::{
    self, Bundle, ExportSpec, ImportChoice, MaterialConflict, ScenarioMode,
};
use ad_astra::sim::design::{Design, list_designs};
use ad_astra::sim::materials::{self, MaterialDef, all_materials, is_builtin, material};
use ad_astra::sim::time::fmt_date;
use ad_astra::sim::units::Confidence;
use ad_astra::sim::world::World;
use bevy::prelude::*;
use bevy::window::FileDragAndDrop;
use bevy_egui::{EguiContexts, egui};
use ad_astra::files;
use std::path::{Path, PathBuf};

pub const MATERIALS_FILE: &str = "materials.json";
pub const EXPORT_DIR: &str = "exports";
pub const BUNDLE_EXT: &str = ".astra.json";

fn materials_path() -> PathBuf {
    super::data_dir().join(MATERIALS_FILE)
}
fn export_dir() -> PathBuf {
    super::data_dir().join(EXPORT_DIR)
}
fn design_dir() -> PathBuf {
    super::data_dir().join(super::ui::DESIGN_DIR)
}

/// Called once before the app starts, so every lookup already sees user materials.
pub fn load_user_materials() {
    if let Err(e) = files::create_dir_all(super::data_dir()) {
        eprintln!("WARNING could not create user data folder {}: {e}", super::data_dir().display());
        return;
    }
    let Ok(text) = files::read_to_string(&materials_path()) else {
        return;
    };
    // Runs before Bevy's logger exists, so report on stderr directly.
    let (n, errs) = materials::load_custom_json(&text);
    eprintln!("loaded {n} user materials from {}", materials_path().display());
    for e in errs {
        eprintln!("WARNING {MATERIALS_FILE}: {e} (that material was skipped)");
    }
}

fn save_user_materials() -> Result<(), String> {
    files::write(&materials_path(), &materials::custom_json())
        .map_err(|e| format!("could not write {MATERIALS_FILE}: {e}"))
}

// ---------------------------------------------------------------------------
// Materials window
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct MatUi {
    selected: Option<String>,
    /// The custom material being edited (unsaved changes live here).
    draft: Option<MaterialDef>,
    msg: String,
    filter: String,
}

/// Editable view of one number in friendly units.
fn num(ui: &mut egui::Ui, label: &str, v: &mut f64, scale: f64, unit: &str, hint: &str) {
    ui.label(label).on_hover_text(hint);
    let mut shown = *v / scale;
    let speed = (shown.abs() * 0.01).max(0.001);
    if ui
        .add(
            egui::DragValue::new(&mut shown)
                .speed(speed)
                .max_decimals(4)
                .suffix(format!(" {unit}")),
        )
        .changed()
    {
        *v = shown * scale;
    }
    ui.end_row();
}

fn new_draft_from(m: &MaterialDef) -> MaterialDef {
    let base = if is_builtin(&m.id) {
        format!("{}_custom", m.id)
    } else {
        m.id.clone()
    };
    MaterialDef {
        id: materials::unique_id(&base),
        name: format!("{} (custom)", m.name),
        // A copied/edited material is no longer the handbook value: say so until
        // the user picks a confidence they can source.
        confidence: Confidence::Assumption,
        ..m.clone()
    }
}

pub fn materials_window(
    mut contexts: EguiContexts,
    mut windows: ResMut<Windows>,
    settings: Res<Settings>,
    mut editor: ResMut<Editor>,
    world: Res<SimWorld>,
    mut st: Local<MatUi>,
) -> Result {
    if !windows.materials {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let mut open = true;
    let st = &mut *st;
    egui::Window::new(format!("Materials  [{}]", settings.key_label(Action::Materials)))
        .open(&mut open)
        .default_pos([360.0, 90.0])
        .default_size([640.0, 470.0])
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Built-in materials are read-only. Duplicate one to make your own; yours are saved to ./{MATERIALS_FILE} and travel in exports."
                ))
                .small()
                .weak(),
            );
            ui.horizontal(|ui| {
                ui.label("🔍");
                ui.text_edit_singleline(&mut st.filter);
            });
            ui.separator();
            ui.columns(2, |cols| {
                // ---- list
                egui::ScrollArea::vertical().id_salt("matlist").max_height(380.0).show(&mut cols[0], |ui| {
                    let f = st.filter.to_lowercase();
                    for m in all_materials() {
                        if !f.is_empty() && !m.name.to_lowercase().contains(&f) && !m.id.contains(&f) {
                            continue;
                        }
                        let tag = if is_builtin(m.id) { "" } else { "  ★ yours" };
                        let sel = st.selected.as_deref() == Some(m.id);
                        if ui.selectable_label(sel, format!("{}{tag}", m.name)).on_hover_text(m.id).clicked() {
                            st.selected = Some(m.id.to_string());
                            st.draft = (!is_builtin(m.id)).then(|| MaterialDef::from(m));
                            st.msg.clear();
                        }
                    }
                });
                // ---- details / editor
                let ui = &mut cols[1];
                let mut clear_draft = false;
                if let Some(d) = st.draft.as_mut() {
                    ui.label(egui::RichText::new("Your material").strong());
                    egui::Grid::new("matedit").num_columns(2).striped(true).show(ui, |ui| {
                        ui.label("id").on_hover_text("What design files store. Saving under a new id creates a new material.");
                        ui.text_edit_singleline(&mut d.id);
                        ui.end_row();
                        ui.label("name");
                        ui.text_edit_singleline(&mut d.name);
                        ui.end_row();
                        num(ui, "density", &mut d.density, 1.0, "kg/m³", "mass per volume");
                        num(ui, "Young's modulus E", &mut d.youngs_modulus, 1e9, "GPa", "stiffness");
                        num(ui, "Poisson's ratio", &mut d.poisson, 1.0, "", "0 – 0.5");
                        num(ui, "yield strength σy", &mut d.yield_strength, 1e6, "MPa", "tension; 0 if it can't take tension (loose soil)");
                        num(ui, "ultimate strength", &mut d.ultimate_strength, 1e6, "MPa", "≥ yield");
                        num(ui, "compressive strength", &mut d.compressive_strength, 1e6, "MPa", "0 for fabrics");
                        num(ui, "min temperature", &mut d.min_temp_k, 1.0, "K", "service window");
                        num(ui, "max temperature", &mut d.max_temp_k, 1.0, "K", "service window");
                        num(ui, "UV transmittance", &mut d.uv_transmittance, 0.01, "%", "fraction of 280–400 nm light passing a few mm");
                        ui.label("UV dose limit");
                        ui.horizontal(|ui| {
                            let mut limited = d.uv_limit_mj_m2.is_some();
                            if ui.checkbox(&mut limited, "").changed() {
                                d.uv_limit_mj_m2 = limited.then_some(100.0);
                            }
                            if let Some(u) = &mut d.uv_limit_mj_m2 {
                                ui.add(egui::DragValue::new(u).range(0.001..=1e9).suffix(" MJ/m²"));
                            } else {
                                ui.label("not UV-limited");
                            }
                        });
                        ui.end_row();
                        ui.label("brittle");
                        ui.checkbox(&mut d.brittle, "");
                        ui.end_row();
                        ui.label("confidence").on_hover_text("Be honest: Assumption until you have a source");
                        egui::ComboBox::from_id_salt("conf").selected_text(d.confidence.label()).show_ui(ui, |ui| {
                            for c in [Confidence::Standard, Confidence::Handbook, Confidence::Approximate, Confidence::Assumption] {
                                ui.selectable_value(&mut d.confidence, c, c.label());
                            }
                        });
                        ui.end_row();
                    });
                    ui.label("note / source");
                    ui.add(egui::TextEdit::multiline(&mut d.note).desired_rows(2).desired_width(f32::INFINITY));
                    let problems = d.problems();
                    for p in &problems {
                        ui.colored_label(egui::Color32::from_rgb(240, 120, 90), format!("⚠ {p}"));
                    }
                    ui.horizontal(|ui| {
                        if ui.add_enabled(problems.is_empty(), egui::Button::new("💾 Save material")).clicked() {
                            st.msg = match materials::register_custom(d.clone()).and_then(|_| save_user_materials()) {
                                Ok(()) => format!("Saved '{}'. Parts using it update immediately.", d.id),
                                Err(e) => e,
                            };
                            st.selected = Some(d.id.clone());
                        }
                        if ui.button("Duplicate").clicked() {
                            let n = new_draft_from(d);
                            st.selected = None;
                            *d = n;
                            st.msg = "Copy created; edit it, then Save.".into();
                        }
                        let id = d.id.clone();
                        let saved = material(&id).is_some() && !is_builtin(&id);
                        let users = usage(&id, &editor.design, &world);
                        let del = ui.add_enabled(saved, egui::Button::new("🗑 Delete"));
                        let del = if users > 0 { del.on_hover_text(format!("{users} part(s) use it; they will fall back to aluminium until you pick another material")) } else { del };
                        if del.clicked() {
                            materials::remove_custom(&id);
                            st.msg = match save_user_materials() {
                                Ok(()) => format!("Deleted '{id}'."),
                                Err(e) => e,
                            };
                            clear_draft = true;
                        }
                    });
                    if let Some(sel) = editor.selected
                        && material(&d.id).is_some()
                        && ui.button("Use on the selected part").clicked()
                        && let Some(p) = editor.design.parts.iter_mut().find(|p| p.id == sel)
                    {
                        p.material = d.id.clone();
                    }
                } else if let Some(m) = st.selected.as_deref().and_then(material) {
                    ui.label(egui::RichText::new(m.name).strong());
                    ui.monospace(format!("id {}", m.id));
                    let d = MaterialDef::from(m);
                    egui::Grid::new("matview").num_columns(2).striped(true).show(ui, |ui| {
                        for (k, v) in [
                            ("density", format!("{:.0} kg/m³", d.density)),
                            ("E", format!("{:.1} GPa", d.youngs_modulus / 1e9)),
                            ("Poisson", format!("{:.3}", d.poisson)),
                            ("σy / σu", format!("{:.0} / {:.0} MPa", d.yield_strength / 1e6, d.ultimate_strength / 1e6)),
                            ("σc", format!("{:.0} MPa", d.compressive_strength / 1e6)),
                            ("service", format!("{:.0} – {:.0} K", d.min_temp_k, d.max_temp_k)),
                            ("UV transmit", format!("{:.0} %", d.uv_transmittance * 100.0)),
                            ("UV limit", d.uv_limit_mj_m2.map(|u| format!("{u} MJ/m²")).unwrap_or("—".into())),
                            ("confidence", d.confidence.label().into()),
                        ] {
                            ui.label(k);
                            ui.monospace(v);
                            ui.end_row();
                        }
                    });
                    ui.label(egui::RichText::new(m.note).small().weak());
                    if ui.button("Duplicate as my material").clicked() {
                        st.draft = Some(new_draft_from(&d));
                        st.selected = None;
                        st.msg = "Copy created; edit it, then Save.".into();
                    }
                } else {
                    ui.label("Pick a material on the left.");
                }
                if clear_draft {
                    st.draft = None;
                    st.selected = None;
                }
                if !st.msg.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new(&st.msg).small());
                }
            });
        });
    if !open {
        windows.materials = false;
    }
    Ok(())
}

/// Parts using a material in the builder design and the running simulation.
fn usage(id: &str, design: &Design, world: &SimWorld) -> usize {
    use ad_astra::sim::world::Object;
    let count = |d: &Design| d.parts.iter().filter(|p| p.material == id).count();
    count(design)
        + world
            .objects
            .iter()
            .map(|o| match o {
                Object::Craft(c) => count(&c.design),
                Object::Base(b) => count(&b.design),
            })
            .sum::<usize>()
}

// ---------------------------------------------------------------------------
// Export / import window
// ---------------------------------------------------------------------------

#[derive(Resource)]
pub struct TransferState {
    // export
    pub name: String,
    pub description: String,
    pub inc_open_design: bool,
    pub inc_saved_designs: bool,
    pub inc_scenario: bool,
    pub inc_all_materials: bool,
    pub inc_settings: bool,
    pub export_msg: String,
    // import
    pub path: String,
    pub loaded: Option<(PathBuf, Bundle)>,
    pub choice: ImportChoice,
    pub inc_settings_import: bool,
    pub import_msg: Vec<String>,
    pub imported_designs: Vec<Design>,
}

impl Default for TransferState {
    fn default() -> Self {
        TransferState {
            name: "my-work".into(),
            description: String::new(),
            inc_open_design: true,
            inc_saved_designs: true,
            inc_scenario: true,
            inc_all_materials: true,
            inc_settings: false,
            export_msg: String::new(),
            path: String::new(),
            loaded: None,
            choice: ImportChoice {
                materials: true,
                designs: true,
                scenario: ScenarioMode::Skip,
                conflict: MaterialConflict::KeepBoth,
            },
            inc_settings_import: false,
            import_msg: Vec::new(),
            imported_designs: Vec::new(),
        }
    }
}

impl TransferState {
    pub fn open(&mut self, path: &Path) {
        self.import_msg.clear();
        self.imported_designs.clear();
        self.path = path.display().to_string();
        let read = files::len(path)
            .map_err(|e| e.to_string())
            .and_then(|len| {
                if len > bundle::MAX_BYTES {
                    Err("file is larger than 64 MB".into())
                } else {
                    Ok(())
                }
            })
            .and_then(|_| files::read_to_string(path).map_err(|e| e.to_string()));
        match read.and_then(|t| bundle::parse(&t)) {
            Ok(b) => {
                // Sensible defaults for what is in the file.
                self.choice.scenario = if b.scenario.is_some() {
                    ScenarioMode::Replace
                } else {
                    ScenarioMode::Skip
                };
                self.inc_settings_import = false;
                self.loaded = Some((path.to_path_buf(), b));
            }
            Err(e) => {
                self.loaded = None;
                self.import_msg = vec![format!("⚠ {e}")];
            }
        }
    }
}

fn safe_file_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if t.is_empty() { "export".into() } else { t }
}

/// Save an imported design without overwriting a DIFFERENT local one of the same name.
fn save_imported_design(mut d: Design) -> Result<(Design, PathBuf), String> {
    let dir = design_dir();
    let base = d.name.clone();
    for k in 1.. {
        if k > 1 {
            d.name = format!("{base} ({k})");
        }
        let candidate = dir.join(format!(
            "{}.json",
            d.name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                })
                .collect::<String>()
        ));
        match Design::load(&candidate) {
            Ok(existing) if existing == d => return Ok((d, candidate)), // identical: nothing to do
            Ok(_) => continue, // different design, try next name
            Err(_) => break,   // free name
        }
    }
    let p = d.save(&dir).map_err(|e| e.to_string())?;
    Ok((d, p))
}

fn open_in_file_manager(p: &Path) {
    // A browser has no folders to open (the button is hidden there).
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = std::fs::create_dir_all(p);
        #[cfg(target_os = "windows")]
        let cmd = "explorer";
        #[cfg(target_os = "macos")]
        let cmd = "open";
        #[cfg(all(unix, not(target_os = "macos")))]
        let cmd = "xdg-open";
        let _ = std::process::Command::new(cmd).arg(p).spawn();
    }
    #[cfg(target_arch = "wasm32")]
    let _ = p;
}


#[allow(clippy::too_many_arguments)]
pub fn transfer_window(
    mut contexts: EguiContexts,
    mut windows: ResMut<Windows>,
    mut settings: ResMut<Settings>,
    mut world: ResMut<SimWorld>,
    mut vs: ResMut<ViewState>,
    mut editor: ResMut<Editor>,
    mut st: ResMut<TransferState>,
) -> Result {
    if !windows.transfer {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let mut open = true;
    let st = &mut *st;
    egui::Window::new(format!("Export / import  [{}]", settings.key_label(Action::ImportExport)))
        .open(&mut open)
        .default_pos([420.0, 80.0])
        .default_width(520.0)
        .vscroll(true)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Move work between devices: export here, copy the file (USB, e-mail, or let OneDrive sync ./{EXPORT_DIR}), then import it on the other device. You can also drop a file onto the window."
                ))
                .small()
                .weak(),
            );

            // ------------------------------------------------------------ export
            ui.add_space(4.0);
            ui.heading("Export");
            let saved = list_designs(&design_dir());
            let customs = materials::custom_materials().len();
            ui.checkbox(&mut st.inc_open_design, format!("Design open in the builder ({})", editor.design.name));
            ui.checkbox(&mut st.inc_saved_designs, format!("Saved designs in ./designs ({})", saved.len()));
            ui.checkbox(&mut st.inc_scenario, format!("Running simulation: clock, warp and {} objects with full state", world.objects.len()));
            ui.checkbox(&mut st.inc_all_materials, format!("All my materials ({customs}), even unused ones"))
                .on_hover_text("Materials USED by exported designs/objects are always included, built-ins too, so the other device simulates with identical numbers.");
            ui.checkbox(&mut st.inc_settings, "Settings (key bindings, camera speeds)");
            ui.horizontal(|ui| {
                ui.label("Description");
                ui.text_edit_singleline(&mut st.description);
            });
            ui.horizontal(|ui| {
                ui.label("File name");
                ui.text_edit_singleline(&mut st.name);
                ui.label(BUNDLE_EXT);
            });
            ui.horizontal(|ui| {
                if ui.button("⬆ Export").clicked() {
                    export_now(st, &settings, &world, &editor.design);
                }
                // In a browser the page's Files panel downloads exports instead.
                if !cfg!(target_arch = "wasm32") && ui.button("📂 Open exports folder").clicked() {
                    open_in_file_manager(&export_dir());
                }
            });
            if !st.export_msg.is_empty() {
                ui.label(egui::RichText::new(&st.export_msg).small());
            }

            // ------------------------------------------------------------ import
            ui.separator();
            ui.heading("Import");
            let files: Vec<PathBuf> = files::list(&export_dir()).into_iter().filter(|p| p.to_string_lossy().ends_with(BUNDLE_EXT)).collect();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("In ./{EXPORT_DIR}:"));
                if files.is_empty() {
                    ui.label(egui::RichText::new("none yet").weak());
                }
                for f in &files {
                    let n = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.small_button(n).clicked() {
                        st.open(f);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Or any file:");
                ui.add(egui::TextEdit::singleline(&mut st.path).desired_width(300.0).hint_text("C:\\path\\to\\file.astra.json"));
                if ui.button("Open").clicked() {
                    let p = PathBuf::from(st.path.trim().trim_matches('"'));
                    st.open(&p);
                }
            });

            let mut do_import = false;
            if let Some((path, b)) = &st.loaded {
                ui.group(|ui| {
                    ui.label(egui::RichText::new(path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).strong());
                    if !b.description.is_empty() {
                        ui.label(format!("“{}”", b.description));
                    }
                    // Preview what each material would do.
                    let (mut new, mut same, mut differ) = (0, 0, Vec::new());
                    for m in &b.materials {
                        match material(&m.id).map(MaterialDef::from) {
                            None => new += 1,
                            Some(l) if l.same_values(m) => same += 1,
                            Some(_) => differ.push(m.id.clone()),
                        }
                    }
                    ui.label(format!("Materials: {} ({new} new, {same} identical here, {} different here)", b.materials.len(), differ.len()));
                    if !differ.is_empty() {
                        ui.colored_label(egui::Color32::from_rgb(230, 190, 90), format!("Different values on this device: {}", differ.join(", ")));
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut st.choice.conflict, MaterialConflict::KeepBoth, "keep both (import as a new id)");
                            ui.radio_value(&mut st.choice.conflict, MaterialConflict::Replace, "replace mine")
                                .on_hover_text("Only your own materials; built-ins are never replaced");
                        });
                    }
                    ui.checkbox(&mut st.choice.materials, "Add materials no design uses too");
                    ui.checkbox(
                        &mut st.choice.designs,
                        format!("Designs ({}): {}", b.designs.len(), b.designs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ")),
                    );
                    if let Some(s) = &b.scenario {
                        ui.label(format!("Simulation at {} · warp {}× · {} objects:", fmt_date(s.t), s.warp, s.objects.len()));
                        ui.label(egui::RichText::new(s.objects.iter().map(|o| o.name()).collect::<Vec<_>>().join(", ")).small());
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut st.choice.scenario, ScenarioMode::Replace, "replace my simulation");
                            ui.radio_value(&mut st.choice.scenario, ScenarioMode::Add, "add objects to mine");
                            ui.radio_value(&mut st.choice.scenario, ScenarioMode::Skip, "skip");
                        });
                    } else {
                        ui.label(egui::RichText::new("No simulation in this file.").weak());
                    }
                    if b.settings.is_some() {
                        ui.checkbox(&mut st.inc_settings_import, "Use its settings (replaces my key bindings)");
                    }
                    do_import = ui.button("⬇ Import").clicked();
                });
            }
            if do_import {
                import_now(st, &mut settings, &mut world, &mut vs);
            }
            for m in &st.import_msg {
                ui.label(egui::RichText::new(m).small());
            }
            if !st.imported_designs.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Open in builder:");
                    for d in &st.imported_designs {
                        if ui.small_button(&d.name).clicked() {
                            editor.load(d.clone());
                            vs.set_view(View::Builder);
                            vs.reframe = true;
                        }
                    }
                });
            }
        });
    if !open {
        windows.transfer = false;
    }
    Ok(())
}

/// The Export button: writes ./exports/<name>.astra.json.
pub fn export_now(st: &mut TransferState, settings: &Settings, world: &World, design: &Design) {
    let mut designs = Vec::new();
    let mut problems = Vec::new();
    if st.inc_open_design {
        designs.push(design.clone());
    }
    if st.inc_saved_designs {
        for f in &list_designs(&design_dir()) {
            match Design::load(f) {
                Ok(d) if !designs.contains(&d) => designs.push(d),
                Ok(_) => {}
                Err(e) => problems.push(format!("skipped {}: {e}", f.display())),
            }
        }
    }
    let spec = ExportSpec {
        description: st.description.clone(),
        all_custom_materials: st.inc_all_materials,
        designs,
        include_scenario: st.inc_scenario,
        settings: st
            .inc_settings
            .then(|| serde_json::to_value(settings).ok())
            .flatten(),
    };
    let b = bundle::export(spec, world);
    let path = export_dir().join(format!("{}{BUNDLE_EXT}", safe_file_name(&st.name)));
    let json = bundle::to_json(&b);
    st.export_msg =
        match files::write(&path, &json) {
            Ok(()) => {
                let mut s = format!(
                    "Exported {} materials, {} designs{}{} → {} ({:.0} KB)",
                    b.materials.len(),
                    b.designs.len(),
                    b.scenario
                        .as_ref()
                        .map(|s| format!(", {} objects", s.objects.len()))
                        .unwrap_or_default(),
                    if b.settings.is_some() {
                        ", settings"
                    } else {
                        ""
                    },
                    path.display(),
                    json.len() as f64 / 1024.0
                );
                for p in problems {
                    s.push_str(&format!("\n⚠ {p}"));
                }
                s
            }
            Err(e) => format!("⚠ Export failed: {e}"),
        };
}

/// The Import button: applies the opened bundle with the chosen options.
pub fn import_now(
    st: &mut TransferState,
    settings: &mut Settings,
    world: &mut World,
    vs: &mut ViewState,
) {
    let Some((_, b)) = st.loaded.take() else {
        return;
    };
    let settings_json = b.settings.clone();
    let rep = bundle::apply(b, &st.choice, world);
    let mut msg = rep.summary();
    st.imported_designs.clear();
    for d in rep.designs {
        match save_imported_design(d) {
            Ok((d, p)) => {
                msg.push(format!("saved {}", p.display()));
                st.imported_designs.push(d);
            }
            Err(e) => msg.push(format!("⚠ could not save design: {e}")),
        }
    }
    if rep.scenario_replaced {
        vs.selected_object = None;
        vs.follow = None;
        if matches!(vs.view, View::Base(_)) {
            vs.set_view(View::Solar);
        }
    }
    if st.inc_settings_import
        && let Some(v) = settings_json
    {
        match serde_json::from_value::<Settings>(v) {
            Ok(mut s) => {
                s.fill_missing();
                *settings = s;
                if let Err(e) = settings.save() {
                    msg.push(format!("⚠ settings not saved: {e}"));
                } else {
                    msg.push("Settings applied".into());
                }
            }
            Err(e) => msg.push(format!("⚠ settings in the file are unreadable: {e}")),
        }
    }
    if let Err(e) = save_user_materials() {
        msg.push(format!("⚠ {e}"));
    }
    if msg.is_empty() {
        msg.push("Nothing to import with these choices.".into());
    }
    st.import_msg = msg;
}

/// Files dropped on the window: bundles → import preview, single designs → builder.
pub fn file_drop(
    mut drops: MessageReader<FileDragAndDrop>,
    mut st: ResMut<TransferState>,
    mut windows: ResMut<Windows>,
    mut editor: ResMut<Editor>,
    mut vs: ResMut<ViewState>,
) {
    for ev in drops.read() {
        let FileDragAndDrop::DroppedFile { path_buf, .. } = ev else {
            continue;
        };
        let is_bundle = files::read_to_string(path_buf)
            .ok()
            .is_some_and(|t| t.contains("\"ad-astra-bundle\""));
        if !is_bundle && let Ok(d) = Design::load(path_buf) {
            editor.load(d);
            vs.set_view(View::Builder);
            vs.reframe = true;
            continue;
        }
        st.open(path_buf);
        windows.transfer = true;
    }
}
