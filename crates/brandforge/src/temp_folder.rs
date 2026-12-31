//! A test's folder under the system temporary directory, removed when dropped: at the end of the test and on a
//! panic. The unit tests use it as `crate::temp_folder`; `tests/it.rs` includes this file for the integration tests.

use std::fs;
use std::io;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Tells apart two folders of one test binary that share a label.
static SERIAL: AtomicU64 = AtomicU64::new(0);

/// Keep it alive as long as the folder is used: a path joined from it does not keep the folder.
#[derive(Debug)]
#[must_use]
pub(crate) struct TempFolder(PathBuf);

impl TempFolder {
    /// An empty folder `brandforge-<label>-<pid>-<serial>`.
    pub(crate) fn new(label: &str) -> io::Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "brandforge-{label}-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        if path.exists() {
            fs::remove_dir_all(&path)?; // a killed run with the same process id
        }
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Deref for TempFolder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TempFolder {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // A test may have removed it already, and a drop must not panic.
        let _ = fs::remove_dir_all(&self.0);
    }
}
