//! Replace a file in one step: a crash or a full disk leaves the old file, never a part of the new one.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static SERIAL: AtomicU64 = AtomicU64::new(0);

/// `fs::write` through a temporary file beside the target and a rename.
///
/// As with `fs::write`, a link is followed and a read-only file is refused; an existing file keeps its permissions.
///
/// # Errors
///
/// The target is read-only, or the temporary file cannot be written or renamed (the target is then untouched).
pub(crate) fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> io::Result<()> {
    let path = path.as_ref();
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let kept = fs::metadata(&target).ok().map(|found| found.permissions());
    if kept.as_ref().is_some_and(fs::Permissions::readonly) {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    let Some(name) = target.file_name() else {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    };
    let mut temporary_name = OsString::from(".");
    temporary_name.push(name);
    temporary_name.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let temporary = target.with_file_name(temporary_name);
    let written = File::create_new(&temporary).and_then(|mut file| {
        file.write_all(data.as_ref())?;
        if let Some(permissions) = kept {
            file.set_permissions(permissions)?;
        }
        file.sync_all()
    });
    let renamed = written.and_then(|()| fs::rename(&temporary, &target));
    if renamed.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    renamed
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::Path;

    use super::write;
    use crate::temp_folder::TempFolder;

    fn names(folder: &Path) -> io::Result<Vec<String>> {
        let mut names = fs::read_dir(folder)?
            .map(|entry| entry.map(|found| found.file_name().to_string_lossy().into_owned()))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }

    #[test]
    fn replaces_the_file_and_leaves_no_temporary() -> io::Result<()> {
        let folder = TempFolder::new("replace")?;
        let file = folder.join("brand.yaml");
        write(&file, "old")?;
        write(&file, "new")?;
        assert_eq!(fs::read_to_string(&file)?, "new");
        assert_eq!(names(&folder)?, ["brand.yaml"]);
        fs::remove_dir_all(folder)
    }

    #[test]
    fn a_failed_rename_leaves_no_temporary() -> io::Result<()> {
        let folder = TempFolder::new("rename")?;
        let taken = folder.join("taken");
        fs::create_dir(&taken)?;
        assert!(write(&taken, "new").is_err());
        assert_eq!(names(&folder)?, ["taken"]);
        fs::remove_dir_all(folder)
    }

    #[cfg(unix)]
    #[test]
    fn follows_a_link_and_keeps_the_mode() -> io::Result<()> {
        use std::os::unix::fs::{PermissionsExt as _, symlink};

        let folder = TempFolder::new("link")?;
        let (file, link) = (folder.join("real"), folder.join("link"));
        fs::write(&file, "old")?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o750))?;
        symlink(&file, &link)?;
        write(&link, "new")?;
        assert!(fs::symlink_metadata(&link)?.file_type().is_symlink());
        assert_eq!(fs::read_to_string(&file)?, "new");
        assert_eq!(fs::metadata(&file)?.permissions().mode() & 0o777, 0o750);
        fs::remove_dir_all(folder)
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_file_is_refused_and_kept() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = TempFolder::new("readonly")?;
        let file = folder.join("kept");
        fs::write(&file, "old")?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o444))?;
        assert!(write(&file, "new").is_err());
        assert_eq!(fs::read_to_string(&file)?, "old");
        assert_eq!(names(&folder)?, ["kept"]);
        fs::remove_dir_all(folder)
    }
}
