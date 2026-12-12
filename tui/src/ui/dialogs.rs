use super::*;
pub(super) fn draw_create_cake(f: &mut Frame, title: &str, theme: &Theme) {
    let area = f.area();
    let block = panel("New Cake", theme).padding(Padding::new(1, 1, 1, 1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .split(inner);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled("TITLE:", theme.bold_style()))),
        rows[0],
    );
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(title),
            Span::styled("_", Style::new().add_modifier(Modifier::SLOW_BLINK)),
        ])),
        rows[1],
    );
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("  Enter: create  ", theme.dim_style()),
            Span::styled("  Esc: cancel", theme.dim_style()),
        ])),
        rows[3],
    );
}

// ── pickers ───────────────────────────────────────────────────────────────────

pub(super) fn draw_pick_cake(
    f: &mut Frame,
    cakes: &[Cake],
    selected: usize,
    filter: &str,
    theme: &Theme,
) {
    let items: Vec<String> = std::iter::once("none".to_string())
        .chain(cakes.iter().map(|c| c.title.clone()))
        .filter(|t| filter.is_empty() || t.to_lowercase().contains(&filter.to_lowercase()))
        .collect();
    draw_user_picker(f, "Pick Cake", &items, selected, filter, theme);
}

pub(super) fn draw_assign_task(
    f: &mut Frame,
    users: &[String],
    selected: usize,
    filter: &str,
    theme: &Theme,
) {
    draw_user_picker(f, "Assign To", users, selected, filter, theme);
}

fn draw_user_picker(
    f: &mut Frame,
    title: &str,
    users: &[String],
    selected: usize,
    filter: &str,
    theme: &Theme,
) {
    let filtered: Vec<&String> = if filter.is_empty() {
        users.iter().collect()
    } else {
        users
            .iter()
            .filter(|u| u.to_lowercase().starts_with(&filter.to_lowercase()))
            .collect()
    };
    let height = (filtered.len() as u16 + 7).min(f.area().height);
    let inner = render_popup(f, title, 50, height, theme);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .split(inner);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("/ ", theme.dim_style()),
            Span::styled(filter, theme.bold_style()),
            Span::styled("_", Style::new().add_modifier(Modifier::SLOW_BLINK)),
        ])),
        rows[0],
    );
    if filtered.is_empty() {
        f.render_widget(
            Paragraph::new("No matching users.").style(theme.dim_style()),
            rows[2],
        );
    } else {
        let items = user_picker_items(&filtered, selected, theme);
        let mut state = ListState::default();
        state.select(Some(selected));
        f.render_stateful_widget(List::new(items), rows[2], &mut state);
    }
    f.render_widget(
        Paragraph::new("↑↓: navigate  Type to filter  Enter: select  Esc: cancel")
            .style(theme.dim_style()),
        rows[3],
    );
}

fn user_picker_items(
    filtered: &[&String],
    selected: usize,
    theme: &Theme,
) -> Vec<ListItem<'static>> {
    filtered
        .iter()
        .enumerate()
        .map(|(i, u)| {
            if i == selected {
                ListItem::new(Line::from(vec![
                    Span::styled(format!("{} ", theme.cursor), theme.cursor_style()),
                    Span::styled(u.to_string(), theme.highlight),
                ]))
            } else {
                ListItem::new(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(u.to_string(), Style::new()),
                ]))
            }
        })
        .collect()
}

// ── confirm dialogs ───────────────────────────────────────────────────────────

pub(super) fn draw_sync_confirm(f: &mut Frame, context: TaskContext, theme: &Theme) {
    let inner = render_popup(f, "Push", 54, 7, theme);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .split(inner);
    let what = match context {
        TaskContext::Personal => "This will commit and push your tasks.",
        TaskContext::Backlog => "This will commit and push the shared backlog.",
    };
    f.render_widget(Paragraph::new(what).style(theme.dim_style()), rows[0]);
    f.render_widget(Paragraph::new("Continue? [y/N]"), rows[1]);
    f.render_widget(
        Paragraph::new("y: push  Enter/n/q: cancel").style(theme.dim_style()),
        rows[3],
    );
}

pub(super) fn draw_delete_confirm(f: &mut Frame, task_title: &str, theme: &Theme) {
    let inner = render_popup(f, "Delete", 60, 8, theme);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);
    let question_line = Line::from(vec![
        Span::raw("Delete \""),
        Span::styled(task_title, theme.bold_style()),
        Span::raw("\"?"),
    ]);
    f.render_widget(
        Paragraph::new(question_line).wrap(ratatui::widgets::Wrap { trim: true }),
        rows[0],
    );
    f.render_widget(
        Paragraph::new("This action cannot be undone.").style(theme.dim_style()),
        rows[2],
    );
    f.render_widget(Paragraph::new("[y/N]"), rows[4]);
}

pub(super) fn draw_push_prompt(f: &mut Frame, theme: &Theme) {
    let inner = render_popup(f, "Quit gitcake", 60, 7, theme);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(2),
        ])
        .split(inner);
    f.render_widget(
        Paragraph::new("You have uncommitted task changes.").style(theme.dim_style()),
        rows[0],
    );
    f.render_widget(Paragraph::new("Push before quitting? [y/N]"), rows[1]);
    f.render_widget(
        Paragraph::new(theme.bar_text(
            &[("y", "push + quit"), ("Enter/n", "quit"), ("Esc", "cancel")],
            rows[3].width,
        )),
        rows[3],
    );
}

// ── command bars / top bar ────────────────────────────────────────────────────
