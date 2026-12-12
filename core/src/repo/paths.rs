use super::*;

pub(super) fn validate_id(id: &str) -> Result<(), AppError> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(AppError::InvalidRepo(format!("invalid id {id:?}")));
    }
    Ok(())
}

pub(super) fn find_task_path(root: &Path, id: &str) -> Result<(PathBuf, TaskType), AppError> {
    validate_id(id)?;
    let mut found = None;
    for kind in [TaskType::Task, TaskType::Bug, TaskType::Incident] {
        let folder = type_folder(root, &kind);
        if !storage::check_dir(&folder)? {
            continue;
        }
        let path = folder.join(format!("{id}.md"));
        if storage::check_file(&path)? {
            if let Some((ref previous, _)) = found {
                return Err(AppError::InvalidRepo(format!(
                    "duplicate id {id} at {previous:?} and {}",
                    path.display()
                )));
            }
            found = Some((path, kind));
        }
    }
    found.ok_or_else(|| AppError::TaskNotFound(id.into()))
}

pub(super) fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

pub(super) fn hex_id(root: &Path, folders: &[&str]) -> Result<String, AppError> {
    for folder in folders {
        storage::check_dir(&root.join(folder))?;
    }
    use std::time::{SystemTime, UNIX_EPOCH};
    let base = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    let mut n = base ^ (pid * 6_364_136_223_846_793_005);

    for _ in 0..1024 {
        let id = format!("{:08x}", n & 0xFFFF_FFFF);
        let mut used = false;
        for folder in folders {
            used |= storage::check_file(&root.join(folder).join(format!("{id}.md")))?;
        }
        if !used {
            return Ok(id);
        }
        n = n.wrapping_add(1);
    }
    Err(AppError::InvalidRepo(
        "could not allocate a unique id".into(),
    ))
}
