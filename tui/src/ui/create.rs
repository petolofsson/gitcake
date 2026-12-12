use super::*;
// ── create two-pane ───────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_create(
    f: &mut Frame,
    focus: CreateFocus,
    title: &Input,
    task_type: &TaskType,
    priority: &Priority,
    users: &[String],
    user_filter: &str,
    user_sel: usize,
    cakes: &[Cake],
    cake_filter: &str,
    cake_sel: usize,
    theme: &Theme,
    repo_name: &str,
    username: &str,
    glyphs: &NavGlyphs,
) {
    let area = f.area();
    let [top_row, _gap, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(2),
    ])
    .areas(area);
    render_top_bar(
        f,
        top_row,
        ActiveView::Personal,
        repo_name,
        username,
        Some("NEW SLICE"),
        theme,
    );
    let [left, right] =
        Layout::horizontal([Constraint::Length(34), Constraint::Fill(1)]).areas(body);
    let prop_block = panel("PROPERTIES", theme).padding(Padding::new(1, 1, 1, 1));
    let prop_inner = prop_block.inner(left);
    f.render_widget(prop_block, left);
    draw_create_properties(
        f,
        prop_inner,
        focus,
        title,
        task_type,
        priority,
        users,
        user_filter,
        user_sel,
        cakes,
        cake_filter,
        cake_sel,
        theme,
    );
    let preview_block = panel("PREVIEW", theme).padding(Padding::new(1, 1, 1, 1));
    let preview_inner = preview_block.inner(right);
    f.render_widget(preview_block, right);
    draw_create_preview(
        f,
        preview_inner,
        title.value(),
        task_type,
        priority,
        cakes,
        cake_filter,
        cake_sel,
        theme,
    );
    f.render_widget(
        Paragraph::new(create_hint_bar_text(footer.width, theme, glyphs)),
        footer,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_create_properties(
    f: &mut Frame,
    area: Rect,
    focus: CreateFocus,
    title: &Input,
    task_type: &TaskType,
    priority: &Priority,
    users: &[String],
    user_filter: &str,
    user_sel: usize,
    cakes: &[Cake],
    cake_filter: &str,
    cake_sel: usize,
    theme: &Theme,
) {
    let mut y = area.y;
    // ── Title row ────────────────────────────────────────────────────────────
    if y < area.y + area.height {
        let title_active = focus == CreateFocus::Title;
        let row = Rect {
            x: area.x,
            y,
            width: area.width,
            height: 1,
        };
        let lbl_sty = if title_active {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme.fg).add_modifier(Modifier::BOLD)
        };
        let title_val = title.value();
        let max_w = area.width.saturating_sub(9) as usize;
        let display = truncate_title(title_val, max_w);
        let cursor_ch = if title_active { "│" } else { "" };
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("TITLE    ", lbl_sty),
                Span::styled(display.to_string(), Style::new().fg(theme.fg)),
                Span::styled(
                    cursor_ch.to_string(),
                    Style::new()
                        .fg(theme.accent)
                        .add_modifier(Modifier::RAPID_BLINK),
                ),
            ]))
            .style(if title_active {
                Style::new().bg(theme.sel_bg)
            } else {
                Style::new()
            }),
            row,
        );
        if title_active {
            let cursor_x = area.x + 9 + title.visual_cursor() as u16;
            let cursor_x = cursor_x.min(area.x + area.width.saturating_sub(1));
            f.set_cursor_position((cursor_x, y));
        }
        y += 1;
    }
    if y < area.y + area.height {
        f.render_widget(
            Paragraph::new(Span::styled(
                "─".repeat(area.width as usize),
                Style::new().fg(theme.faint),
            )),
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
        );
        y += 1;
    }
    // ── Type field ───────────────────────────────────────────────────────────
    if y < area.y + area.height {
        let cur_type = type_label(task_type);
        let row = Rect {
            x: area.x,
            y,
            width: area.width,
            height: 1,
        };
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("[1] ", theme.dim_style()),
                Span::styled(
                    format!("{:<9}", "TYPE"),
                    Style::new().fg(theme.fg).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("[{cur_type}]"),
                    Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
                ),
            ])),
            row,
        );
        y += 1;
    }
    // ── Priority field ───────────────────────────────────────────────────────
    if y < area.y + area.height {
        let cur_prio = priority_label(priority);
        let prio_sty = match priority {
            Priority::Urgent => Style::new().fg(theme.flag).add_modifier(Modifier::BOLD),
            Priority::High => Style::new()
                .fg(theme.priority_color)
                .add_modifier(Modifier::BOLD),
            Priority::Normal => Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        };
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("[2] ", theme.dim_style()),
                Span::styled(
                    format!("{:<9}", "PRIORITY"),
                    Style::new().fg(theme.fg).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("[{cur_prio}]"), prio_sty),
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
    // ── Assign field ─────────────────────────────────────────────────────────
    if y < area.y + area.height {
        let assign_active = focus == CreateFocus::Assignee;
        let f_lower = user_filter.to_lowercase();
        let filtered_users: Vec<&str> = users
            .iter()
            .filter(|u| f_lower.is_empty() || u.to_lowercase().contains(&f_lower))
            .map(|s| s.as_str())
            .collect();
        let assign_val = filtered_users.get(user_sel).copied().unwrap_or("none");
        let row_bg = if assign_active {
            Style::new().bg(theme.sel_bg)
        } else {
            Style::new()
        };
        let lbl_sty = if assign_active {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme.fg).add_modifier(Modifier::BOLD)
        };
        if assign_active {
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("[3] ", theme.dim_style()),
                    Span::styled(format!("{:<9}", "ASSIGN"), lbl_sty),
                    Span::styled(user_filter.to_string(), Style::new()),
                    Span::styled("│", Style::new().fg(theme.accent)),
                ]))
                .style(row_bg),
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
            );
            let cursor_x =
                (area.x + 13 + user_filter.len() as u16).min(area.x + area.width.saturating_sub(1));
            f.set_cursor_position((cursor_x, y));
            y += 1;
            let list_rows = (area.y + area.height).saturating_sub(y).min(5) as usize;
            for i in 0..list_rows {
                if y >= area.y + area.height {
                    break;
                }
                if let Some(name) = filtered_users.get(i) {
                    let is_sel = i == user_sel;
                    let (cur, sty) = if is_sel {
                        (format!("{} ", theme.cursor), Style::new().fg(theme.accent))
                    } else {
                        ("  ".to_string(), theme.dim_style())
                    };
                    let bg = if is_sel {
                        Style::new().bg(theme.sel_bg)
                    } else {
                        Style::new()
                    };
                    f.render_widget(
                        Paragraph::new(Line::from(vec![
                            Span::raw("    "),
                            Span::styled(cur, sty),
                            Span::styled(name.to_string(), bg),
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
            }
        } else {
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("[3] ", theme.dim_style()),
                    Span::styled(format!("{:<9}", "ASSIGN"), lbl_sty),
                    Span::styled(assign_val.to_string(), theme.dim_style()),
                    Span::styled("   ▶", Style::new().fg(theme.faint)),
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
    }
    // ── Cake field ───────────────────────────────────────────────────────────
    if y < area.y + area.height {
        let cake_active = focus == CreateFocus::Cake;
        let f_lower = cake_filter.to_lowercase();
        let none_vis = f_lower.is_empty() || "none".contains(&f_lower);
        let filtered_cakes: Vec<Option<&Cake>> = (if none_vis { vec![None] } else { vec![] })
            .into_iter()
            .chain(
                cakes
                    .iter()
                    .filter(|c| f_lower.is_empty() || c.title.to_lowercase().contains(&f_lower))
                    .map(Some),
            )
            .collect();
        let cake_display = filtered_cakes
            .get(cake_sel)
            .map(|e| e.map(|c| c.title.as_str()).unwrap_or("none"))
            .unwrap_or("none");
        let lbl_sty = if cake_active {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme.fg).add_modifier(Modifier::BOLD)
        };
        if cake_active {
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("[4] ", theme.dim_style()),
                    Span::styled(format!("{:<9}", "CAKE"), lbl_sty),
                    Span::styled(cake_filter.to_string(), Style::new()),
                    Span::styled("│", Style::new().fg(theme.accent)),
                ]))
                .style(Style::new().bg(theme.sel_bg)),
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
            );
            let cursor_x =
                (area.x + 13 + cake_filter.len() as u16).min(area.x + area.width.saturating_sub(1));
            f.set_cursor_position((cursor_x, y));
            y += 1;
            let list_rows = (area.y + area.height).saturating_sub(y).min(5) as usize;
            for i in 0..list_rows {
                if y >= area.y + area.height {
                    break;
                }
                if let Some(entry) = filtered_cakes.get(i) {
                    let name = entry.map(|c| c.title.as_str()).unwrap_or("None (default)");
                    let is_sel = i == cake_sel;
                    let (cur, sty) = if is_sel {
                        (format!("{} ", theme.cursor), Style::new().fg(theme.accent))
                    } else {
                        ("  ".to_string(), theme.dim_style())
                    };
                    let bg = if is_sel {
                        Style::new().bg(theme.sel_bg)
                    } else {
                        Style::new()
                    };
                    f.render_widget(
                        Paragraph::new(Line::from(vec![
                            Span::raw("    "),
                            Span::styled(cur, sty),
                            Span::styled(name.to_string(), bg),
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
            }
        } else {
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("[4] ", theme.dim_style()),
                    Span::styled(format!("{:<9}", "CAKE"), lbl_sty),
                    Span::styled(cake_display.to_string(), theme.dim_style()),
                    Span::styled("   ▶", Style::new().fg(theme.faint)),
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
    }
    // ── Progress counter + bar ───────────────────────────────────────────────
    {
        let uf_l = user_filter.to_lowercase();
        let filt_u: Vec<&str> = users
            .iter()
            .filter(|u| uf_l.is_empty() || u.to_lowercase().contains(&uf_l))
            .map(|s| s.as_str())
            .collect();
        let assign_is_set = filt_u.get(user_sel).is_some();
        let cf_l = cake_filter.to_lowercase();
        let none_vis_p = cf_l.is_empty() || "none".contains(&cf_l);
        let cake_is_set = if none_vis_p { cake_sel != 0 } else { true };
        let set_count: usize =
            2 + if assign_is_set { 1 } else { 0 } + if cake_is_set { 1 } else { 0 };
        if y < area.y + area.height {
            y += 1;
        } // spacer
        if y < area.y + area.height {
            f.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    format!("{set_count} of 4 set"),
                    theme.dim_style(),
                ))),
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
            );
            y += 1;
        }
        if y < area.y + area.height {
            let bar_w = area.width as usize;
            let filled = (bar_w * set_count + 2) / 4;
            let spans = vec![
                Span::styled(" ".repeat(filled), Style::new().bg(theme.accent)),
                Span::styled(
                    " ".repeat(bar_w.saturating_sub(filled)),
                    Style::new().bg(theme.faint),
                ),
            ];
            f.render_widget(
                Paragraph::new(Line::from(spans)),
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: 1,
                },
            );
            y += 1;
        }
    }
    let _ = y;
}

#[allow(clippy::too_many_arguments)]
fn draw_create_preview(
    f: &mut Frame,
    area: Rect,
    title_val: &str,
    task_type: &TaskType,
    priority: &Priority,
    cakes: &[Cake],
    cake_filter: &str,
    cake_sel: usize,
    theme: &Theme,
) {
    let f_lower = cake_filter.to_lowercase();
    let none_vis = f_lower.is_empty() || "none".contains(&f_lower);
    let filtered_cakes: Vec<Option<&Cake>> = (if none_vis { vec![None] } else { vec![] })
        .into_iter()
        .chain(
            cakes
                .iter()
                .filter(|c| f_lower.is_empty() || c.title.to_lowercase().contains(&f_lower))
                .map(Some),
        )
        .collect();
    let selected_cake = filtered_cakes.get(cake_sel).and_then(|e| *e);
    let type_str = type_label_plural(task_type);
    let file_path = format!("{type_str}/<hash>.md");
    let display_title = if title_val.is_empty() {
        "← type title".to_string()
    } else {
        title_val.to_string()
    };
    let title_sty = if title_val.is_empty() {
        theme.dim_style()
    } else {
        Style::new().fg(theme.fg).add_modifier(Modifier::BOLD)
    };
    let (prio_text, prio_sty) = match priority {
        Priority::Urgent => (
            format!("{} ", theme.sym_urgent),
            Style::new().fg(theme.flag).add_modifier(Modifier::BOLD),
        ),
        Priority::High => (
            format!("{} ", theme.sym_high),
            Style::new().fg(theme.priority_color),
        ),
        Priority::Normal => (String::new(), Style::new()),
    };
    let type_ch = type_char(task_type);
    let open_sym = theme.sym_open.clone();
    let rule = "─".repeat(area.width as usize);
    let mut lines: Vec<Line<'static>> = vec![
        Line::from(Span::styled("how it lands in the list", theme.dim_style())),
        Line::from(""),
        Line::from(Span::styled(rule.clone(), Style::new().fg(theme.faint))),
    ];
    if let Some(cake) = selected_cake {
        let cake_name = cake.title.clone();
        let dashes = "─".repeat(area.width.saturating_sub(cake_name.len() as u16 + 1) as usize);
        lines.push(Line::from(vec![
            Span::styled(
                cake_name,
                Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" {dashes}"), Style::new().fg(theme.faint)),
        ]));
    }
    let indent = if selected_cake.is_some() {
        "└── "
    } else {
        ""
    };
    let mut row_spans: Vec<Span<'static>> = vec![Span::raw(indent.to_string())];
    if !prio_text.is_empty() {
        row_spans.push(Span::styled(prio_text, prio_sty));
    }
    row_spans.push(Span::styled(
        format!("{open_sym} {type_ch} "),
        theme.dim_style(),
    ));
    row_spans.push(Span::styled(display_title, title_sty));
    row_spans.push(Span::styled("█", Style::new().fg(theme.accent)));
    lines.push(Line::from(row_spans));
    lines.push(Line::from(Span::styled(rule, Style::new().fg(theme.faint))));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            format!("{:<8}", "WRITES"),
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(file_path, theme.dim_style()),
    ]));
    lines.push(Line::from(vec![
        Span::styled(
            format!("{:<8}", "BODY"),
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "$EDITOR on create  ·  E inline".to_string(),
            theme.dim_style(),
        ),
    ]));
    f.render_widget(
        Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false }),
        area,
    );
}
