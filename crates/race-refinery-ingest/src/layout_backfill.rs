//! One-time upgrade of sessions stored before track names carried their layout.

use std::path::Path;

use race_refinery_analysis::{build_outline, GpsSample};
use tracing::{info, warn};

use crate::ibt_importer::read_ibt_track;
use crate::ImportHandles;

/// Read each old session's layout from its IBT and rename it. Sessions whose file
/// is gone keep their name and are retried on the next launch.
pub fn spawn_layout_backfill(import: ImportHandles) {
    std::thread::spawn(move || {
        let pending = import.db.lock().sessions_missing_layout();
        let pending = match pending {
            Ok(pending) => pending,
            Err(e) => {
                warn!("Track layout backfill skipped: {e:#}");
                return;
            }
        };
        for (session_id, ibt_path) in pending {
            let path = Path::new(&ibt_path);
            if !path.is_file() {
                continue;
            }
            let track = match read_ibt_track(path) {
                Ok(track) => track,
                Err(e) => {
                    warn!("Track layout unreadable in {ibt_path}: {e:#}");
                    continue;
                }
            };
            let stored = import.db.lock().set_session_track(session_id, &track);
            match stored {
                Ok(()) => {
                    cache_outline(&import, session_id, &track);
                    info!("Session {session_id} is at {track}");
                }
                Err(e) => warn!("Track layout not stored for {ibt_path}: {e:#}"),
            }
        }
    });
}

/// The old outline may mix layouts, so rebuild from this session's best stored lap.
fn cache_outline(import: &ImportHandles, session_id: i64, track: &str) {
    let traces = {
        let db = import.db.lock();
        let Ok(Some(lap_id)) = db.best_lap_id(session_id) else {
            return;
        };
        match db.get_lap_compare_data(lap_id) {
            Ok((_, _, traces, _)) => traces,
            Err(_) => return,
        }
    };
    let samples: Vec<GpsSample> = traces
        .iter()
        .filter_map(|p| {
            Some(GpsSample {
                lap_dist_pct: p.dist_pct,
                lat: p.lat?,
                lon: p.lon?,
            })
        })
        .collect();
    if let Some(outline) = build_outline(track, &samples) {
        if let Err(e) = race_refinery_storage::save_track_map(&outline) {
            warn!("Track map not cached for {track}: {e:#}");
        }
    }
}
