//! Compatibility for the v1 owner-directory layout. Opening never stages or commits.
use super::*;

struct Transfer {
    source: PathBuf,
    destination: PathBuf,
    original: String,
    task: Task,
}

pub(super) fn migrate_if_needed(root: &Path, username: &str) -> Result<(), AppError> {
    if MANAGED.contains(&username)
        || root.join("tasks").try_exists()?
        || !storage::check_dir(&root.join(username))?
    {
        return Ok(());
    }
    let _guard = write_guard(root)?;
    // A competing opener may have finished while we waited.
    if root.join("tasks").try_exists()? || !storage::check_dir(&root.join(username))? {
        return Ok(());
    }
    let transfers = plan(root, username)?;
    // No original is removed until every destination has been published and checked.
    for item in &transfers {
        task_file::create_task(&item.destination, &item.task)?;
        let saved = task_file::read_task(&item.destination, item.task.task_type.clone())?;
        if saved != item.task {
            return Err(AppError::Parse(format!(
                "Migration verification failed for {}",
                item.source.display()
            )));
        }
    }
    for item in transfers {
        storage::check_file(&item.source)?;
        if fs::read_to_string(&item.source)? != item.original {
            return Err(AppError::InvalidRepo(format!(
                "Changed during migration: {}",
                item.source.display()
            )));
        }
        fs::remove_file(&item.source)?;
        if let Some(parent) = item.source.parent() {
            // Only empty directories are eligible for cleanup.
            if fs::read_dir(parent)?.next().is_none() {
                fs::remove_dir(parent)?;
            }
        }
    }
    Ok(())
}

fn plan(root: &Path, username: &str) -> Result<Vec<Transfer>, AppError> {
    let mut transfers = Vec::new();
    let mut ids = HashSet::new();
    let mut folders = vec![(root.join("backlog"), None)];
    for base in [root.to_owned(), root.join("completed")] {
        if !storage::check_dir(&base)? {
            continue;
        }
        for entry in fs::read_dir(&base)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !entry.file_type()?.is_dir()
                || name.starts_with('.')
                || MANAGED.contains(&name.as_str())
                || matches!(name.as_str(), "backlog" | "completed")
            {
                continue;
            }
            folders.push((entry.path(), Some(name)));
        }
    }
    for (folder, owner) in folders {
        for source in storage::markdown_files(&folder)? {
            storage::check_file(&source)?;
            let original = fs::read_to_string(&source)?;
            // Ordinary documentation in other directories is outside the migration.
            if owner.as_deref().is_some_and(|s| s != username)
                && !original
                    .lines()
                    .skip(1)
                    .take_while(|line| line.trim() != "---")
                    .any(|line| line.starts_with("type:"))
            {
                continue;
            }
            let task = legacy_task(&source, owner.clone())?;
            if !ids.insert(task.id.clone())
                || !matches!(
                    find_task_path(root, &task.id),
                    Err(AppError::TaskNotFound(_))
                )
            {
                return Err(AppError::InvalidRepo(format!(
                    "Cannot safely migrate {}. Check for duplicate IDs and invalid paths.",
                    source.display()
                )));
            }
            let destination = type_folder(root, &task.task_type).join(format!("{}.md", task.id));
            transfers.push(Transfer {
                source,
                destination,
                original,
                task,
            });
        }
    }
    Ok(transfers)
}

fn legacy_task(source: &Path, owner: Option<String>) -> Result<Task, AppError> {
    let (fm, description) = task_file::read_v1_task(source)?;
    validate_id(&fm.id)?;
    if source.file_stem().and_then(|s| s.to_str()) != Some(&fm.id) {
        return Err(AppError::Parse(format!(
            "id mismatch in {}",
            source.display()
        )));
    }
    let done = fm
        .done
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(task_file::parse_dt)
        .transpose()?;
    let (bites, crumbs) = description
        .as_deref()
        .map(task_file::parse_bites_crumbs)
        .unwrap_or_default();
    Ok(Task {
        id: fm.id,
        task_type: fm.task_type,
        title: fm.title,
        status: fm.status,
        created: task_file::parse_dt(&fm.created)?,
        done,
        description,
        owner,
        priority: Default::default(),
        ai_flagged: false,
        order: None,
        parent_id: None,
        cake_id: None,
        bites,
        crumbs,
    })
}
