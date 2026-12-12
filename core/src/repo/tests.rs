use super::*;
use std::process::Command;
use tempfile::TempDir;

fn git_cmd(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git command failed");
    assert!(out.status.success(), "{args:?} {out:?}");
}

fn make_repo(username: &str) -> (TempDir, TaskRepo) {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    git_cmd(p, &["init"]);
    git_cmd(p, &["config", "user.name", username]);
    git_cmd(p, &["config", "user.email", "test@example.com"]);
    fs::write(p.join("gitcake.toml"), "name = \"test\"\n").unwrap();
    git_cmd(p, &["add", "."]);
    git_cmd(p, &["commit", "-m", "init"]);
    let repo = TaskRepo::open(p).unwrap();
    (dir, repo)
}

fn make_repo_with_remote(username: &str) -> (TempDir, TempDir, TaskRepo) {
    let (work_dir, repo) = make_repo(username);
    let bare_dir = TempDir::new().unwrap();
    git_cmd(bare_dir.path(), &["init", "--bare"]);
    git_cmd(
        work_dir.path(),
        &[
            "remote",
            "add",
            "origin",
            &bare_dir.path().to_string_lossy(),
        ],
    );
    git_cmd(work_dir.path(), &["push", "-u", "origin", "HEAD"]);
    (work_dir, bare_dir, repo)
}

// ── open ──────────────────────────────────────────────────────────────────

#[test]
fn open_succeeds_on_valid_repo() {
    let (dir, repo) = make_repo("Alice Smith");
    assert_eq!(repo.info.username, "alice-smith");
    assert_eq!(repo.info.name, "test");
    drop(dir);
}

#[test]
fn open_no_personal_folder_created() {
    let (dir, repo) = make_repo("Alice Smith");
    assert!(
        !Path::new(&repo.info.path).join("alice-smith").exists(),
        "v2 should not create personal folders"
    );
    drop(dir);
}

#[test]
fn open_fails_on_plain_directory() {
    let dir = TempDir::new().unwrap();
    assert!(matches!(
        TaskRepo::open(dir.path()),
        Err(AppError::InvalidRepo(_))
    ));
}

#[test]
fn open_fails_without_gitcake_toml() {
    let dir = TempDir::new().unwrap();
    git_cmd(dir.path(), &["init"]);
    git_cmd(dir.path(), &["config", "user.name", "Alice"]);
    assert!(matches!(
        TaskRepo::open(dir.path()),
        Err(AppError::InvalidRepo(_))
    ));
}

#[test]
fn open_fails_if_user_name_not_configured() {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    git_cmd(p, &["init"]);
    git_cmd(p, &["config", "--local", "user.name", ""]);
    fs::write(p.join("gitcake.toml"), "name = \"test\"\n").unwrap();
    assert!(matches!(
        TaskRepo::open(p),
        Err(AppError::UserNotConfigured)
    ));
}

// ── list_tasks ────────────────────────────────────────────────────────────

#[test]
fn list_tasks_empty_on_fresh_repo() {
    let (dir, repo) = make_repo("Alice Smith");
    let (tasks, warnings) = repo.list_tasks().unwrap();
    assert!(tasks.is_empty());
    assert!(warnings.is_empty());
    drop(dir);
}

#[test]
fn list_tasks_returns_only_owned_tasks() {
    let (dir, repo) = make_repo("Alice Smith");
    repo.create_task(NewTask {
        title: "Mine".into(),
        task_type: TaskType::Task,
        ..Default::default()
    })
    .unwrap();
    repo.create_backlog_task(NewTask {
        title: "Unowned".into(),
        task_type: TaskType::Bug,
        ..Default::default()
    })
    .unwrap();
    let (tasks, _) = repo.list_tasks().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title, "Mine");
    assert_eq!(tasks[0].owner.as_deref(), Some("alice-smith"));
    drop(dir);
}

// ── list_backlog_tasks ────────────────────────────────────────────────────

#[test]
fn list_backlog_returns_only_unowned_tasks() {
    let (dir, repo) = make_repo("Alice Smith");
    repo.create_task(NewTask {
        title: "Mine".into(),
        task_type: TaskType::Task,
        ..Default::default()
    })
    .unwrap();
    repo.create_backlog_task(NewTask {
        title: "Shared".into(),
        task_type: TaskType::Bug,
        ..Default::default()
    })
    .unwrap();
    let (backlog, _) = repo.list_backlog_tasks().unwrap();
    assert_eq!(backlog.len(), 1);
    assert_eq!(backlog[0].title, "Shared");
    assert!(backlog[0].owner.is_none());
    drop(dir);
}

// ── create_task ───────────────────────────────────────────────────────────

#[test]
fn create_task_writes_to_type_folder() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "Fix login".into(),
            task_type: TaskType::Bug,
            ..Default::default()
        })
        .unwrap();

    assert_eq!(task.id.len(), 8);
    assert!(task.id.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(task.task_type, TaskType::Bug);
    assert_eq!(task.owner.as_deref(), Some("alice-smith"));
    assert!(Path::new(&repo.info.path)
        .join(format!("bugs/{}.md", task.id))
        .exists());
    // No personal folder created
    assert!(!Path::new(&repo.info.path).join("alice-smith").exists());
    drop(dir);
}

#[test]
fn create_backlog_task_has_no_owner() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_backlog_task(NewTask {
            title: "Shared".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    assert!(task.owner.is_none());
    assert!(Path::new(&repo.info.path)
        .join(format!("tasks/{}.md", task.id))
        .exists());
    drop(dir);
}

// ── claim ─────────────────────────────────────────────────────────────────

#[test]
fn claim_sets_owner_no_file_move() {
    let (dir, repo) = make_repo("Alice Smith");
    let backlog = repo
        .create_backlog_task(NewTask {
            title: "Team item".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    let id = backlog.id.clone();
    let original_path = Path::new(&repo.info.path).join(format!("tasks/{id}.md"));
    assert!(original_path.exists());

    let claimed = repo.claim_backlog_task(&id).unwrap();
    assert_eq!(claimed.owner.as_deref(), Some("alice-smith"));
    assert_eq!(claimed.status, TaskStatus::Open);
    // File stays in same location
    assert!(
        original_path.exists(),
        "file should stay in tasks/ after claim"
    );
    drop(dir);
}

#[test]
fn claim_fails_if_already_owned() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "Mine".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    assert!(matches!(
        repo.claim_backlog_task(&task.id),
        Err(AppError::InvalidRepo(_))
    ));
    drop(dir);
}

// ── move_task_to_backlog ──────────────────────────────────────────────────

#[test]
fn move_to_backlog_clears_owner() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "My task".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    let id = task.id.clone();
    repo.move_task_to_backlog(&id).unwrap();

    let (backlog, _) = repo.list_backlog_tasks().unwrap();
    assert_eq!(backlog.len(), 1);
    assert!(backlog[0].owner.is_none());
    // File stays in tasks/
    assert!(Path::new(&repo.info.path)
        .join(format!("tasks/{id}.md"))
        .exists());
    drop(dir);
}

// ── mark_task_done ────────────────────────────────────────────────────────

#[test]
fn mark_task_done_stays_in_type_folder() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "Task".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    let id = task.id.clone();
    let task = repo.mark_task_done(&id).unwrap();
    assert_eq!(task.status, TaskStatus::Done);
    assert!(task.done.is_some());
    // File stays in tasks/, no completed/ folder created
    assert!(Path::new(&repo.info.path)
        .join(format!("tasks/{id}.md"))
        .exists());
    assert!(!Path::new(&repo.info.path).join("completed").exists());
    drop(dir);
}

// ── set_task_in_progress ──────────────────────────────────────────────────

#[test]
fn set_task_in_progress_changes_status() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "Task".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    let task = repo.set_task_in_progress(&task.id).unwrap();
    assert_eq!(task.status, TaskStatus::InProgress);
    drop(dir);
}

#[test]
fn set_task_in_progress_cycles_back_from_done() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "Task".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    let id = task.id.clone();
    repo.mark_task_done(&id).unwrap();
    let task = repo.set_task_in_progress(&id).unwrap();
    assert_eq!(task.status, TaskStatus::InProgress);
    assert!(task.done.is_none());
    drop(dir);
}

// ── assign_task ───────────────────────────────────────────────────────────

#[test]
fn assign_task_changes_owner_no_file_move() {
    let (dir, repo) = make_repo("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "Hand off".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    let id = task.id.clone();
    let original_path = Path::new(&repo.info.path).join(format!("tasks/{id}.md"));

    let updated = repo.assign_task(&id, Some("bob-jones".into())).unwrap();
    assert_eq!(updated.owner.as_deref(), Some("bob-jones"));
    // File stays in same place
    assert!(original_path.exists());
    drop(dir);
}

// ── push ──────────────────────────────────────────────────────────────────

#[test]
fn push_stages_type_folders_no_completed_created() {
    let (work_dir, bare_dir, repo) = make_repo_with_remote("Alice Smith");
    let task = repo
        .create_task(NewTask {
            title: "Task".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    let id = task.id.clone();
    repo.mark_task_done(&id).unwrap();
    repo.push().unwrap();

    // Task stays in tasks/, no completed/ folder
    assert!(Path::new(&repo.info.path)
        .join(format!("tasks/{id}.md"))
        .exists());
    assert!(!Path::new(&repo.info.path).join("completed").exists());
    drop(work_dir);
    drop(bare_dir);
}

// ── list_users ────────────────────────────────────────────────────────────

#[test]
fn list_users_includes_current_user() {
    let (dir, repo) = make_repo("Alice Smith");
    let users = repo.list_users().unwrap();
    assert!(users.contains(&"alice-smith".to_string()));
    drop(dir);
}

#[test]
fn list_users_discovers_owners_from_tasks() {
    let (dir, repo) = make_repo("Alice Smith");
    // Create a task then manually set owner to another user
    let task = repo
        .create_task(NewTask {
            title: "Task".into(),
            task_type: TaskType::Task,
            ..Default::default()
        })
        .unwrap();
    repo.assign_task(&task.id, Some("bob-jones".into()))
        .unwrap();
    let users = repo.list_users().unwrap();
    assert!(users.contains(&"bob-jones".to_string()));
    drop(dir);
}

// ── v1 migration ──────────────────────────────────────────────────────────

#[test]
fn open_migrates_v1_personal_tasks() {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    git_cmd(p, &["init"]);
    git_cmd(p, &["config", "user.name", "Alice Smith"]);
    git_cmd(p, &["config", "user.email", "test@example.com"]);
    fs::write(p.join("gitcake.toml"), "name = \"test\"\n").unwrap();

    // Create v1 structure
    fs::create_dir_all(p.join("alice-smith")).unwrap();
    fs::write(
            p.join("alice-smith/aabbccdd.md"),
            "---\nid: \"aabbccdd\"\ntype: task\ntitle: Old task\nstatus: in-progress\ncreated: 2026-05-01T10:00:00\ndone: \n---\n",
        ).unwrap();

    git_cmd(p, &["add", "."]);
    git_cmd(p, &["commit", "-m", "init"]);

    let repo = TaskRepo::open(p).unwrap();
    let (tasks, _) = repo.list_tasks().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title, "Old task");
    assert_eq!(tasks[0].owner.as_deref(), Some("alice-smith"));
    assert_eq!(tasks[0].task_type, TaskType::Task);
    // Old folder gone, new folder exists
    assert!(!p.join("alice-smith").exists());
    assert!(p.join("tasks/aabbccdd.md").exists());
    drop(dir);
}

#[test]
fn open_migrates_v1_backlog() {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    git_cmd(p, &["init"]);
    git_cmd(p, &["config", "user.name", "Alice Smith"]);
    git_cmd(p, &["config", "user.email", "test@example.com"]);
    fs::write(p.join("gitcake.toml"), "name = \"test\"\n").unwrap();
    fs::create_dir_all(p.join("alice-smith")).unwrap(); // trigger migration
    fs::create_dir_all(p.join("backlog")).unwrap();
    fs::write(
            p.join("backlog/11223344.md"),
            "---\nid: \"11223344\"\ntype: bug\ntitle: Backlog bug\nstatus: open\ncreated: 2026-05-01T10:00:00\ndone: \n---\n",
        ).unwrap();
    git_cmd(p, &["add", "."]);
    git_cmd(p, &["commit", "-m", "init"]);

    let repo = TaskRepo::open(p).unwrap();
    let (backlog, _) = repo.list_backlog_tasks().unwrap();
    assert_eq!(backlog.len(), 1);
    assert_eq!(backlog[0].title, "Backlog bug");
    assert!(backlog[0].owner.is_none());
    assert_eq!(backlog[0].task_type, TaskType::Bug);
    assert!(!p.join("backlog").exists());
    drop(dir);
}
