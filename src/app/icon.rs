//! Window / taskbar icon.
//!
//! The `.exe` also carries the icon (build.rs), which is what Explorer, the
//! Start menu and a pinned taskbar button show. This sets the icon on the open
//! window itself (title bar, Alt+Tab, the running taskbar button), and on
//! Linux, where executables have no embedded icons.

use bevy::prelude::*;
use bevy::winit::WINIT_WINDOWS;

/// Built into the binary so it works wherever the app is installed.
const ICON_PNG: &[u8] = include_bytes!("../../assets/icon/ad-astra-256.png");

/// Runs every frame until the window exists, then sets the icon once.
///
/// `WINIT_WINDOWS` is thread-local and only filled on the main thread;
/// `NonSendMarker` makes Bevy run this system there.
pub fn set_window_icon(_main_thread: bevy::ecs::system::NonSendMarker, mut done: Local<bool>) {
    if *done {
        return;
    }
    WINIT_WINDOWS.with_borrow(|ww| {
        if ww.windows.is_empty() {
            return; // not created yet
        }
        *done = true;
        let Some(icon) = decode() else {
            warn!("could not decode the window icon");
            return;
        };
        for w in ww.windows.values() {
            w.set_window_icon(Some(icon.clone()));
            #[cfg(windows)]
            {
                use winit::platform::windows::WindowExtWindows;
                w.set_taskbar_icon(Some(icon.clone()));
            }
        }
    });
}

/// On a screen too small for the default window (many laptops), start maximised
/// instead of with the edges off-screen. Runs until the monitor is known, then once.
pub fn fit_small_screen(
    mut window: Single<&mut Window, With<bevy::window::PrimaryWindow>>,
    monitor: Option<Single<&bevy::window::Monitor, With<bevy::window::PrimaryMonitor>>>,
    mut done: Local<bool>,
) {
    let (false, Some(m)) = (*done, monitor) else { return };
    *done = true;
    let scale = m.scale_factor as f32;
    let (w, h) = (m.physical_width as f32 / scale, m.physical_height as f32 / scale);
    // 80: room for the title bar and a taskbar / dock / menu bar.
    if window.width() > w || window.height() + 80.0 > h {
        window.set_maximized(true);
    }
}

fn decode() -> Option<winit::window::Icon> {
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    use bevy::asset::RenderAssetUsages;
    let img = Image::from_buffer(ICON_PNG, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::Default, RenderAssetUsages::default()).ok()?;
    let rgba = img.try_into_dynamic().ok()?.to_rgba8();
    let (w, h) = rgba.dimensions();
    winit::window::Icon::from_rgba(rgba.into_raw(), w, h).ok()
}
