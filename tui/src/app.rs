use std::{
    fs,
    path::{Path, PathBuf},
};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use gitcake_core::{
    models::{
        cake::{Cake, NewCake},
        task::{NewTask, Priority, Task, TaskPatch, TaskStatus, TaskType},
    },
    repo::TaskRepo,
};

use tui_input::Input;

use crate::config::{Config, NavGlyphs};

mod create;
mod detail;
mod dialogs;
mod editor;
mod list;
mod planner;
mod selection;
mod setup;
#[cfg(test)]
mod tests;
use selection::*;
pub(crate) use selection::{filter_matches_with_cakes, standalone};
const DESCRIPTION_MAX_CHARS: usize = 850;
const DESC_TOO_LONG_MSG: &str = "Whoa there buddy, this is a task tracker, not The Lord of The Rings! Keep it under 850 characters.";

fn desc_too_long(len: usize) -> String {
    format!("{DESC_TOO_LONG_MSG} ({len}/{DESCRIPTION_MAX_CHARS})")
}

const CREATE_EDITOR_TEMPLATE: &str = "\
# Write title here

## Description:

";

fn parse_create_editor_output(s: &str) -> (String, Option<String>) {
    let title = s
        .lines()
        .next()
        .map(|l| l.trim_start_matches('#').trim().to_string())
        .unwrap_or_default();
    let marker = "## Description:";
    let description = s
        .find(marker)
        .map(|pos| s[pos + marker.len()..].trim().to_string())
        .filter(|d| !d.is_empty());
    (title, description)
}

// ── context ───────────────────────────────────────────────────────────────────

#[derive(PartialEq, Clone, Copy)]
pub enum TaskContext {
    Personal,
    Backlog,
}

// ── screens ───────────────────────────────────────────────────────────────────

pub enum Screen {
    Setup {
        input: String,
        error: Option<String>,
        /// True when reached via Ctrl+O from task list; Esc returns instead of quitting.
        can_cancel: bool,
    },
    InitRepo {
        path: String,
        name: String,
        error: Option<String>,
    },
    TaskList {
        tasks: Vec<Task>,
        selected: usize,
        message: Option<String>,
    },
    Detail {
        task: Task,
        siblings: Vec<Task>,
        message: Option<String>,
        selected_field: DetailField,
        from_planner: bool,
    },
    Create {
        title: Input,
        focus: CreateFocus,
        task_type: TaskType,
        priority: Priority,
        users: Vec<String>,
        user_filter: String,
        user_sel: usize,
        cakes: Vec<Cake>,
        cake_filter: String,
        cake_sel: usize,
    },
    CreateCake {
        title: String,
        from_planner: bool,
    },
    PickCake {
        task_id: String,
        cakes: Vec<Cake>,
        selected: usize,
        filter: String,
    },
    AssignTask {
        task_id: String,
        users: Vec<String>,
        selected: usize,
        filter: String,
    },
    DeleteConfirm {
        task_id: String,
        task_title: String,
    },
    SyncConfirm,
    PushPrompt,
    PlannerView {
        cakes: Vec<Cake>,
        tasks: Vec<(String, Task)>,
        selected: usize,
        message: Option<String>,
    },
}

#[derive(PartialEq, Clone, Copy)]
pub enum CreateFocus {
    /// Default: no field focused for typing; 1–4 cycle metadata, ↵/^V opens editor.
    Title,
    Assignee,
    Cake,
}

#[derive(PartialEq, Clone, Copy)]
pub enum DetailField {
    Type,
    Status,
    Priority,
    AiFlagged,
    Cake,
    Assign,
}

// ── app ───────────────────────────────────────────────────────────────────────

pub struct App {
    pub screen: Screen,
    pub repo: Option<TaskRepo>,
    pub config: Config,
    pub glyphs: NavGlyphs,
    pub context: TaskContext,
    pub should_quit: bool,
    pub exit_message: Option<String>,
    pub pull_error: Option<String>,
    pub lock_warning: Option<String>,
    pub lock_path: Option<PathBuf>,
    /// Persists across screen transitions — cleared only by Esc.
    pub filter: String,
    pub filter_active: bool,
    pub hide_done: bool,
    pub needs_clear: bool,
    /// Cached cake list for detail view and pickers. Refreshed when entering planner.
    pub cached_cakes: Vec<Cake>,
    /// (commits ahead, last push relative time) — refreshed when entering detail view.
    pub git_ahead: Option<(u32, String)>,
}

impl App {
    pub fn new(config: Config, load_warning: Option<String>) -> Self {
        let glyphs = NavGlyphs::from_keymap(&config.keys);

        let mut app = Self {
            screen: Screen::Setup {
                input: config.repo_path.clone().unwrap_or_default(),
                error: load_warning.clone(),
                can_cancel: false,
            },
            repo: None,
            glyphs,
            config,
            context: TaskContext::Personal,
            should_quit: false,
            exit_message: None,
            pull_error: None,
            lock_warning: None,
            lock_path: None,
            filter: String::new(),
            filter_active: false,
            hide_done: false,
            needs_clear: false,
            cached_cakes: Vec::new(),
            git_ahead: None,
        };
        if let Some(path) = &app.config.repo_path {
            match TaskRepo::open(path) {
                Ok(repo) => {
                    (app.lock_path, app.lock_warning) = acquire_lock(path, &app.glyphs.push);
                    app.repo = Some(repo);
                    app.enter_task_list(load_warning, None);
                }
                Err(e) => {
                    if let Screen::Setup { error, .. } = &mut app.screen {
                        *error = Some(e.to_string());
                    }
                }
            }
        }
        app
    }

    pub fn handle_event(&mut self, event: Event) {
        let Event::Key(key) = event else { return };
        match &self.screen {
            Screen::Setup { .. } => self.handle_setup(key),
            Screen::InitRepo { .. } => self.handle_init_repo(key),
            Screen::TaskList { .. } => self.handle_task_list(key),
            Screen::Detail { .. } => self.handle_detail(key),
            Screen::Create { .. } => self.handle_create(key),
            Screen::AssignTask { .. } => self.handle_assign_task(key),
            Screen::DeleteConfirm { .. } => self.handle_delete_confirm(key),
            Screen::SyncConfirm => self.handle_sync_confirm(key),
            Screen::PushPrompt => self.handle_push_prompt(key),
            Screen::PlannerView { .. } => self.handle_planner_view(key),
            Screen::CreateCake { .. } => self.handle_create_cake(key),
            Screen::PickCake { .. } => self.handle_pick_cake(key),
        }
    }

    fn try_quit(&mut self) {
        let has_changes = self
            .repo
            .as_ref()
            .and_then(|r| r.has_local_changes().ok())
            .unwrap_or(true);
        if has_changes {
            self.screen = Screen::PushPrompt;
        } else {
            self.should_quit = true;
        }
    }

    /// Removes the session lock file. Call only on clean exit.
    pub fn cleanup(&self) {
        if let Some(ref path) = self.lock_path {
            let _ = fs::remove_file(path); // best-effort cleanup; errors are non-fatal
        }
    }
}

// ── key matching ──────────────────────────────────────────────────────────────

pub fn is_key(event: &KeyEvent, binding: &str) -> bool {
    if let Some(ctrl_key) = binding.strip_prefix("ctrl+") {
        let ch = ctrl_key.chars().next().unwrap_or('\0');
        return event.modifiers.contains(KeyModifiers::CONTROL) && event.code == KeyCode::Char(ch);
    }
    if binding == "space" {
        return event.code == KeyCode::Char(' ');
    }
    if binding == "enter" {
        return event.modifiers == KeyModifiers::NONE && event.code == KeyCode::Enter;
    }
    if let Some(shift_key) = binding.strip_prefix("shift+") {
        let ch = shift_key
            .chars()
            .next()
            .unwrap_or('\0')
            .to_ascii_uppercase();
        return event.code == KeyCode::Char(ch);
    }
    if binding.len() == 1 {
        let ch = binding.chars().next().unwrap_or('\0');
        // Uppercase single-char bindings match regardless of modifier (Shift generates uppercase).
        if ch.is_ascii_uppercase() {
            return event.code == KeyCode::Char(ch);
        }
        return event.modifiers == KeyModifiers::NONE && event.code == KeyCode::Char(ch);
    }
    false
}

pub fn is_ctrl_q(event: &KeyEvent) -> bool {
    event.modifiers.contains(KeyModifiers::CONTROL) && event.code == KeyCode::Char('q')
}

fn acquire_lock(repo_path: &str, push_glyph: &str) -> (Option<PathBuf>, Option<String>) {
    let Some(path) = lock_file_path(repo_path) else {
        return (None, None);
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    } // best-effort
    let warn = if path.exists() {
        stale_lock_warning(&path, push_glyph)
    } else {
        None
    };
    let _ = fs::write(&path, std::process::id().to_string()); // best-effort
    (Some(path), warn)
}

fn stale_lock_warning(path: &Path, push_glyph: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let pid: u32 = content.trim().parse().ok()?;
    if pid == std::process::id() {
        return None;
    }
    if process_running(pid) {
        Some("Another gitcake session is already open for this repo".to_string())
    } else {
        Some(format!(
            "Last session ended without pushing — consider {push_glyph} to sync"
        ))
    }
}

fn lock_file_path(repo_path: &str) -> Option<PathBuf> {
    let key: String = repo_path
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    dirs::config_dir().map(|d| d.join("gitcake").join(format!("{key}.lock")))
}

fn process_running(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        false
    }
}

fn read_cakes(repo: Option<&TaskRepo>) -> (Vec<Cake>, Option<String>) {
    let (cakes, warnings) = repo.map(TaskRepo::scan_cakes).unwrap_or_default();
    let message =
        (!warnings.is_empty()).then(|| format!("Unreadable cakes: {}", warnings.join(", ")));
    (cakes, message)
}

fn warn_summary(warnings: &[String]) -> Option<String> {
    match warnings.len() {
        0 => None,
        1 => Some(format!("1 slice could not be read: {}", warnings[0])),
        n => Some(format!("{n} slices could not be read")),
    }
}

fn merge_messages(primary: Option<String>, secondary: Option<String>) -> Option<String> {
    match (primary, secondary) {
        (Some(a), Some(b)) => Some(format!("{a} · {b}")),
        (a, None) => a,
        (None, b) => b,
    }
}

fn classify_push_error(err: &str, push_glyph: &str) -> String {
    let lower = err.to_lowercase();
    if lower.contains("rejected")
        || lower.contains("non-fast-forward")
        || lower.contains("fetch first")
        || lower.contains("updates were rejected")
    {
        format!("Push rejected: remote has new commits — run `git pull` in the repo, then {push_glyph} to retry")
    } else {
        format!("Sync failed: {err} · {push_glyph} to retry")
    }
}

fn classify_pull_result(
    result: Result<String, gitcake_core::error::AppError>,
) -> (Option<String>, Option<String>) {
    match result {
        Ok(out) if out.trim().is_empty() || out.contains("Already up to date") => (None, None),
        Ok(_) => (Some("Pulled latest changes.".to_string()), None),
        Err(e) => {
            let raw = e.to_string();
            let lower = raw.to_lowercase();
            let msg = if lower.contains("permission denied")
                || lower.contains("authentication failed")
                || lower.contains("could not read username")
                || lower.contains("access denied")
                || lower.contains("publickey")
                || lower.contains("invalid username or password")
            {
                "Pull failed: auth error — SSH key not loaded or credentials expired".to_string()
            } else if lower.contains("could not resolve host")
                || lower.contains("could not resolve hostname")
                || lower.contains("network is unreachable")
                || lower.contains("connection timed out")
                || lower.contains("no route to host")
                || lower.contains("unable to connect")
            {
                "Pull failed: no network — check VPN or connection".to_string()
            } else {
                format!("Pull failed: {raw}")
            };
            (None, Some(msg))
        }
    }
}

// ── internal helpers ──────────────────────────────────────────────────────────

fn next_task_type(t: TaskType) -> TaskType {
    match t {
        TaskType::Task => TaskType::Bug,
        TaskType::Bug => TaskType::Incident,
        TaskType::Incident => TaskType::Task,
    }
}

fn next_priority(p: Priority) -> Priority {
    match p {
        Priority::Normal => Priority::High,
        Priority::High => Priority::Urgent,
        Priority::Urgent => Priority::Normal,
    }
}
