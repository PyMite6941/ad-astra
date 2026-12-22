//! Reading and saving the app's own files (designs, materials, settings, exports).
//!
//! On a desktop these are ordinary files. In a web browser there is no file
//! system, so the same paths become keys in the browser's `localStorage`
//! (e.g. "/ad-astra/designs/Rover.json"); the web page lists the `exports/` keys
//! for download and puts uploaded bundles there. Everything else in the code just
//! calls these functions and doesn't care which one it is.

use std::io;
use std::path::{Path, PathBuf};

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;

    pub fn read_to_string(p: &Path) -> io::Result<String> {
        std::fs::read_to_string(p)
    }
    pub fn write(p: &Path, text: &str) -> io::Result<()> {
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(p, text)
    }
    pub fn len(p: &Path) -> io::Result<u64> {
        std::fs::metadata(p).map(|m| m.len())
    }
    pub fn list(dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file()).collect())
            .unwrap_or_default()
    }
    pub fn create_dir_all(dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;

    fn storage() -> io::Result<web_sys::Storage> {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or_else(|| io::Error::other("this browser blocks storage (private mode?)"))
    }
    /// Always "/"-separated, so keys look the same whatever built the path.
    fn key(p: &Path) -> String {
        p.to_string_lossy().replace('\\', "/")
    }
    fn not_found(p: &Path) -> io::Error {
        io::Error::new(io::ErrorKind::NotFound, format!("{} not found", key(p)))
    }

    pub fn read_to_string(p: &Path) -> io::Result<String> {
        storage()?.get_item(&key(p)).ok().flatten().ok_or_else(|| not_found(p))
    }
    pub fn write(p: &Path, text: &str) -> io::Result<()> {
        // The usual limit is about 5 MB for the whole site.
        storage()?
            .set_item(&key(p), text)
            .map_err(|_| io::Error::other("browser storage is full; delete some exports in the page's Files panel"))
    }
    pub fn len(p: &Path) -> io::Result<u64> {
        read_to_string(p).map(|t| t.len() as u64)
    }
    pub fn list(dir: &Path) -> Vec<PathBuf> {
        let Ok(s) = storage() else { return Vec::new() };
        let prefix = format!("{}/", key(dir).trim_end_matches('/'));
        let n = s.length().unwrap_or(0);
        (0..n)
            .filter_map(|i| s.key(i).ok().flatten())
            .filter(|k| k.strip_prefix(&prefix).is_some_and(|rest| !rest.is_empty() && !rest.contains('/')))
            .map(PathBuf::from)
            .collect()
    }
    pub fn create_dir_all(_dir: &Path) -> io::Result<()> {
        Ok(()) // keys need no folders
    }
}

/// The whole file as text.
pub fn read_to_string(p: &Path) -> io::Result<String> {
    imp::read_to_string(p)
}
/// Replace the file, creating its folder first if needed.
pub fn write(p: &Path, text: &str) -> io::Result<()> {
    imp::write(p, text)
}
/// Size in bytes (checked before reading untrusted files).
pub fn len(p: &Path) -> io::Result<u64> {
    imp::len(p)
}
/// Files directly inside `dir`, sorted; empty if it doesn't exist.
pub fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v = imp::list(dir);
    v.sort();
    v
}
pub fn create_dir_all(dir: &Path) -> io::Result<()> {
    imp::create_dir_all(dir)
}
