use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::AppError;

fn abbrev_relative(s: &str) -> String {
    s.replace(" days ago", "d ago")
        .replace(" day ago", "d ago")
        .replace(" hours ago", "h ago")
        .replace(" hour ago", "h ago")
        .replace(" minutes ago", "m ago")
        .replace(" minute ago", "m ago")
        .replace(" weeks ago", "w ago")
        .replace(" week ago", "w ago")
        .replace(" months ago", "mo ago")
        .replace(" month ago", "mo ago")
}

pub struct GitRepo {
    pub path: PathBuf,
}

impl GitRepo {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns true if `path` contains a `.git` entry (file or directory).
    pub fn is_git_repo(&self) -> bool {
        self.path.join(".git").exists()
    }

    /// Returns true if the repo has at least one remote configured.
    pub fn has_remote(&self) -> Result<bool, AppError> {
        let out = self.run_git(&["remote"])?;
        Ok(!out.is_empty())
    }

    /// Reads `git config user.name` from the repo context and derives
    /// the username: lowercased with spaces replaced by hyphens.
    /// Returns `AppError::UserNotConfigured` if user.name is unset or empty.
    /// Returns `AppError::UsernameInvalid` if user.name contains non-ASCII
    /// characters that would produce an unsafe or ambiguous folder name.
    pub fn get_username(&self) -> Result<String, AppError> {
        let name = self
            .run_git(&["config", "user.name"])
            .map_err(|_| AppError::UserNotConfigured)?;
        if name.is_empty() {
            return Err(AppError::UserNotConfigured);
        }
        let username = name.to_lowercase().replace(' ', "-");
        if !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(AppError::UsernameInvalid(name));
        }
        Ok(username)
    }

    /// Returns true if there are staged or unstaged changes under `folder`
    /// (relative to the repo root). Used to decide whether to show the
    /// on-exit push prompt.
    pub fn has_local_changes(&self, folder: &str) -> Result<bool, AppError> {
        let out = self.run_git(&["status", "--porcelain", "--", folder])?;
        Ok(!out.is_empty())
    }

    /// Runs `git pull` and returns stdout.
    pub fn pull(&self) -> Result<String, AppError> {
        self.run_git(&["pull"])
    }

    /// Moves `from` to `to` (both relative to the repo root) via `git mv`,
    /// creating the destination directory if it does not exist.
    pub fn move_file(&self, from: &Path, to: &Path) -> Result<(), AppError> {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(self.path.join(parent))?;
        }
        self.run_git(&["mv", "--", &from.to_string_lossy(), &to.to_string_lossy()])?;
        Ok(())
    }

    /// Stages all changes under `folder` and commits with `message`.
    /// Returns `Ok` with a "nothing to commit" note if the working tree
    /// is clean — does not treat that as an error.
    pub fn commit(&self, folder: &str, message: &str) -> Result<String, AppError> {
        if !self.has_local_changes(folder)? {
            return Ok("Nothing to commit".to_string());
        }
        self.check_index(&[folder])?;
        self.stage(folder)?;
        self.run_git(&["commit", "-m", message])
    }

    /// Stages changes under `path` (relative to repo root) without committing.
    /// Used when building a single commit from multiple paths.
    pub fn stage(&self, path: &str) -> Result<(), AppError> {
        self.run_git(&["add", "--", path])?;
        Ok(())
    }

    /// Commits whatever is currently staged. Treats "nothing to commit" as
    /// `Ok` rather than an error.
    pub fn commit_staged(&self, message: &str) -> Result<String, AppError> {
        if self
            .run_git(&["diff", "--cached", "--name-only", "-z"])?
            .is_empty()
        {
            return Ok("Nothing to commit".into());
        }
        self.run_git(&["commit", "-m", message])
    }

    /// Never mix unrelated index entries into a gitcake commit.
    pub(crate) fn check_index(&self, allowed: &[&str]) -> Result<(), AppError> {
        let staged = self.run_git(&["diff", "--cached", "--name-only", "--no-renames", "-z"])?;
        for path in staged.split_terminator('\0') {
            if !allowed
                .iter()
                .any(|prefix| Path::new(path).starts_with(prefix))
            {
                return Err(AppError::Git(format!(
                    "Review and commit or unstage changes outside gitcake first ({path})"
                )));
            }
        }
        Ok(())
    }

    /// Legacy removals outside managed directories require a reviewed migration commit.
    pub(crate) fn check_legacy_deletions(&self, managed: &[&str]) -> Result<(), AppError> {
        let deleted = self.run_git(&["ls-files", "--deleted", "-z"])?;
        for name in deleted.split_terminator('\0') {
            let path = Path::new(name);
            if name.ends_with(".md")
                && !managed.iter().any(|prefix| path.starts_with(prefix))
                && managed.iter().any(|folder| {
                    self.path
                        .join(folder)
                        .join(path.file_name().unwrap_or_default())
                        .is_file()
                })
            {
                return Err(AppError::Git(format!(
                    "Review and commit the layout migration before pushing ({name})"
                )));
            }
        }
        Ok(())
    }

    pub(crate) fn tracked(&self, path: &str) -> Result<bool, AppError> {
        Ok(!self.run_git(&["ls-files", "-z", "--", path])?.is_empty())
    }

    /// Fall back to filesystem removal only for a confirmed untracked file.
    pub fn remove_tracked(&self, path: &str) -> Result<(), AppError> {
        if self.tracked(path)? {
            self.run_git(&["rm", "--force", "--", path])?;
        } else {
            std::fs::remove_file(self.path.join(path))?;
        }
        Ok(())
    }

    /// Runs `git push` and returns stdout.
    pub fn push(&self) -> Result<String, AppError> {
        self.run_git(&["push"])
    }

    /// Returns (commits_ahead_of_remote, last_push_relative_time).
    /// Returns None if there is no upstream or the git calls fail.
    pub fn ahead_status(&self) -> Option<(u32, String)> {
        let count: u32 = self
            .run_git(&["rev-list", "--count", "@{u}..HEAD"])
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let raw = self.run_git(&["log", "-1", "--format=%cr", "@{u}"]).ok()?;
        let time = abbrev_relative(raw.trim());
        if time.is_empty() {
            return None;
        }
        Some((count, time))
    }

    // ── private ──────────────────────────────────────────────────────────────

    fn run_git(&self, args: &[&str]) -> Result<String, AppError> {
        let mut command = Command::new("git");
        #[cfg(test)]
        command
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        let output = command
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .args(args)
            .current_dir(&self.path)
            .output()
            .map_err(|e| AppError::Git(format!("failed to run git: {e}")))?;

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            Ok(if args.contains(&"-z") {
                stdout.into_owned()
            } else {
                stdout.trim().to_owned()
            })
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            Err(AppError::Git(if stderr.is_empty() {
                stdout
            } else {
                stderr
            }))
        }
    }
}

// ── tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests;
