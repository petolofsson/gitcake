//! Shared filesystem boundaries for the Markdown stores.
use crate::error::AppError;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

fn check_kind(path: &Path, directory: bool) -> Result<bool, AppError> {
    match fs::symlink_metadata(path) {
        Ok(m) if (directory && m.is_dir()) || (!directory && m.is_file()) => Ok(true),
        Ok(_) => Err(AppError::InvalidRepo(format!(
            "Unexpected file type at {}",
            path.display()
        ))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(AppError::Io(format!("{}: {e}", path.display()))),
    }
}
pub(crate) fn check_file(path: &Path) -> Result<bool, AppError> {
    check_kind(path, false)
}
pub(crate) fn check_dir(path: &Path) -> Result<bool, AppError> {
    check_kind(path, true)
}

pub(crate) fn markdown_files(folder: &Path) -> Result<Vec<PathBuf>, AppError> {
    if !check_dir(folder)? {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "md") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Publish only complete files. Exclusive creation protects against ID collisions.
pub(crate) fn write(path: &Path, contents: &str, replace: bool) -> Result<(), AppError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !check_dir(parent)? {
        fs::create_dir_all(parent)?;
    }
    let exists = check_file(path)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(contents.as_bytes())?;
    if exists && replace {
        tmp.as_file()
            .set_permissions(fs::metadata(path)?.permissions())?;
    }
    tmp.as_file().sync_all()?;
    let result = if replace {
        tmp.persist(path)
    } else {
        tmp.persist_noclobber(path)
    };
    result.map_err(|e| AppError::Io(format!("{}: {}", path.display(), e.error)))?;
    Ok(())
}
