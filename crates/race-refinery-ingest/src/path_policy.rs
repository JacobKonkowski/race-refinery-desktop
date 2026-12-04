//! Restrict IBT import paths to the telemetry folder or files the user picked.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use parking_lot::Mutex;

use super::config_check::default_telemetry_dir;

/// Canonical paths returned by the native file dialog this run.
static PICKED: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);

pub fn is_ibt(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("ibt"))
}

/// Allow importing a file the user chose in the native dialog. Call only with the
/// dialog's own result, never with a path from the webview.
pub fn allow_picked_path(path: &Path) {
    if let Ok(canon) = path.canonicalize() {
        PICKED.lock().insert(canon);
    }
}

/// True if `path` is an `.ibt` file under the default telemetry directory
/// (after canonicalize), or a dialog-picked path that is still `.ibt`.
pub fn is_allowed_ibt_path(path: &Path) -> bool {
    if !is_ibt(path) {
        return false;
    }

    let Ok(canon) = path.canonicalize() else {
        // File may not exist yet during watcher races; still require .ibt and
        // a parent under telemetry when possible.
        return path_under_telemetry_loose(path);
    };
    if PICKED.lock().contains(&canon) {
        return true;
    }

    let Ok(tele) = default_telemetry_dir().canonicalize() else {
        return is_ibt(&canon);
    };

    canon.starts_with(&tele)
}

fn path_under_telemetry_loose(path: &Path) -> bool {
    let tele = default_telemetry_dir();
    path.starts_with(&tele)
}

/// Normalize and validate an import path from IPC.
pub fn validate_import_path(path: impl AsRef<Path>) -> Result<PathBuf, String> {
    let path = path.as_ref();
    if !is_allowed_ibt_path(path) {
        return Err(format!(
            "Import refused: pick the .ibt in the file dialog, or place it under the telemetry folder ({})",
            default_telemetry_dir().display()
        ));
    }
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_ibt() {
        let p = default_telemetry_dir().join("notes.txt");
        assert!(!is_allowed_ibt_path(&p));
    }

    #[test]
    fn picked_files_are_allowed_anywhere_but_must_be_ibt() {
        let dir = std::env::temp_dir();
        let ibt = dir.join(format!("rr-picked-{}.ibt", std::process::id()));
        let txt = dir.join(format!("rr-picked-{}.txt", std::process::id()));
        std::fs::write(&ibt, b"x").unwrap();
        std::fs::write(&txt, b"x").unwrap();
        allow_picked_path(&ibt);
        allow_picked_path(&txt);
        assert!(is_allowed_ibt_path(&ibt));
        assert!(!is_allowed_ibt_path(&txt));
        std::fs::remove_file(ibt).unwrap();
        std::fs::remove_file(txt).unwrap();
    }
}
