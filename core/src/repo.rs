use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::{
    cake_file,
    error::AppError,
    git::GitRepo,
    models::{
        cake::{Cake, NewCake},
        config::{RepoConfig, RepoInfo},
        task::{NewTask, Task, TaskPatch, TaskStatus, TaskType},
    },
    task_file,
};

use crate::storage;
mod migration;
mod mutations;
mod paths;
use paths::{find_task_path, hex_id, rel_path, validate_id};
const MANAGED: [&str; 4] = ["tasks", "bugs", "incidents", "cakes"];

/// Cooperating writers lock the working directory. Closing the handle releases it.
fn write_guard(root: &Path) -> Result<fs::File, AppError> {
    let guard = fs::File::open(root)?;
    guard.lock()?;
    Ok(guard)
}

pub struct TaskRepo {
    git: GitRepo,
    pub info: RepoInfo,
}

impl TaskRepo {
    /// Opens a gitcake v2 repo. Auto-migrates v1 repos on first open.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, AppError> {
        let path = path.into();
        let git = GitRepo::new(&path);

        if !git.is_git_repo() {
            return Err(AppError::InvalidRepo("not a git repository".into()));
        }

        let toml_path = path.join("gitcake.toml");
        if !storage::check_file(&toml_path)? {
            return Err(AppError::InvalidRepo(
                "gitcake.toml not found — is this a gitcake repo?".into(),
            ));
        }

        let toml_str = fs::read_to_string(&toml_path)?;
        let config: RepoConfig =
            toml::from_str(&toml_str).map_err(|e| AppError::Parse(format!("gitcake.toml: {e}")))?;

        let username = git.get_username()?;
        let info = RepoInfo {
            name: config.name,
            path: path
                .to_str()
                .ok_or_else(|| AppError::InvalidRepo("repository path must be UTF-8".into()))?
                .to_owned(),
            username,
        };

        migration::migrate_if_needed(&path, &info.username)?;
        Ok(Self { git, info })
    }

    /// Initializes a plain git repo as a gitcake repo.
    pub fn init(path: impl Into<PathBuf>, name: &str) -> Result<Self, AppError> {
        let path = path.into();
        let git = GitRepo::new(&path);

        if !git.is_git_repo() {
            return Err(AppError::InvalidRepo("not a git repository".into()));
        }

        git.get_username()?;
        let guard = write_guard(&path)?;
        git.check_index(&[])?;
        let toml_content = toml::to_string(&RepoConfig { name: name.into() })
            .map_err(|e| AppError::Parse(e.to_string()))?;
        storage::write(&path.join("gitcake.toml"), &toml_content, false)?;
        git.commit("gitcake.toml", "init gitcake")?;
        drop(guard);
        Self::open(path)
    }
    // ── task queries ──────────────────────────────────────────────────────────

    /// Returns all tasks owned by the current user.
    pub fn list_tasks(&self) -> Result<(Vec<Task>, Vec<String>), AppError> {
        let root = Path::new(&self.info.path);
        let (all, warnings) = scan_all(root);
        let mine = all
            .into_iter()
            .filter(|t| t.owner.as_deref() == Some(&self.info.username))
            .collect();
        Ok((mine, warnings))
    }

    /// Returns all unowned tasks (the shared backlog).
    pub fn list_backlog_tasks(&self) -> Result<(Vec<Task>, Vec<String>), AppError> {
        let root = Path::new(&self.info.path);
        let (all, warnings) = scan_all(root);
        let backlog = all.into_iter().filter(|t| t.owner.is_none()).collect();
        Ok((backlog, warnings))
    }

    /// Returns all owned tasks grouped by owner. Used for planner view.
    pub fn list_team_tasks(&self) -> Result<Vec<(String, Task)>, AppError> {
        let root = Path::new(&self.info.path);
        let (all, _) = scan_all(root);
        let result = all
            .into_iter()
            .filter_map(|t| t.owner.clone().map(|o| (o, t)))
            .collect();
        Ok(result)
    }

    pub fn list_all_tasks(&self) -> Result<Vec<Task>, AppError> {
        let (all, _) = scan_all(Path::new(&self.info.path));
        Ok(all)
    }

    // ── sync ──────────────────────────────────────────────────────────────────

    /// Returns true if any type folder has uncommitted changes.
    pub fn has_local_changes(&self) -> Result<bool, AppError> {
        for folder in MANAGED {
            if self.git.has_local_changes(folder)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Runs `git pull`.
    pub fn pull(&self) -> Result<String, AppError> {
        let _guard = write_guard(Path::new(&self.info.path))?;
        self.git.pull()
    }

    /// Returns (commits ahead of remote, last push relative time), or None if no upstream.
    pub fn git_status(&self) -> Option<(u32, String)> {
        self.git.ahead_status()
    }

    /// Stages all type folders, commits, and pushes.
    pub fn push(&self) -> Result<String, AppError> {
        let root = Path::new(&self.info.path);
        let _guard = write_guard(root)?;
        self.push_locked(root)
    }

    fn push_locked(&self, root: &Path) -> Result<String, AppError> {
        self.git.check_index(&MANAGED)?;
        self.git.check_legacy_deletions(&MANAGED)?;
        for folder in MANAGED {
            if (storage::check_dir(&root.join(folder))? || self.git.tracked(folder)?)
                && self.git.has_local_changes(folder)?
            {
                self.git.stage(folder)?;
            }
        }
        self.git.check_index(&MANAGED)?;
        self.git
            .commit_staged(&format!("gitcake: {}", self.info.username))?;
        self.git.push()
    }
    // ── cake operations ───────────────────────────────────────────────────────

    pub fn scan_cakes(&self) -> (Vec<Cake>, Vec<String>) {
        cake_file::scan_cakes(&Path::new(&self.info.path).join("cakes"))
    }

    pub fn list_cakes(&self) -> Result<Vec<Cake>, AppError> {
        let (cakes, warnings) = self.scan_cakes();
        if !warnings.is_empty() {
            return Err(AppError::Parse(format!(
                "Unreadable cakes: {}",
                warnings.join(", ")
            )));
        }
        Ok(cakes)
    }

    pub fn create_cake(&self, args: NewCake) -> Result<Cake, AppError> {
        let folder = Path::new(&self.info.path).join("cakes");

        let root = Path::new(&self.info.path);
        let _guard = write_guard(root)?;
        let id = hex_id(root, &["cakes"])?;
        let cake = Cake {
            id: id.clone(),
            title: args.title,
            created: Local::now().naive_local(),
            owner: args.owner,
            description: args.description,
        };
        cake_file::create_cake(&folder.join(format!("{id}.md")), &cake)?;
        Ok(cake)
    }

    pub fn get_cake(&self, id: &str) -> Result<Cake, AppError> {
        validate_id(id)?;
        storage::check_dir(&Path::new(&self.info.path).join("cakes"))?;
        let path = Path::new(&self.info.path)
            .join("cakes")
            .join(format!("{id}.md"));
        cake_file::read_cake(&path)
    }

    /// Alias — backlog lives in the same type folders.
    pub fn push_backlog(&self) -> Result<String, AppError> {
        self.push()
    }

    /// Full sync: pull → commit type folders → push.
    pub fn sync(&self) -> Result<String, AppError> {
        let root = Path::new(&self.info.path);
        let _guard = write_guard(root)?;
        self.git.check_index(&MANAGED)?;
        self.git.check_legacy_deletions(&MANAGED)?;
        self.git.pull()?;
        self.push_locked(root)
    }

    // ── users ─────────────────────────────────────────────────────────────────

    /// Returns all known usernames by scanning owner fields across all type folders.
    /// Always includes the current user.
    pub fn list_users(&self) -> Result<Vec<String>, AppError> {
        let root = Path::new(&self.info.path);
        let (all, _) = scan_all(root);
        let mut users: HashSet<String> = all.into_iter().filter_map(|t| t.owner).collect();
        users.insert(self.info.username.clone());
        let mut sorted: Vec<String> = users.into_iter().collect();
        sorted.sort();
        Ok(sorted)
    }

    /// Fetches a single task by ID.
    pub fn get_task(&self, id: &str) -> Result<Task, AppError> {
        let root = Path::new(&self.info.path);
        let (path, task_type) = find_task_path(root, id)?;

        let task = task_file::read_task(&path, task_type)?;
        if task.id != id {
            return Err(AppError::Parse(format!(
                "id mismatch in {}",
                path.display()
            )));
        }
        Ok(task)
    }
    // ── path helpers (for TUI detail view) ───────────────────────────────────

    pub fn find_task_file_path(&self, id: &str) -> Option<PathBuf> {
        find_task_path(Path::new(&self.info.path), id)
            .ok()
            .map(|(p, _)| p)
    }
}

// ── module-level helpers ──────────────────────────────────────────────────────

pub fn type_folder(root: &Path, t: &TaskType) -> PathBuf {
    match t {
        TaskType::Task => root.join("tasks"),
        TaskType::Bug => root.join("bugs"),
        TaskType::Incident => root.join("incidents"),
    }
}

pub fn type_from_folder_name(name: &str) -> Option<TaskType> {
    match name {
        "tasks" => Some(TaskType::Task),
        "bugs" => Some(TaskType::Bug),
        "incidents" => Some(TaskType::Incident),
        _ => None,
    }
}

fn scan_all(root: &Path) -> (Vec<Task>, Vec<String>) {
    let mut tasks = Vec::new();
    let mut warnings = Vec::new();
    for (name, task_type) in [
        ("tasks", TaskType::Task),
        ("bugs", TaskType::Bug),
        ("incidents", TaskType::Incident),
    ] {
        match task_file::scan_type_folder(&root.join(name), task_type) {
            Ok((mut t, mut w)) => {
                tasks.append(&mut t);
                warnings.append(&mut w);
            }
            Err(e) => warnings.push(format!("{name}: {e}")),
        }
    }
    (tasks, warnings)
}

#[cfg(test)]
mod tests;
