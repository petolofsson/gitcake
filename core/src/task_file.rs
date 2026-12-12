use std::fs;
use std::path::Path;

use chrono::NaiveDateTime;
use gray_matter::{engine::YAML, Matter};
use serde::Deserialize;

use crate::error::AppError;
use crate::models::task::{Bite, Crumb, Priority, Task, TaskStatus, TaskType};
use crate::storage;

const DATETIME_FMT: &str = "%Y-%m-%dT%H:%M:%S";

// ── internal frontmatter representation ──────────────────────────────────────

/// V2 frontmatter. `type` is omitted — derived from folder name.
#[derive(Debug, Deserialize)]
struct Frontmatter {
    id: String,
    title: String,
    status: TaskStatus,
    created: String,
    #[serde(default)]
    done: Option<String>,
    #[serde(default)]
    owner: Option<String>,
    #[serde(default)]
    priority: Priority,
    #[serde(default, alias = "blocked")]
    ai_flagged: bool,
    #[serde(default)]
    order: Option<u32>,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    cake_id: Option<String>,
}

/// V1 frontmatter used only during migration. Reads the old `type:` and `assignee:` fields.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct V1Frontmatter {
    pub id: String,
    #[serde(rename = "type", default)]
    pub task_type: TaskType,
    pub title: String,
    pub status: TaskStatus,
    pub created: String,
    #[serde(default)]
    pub done: Option<String>,
    #[serde(default)]
    pub assignee: Option<String>,
}

// ── public API ────────────────────────────────────────────────────────────────

/// Parses a v2 task file. `task_type` is derived from the parent folder name
/// and injected — it is NOT read from the file.
pub fn read_task(path: &Path, task_type: TaskType) -> Result<Task, AppError> {
    storage::check_file(path)?;
    let content = fs::read_to_string(path)?;
    parse_task_content(&content, task_type)
        .map_err(|e| AppError::Parse(format!("{}: {}", path.display(), e)))
}

/// Parses a v1 task file for migration purposes. Returns the raw frontmatter
/// so the caller can derive `task_type` from the old `type:` field.
pub fn read_v1_task(path: &Path) -> Result<(V1Frontmatter, Option<String>), AppError> {
    storage::check_file(path)?;
    let content = fs::read_to_string(path)?;
    let matter = Matter::<YAML>::new();
    let parsed = matter.parse(&content);
    let fm: V1Frontmatter = parsed
        .data
        .ok_or_else(|| AppError::Parse(format!("{}: missing frontmatter", path.display())))?
        .deserialize()
        .map_err(|e| AppError::Parse(format!("{}: {}", path.display(), e)))?;
    let body = parsed.content.trim().to_string();
    let description = if body.is_empty() { None } else { Some(body) };
    Ok((fm, description))
}

/// Serializes a `Task` and writes it to `path`, creating parent directories if needed.
pub fn write_task(path: &Path, task: &Task) -> Result<(), AppError> {
    storage::write(path, &serialize_task(task), true)
}

pub(crate) fn create_task(path: &Path, task: &Task) -> Result<(), AppError> {
    storage::write(path, &serialize_task(task), false)
}

/// Scans a type folder (`tasks/`, `bugs/`, `incidents/`) for v2 task files.
/// Unreadable files are skipped; their filenames are collected in the second return value.
pub fn scan_type_folder(
    folder: &Path,
    task_type: TaskType,
) -> Result<(Vec<Task>, Vec<String>), AppError> {
    let mut tasks = Vec::new();
    let mut warnings = Vec::new();
    collect_tasks(folder, task_type, &mut tasks, &mut warnings)?;
    Ok((tasks, warnings))
}

// ── parsing ───────────────────────────────────────────────────────────────────

fn parse_task_content(content: &str, task_type: TaskType) -> Result<Task, AppError> {
    let matter = Matter::<YAML>::new();
    let parsed = matter.parse(content);

    let fm: Frontmatter = parsed
        .data
        .ok_or_else(|| AppError::Parse("missing frontmatter".into()))?
        .deserialize()
        .map_err(|e| AppError::Parse(e.to_string()))?;

    let body = parsed.content.trim().to_string();
    let description = if body.is_empty() { None } else { Some(body) };
    let (bites, crumbs) = description
        .as_deref()
        .map(parse_bites_crumbs)
        .unwrap_or_default();

    Ok(Task {
        id: fm.id,
        task_type,
        title: fm.title,
        status: fm.status,
        created: parse_dt(&fm.created)?,
        done: fm
            .done
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(parse_dt)
            .transpose()?,
        description,
        owner: fm.owner,
        priority: fm.priority,
        ai_flagged: fm.ai_flagged,
        order: fm.order,
        parent_id: fm.parent,
        cake_id: fm.cake_id,
        bites,
        crumbs,
    })
}

pub(crate) fn parse_bites_crumbs(description: &str) -> (Vec<Bite>, Vec<Crumb>) {
    let mut bites = Vec::new();
    let mut crumbs = Vec::new();
    for line in description.lines() {
        if let Some(t) = line.strip_prefix("!!bite ") {
            bites.push(Bite {
                text: t.to_string(),
                done: true,
            });
        } else if let Some(t) = line.strip_prefix("!bite ") {
            bites.push(Bite {
                text: t.to_string(),
                done: false,
            });
        } else if let Some(t) = line.strip_prefix("!!crumb ") {
            crumbs.push(Crumb {
                text: t.to_string(),
                done: true,
            });
        } else if let Some(t) = line.strip_prefix("!crumb ") {
            crumbs.push(Crumb {
                text: t.to_string(),
                done: false,
            });
        }
    }
    (bites, crumbs)
}

pub(crate) fn parse_dt(s: &str) -> Result<NaiveDateTime, AppError> {
    NaiveDateTime::parse_from_str(s.trim(), DATETIME_FMT)
        .map_err(|e| AppError::Parse(format!("invalid datetime '{}': {}", s, e)))
}

// ── serialization ─────────────────────────────────────────────────────────────

fn serialize_task(task: &Task) -> String {
    let status_str = match task.status {
        TaskStatus::Open => "open",
        TaskStatus::InProgress => "in-progress",
        TaskStatus::Done => "done",
    };
    let done_str = task
        .done
        .map(|d| d.format(DATETIME_FMT).to_string())
        .unwrap_or_default();
    let owner_line = task
        .owner
        .as_deref()
        .map(|o| format!("owner: {}\n", yaml_str(o)))
        .unwrap_or_default();
    let priority_line = match task.priority {
        Priority::Normal => String::new(),
        Priority::High => "priority: high\n".to_string(),
        Priority::Urgent => "priority: urgent\n".to_string(),
    };
    let blocked_line = if task.ai_flagged {
        "ai_flagged: true\n".to_string()
    } else {
        String::new()
    };
    let order_line = task
        .order
        .map(|o| format!("order: {o}\n"))
        .unwrap_or_default();
    let parent_line = task
        .parent_id
        .as_deref()
        .map(|p| format!("parent: {}\n", yaml_str(p)))
        .unwrap_or_default();
    let cake_line = task
        .cake_id
        .as_deref()
        .map(|c| format!("cake_id: {}\n", yaml_str(c)))
        .unwrap_or_default();

    let mut out = format!(
        "---\nid: {}\ntitle: {}\nstatus: {}\ncreated: {}\ndone: {}\n{}{}{}{}{}{}---\n",
        yaml_str(&task.id),
        yaml_str(&task.title),
        status_str,
        task.created.format(DATETIME_FMT),
        done_str,
        owner_line,
        priority_line,
        blocked_line,
        order_line,
        parent_line,
        cake_line,
    );

    if let Some(desc) = &task.description {
        out.push('\n');
        out.push_str(desc.trim());
        out.push('\n');
    }

    out
}

/// Double-quotes a string for YAML, escaping backslashes and control characters.
pub(crate) fn yaml_str(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t")
    )
}

fn collect_tasks(
    folder: &Path,
    task_type: TaskType,
    out: &mut Vec<Task>,
    warnings: &mut Vec<String>,
) -> Result<(), AppError> {
    for path in storage::markdown_files(folder)? {
        match read_task(&path, task_type.clone()) {
            Ok(task) if path.file_stem().and_then(|s| s.to_str()) == Some(&task.id) => {
                out.push(task)
            }
            _ => warnings.push(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
