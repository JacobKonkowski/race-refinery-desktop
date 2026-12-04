use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use tauri::AppHandle;
use tracing::warn;

use crate::{
    default_telemetry_dir, finish_folder_status, is_being_written, run_import, scan_ibt_files,
    ImportHandles,
};

const POLL: Duration = Duration::from_secs(3);
/// Polls a file's size must hold steady, on top of nobody writing to it.
const STABLE_POLLS: u32 = 3;

/// Last seen size of a queued file and how many polls it has held.
#[derive(Default)]
struct PendingFile {
    len: u64,
    steady: u32,
}

impl PendingFile {
    /// Record a poll; true once the file has stopped growing.
    fn settled(&mut self, len: u64) -> bool {
        if len == 0 || len != self.len {
            self.len = len;
            self.steady = 0;
            return false;
        }
        self.steady += 1;
        self.steady >= STABLE_POLLS
    }
}

/// Queued files that finished recording. Deleted files are dropped.
fn take_ready(pending: &mut HashMap<PathBuf, PendingFile>) -> Vec<PathBuf> {
    let mut ready = Vec::new();
    pending.retain(|path, state| {
        let Ok(meta) = std::fs::metadata(path) else {
            return false;
        };
        if !state.settled(meta.len()) || is_being_written(path) {
            return true;
        }
        ready.push(path.clone());
        false
    });
    ready
}

pub fn start_watcher(app: AppHandle, import: ImportHandles) {
    let telemetry_dir = default_telemetry_dir();
    if !telemetry_dir.exists() {
        let _ = std::fs::create_dir_all(&telemetry_dir);
    }

    let app_clone = app.clone();
    let import_clone = import.clone();
    let watch_path = telemetry_dir.clone();

    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("watcher runtime");

        let pending: Arc<Mutex<HashMap<PathBuf, PendingFile>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let pending_timer = pending.clone();
        let app_timer = app_clone.clone();
        let import_timer = import_clone.clone();

        std::thread::spawn(move || loop {
            std::thread::sleep(POLL);
            let batch = take_ready(&mut pending_timer.lock());
            for path in batch {
                if let Err(e) = rt.block_on(run_import(&app_timer, &import_timer, path.clone())) {
                    warn!("Auto-import of {} failed: {e:#}", path.display());
                }
            }
        });

        let mut watcher = RecommendedWatcher::new(
            move |res: notify::Result<notify::Event>| {
                if let Ok(event) = res {
                    // iRacing creates the file when recording starts, so queue it here and
                    // import once it settles. Only new files — Modify fires when OneDrive syncs or files are read,
                    // which would queue dozens of parallel imports and block the DB.
                    if matches!(event.kind, EventKind::Create(_)) {
                        for path in event.paths {
                            if path
                                .extension()
                                .and_then(|e| e.to_str())
                                .map(|e| e.eq_ignore_ascii_case("ibt"))
                                == Some(true)
                            {
                                pending.lock().entry(path).or_default();
                            }
                        }
                    }
                }
            },
            notify::Config::default(),
        )
        .expect("create file watcher");

        if watcher
            .watch(&watch_path, RecursiveMode::NonRecursive)
            .is_err()
        {
            return;
        }

        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}

pub async fn import_folder(
    app: &AppHandle,
    import: &ImportHandles,
    dir: PathBuf,
) -> anyhow::Result<usize> {
    let files = scan_ibt_files(&dir)?;
    let count = files.len();

    let mut imported_files = 0usize;
    let mut failed_files = 0usize;
    let mut total_laps = 0usize;
    let mut total_elapsed_ms = 0u128;
    for path in files {
        // One unreadable file must not hide the ones after it.
        let result = match run_import(app, import, path.clone()).await {
            Ok(result) => result,
            Err(e) => {
                warn!("Scan could not import {}: {e:#}", path.display());
                failed_files += 1;
                continue;
            }
        };
        if !result.skipped {
            imported_files += 1;
            total_laps += result.lap_count;
            total_elapsed_ms += result.elapsed_ms;
        }
    }

    finish_folder_status(
        app,
        import,
        imported_files,
        failed_files,
        count,
        total_laps,
        total_elapsed_ms,
    );
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growing_files_never_settle() {
        let mut file = PendingFile::default();
        assert!((1..50).all(|n| !file.settled(n)));
    }

    #[test]
    fn steady_files_settle_after_the_hold() {
        let mut file = PendingFile::default();
        assert!(!file.settled(10));
        let polls: Vec<bool> = (0..STABLE_POLLS).map(|_| file.settled(10)).collect();
        assert_eq!(polls, [false, false, true]);
        assert!(!PendingFile::default().settled(0));
    }
}
