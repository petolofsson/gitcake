use super::*;
// ── setup ─────────────────────────────────────────────────────────────────────

const LOGO: &str = r#"           o8o      .                       oooo
            `"'    .o8                       `888
 .oooooooo oooo  .o888oo  .ooooo.   .oooo.    888  oooo   .ooooo.
888' `88b  `888    888   d88' `"Y8 `P  )88b   888 .8P'   d88' `88b
888   888   888    888   888        .oP"888   888888.    888ooo888
`88bod8P'   888    888 . 888   .o8 d8(  888   888 `88b.  888    .o
`8oooooo.  o888o   "888" `Y8bod8P' `Y888""8o o888o o888o `Y8bod8P'
d"     YD
"Y88888P'                                                          "#;

pub(super) fn draw_setup(
    f: &mut Frame,
    input: &str,
    error: Option<&str>,
    can_cancel: bool,
    theme: &Theme,
    quit_glyph: &str,
) {
    let area = f.area();
    let block = panel("gitcake", theme).padding(Padding::new(1, 1, 1, 1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(9),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .split(inner);
    let logo_col = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(67),
            Constraint::Fill(1),
        ])
        .split(rows[1]);
    f.render_widget(
        Paragraph::new(LOGO).style(Style::new().fg(theme.accent)),
        logo_col[1],
    );
    f.render_widget(
        Paragraph::new("——————————— Everyone Deserves Cake ———————————")
            .alignment(Alignment::Center)
            .style(Style::new().fg(theme.in_progress)),
        rows[3],
    );
    let input_line = Line::from(vec![
        Span::raw("Connect your task repo ⇒ "),
        Span::styled(input, theme.bold_style()),
        Span::styled("_", Style::new().add_modifier(Modifier::SLOW_BLINK)),
    ]);
    f.render_widget(
        Paragraph::new(input_line).alignment(Alignment::Center),
        rows[5],
    );
    f.render_widget(
        Paragraph::new("(e.g. ~/tasks or /home/user/your-folder)")
            .alignment(Alignment::Center)
            .style(theme.dim_style()),
        rows[6],
    );
    draw_error_line(f, rows[7], error, theme);
    let bar = if can_cancel {
        theme.bar_line(&[("Enter", "connect"), ("Esc", "cancel")])
    } else {
        theme.bar_line(&[("Enter", "connect"), (quit_glyph, "quit")])
    };
    f.render_widget(Paragraph::new(bar), rows[9]);
}

// ── init repo ─────────────────────────────────────────────────────────────────

pub(super) fn draw_init_repo(
    f: &mut Frame,
    path: &str,
    name: &str,
    error: Option<&str>,
    theme: &Theme,
) {
    let area = f.area();
    let block = panel("gitcake — initialize repo", theme).padding(Padding::new(1, 1, 1, 1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .split(inner);
    f.render_widget(
        Paragraph::new("Empty git repo detected. Initialize as a gitcake repo?")
            .alignment(Alignment::Center),
        rows[1],
    );
    f.render_widget(
        Paragraph::new(path)
            .alignment(Alignment::Center)
            .style(theme.dim_style()),
        rows[2],
    );
    let name_line = Line::from(vec![
        Span::raw("Repo name: "),
        Span::styled(name, theme.bold_style()),
        Span::styled("_", Style::new().add_modifier(Modifier::SLOW_BLINK)),
    ]);
    f.render_widget(
        Paragraph::new(name_line).alignment(Alignment::Center),
        rows[3],
    );
    draw_error_line(f, rows[4], error, theme);
    f.render_widget(
        Paragraph::new(theme.bar_line(&[("Enter", "initialize"), ("Esc", "back")])),
        rows[6],
    );
}
