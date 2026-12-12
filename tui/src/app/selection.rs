use super::*;
pub(super) fn sort_for_display(mut tasks: Vec<Task>) -> Vec<Task> {
    tasks.sort_by_key(|t| {
        let status_rank = match &t.status {
            TaskStatus::InProgress => 0u8,
            TaskStatus::Open => 1,
            TaskStatus::Done => 2,
        };
        let priority_rank = match &t.priority {
            Priority::Urgent => 0u8,
            Priority::High => 1,
            Priority::Normal => 2,
        };
        (status_rank, priority_rank)
    });
    tasks
}

/// Missing or unreadable cakes must not hide their slices.
pub(crate) fn standalone(task: &Task, cakes: &[Cake]) -> bool {
    task.cake_id
        .as_ref()
        .is_none_or(|id| !cakes.iter().any(|cake| &cake.id == id))
}

/// Returns task indices in cake-grouped tree traversal order (mirrors build_tree_items).
/// Used so Up/Down in tree mode selects tasks in the same order they appear on screen.
pub(crate) fn tree_visible_indices(
    tasks: &[Task],
    cakes: &[Cake],
    filter: &str,
    hide_done: bool,
) -> Vec<usize> {
    let f = if filter.is_empty() {
        String::new()
    } else {
        filter.to_lowercase()
    };
    let is_vis = |t: &Task| {
        (f.is_empty() || filter_matches_with_cakes(t, cakes, &f))
            && (!hide_done || t.status != TaskStatus::Done)
    };

    fn process(result: &mut Vec<usize>, tasks: &[Task], indices: &[usize]) {
        let roots: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| {
                tasks[i]
                    .parent_id
                    .as_ref()
                    .is_none_or(|pid| !indices.iter().any(|&j| tasks[j].id == *pid))
            })
            .collect();
        for ri in roots {
            result.push(ri);
            for ci in indices
                .iter()
                .copied()
                .filter(|&ci| tasks[ci].parent_id.as_deref() == Some(tasks[ri].id.as_str()))
            {
                result.push(ci);
            }
        }
    }

    let mut result = Vec::new();
    for cake in cakes {
        let group: Vec<usize> = tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.cake_id.as_deref() == Some(&cake.id) && is_vis(t))
            .map(|(i, _)| i)
            .collect();
        if !group.is_empty() {
            process(&mut result, tasks, &group);
        }
    }
    let standalone: Vec<usize> = tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| standalone(t, cakes) && is_vis(t))
        .map(|(i, _)| i)
        .collect();
    if !standalone.is_empty() {
        process(&mut result, tasks, &standalone);
    }
    result
}

/// Returns planner tasks in the order the renderer shows them.
/// Table mode: cake-grouped flat order. Tree mode: cake-grouped tree traversal (roots then children).
/// Used so Up/Down and task selection agree with what's on screen.
pub(crate) fn planner_visible_tasks<'a>(
    cakes: &[Cake],
    tasks: &'a [(String, Task)],
    filter: &str,
    hide_done: bool,
    tree: bool,
) -> Vec<&'a (String, Task)> {
    let f = if filter.is_empty() {
        String::new()
    } else {
        filter.to_lowercase()
    };
    let matches_f = |t: &Task| f.is_empty() || filter_matches_with_cakes(t, cakes, &f);
    let is_active = |t: &Task| matches_f(t) && t.status != TaskStatus::Done;

    fn process_group<'a>(
        result: &mut Vec<&'a (String, Task)>,
        group: &[&'a (String, Task)],
        tree: bool,
    ) {
        if !tree {
            result.extend_from_slice(group);
            return;
        }
        let roots: Vec<&(String, Task)> = group
            .iter()
            .copied()
            .filter(|(_, t)| {
                t.parent_id
                    .as_ref()
                    .is_none_or(|pid| !group.iter().any(|(_, pt)| pt.id == *pid))
            })
            .collect();
        for item in roots {
            let root_task = &item.1;
            result.push(item);
            for child in group
                .iter()
                .copied()
                .filter(|(_, t)| t.parent_id.as_deref() == Some(root_task.id.as_str()))
            {
                result.push(child);
            }
        }
    }

    let mut result = Vec::new();
    for cake in cakes {
        let group: Vec<&(String, Task)> = tasks
            .iter()
            .filter(|(_, t)| t.cake_id.as_deref() == Some(&cake.id) && is_active(t))
            .collect();
        if !group.is_empty() {
            process_group(&mut result, &group, tree);
        }
    }
    let standalone: Vec<&(String, Task)> = tasks
        .iter()
        .filter(|(_, t)| standalone(t, cakes) && is_active(t))
        .collect();
    if !standalone.is_empty() {
        process_group(&mut result, &standalone, tree);
    }
    if !hide_done {
        let done: Vec<&(String, Task)> = tasks
            .iter()
            .filter(|(_, t)| matches_f(t) && t.status == TaskStatus::Done)
            .collect();
        if !done.is_empty() {
            process_group(&mut result, &done, tree);
        }
    }
    result
}

// ── filter helpers ────────────────────────────────────────────────────────────

pub fn filter_matches_with_cakes(task: &Task, cakes: &[Cake], f: &str) -> bool {
    if f.is_empty() {
        return true;
    }

    let mut must_include = Vec::new();
    let mut must_exclude = Vec::new();
    let mut user_filter: Option<&str> = None;
    let mut cake_filter: Option<&str> = None;

    for token in f.split_whitespace() {
        if let Some(u) = token.strip_prefix('@') {
            user_filter = Some(u);
        } else if let Some(c) = token.strip_prefix('#') {
            cake_filter = Some(c);
        } else if let Some(e) = token.strip_prefix('!') {
            must_exclude.push(e);
        } else {
            must_include.push(token);
        }
    }

    let cake_name = task
        .cake_id
        .as_deref()
        .and_then(|id| cakes.iter().find(|ck| ck.id == id))
        .map(|ck| ck.title.to_lowercase());

    let field_match = |tok: &str| {
        let title = task.title.to_lowercase();
        let owner = task.owner.as_deref().unwrap_or("").to_lowercase();
        title.contains(tok)
            || owner.contains(tok)
            || task.id.starts_with(tok)
            || task_type_str(&task.task_type).contains(tok)
            || task_status_str(&task.status).contains(tok)
            || (tok == "urgent" && task.priority == Priority::Urgent)
            || (tok == "high" && task.priority == Priority::High)
            || (tok == "ai_flagged" && task.ai_flagged)
    };

    for inc in &must_include {
        if !field_match(inc) {
            return false;
        }
    }
    for exc in &must_exclude {
        if field_match(exc) {
            return false;
        }
    }
    if let Some(u) = user_filter {
        let owner = task.owner.as_deref().unwrap_or("").to_lowercase();
        if !owner.contains(u) {
            return false;
        }
    }
    if let Some(c) = cake_filter {
        let cake_lower = cake_name.as_deref().unwrap_or("");
        if !cake_lower.contains(c) {
            return false;
        }
    }
    true
}

fn task_type_str(t: &TaskType) -> &'static str {
    match t {
        TaskType::Task => "task",
        TaskType::Bug => "bug",
        TaskType::Incident => "incident",
    }
}

fn task_status_str(s: &TaskStatus) -> &'static str {
    match s {
        TaskStatus::Open => "open",
        TaskStatus::InProgress => "in-progress",
        TaskStatus::Done => "done",
    }
}
