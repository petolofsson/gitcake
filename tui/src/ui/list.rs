use super::*;
pub(super) fn draw_list_view(f: &mut Frame, p: ListViewParams<'_>) {
    let ListViewParams {
        active,
        tasks,
        selected,
        message,
        pull_error,
        lock_warning,
        filter,
        filter_active,
        hide_done,
        cakes,
        repo_name,
        username,
        theme,
        glyphs,
    } = p;
    let area = f.area();
    let [top_row, _gap, panel_area, hint_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(2),
    ])
    .areas(area);
    render_top_bar(f, top_row, active, repo_name, username, None, theme);
    let view_bg = match active {
        ActiveView::Personal => theme.bg_personal,
        ActiveView::Backlog => theme.bg_backlog,
        ActiveView::Planner => theme.bg_planner,
    };
    let block = list_view_block(
        active,
        filter,
        filter_active,
        pull_error,
        lock_warning,
        theme,
    )
    .style(Style::new().bg(view_bg));
    let inner = block.inner(panel_area);
    f.render_widget(block, panel_area);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);
    let title_col_width = inner.width.saturating_sub(30) as usize;
    let separate_done = active == ActiveView::Planner;
    let (items, index_map) = build_tree_items(
        cakes,
        tasks,
        selected,
        filter,
        title_col_width,
        hide_done,
        separate_done,
        theme,
    );
    let empty_msg = if filter.is_empty() {
        glyphs.empty_tasks_msg.as_str()
    } else {
        "No tasks match the filter."
    };
    if items.is_empty() {
        f.render_widget(
            Paragraph::new(empty_msg.to_string())
                .alignment(Alignment::Center)
                .style(theme.dim_style()),
            rows[0],
        );
    } else {
        let table = Table::new(items, TREE_COL_WIDTHS)
            .header(tree_column_header(hide_done, &glyphs.hide_done_col))
            .column_spacing(1)
            .row_highlight_style(theme.highlight);
        let mut state = TableState::default();
        state.select(index_map.iter().position(|e| *e == Some(selected)));
        f.render_stateful_widget(table, rows[0], &mut state);
    }
    f.render_widget(filter_line_widget(filter, filter_active, theme), rows[1]);
    render_flash_row(f, rows[2], message, theme);
    f.render_widget(
        Paragraph::new(list_view_hint_bar(hint_area.width, theme, glyphs)),
        hint_area,
    );
}

fn list_view_block(
    _active: ActiveView,
    filter: &str,
    filter_active: bool,
    pull_error: Option<&str>,
    lock_warning: Option<&str>,
    theme: &Theme,
) -> Block<'static> {
    let mut block = panel("TASKS", theme).padding(Padding::new(1, 1, 1, 1));
    if !filter.is_empty() && !filter_active {
        block = block.title_top(
            Line::from(vec![
                Span::styled(format!(" /{filter} "), theme.dim_style()),
                Span::styled(" Q: clear ", theme.dim_style()),
            ])
            .right_aligned(),
        );
    }
    if let Some(err) = pull_error {
        block = block.title_bottom(
            Line::from(vec![
                Span::styled(format!(" ⚠ {err} "), Style::new().fg(theme.in_progress)),
                Span::styled(" Esc: dismiss ", theme.dim_style()),
            ])
            .left_aligned(),
        );
    }
    if let Some(warn) = lock_warning {
        block = block.title_bottom(
            Line::from(Span::styled(
                format!(" ⚠ {warn} "),
                Style::new().fg(theme.in_progress),
            ))
            .right_aligned(),
        );
    }
    block
}

fn filter_line_widget<'a>(filter: &'a str, filter_active: bool, theme: &Theme) -> Paragraph<'a> {
    let dim = theme.dim_style();
    if filter_active {
        if filter.is_empty() {
            Paragraph::new(Line::from(vec![
                Span::raw("  "),
                Span::styled("/ ", dim),
                Span::styled("_", Style::new().add_modifier(Modifier::SLOW_BLINK)),
                Span::styled("  '@' users  '!' exclude  '#' cake", dim),
            ]))
        } else {
            Paragraph::new(Line::from(vec![
                Span::raw("  "),
                Span::styled("/ ", dim),
                Span::styled(filter, Style::new().add_modifier(Modifier::BOLD)),
                Span::styled("_", Style::new().add_modifier(Modifier::SLOW_BLINK)),
            ]))
        }
    } else if !filter.is_empty() {
        Paragraph::new(Line::from(vec![
            Span::raw("  "),
            Span::styled(format!("/{filter}"), dim),
            Span::styled("  Q: clear", dim),
        ]))
    } else {
        Paragraph::new(Line::from(vec![
            Span::raw("  "),
            Span::styled("Q or / to filter", dim),
        ]))
    }
}

pub(super) fn render_flash_row(f: &mut Frame, area: Rect, message: Option<&str>, theme: &Theme) {
    let line = match message {
        Some(msg) => Line::from(vec![
            Span::raw("  "),
            Span::styled(msg.to_string(), theme.dim_style()),
        ]),
        None => Line::from(""),
    };
    f.render_widget(Paragraph::new(line), area);
}

// ── task row ──────────────────────────────────────────────────────────────────

pub(super) fn type_char(t: &TaskType) -> &'static str {
    match t {
        TaskType::Task => "tsk",
        TaskType::Bug => "bug",
        TaskType::Incident => "inc",
    }
}

fn task_flag(task: &Task, theme: &Theme) -> (String, Style) {
    if task.status == TaskStatus::Done {
        return (String::new(), Style::new());
    }
    if task.ai_flagged {
        return (
            theme.sym_blocked.clone(),
            Style::new().fg(theme.flag).add_modifier(Modifier::BOLD),
        );
    }
    match task.priority {
        Priority::Urgent => (
            theme.sym_urgent.clone(),
            Style::new().fg(theme.flag).add_modifier(Modifier::BOLD),
        ),
        Priority::High => (
            theme.sym_high.clone(),
            Style::new()
                .fg(theme.priority_color)
                .add_modifier(Modifier::BOLD),
        ),
        Priority::Normal => (String::new(), Style::new()),
    }
}

fn bite_progress(bites: &[gitcake_core::models::task::Bite]) -> Option<String> {
    if bites.is_empty() {
        return None;
    }
    let done = bites.iter().filter(|b| b.done).count();
    Some(format!("{done}/{}", bites.len()))
}

// ── tree view ─────────────────────────────────────────────────────────────────

// cursor(1) flag(3) type(4) title(fill) bites(5) owner(12)  col_spacing(1) × 5 gaps
const TREE_COL_WIDTHS: [Constraint; 6] = [
    Constraint::Length(1),
    Constraint::Length(3),
    Constraint::Length(4),
    Constraint::Fill(1),
    Constraint::Length(5),
    Constraint::Length(12),
];

fn tree_column_header(hide_done: bool, hide_done_col: &str) -> Row<'static> {
    let rev = Style::new().add_modifier(Modifier::REVERSED);
    let revd = Style::new().add_modifier(Modifier::REVERSED | Modifier::DIM);
    let assigned_label = if hide_done {
        hide_done_col.to_string()
    } else {
        "ASSIGNED".to_string()
    };
    Row::new(vec![
        Cell::from("").style(revd),
        Cell::from("").style(revd),
        Cell::from("TASK").style(rev),
        Cell::from("TITLE").style(rev),
        Cell::from("PRG%").style(revd),
        Cell::from(assigned_label).style(rev),
    ])
    .style(Style::new().add_modifier(Modifier::REVERSED))
}

fn task_row_tree(
    task: &Task,
    owner: &str,
    is_sel: bool,
    prefix: &str,
    theme: &Theme,
) -> Row<'static> {
    let base = match task.status {
        TaskStatus::Done => Style::new()
            .fg(theme.done_color)
            .add_modifier(Modifier::DIM),
        TaskStatus::InProgress => Style::new().add_modifier(Modifier::BOLD),
        TaskStatus::Open => Style::new(),
    };
    let cursor_sty = if is_sel {
        Style::new().add_modifier(Modifier::BOLD).fg(theme.accent)
    } else {
        Style::new().fg(theme.dim)
    };
    let (flag_str, flag_sty) = task_flag(task, theme);
    let (status_sym, status_sty) = match task.status {
        TaskStatus::InProgress => (
            theme.sym_progress.clone(),
            Style::new()
                .add_modifier(Modifier::BOLD)
                .fg(theme.in_progress),
        ),
        TaskStatus::Open => (theme.sym_open.clone(), Style::new().fg(theme.open_color)),
        TaskStatus::Done => (
            theme.sym_done.clone(),
            Style::new()
                .add_modifier(Modifier::DIM)
                .fg(theme.done_color),
        ),
    };
    let cursor_char = if is_sel {
        theme.cursor.clone()
    } else {
        " ".to_string()
    };
    let mut title_spans: Vec<Span<'static>> = Vec::new();
    if !prefix.is_empty() {
        title_spans.push(Span::styled(
            prefix.to_string(),
            Style::new().fg(theme.faint),
        ));
    }
    title_spans.extend([
        Span::styled(status_sym, status_sty),
        Span::raw(" "),
        Span::styled(truncate_title(&task.title, 200), base),
    ]);
    Row::new(vec![
        Cell::from(cursor_char).style(cursor_sty),
        Cell::from(Line::from(flag_str).right_aligned()).style(flag_sty),
        Cell::from(type_char(&task.task_type).to_string()).style(base.add_modifier(Modifier::DIM)),
        Cell::from(Line::from(title_spans)),
        Cell::from(bite_progress(&task.bites).unwrap_or_default())
            .style(base.add_modifier(Modifier::DIM)),
        Cell::from(truncate_title(owner, 12)).style(base.add_modifier(Modifier::DIM)),
    ])
    .style(base)
}

#[allow(clippy::too_many_arguments)]
fn build_tree_items(
    cakes: &[Cake],
    tasks: &[(&str, &Task)],
    selected: usize,
    filter: &str,
    title_col_width: usize,
    hide_done: bool,
    separate_done: bool,
    theme: &Theme,
) -> (Vec<Row<'static>>, Vec<Option<usize>>) {
    use crate::app::filter_matches_with_cakes;
    let f = if filter.is_empty() {
        String::new()
    } else {
        filter.to_lowercase()
    };
    let is_vis = |t: &Task| {
        (f.is_empty() || filter_matches_with_cakes(t, cakes, &f))
            && (!(hide_done || separate_done) || t.status != TaskStatus::Done)
    };
    let mut rows: Vec<Row<'static>> = Vec::new();
    let mut index_map: Vec<Option<usize>> = Vec::new();
    let mut vis_idx = 0usize;
    let mut first_group = true;
    let cake_hdr_sty = Style::new().add_modifier(Modifier::BOLD).fg(theme.accent);
    let rule_sty = Style::new().fg(theme.faint);
    let make_header = |title: String, progress: String| -> Row<'static> {
        let rule_len = title_col_width.saturating_sub(
            UnicodeWidthStr::width(title.as_str()) + UnicodeWidthStr::width(progress.as_str()) + 1,
        );
        let hdr_line = Line::from(vec![
            Span::styled(title, cake_hdr_sty),
            Span::styled(progress, Style::new().fg(theme.dim)),
            Span::styled(" ", rule_sty),
            Span::styled("─".repeat(rule_len), rule_sty),
        ]);
        Row::new(vec![
            Cell::from(""),
            Cell::from(""),
            Cell::from(""),
            Cell::from(hdr_line),
            Cell::from(""),
            Cell::from(""),
        ])
    };
    for cake in cakes {
        let cake_vis: Vec<(&str, &Task)> = tasks
            .iter()
            .filter(|(_, t)| t.cake_id.as_deref() == Some(&cake.id) && is_vis(t))
            .copied()
            .collect();
        if cake_vis.is_empty() {
            continue;
        }
        let total = tasks
            .iter()
            .filter(|(_, t)| t.cake_id.as_deref() == Some(&cake.id))
            .count();
        let active = tasks
            .iter()
            .filter(|(_, t)| t.cake_id.as_deref() == Some(&cake.id) && t.status != TaskStatus::Done)
            .count();
        let progress = if total > 0 {
            format!(" {active}/{total}")
        } else {
            String::new()
        };
        if !first_group {
            rows.push(Row::new(vec![""; 6]));
            index_map.push(None);
        }
        first_group = false;
        rows.push(make_header(cake.title.clone(), progress));
        index_map.push(None);
        render_tree_rows(
            &mut rows,
            &mut index_map,
            &mut vis_idx,
            selected,
            &cake_vis,
            theme,
        );
    }
    let standalone: Vec<(&str, &Task)> = tasks
        .iter()
        .filter(|(_, t)| crate::app::standalone(t, cakes) && is_vis(t))
        .copied()
        .collect();
    if !standalone.is_empty() {
        if !first_group {
            rows.push(Row::new(vec![""; 6]));
            index_map.push(None);
        }
        rows.push(make_header("STANDALONE".to_string(), String::new()));
        index_map.push(None);
        render_tree_rows(
            &mut rows,
            &mut index_map,
            &mut vis_idx,
            selected,
            &standalone,
            theme,
        );
        first_group = false;
    }
    if separate_done && !hide_done {
        let done_vis: Vec<(&str, &Task)> = tasks
            .iter()
            .filter(|(_, t)| {
                (f.is_empty() || filter_matches_with_cakes(t, cakes, &f))
                    && t.status == TaskStatus::Done
            })
            .copied()
            .collect();
        if !done_vis.is_empty() {
            if !first_group {
                rows.push(Row::new(vec![""; 6]));
                index_map.push(None);
            }
            rows.push(make_header("DONE".to_string(), String::new()));
            index_map.push(None);
            render_tree_rows(
                &mut rows,
                &mut index_map,
                &mut vis_idx,
                selected,
                &done_vis,
                theme,
            );
        }
    }
    (rows, index_map)
}

fn render_tree_rows(
    rows: &mut Vec<Row<'static>>,
    index_map: &mut Vec<Option<usize>>,
    vis_idx: &mut usize,
    selected: usize,
    group: &[(&str, &Task)],
    theme: &Theme,
) {
    let roots: Vec<(&str, &Task)> = group
        .iter()
        .filter(|(_, t)| {
            t.parent_id
                .as_ref()
                .is_none_or(|pid| !group.iter().any(|(_, pt)| pt.id == *pid))
        })
        .copied()
        .collect();
    let root_count = roots.len();
    for (ri, (owner, root_task)) in roots.iter().enumerate() {
        let is_last_root = ri + 1 == root_count;
        let root_conn = if is_last_root {
            "└── "
        } else {
            "├── "
        };
        let child_vert = if is_last_root { "    " } else { "│   " };
        let children: Vec<(&str, &Task)> = group
            .iter()
            .filter(|(_, t)| t.parent_id.as_deref() == Some(root_task.id.as_str()))
            .copied()
            .collect();
        rows.push(task_row_tree(
            root_task,
            owner,
            *vis_idx == selected,
            root_conn,
            theme,
        ));
        index_map.push(Some(*vis_idx));
        *vis_idx += 1;
        let child_count = children.len();
        for (ci, (co, ct)) in children.iter().enumerate() {
            let is_last_child = ci + 1 == child_count;
            let prefix = format!(
                "{}{}",
                child_vert,
                if is_last_child {
                    "└── "
                } else {
                    "├── "
                }
            );
            rows.push(task_row_tree(ct, co, *vis_idx == selected, &prefix, theme));
            index_map.push(Some(*vis_idx));
            *vis_idx += 1;
        }
    }
}
