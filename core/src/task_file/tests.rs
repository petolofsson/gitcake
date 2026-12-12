use super::*;
use crate::models::task::{TaskStatus, TaskType};
use tempfile::TempDir;

fn dt(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, DATETIME_FMT).unwrap()
}

fn minimal_task_content() -> &'static str {
    "---\nid: \"001\"\ntitle: Fix login\nstatus: open\ncreated: 2026-05-29T09:14:00\ndone: \n---\n"
}

// ── parse ─────────────────────────────────────────────────────────────────

#[test]
fn parse_minimal_task() {
    let task = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    assert_eq!(task.id, "001");
    assert_eq!(task.task_type, TaskType::Task);
    assert_eq!(task.title, "Fix login");
    assert_eq!(task.status, TaskStatus::Open);
    assert_eq!(task.created, dt("2026-05-29T09:14:00"));
    assert!(task.done.is_none());
    assert!(task.description.is_none());
    assert!(task.owner.is_none());
}

#[test]
fn parse_task_with_done_timestamp() {
    let content = "---\nid: \"002\"\ntitle: Crash on load\nstatus: done\ncreated: 2026-05-29T09:00:00\ndone: 2026-05-29T17:30:00\n---\n";
    let task = parse_task_content(content, TaskType::Bug).unwrap();
    assert_eq!(task.task_type, TaskType::Bug);
    assert_eq!(task.status, TaskStatus::Done);
    assert_eq!(task.done, Some(dt("2026-05-29T17:30:00")));
}

#[test]
fn parse_task_with_owner() {
    let content = "---\nid: \"003\"\ntitle: My task\nstatus: in-progress\ncreated: 2026-05-29T09:00:00\ndone: \nowner: \"alice-smith\"\n---\n";
    let task = parse_task_content(content, TaskType::Task).unwrap();
    assert_eq!(task.owner.as_deref(), Some("alice-smith"));
}

#[test]
fn parse_task_with_description() {
    let content = "---\nid: \"003\"\ntitle: DB outage\nstatus: in-progress\ncreated: 2026-05-29T10:00:00\ndone: \n---\n\nDatabase went down at 10am. Investigating.\n";
    let task = parse_task_content(content, TaskType::Incident).unwrap();
    assert_eq!(task.task_type, TaskType::Incident);
    assert_eq!(task.status, TaskStatus::InProgress);
    assert_eq!(
        task.description.as_deref(),
        Some("Database went down at 10am. Investigating.")
    );
}

#[test]
fn parse_title_with_special_chars() {
    let content = "---\nid: \"004\"\ntitle: \"Fix \\\"quoted\\\" title\"\nstatus: open\ncreated: 2026-05-29T09:00:00\ndone: \n---\n";
    let task = parse_task_content(content, TaskType::Task).unwrap();
    assert_eq!(task.title, "Fix \"quoted\" title");
}

#[test]
fn parse_errors_on_missing_frontmatter() {
    let result = parse_task_content("no frontmatter here", TaskType::Task);
    assert!(matches!(result, Err(AppError::Parse(_))));
}

// ── serialize ─────────────────────────────────────────────────────────────

#[test]
fn serialize_round_trip_no_done_no_description() {
    let original = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    let serialized = serialize_task(&original);
    let reparsed = parse_task_content(&serialized, TaskType::Task).unwrap();

    assert_eq!(reparsed.id, original.id);
    assert_eq!(reparsed.title, original.title);
    assert_eq!(reparsed.status, original.status);
    assert_eq!(reparsed.created, original.created);
    assert_eq!(reparsed.done, original.done);
    assert_eq!(reparsed.description, original.description);
}

#[test]
fn serialize_round_trip_with_done_and_description() {
    let content = "---\nid: \"005\"\ntitle: Memory leak\nstatus: done\ncreated: 2026-05-29T08:00:00\ndone: 2026-05-29T12:00:00\n---\n\nFound in the renderer thread.\n";
    let original = parse_task_content(content, TaskType::Bug).unwrap();
    let serialized = serialize_task(&original);
    let reparsed = parse_task_content(&serialized, TaskType::Bug).unwrap();

    assert_eq!(reparsed.done, original.done);
    assert_eq!(reparsed.description, original.description);
}

#[test]
fn serialize_omits_type_field() {
    let original = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    let serialized = serialize_task(&original);
    assert!(
        !serialized.contains("type:"),
        "type: should not appear in v2 files"
    );
}

#[test]
fn yaml_str_escapes_double_quotes() {
    assert_eq!(yaml_str("say \"hello\""), r#""say \"hello\"""#);
}

#[test]
fn yaml_str_escapes_backslashes() {
    assert_eq!(yaml_str("C:\\path"), r#""C:\\path""#);
}

#[test]
fn yaml_str_escapes_newline_and_tab() {
    assert_eq!(yaml_str("line1\nline2"), r#""line1\nline2""#);
    assert_eq!(yaml_str("col1\tcol2"), r#""col1\tcol2""#);
    assert_eq!(yaml_str("a\rb"), r#""a\rb""#);
}

#[test]
fn round_trip_title_with_newline() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("001.md");
    let mut task = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    task.title = "line1\nline2".to_string();
    write_task(&path, &task).unwrap();
    let back = read_task(&path, TaskType::Task).unwrap();
    assert_eq!(back.title, "line1\nline2");
}

// ── filesystem ───────────────────────────────────────────────────────────

#[test]
fn write_and_read_round_trip() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("001.md");

    let task = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    write_task(&path, &task).unwrap();
    let read_back = read_task(&path, TaskType::Task).unwrap();

    assert_eq!(read_back.id, task.id);
    assert_eq!(read_back.title, task.title);
    assert_eq!(read_back.created, task.created);
}

#[test]
fn write_task_creates_parent_dirs() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("tasks").join("001.md");
    let task = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    write_task(&path, &task).unwrap();
    assert!(path.exists());
}

// ── scan_type_folder ──────────────────────────────────────────────────────

#[test]
fn scan_returns_empty_for_missing_folder() {
    let dir = TempDir::new().unwrap();
    let (tasks, warnings) = scan_type_folder(&dir.path().join("tasks"), TaskType::Task).unwrap();
    assert!(tasks.is_empty());
    assert!(warnings.is_empty());
}

#[test]
fn scan_finds_tasks_in_folder() {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("tasks");
    fs::create_dir_all(&folder).unwrap();

    let task = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    write_task(&folder.join("001.md"), &task).unwrap();

    let (tasks, warnings) = scan_type_folder(&folder, TaskType::Task).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].task_type, TaskType::Task);
    assert!(warnings.is_empty());
}

#[test]
fn scan_ignores_non_md_files() {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("bugs");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("notes.txt"), "not a task").unwrap();
    fs::write(folder.join(".gitkeep"), "").unwrap();

    let (tasks, warnings) = scan_type_folder(&folder, TaskType::Bug).unwrap();
    assert!(tasks.is_empty());
    assert!(warnings.is_empty());
}

#[test]
fn scan_skips_malformed_file_and_reports_warning() {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("tasks");
    fs::create_dir_all(&folder).unwrap();

    let task = parse_task_content(minimal_task_content(), TaskType::Task).unwrap();
    write_task(&folder.join("001.md"), &task).unwrap();
    fs::write(folder.join("002.md"), "not valid yaml frontmatter").unwrap();

    let (tasks, warnings) = scan_type_folder(&folder, TaskType::Task).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, "001");
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0], "002.md");
}
