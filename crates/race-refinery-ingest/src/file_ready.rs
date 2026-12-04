//! Detects IBTs that iRacing is still recording.

use std::path::Path;

/// True while another process holds `path` open for writing.
///
/// iRacing keeps the IBT open for the whole stint, and a partial file parses
/// without error, so importing one would store a truncated session.
#[cfg(windows)]
pub fn is_being_written(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 0x1;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    // Sharing only reads makes Windows refuse the open while a writer exists.
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .err()
        .and_then(|e| e.raw_os_error())
        == Some(ERROR_SHARING_VIOLATION)
}

#[cfg(not(windows))]
pub fn is_being_written(_path: &Path) -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests {
    use super::is_being_written;

    #[test]
    fn detects_an_open_writer() {
        let path = std::env::temp_dir().join(format!("rr-writer-{}.ibt", std::process::id()));
        let writer = std::fs::File::create(&path).unwrap();
        assert!(is_being_written(&path));
        drop(writer);
        assert!(!is_being_written(&path));

        let reader = std::fs::File::open(&path).unwrap();
        assert!(!is_being_written(&path));
        drop(reader);
        std::fs::remove_file(&path).unwrap();
        assert!(!is_being_written(&path));
    }
}
