#[path = "../../tests/support/mod.rs"]
mod support;
use gitcake_core::{
    models::{
        cake::NewCake,
        task::{NewTask, TaskPatch, TaskType},
    },
    repo::TaskRepo,
};
use std::{fs, path::Path, process::Command};

fn git(p: &Path, args: &[&str]) -> String {
    let o = support::isolated(&mut Command::new("git"), p)
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
    String::from_utf8(o.stdout).unwrap()
}
fn legacy(p: &Path, user: &str) {
    fs::create_dir_all(p.join(user)).unwrap();
    fs::write(p.join(user).join("abc.md"),"---\nid: abc\ntype: task\ntitle: test\nstatus: open\ncreated: 2026-01-01T10:00:00\n---\n\nnotes\n").unwrap();
}
#[test]
fn migration_leaves_unrelated_files_and_history_alone() {
    let tmp = support::fixture();
    let p = tmp.path();
    legacy(p, "alice");
    fs::create_dir(p.join("docs")).unwrap();
    fs::write(p.join("docs/README.md"), "keep").unwrap();
    fs::write(p.join("alice/photo"), "photo").unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-m", "original"]);
    let head = git(p, &["rev-parse", "HEAD"]);
    let r = TaskRepo::open(p).unwrap();
    assert_eq!(
        r.get_task("abc").unwrap().description.as_deref(),
        Some("notes")
    );
    assert_eq!(
        fs::read_to_string(p.join("docs/README.md")).unwrap(),
        "keep"
    );
    assert_eq!(fs::read_to_string(p.join("alice/photo")).unwrap(), "photo");
    assert_eq!(git(p, &["rev-parse", "HEAD"]), head);
}
#[test]
fn conflicting_legacy_ids_do_not_destroy_either_file() {
    let tmp = support::fixture();
    let p = tmp.path();
    legacy(p, "alice");
    legacy(p, "bob");
    assert!(TaskRepo::open(p).is_err());
    assert!(p.join("alice/abc.md").exists() && p.join("bob/abc.md").exists());
    assert!(!p.join("tasks/abc.md").exists());
}
#[test]
fn malformed_legacy_input_is_recoverable() {
    let tmp = support::fixture();
    let p = tmp.path();
    legacy(p, "alice");
    fs::write(p.join("alice/bad.md"), "---\nid: bad").unwrap();
    assert!(TaskRepo::open(p).is_err());
    assert!(p.join("alice/abc.md").exists() && p.join("alice/bad.md").exists());
}
#[test]
fn paths_are_confined_and_ambiguous_ids_fail() {
    let tmp = support::fixture();
    let p = tmp.path();
    let r = TaskRepo::open(p).unwrap();
    let t = r.create_task(NewTask::default()).unwrap();
    fs::write(p.join("outside.md"), "keep").unwrap();
    assert!(r.delete_task("../outside").is_err());
    assert!(p.join("outside.md").exists());
    fs::create_dir(p.join("bugs")).unwrap();
    let f = format!("{}.md", t.id);
    fs::copy(p.join("tasks").join(&f), p.join("bugs").join(&f)).unwrap();
    assert!(r.delete_task(&t.id).is_err());
    assert!(r.get_task(&t.id).is_err());
}
#[cfg(unix)]
#[test]
fn linked_folder_cannot_redirect_writes() {
    let tmp = support::fixture();
    let outside = tempfile::tempdir().unwrap();
    let r = TaskRepo::open(tmp.path()).unwrap();
    std::os::unix::fs::symlink(outside.path(), tmp.path().join("tasks")).unwrap();
    assert!(r.create_task(NewTask::default()).is_err());
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
}
#[test]
fn index_failure_does_not_delete_tracked_file() {
    let tmp = support::fixture();
    let p = tmp.path();
    let r = TaskRepo::open(p).unwrap();
    let t = r.create_task(NewTask::default()).unwrap();
    git(p, &["add", "tasks"]);
    fs::write(p.join(".git/index.lock"), "busy").unwrap();
    assert!(r.delete_task(&t.id).is_err());
    assert!(r.get_task(&t.id).is_ok());
}
#[test]
fn untracked_task_type_change_preserves_body() {
    let tmp = support::fixture();
    let r = TaskRepo::open(tmp.path()).unwrap();
    let t = r
        .create_task(NewTask {
            description: Some("!bite hello".into()),
            ..Default::default()
        })
        .unwrap();
    let moved = r.change_task_type(&t.id, TaskType::Bug).unwrap();
    assert_eq!(moved.bites[0].text, "hello");
    let edit = r
        .update_task(
            &t.id,
            TaskPatch {
                description: Some(Some("!!crumb done".into())),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(edit.bites.is_empty() && edit.crumbs[0].done);
}
#[test]
fn cake_roundtrip_and_dirty_state() {
    let tmp = support::fixture();
    let r = TaskRepo::open(tmp.path()).unwrap();
    let c = r
        .create_cake(NewCake {
            title: "a \"quote\" \\path\nnext".into(),
            owner: Some("a\"b".into()),
            description: Some("body".into()),
        })
        .unwrap();
    let saved = r.get_cake(&c.id).unwrap();
    assert_eq!(saved.title, c.title);
    assert_eq!(saved.owner, c.owner);
    assert_eq!(r.list_cakes().unwrap().len(), 1);
    assert!(r.has_local_changes().unwrap());
}
#[test]
fn push_cannot_commit_unrelated_staged_changes() {
    let tmp = support::fixture();
    let p = tmp.path();
    git(p, &["add", "gitcake.toml"]);
    git(p, &["commit", "-m", "init"]);
    fs::write(p.join("private"), "do not publish").unwrap();
    git(p, &["add", "private"]);
    let r = TaskRepo::open(p).unwrap();
    r.create_task(NewTask::default()).unwrap();
    assert!(r.push().is_err());
    assert_eq!(
        git(p, &["diff", "--cached", "--name-only", "--", "private"]),
        "private\n"
    );
}

#[test]
fn simultaneous_disjoint_patches_are_serialized() {
    let dir = support::fixture();
    let repo = TaskRepo::open(dir.path()).unwrap();
    let task = repo.create_task(NewTask::default()).unwrap();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for patch in [
            TaskPatch {
                title: Some("new".into()),
                ..Default::default()
            },
            TaskPatch {
                ai_flagged: Some(true),
                ..Default::default()
            },
        ] {
            let (barrier, repo, id) = (&barrier, &repo, &task.id);
            scope.spawn(move || {
                barrier.wait();
                repo.update_task(id, patch).unwrap();
            });
        }
    });
    let updated = repo.get_task(&task.id).unwrap();
    assert_eq!(updated.title, "new");
    assert!(updated.ai_flagged);
    assert!(repo.update_if_current(&task, TaskPatch::default()).is_err());
}
#[test]
fn init_escapes_names_and_does_not_replace_existing_config() {
    let tmp = support::fixture();
    let p = tmp.path();
    let name = "a \"name\"\nwith lines";
    assert!(TaskRepo::init(p, name).is_err());
    fs::remove_file(p.join("gitcake.toml")).unwrap();
    assert_eq!(TaskRepo::init(p, name).unwrap().info.name, name);
}
#[test]
fn malformed_folder_reports_a_warning() {
    let tmp = support::fixture();
    let r = TaskRepo::open(tmp.path()).unwrap();
    fs::write(tmp.path().join("tasks"), "not a directory").unwrap();
    assert!(!r.list_tasks().unwrap().1.is_empty());
    assert!(r.create_task(NewTask::default()).is_err());
}

#[test]
fn explicit_sync_between_clones_preserves_rejected_work() {
    let first = support::fixture();
    let a = first.path();
    let bare = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let b = second.path();
    git(a, &["add", "gitcake.toml"]);
    git(a, &["commit", "-m", "init"]);
    git(bare.path(), &["init", "--bare"]);
    let remote = bare.path().to_str().unwrap();
    git(a, &["remote", "add", "origin", remote]);
    git(a, &["push", "-u", "origin", "HEAD"]);
    git(b, &["clone", remote, "."]);
    git(b, &["config", "user.name", "Bob"]);
    git(b, &["config", "user.email", "bob@example.org"]);
    git(b, &["config", "commit.gpgsign", "false"]);
    let alice = TaskRepo::open(a).unwrap();
    let id = alice.create_task(NewTask::default()).unwrap().id;
    alice.push().unwrap();
    let bob = TaskRepo::open(b).unwrap();
    assert!(bob.get_task(&id).is_err());
    bob.sync().unwrap();
    assert_eq!(bob.get_task(&id).unwrap().owner.as_deref(), Some("alice"));

    alice.assign_task(&id, Some("carol".into())).unwrap();
    alice.push().unwrap();
    bob.assign_task(&id, Some("bob".into())).unwrap();
    assert!(bob.push().is_err());
    assert_eq!(bob.get_task(&id).unwrap().owner.as_deref(), Some("bob"));
    assert_eq!(bob.git_status().unwrap().0, 1);
    assert_eq!(
        git(bare.path(), &["rev-parse", "HEAD"]),
        git(a, &["rev-parse", "HEAD"])
    );
}
