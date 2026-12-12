use super::*;
// ── detail two-pane ──────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_detail(
    f: &mut Frame,
    context: TaskContext,
    task: &Task,
    siblings: &[Task],
    message: Option<&str>,
    selected: DetailField,
    cakes: &[Cake],
    from_planner: bool,
    repo_name: &str,
    username: &str,
    git_ahead: Option<&(u32, String)>,
    theme: &Theme,
    glyphs: &NavGlyphs,
) {
    let area = f.area();
    let [top_row, gap, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(2),
    ])
    .areas(area);
    render_flash_row(f, gap, message, theme);
    let (crumb_label, active_tab) = if from_planner {
        ("PLANNER", ActiveView::Planner)
    } else if context == TaskContext::Backlog {
        ("BACKLOG", ActiveView::Backlog)
    } else {
        ("PERSONAL", ActiveView::Personal)
    };
    let crumb = format!("{crumb_label} › {}", task.id);
    render_top_bar(
        f,
        top_row,
        active_tab,
        repo_name,
        username,
        Some(&crumb),
        theme,
    );
    let [left, right] =
        Layout::horizontal([Constraint::Length(34), Constraint::Fill(1)]).areas(body);
    let sib_h = if siblings.is_empty() {
        5u16
    } else {
        (siblings.len() as u16 + 4).min(12)
    };
    let [prop_area, sib_area] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(sib_h)]).areas(left);
    let prop_block = panel("SLICE PROPERTIES", theme).padding(Padding::new(1, 1, 1, 1));
    let prop_inner = prop_block.inner(prop_area);
    f.render_widget(prop_block, prop_area);
    draw_detail_properties(f, prop_inner, task, selected, cakes, git_ahead, theme);
    let sib_title = if siblings.is_empty() {
        "STANDALONE"
    } else {
        "CAKE SLICES"
    };
    let sib_block = panel(sib_title, theme).padding(Padding::new(1, 1, 1, 1));
    let sib_inner = sib_block.inner(sib_area);
    f.render_widget(sib_block, sib_area);
    draw_detail_siblings(f, sib_inner, task, siblings, theme);
    let content_block = panel("CONTENT", theme).padding(Padding::new(1, 1, 1, 1));
    let content_inner = content_block.inner(right);
    f.render_widget(content_block, right);
    draw_detail_content(f, content_inner, task, cakes, theme);
    f.render_widget(
        Paragraph::new(detail_nav_bar(footer.width, theme, glyphs)),
        footer,
    );
}

fn draw_detail_properties(
    f: &mut Frame,
    area: Rect,
    task: &Task,
    focused: DetailField,
    cakes: &[Cake],
    git_ahead: Option<&(u32, String)>,
    theme: &Theme,
) {
    let cake_name = task
        .cake_id
        .as_deref()
        .and_then(|id| cakes.iter().find(|c| c.id == id))
        .map(|c| c.title.clone())
        .unwrap_or_else(|| "none".to_string());
    let fields: &[(DetailField, &str, &str)] = &[
        (DetailField::Type, "1", "TYPE"),
        (DetailField::Status, "2", "STATUS"),
        (DetailField::Priority, "3", "PRIORITY"),
        (DetailField::AiFlagged, "4", "AI FLAG"),
        (DetailField::Cake, "5", "CAKE"),
        (DetailField::Assign, "6", "ASSIGN"),
    ];
    let mut y = area.y;
    for (field, badge, label) in fields {
        if y >= area.y + area.height {
            break;
        }
        let is_focused = *field == focused;
        let value = detail_field_value(*field, task, &cake_name);
        let val_sty = detail_field_value_style(*field, task, theme);
        let bg = if is_focused {
            Style::new().bg(theme.sel_bg)
        } else {
            Style::new()
        };
        let lbl_sty = if is_focused {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme.fg).add_modifier(Modifier::BOLD)
        };
        let caret = if is_focused { " ◀" } else { "   " };
        let row = Rect {
            x: area.x,
            y,
            width: area.width,
            height: 1,
        };
        let val_max = area.width.saturating_sub(15) as usize;
        f.render_widget(
            Paragraph::new(
                Line::from(vec![
                    Span::styled(format!("[{badge}] "), theme.dim_style()),
                    Span::styled(format!("{label:<9}"), lbl_sty),
                    Span::styled(truncate_title(&value, val_max), val_sty),
                    Span::styled(caret.to_string(), Style::new().fg(theme.accent)),
                ])
                .style(bg),
            ),
            row,
        );
        y += 1;
        if is_focused && y < area.y + area.height {
            if let Some(opts) = detail_field_options(*field) {
                let ribbon_row = Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                };
                detail_ribbon(f, ribbon_row, opts, &value, theme);
                y += 1;
            }
        }
    }
    // read-only metadata rows
    let meta: &[(&str, String)] = &[
        (
            "FILE",
            format!("{}/{}.md", type_label_plural(&task.task_type), task.id),
        ),
        ("CREATED", task.created.format("%Y-%m-%d").to_string()),
    ];
    for (label, value) in meta {
        if y >= area.y + area.height {
            break;
        }
        let val_max = area.width.saturating_sub(12) as usize;
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("    {label:<7}"), theme.dim_style()),
                Span::styled(truncate_title(value, val_max), theme.dim_style()),
            ])),
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
        );
        y += 1;
    }
    let _ = y;
    // git status pinned to panel bottom
    if let Some((ahead, last_push)) = git_ahead {
        let bottom_y = area.y + area.height - 1;
        let line = if *ahead == 0 {
            Line::from(vec![Span::styled(
                format!("  push {last_push}"),
                theme.dim_style(),
            )])
        } else {
            Line::from(vec![
                Span::styled(
                    format!("  {} ahead", ahead),
                    Style::new().fg(theme.in_progress),
                ),
                Span::styled(format!(" · push {last_push}"), theme.dim_style()),
            ])
        };
        f.render_widget(
            Paragraph::new(line),
            Rect {
                x: area.x,
                y: bottom_y,
                width: area.width,
                height: 1,
            },
        );
    }
}

fn status_sort_key(s: &TaskStatus) -> u8 {
    match s {
        TaskStatus::InProgress => 0,
        TaskStatus::Open => 1,
        TaskStatus::Done => 2,
    }
}

fn priority_sort_key(p: &Priority) -> u8 {
    match p {
        Priority::Urgent => 0,
        Priority::High => 1,
        Priority::Normal => 2,
    }
}

fn draw_detail_siblings(f: &mut Frame, area: Rect, task: &Task, siblings: &[Task], theme: &Theme) {
    if siblings.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(
                "Not part of a Cake".to_string(),
                theme.dim_style(),
            )),
            area,
        );
        return;
    }
    let mut sorted: Vec<&Task> = siblings.iter().collect();
    sorted.sort_by_key(|t| (status_sort_key(&t.status), priority_sort_key(&t.priority)));
    let title_max = area.width.saturating_sub(5) as usize;
    for (row, sib) in sorted.into_iter().enumerate() {
        let y = area.y.saturating_add(row as u16);
        if y >= area.y.saturating_add(area.height) {
            break;
        }
        let is_current = sib.id == task.id;
        let sym = match sib.status {
            TaskStatus::InProgress => Span::styled(
                format!("{} ", theme.sym_progress),
                Style::new().fg(theme.in_progress),
            ),
            TaskStatus::Done => Span::styled(
                format!("{} ", theme.sym_done),
                Style::new()
                    .fg(theme.done_color)
                    .add_modifier(Modifier::DIM),
            ),
            TaskStatus::Open => Span::styled(
                format!("{} ", theme.sym_open),
                Style::new().fg(theme.open_color),
            ),
        };
        let prio = match sib.priority {
            Priority::Urgent => Span::styled(
                format!("{} ", theme.sym_urgent),
                Style::new().fg(theme.flag).add_modifier(Modifier::BOLD),
            ),
            Priority::High => Span::styled(
                format!("{} ", theme.sym_high),
                Style::new().fg(theme.priority_color),
            ),
            Priority::Normal => Span::raw(""),
        };
        let (title_sty, row_bg) = if is_current {
            (
                Style::new().fg(theme.fg).add_modifier(Modifier::BOLD),
                Style::new().bg(theme.sel_bg),
            )
        } else {
            (theme.dim_style(), Style::new())
        };
        f.render_widget(
            Paragraph::new(
                Line::from(vec![
                    sym,
                    prio,
                    Span::styled(truncate_title(&sib.title, title_max), title_sty),
                ])
                .style(row_bg),
            ),
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
        );
    }
}

fn detail_field_value(field: DetailField, task: &Task, cake_name: &str) -> String {
    match field {
        DetailField::Type => type_label(&task.task_type).to_string(),
        DetailField::Status => match task.status {
            TaskStatus::Open => "open",
            TaskStatus::InProgress => "in-progress",
            TaskStatus::Done => "done",
        }
        .to_string(),
        DetailField::Priority => priority_label(&task.priority).to_string(),
        DetailField::AiFlagged => if task.ai_flagged { "yes" } else { "no" }.to_string(),
        DetailField::Cake => cake_name.to_string(),
        DetailField::Assign => task.owner.clone().unwrap_or_else(|| "none".to_string()),
    }
}

fn detail_field_value_style(field: DetailField, task: &Task, theme: &Theme) -> Style {
    match field {
        DetailField::Status => match task.status {
            TaskStatus::InProgress => Style::new()
                .fg(theme.in_progress)
                .add_modifier(Modifier::BOLD),
            TaskStatus::Done => Style::new().fg(theme.done_color),
            TaskStatus::Open => Style::new().fg(theme.open_color),
        },
        DetailField::Priority => match task.priority {
            Priority::Urgent => Style::new().fg(theme.flag).add_modifier(Modifier::BOLD),
            Priority::High => Style::new().fg(theme.priority_color),
            Priority::Normal => theme.dim_style(),
        },
        DetailField::AiFlagged => {
            if task.ai_flagged {
                Style::new().fg(theme.flag)
            } else {
                theme.dim_style()
            }
        }
        _ => theme.dim_style(),
    }
}

fn detail_field_options(field: DetailField) -> Option<&'static [&'static str]> {
    match field {
        DetailField::Type => Some(&["task", "bug", "incident"]),
        DetailField::Status => Some(&["open", "in-progress", "done"]),
        DetailField::Priority => Some(&["normal", "high", "urgent"]),
        DetailField::AiFlagged => Some(&["no", "yes"]),
        _ => None,
    }
}

fn detail_ribbon(f: &mut Frame, area: Rect, opts: &[&str], current: &str, theme: &Theme) {
    let mut spans = vec![Span::styled("   ↳ ", theme.dim_style())];
    for (i, opt) in opts.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ·  ", theme.dim_style()));
        }
        if *opt == current {
            spans.push(Span::styled(
                opt.to_string(),
                Style::new()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD)
                    .bg(theme.sel_bg),
            ));
        } else {
            spans.push(Span::styled(opt.to_string(), theme.dim_style()));
        }
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(theme.sel_bg)),
        area,
    );
}

fn draw_detail_content(f: &mut Frame, area: Rect, task: &Task, cakes: &[Cake], theme: &Theme) {
    let cake_name = task
        .cake_id
        .as_deref()
        .and_then(|id| cakes.iter().find(|c| c.id == id))
        .map(|c| c.title.as_str())
        .unwrap_or("standalone");
    let mut lines: Vec<Line<'static>> = Vec::new();
    let created_str = format!("baked {}", task.created.format("%Y-%m-%d"));
    let left_part = format!("{}  ▸  slice · #{}", cake_name, task.id);
    let gap = (area.width as usize).saturating_sub(left_part.chars().count() + created_str.len());
    lines.push(Line::from(vec![
        Span::styled(cake_name.to_string(), Style::new().fg(theme.accent)),
        Span::styled("  ▸  slice · #".to_string(), theme.dim_style()),
        Span::styled(task.id.clone(), theme.dim_style()),
        Span::styled(" ".repeat(gap), Style::new()),
        Span::styled(created_str, theme.dim_style()),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        task.title.clone(),
        Style::new().fg(theme.fg).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));
    if !task.bites.is_empty() {
        let done_b = task.bites.iter().filter(|b| b.done).count();
        let tot_b = task.bites.len();
        lines.push(Line::from(vec![
            Span::styled(
                "BITES".to_string(),
                Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  {done_b}/{tot_b}  "), theme.dim_style()),
            Span::styled("─".repeat(14), Style::new().fg(theme.faint)),
        ]));
        for (i, bite) in task.bites.iter().enumerate() {
            let conn = if i + 1 == tot_b { "└─" } else { "├─" };
            let (sym, sty, txt) = if bite.done {
                (
                    &theme.sym_done,
                    Style::new().fg(theme.done_color),
                    Style::new()
                        .fg(theme.done_color)
                        .add_modifier(Modifier::DIM),
                )
            } else {
                (
                    &theme.sym_open,
                    Style::new().fg(theme.open_color),
                    Style::new(),
                )
            };
            lines.push(Line::from(vec![
                Span::styled(conn.to_string(), Style::new().fg(theme.faint)),
                Span::styled(sym.clone(), sty),
                Span::styled(format!(" {}", bite.text), txt),
            ]));
        }
        lines.push(Line::from(""));
    }
    let desc_str = task.description.as_deref().unwrap_or("");
    let char_count = desc_str.chars().count();
    let file_path = format!("{}/{}.md", type_label_plural(&task.task_type), task.id);
    let count_sty = if char_count > 850 {
        Style::new().fg(theme.flag).add_modifier(Modifier::BOLD)
    } else if char_count > 595 {
        Style::new().fg(theme.in_progress)
    } else {
        theme.dim_style()
    };
    lines.push(Line::from(vec![
        Span::styled(
            "BODY".to_string(),
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("  {file_path}  "), theme.dim_style()),
        Span::styled(format!("{char_count}/850"), count_sty),
        Span::styled("  ─────", Style::new().fg(theme.faint)),
    ]));
    if desc_str.is_empty() {
        lines.push(Line::from(Span::styled(
            "  (empty — E to edit)",
            theme.dim_style(),
        )));
    } else {
        let prose: Vec<&str> = desc_str
            .lines()
            .filter(|l| {
                !l.starts_with("!bite ")
                    && !l.starts_with("!!bite ")
                    && !l.starts_with("!crumb ")
                    && !l.starts_with("!!crumb ")
            })
            .collect();
        if prose.is_empty() {
            lines.push(Line::from(Span::styled(
                "  (bites only — E to edit body)",
                theme.dim_style(),
            )));
        } else {
            for l in prose {
                lines.push(desc_line_render(l, theme));
            }
        }
    }
    if task.order.is_some() || task.parent_id.is_some() {
        let mut meta = String::new();
        if let Some(o) = task.order {
            meta.push_str(&format!("order: {o}  "));
        }
        if let Some(p) = &task.parent_id {
            meta.push_str(&format!("parent: {p}"));
        }
        lines.push(desc_line_render(&meta, theme));
    }
    f.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }),
        area,
    );
}

fn desc_line_render(line: &str, theme: &Theme) -> Line<'static> {
    if let Some(t) = line.strip_prefix("!!bite ") {
        Line::from(vec![
            Span::styled(
                format!("  {} ", theme.sym_done),
                Style::new()
                    .fg(theme.done_color)
                    .add_modifier(Modifier::DIM),
            ),
            Span::styled(
                t.to_string(),
                Style::new()
                    .fg(theme.done_color)
                    .add_modifier(Modifier::DIM),
            ),
        ])
    } else if let Some(t) = line.strip_prefix("!bite ") {
        Line::from(vec![
            Span::styled(
                format!("  {} ", theme.sym_open),
                Style::new().fg(theme.open_color),
            ),
            Span::styled(t.to_string(), Style::new()),
        ])
    } else if let Some(t) = line
        .strip_prefix("!!crumb ")
        .or_else(|| line.strip_prefix("!crumb "))
    {
        Line::from(vec![
            Span::styled(format!("  {} ", theme.sym_dot), theme.dim_style()),
            Span::styled(t.to_string(), theme.dim_style()),
        ])
    } else {
        Line::from(vec![
            Span::raw("  "),
            Span::styled(line.to_string(), theme.dim_style()),
        ])
    }
}
