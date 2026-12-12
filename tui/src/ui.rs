use std::{collections::HashMap, str::FromStr};

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{
        Block, BorderType, Cell, Clear, List, ListItem, ListState, Padding, Paragraph, Row, Table,
        TableState,
    },
    Frame,
};

use gitcake_core::models::{
    cake::Cake,
    task::{Priority, Task, TaskStatus, TaskType},
};

use tui_input::Input;

use crate::app::{App, CreateFocus, DetailField, Screen, TaskContext};
use crate::config::{NavGlyphs, ThemeConfig};

// ── style string parser ───────────────────────────────────────────────────────

fn resolve_color(s: &str, palette: &HashMap<String, String>) -> Option<Color> {
    if let Some(alias) = palette.get(s) {
        return Color::from_str(alias).ok();
    }
    Color::from_str(s).ok()
}

fn parse_style(s: &str, palette: &HashMap<String, String>) -> Style {
    let mut style = Style::new();
    for token in s.split_whitespace() {
        match token.to_lowercase().as_str() {
            "bold" => style = style.add_modifier(Modifier::BOLD),
            "dim" => style = style.add_modifier(Modifier::DIM),
            "italic" => style = style.add_modifier(Modifier::ITALIC),
            "underline" | "underlined" => style = style.add_modifier(Modifier::UNDERLINED),
            "reversed" | "reverse" => style = style.add_modifier(Modifier::REVERSED),
            t if t.starts_with("fg:") => {
                if let Some(c) = resolve_color(&t[3..], palette) {
                    style = style.fg(c);
                }
            }
            t if t.starts_with("bg:") => {
                if let Some(c) = resolve_color(&t[3..], palette) {
                    style = style.bg(c);
                }
            }
            t => {
                if let Some(c) = resolve_color(t, palette) {
                    style = style.fg(c);
                }
            }
        }
    }
    style
}

// ── theme ─────────────────────────────────────────────────────────────────────

pub struct Theme {
    pub highlight: Style,
    pub accent: Color,
    pub in_progress: Color,
    pub flag: Color,
    pub priority_color: Color,
    pub fg: Color,
    pub bg: Color,
    pub dim: Color,
    pub faint: Color,
    pub border: Color,
    pub sel_bg: Color,
    pub done_color: Color,
    pub open_color: Color,
    pub bg_personal: Color,
    pub bg_planner: Color,
    pub bg_backlog: Color,
    pub cursor: String,
    pub sym_high: String,
    pub sym_urgent: String,
    pub sym_blocked: String,
    pub sym_done: String,
    pub sym_open: String,
    pub sym_progress: String,
    pub sym_dot: String,
}

impl Theme {
    pub fn from_config(tc: &ThemeConfig) -> Self {
        let pal = &tc.palette;
        let s = |src: &str| parse_style(src, pal);
        let c = |src: &str, fb: Color| s(src).fg.unwrap_or(fb);
        Self {
            highlight: s(&tc.highlight),
            accent: c(&tc.accent, Color::Rgb(230, 164, 180)),
            in_progress: c(&tc.in_progress, Color::Yellow),
            flag: c(&tc.flag, Color::Red),
            priority_color: c(&tc.priority_color, Color::Rgb(217, 140, 106)),
            fg: c(&tc.fg, Color::Reset),
            bg: c(&tc.bg, Color::Reset),
            dim: c(&tc.dim, Color::DarkGray),
            faint: c(&tc.faint, Color::DarkGray),
            border: c(&tc.border, Color::DarkGray),
            sel_bg: c(&tc.sel_bg, Color::Reset),
            done_color: c(&tc.done_color, Color::Green),
            open_color: c(&tc.open_color, Color::DarkGray),
            bg_personal: c(&tc.bg_personal, Color::Reset),
            bg_planner: c(&tc.bg_planner, Color::Reset),
            bg_backlog: c(&tc.bg_backlog, Color::Reset),
            cursor: tc.cursor.clone(),
            sym_high: tc.sym_high.clone(),
            sym_urgent: tc.sym_urgent.clone(),
            sym_blocked: tc.sym_blocked.clone(),
            sym_done: tc.sym_done.clone(),
            sym_open: tc.sym_open.clone(),
            sym_progress: tc.sym_progress.clone(),
            sym_dot: tc.sym_dot.clone(),
        }
    }

    // ── style helpers ─────────────────────────────────────────────────────────

    fn dim_style(&self) -> Style {
        Style::new().fg(self.dim)
    }

    fn bold_style(&self) -> Style {
        Style::new().add_modifier(Modifier::BOLD).fg(self.fg)
    }

    fn chip_style(&self) -> Style {
        Style::new().bg(self.sel_bg).fg(self.fg)
    }

    fn chip_cap_style(&self) -> Style {
        Style::new().fg(self.sel_bg).bg(self.bg)
    }

    fn label_style(&self) -> Style {
        Style::new().fg(self.dim)
    }

    fn cursor_style(&self) -> Style {
        Style::new()
            .add_modifier(Modifier::BOLD)
            .fg(self.accent)
            .bg(self.sel_bg)
    }

    // ── bar builders ──────────────────────────────────────────────────────────

    fn bar_line(&self, items: &[(&str, &str)]) -> Line<'static> {
        bar_make_line(
            items,
            self.chip_style(),
            self.chip_cap_style(),
            self.label_style(),
        )
    }

    fn bar_text(&self, items: &[(&str, &str)], width: u16) -> Text<'static> {
        let chip = self.chip_style();
        let cap = self.chip_cap_style();
        let lbl = self.label_style();
        // each chip is now: cap(1) + " key "(k+2) + cap(1) + " label  "(l+3)
        let iw = |k: &str, l: &str| -> usize {
            1 + 1 + UnicodeWidthStr::width(k) + 1 + 1 + 1 + UnicodeWidthStr::width(l) + 2
        };
        let total: usize = 1 + items.iter().map(|(k, l)| iw(k, l)).sum::<usize>();
        if total <= width as usize {
            return Text::from(bar_make_line(items, chip, cap, lbl));
        }
        let mut w = 1usize;
        let mut split = items.len().max(1);
        for (i, (k, l)) in items.iter().enumerate() {
            w += iw(k, l);
            if w > width as usize {
                split = i.max(1);
                break;
            }
        }
        Text::from(vec![
            bar_make_line(&items[..split], chip, cap, lbl),
            bar_make_line(&items[split..], chip, cap, lbl),
        ])
    }
}

// ── panel factory ─────────────────────────────────────────────────────────────

fn panel(title: &str, theme: &Theme) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(theme.border))
        .title(Span::styled(
            format!(" {title} "),
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        ))
        .title_alignment(Alignment::Left)
}

// ── entry point ───────────────────────────────────────────────────────────────

mod create;
mod detail;
mod dialogs;
mod list;
mod setup;
use create::draw_create;
use detail::draw_detail;
use dialogs::*;
use list::{draw_list_view, render_flash_row, type_char};
use setup::{draw_init_repo, draw_setup};
pub fn draw(f: &mut Frame, app: &App, t: &Theme) {
    let area = f.area();
    if area.width < 60 || area.height < 20 {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(1),
                Constraint::Fill(1),
            ])
            .split(area);
        f.render_widget(
            Paragraph::new(format!(
                "Terminal too small ({}×{}) — resize to at least 60×20",
                area.width, area.height
            ))
            .alignment(Alignment::Center)
            .style(Style::new().add_modifier(Modifier::DIM)),
            rows[1],
        );
        return;
    }

    match &app.screen {
        Screen::Setup {
            input,
            error,
            can_cancel,
        } => draw_setup(f, input, error.as_deref(), *can_cancel, t, &app.glyphs.quit),
        Screen::InitRepo { path, name, error } => {
            draw_init_repo(f, path, name, error.as_deref(), t)
        }
        Screen::TaskList {
            tasks,
            selected,
            message,
        } => {
            let active = if app.context == TaskContext::Backlog {
                ActiveView::Backlog
            } else {
                ActiveView::Personal
            };
            let (rn, un) = app
                .repo
                .as_ref()
                .map(|r| (r.info.name.as_str(), r.info.username.as_str()))
                .unwrap_or(("", ""));

            let owned: Vec<_> = tasks
                .iter()
                .map(|task| {
                    let owner = if active == ActiveView::Backlog {
                        task.owner.as_deref().unwrap_or("(none)")
                    } else {
                        ""
                    };
                    (owner, task)
                })
                .collect();
            draw_list_view(
                f,
                ListViewParams {
                    active,
                    tasks: &owned,
                    selected: *selected,
                    message: message.as_deref(),
                    pull_error: app.pull_error.as_deref(),
                    lock_warning: app.lock_warning.as_deref(),
                    filter: &app.filter,
                    filter_active: app.filter_active,
                    hide_done: app.hide_done,
                    cakes: &app.cached_cakes,
                    repo_name: rn,
                    username: un,
                    theme: t,
                    glyphs: &app.glyphs,
                },
            );
        }
        Screen::Detail {
            task,
            siblings,
            message,
            selected_field,
            from_planner,
        } => {
            let (rn, un) = app
                .repo
                .as_ref()
                .map(|r| (r.info.name.as_str(), r.info.username.as_str()))
                .unwrap_or(("", ""));
            draw_detail(
                f,
                app.context,
                task,
                siblings,
                message.as_deref(),
                *selected_field,
                &app.cached_cakes,
                *from_planner,
                rn,
                un,
                app.git_ahead.as_ref(),
                t,
                &app.glyphs,
            );
        }
        Screen::Create {
            title,
            focus,
            task_type,
            priority,
            users,
            user_filter,
            user_sel,
            cakes,
            cake_filter,
            cake_sel,
        } => {
            let (rn, un) = app
                .repo
                .as_ref()
                .map(|r| (r.info.name.as_str(), r.info.username.as_str()))
                .unwrap_or(("", ""));
            draw_create(
                f,
                *focus,
                title,
                task_type,
                priority,
                users,
                user_filter,
                *user_sel,
                cakes,
                cake_filter,
                *cake_sel,
                t,
                rn,
                un,
                &app.glyphs,
            );
        }
        Screen::CreateCake { title, .. } => draw_create_cake(f, title, t),
        Screen::PickCake {
            cakes,
            selected,
            filter,
            ..
        } => draw_pick_cake(f, cakes, *selected, filter, t),
        Screen::AssignTask {
            users,
            selected,
            filter,
            ..
        } => draw_assign_task(f, users, *selected, filter, t),
        Screen::DeleteConfirm { task_title, .. } => draw_delete_confirm(f, task_title, t),
        Screen::SyncConfirm => draw_sync_confirm(f, app.context, t),
        Screen::PushPrompt => draw_push_prompt(f, t),
        Screen::PlannerView {
            cakes,
            tasks,
            selected,
            message,
        } => {
            let (rn, un) = app
                .repo
                .as_ref()
                .map(|r| (r.info.name.as_str(), r.info.username.as_str()))
                .unwrap_or(("", ""));
            draw_list_view(
                f,
                ListViewParams {
                    active: ActiveView::Planner,
                    tasks: &tasks
                        .iter()
                        .map(|(o, t)| (o.as_str(), t))
                        .collect::<Vec<_>>(),
                    selected: *selected,
                    message: message.as_deref(),
                    pull_error: None,
                    lock_warning: None,
                    filter: &app.filter,
                    filter_active: app.filter_active,
                    hide_done: app.hide_done,
                    cakes,
                    repo_name: rn,
                    username: un,
                    theme: t,
                    glyphs: &app.glyphs,
                },
            );
        }
    }
}

// ── task list ─────────────────────────────────────────────────────────────────

struct ListViewParams<'a> {
    active: ActiveView,
    tasks: &'a [(&'a str, &'a Task)],
    selected: usize,
    message: Option<&'a str>,
    pull_error: Option<&'a str>,
    lock_warning: Option<&'a str>,
    filter: &'a str,
    filter_active: bool,
    hide_done: bool,
    cakes: &'a [Cake],
    repo_name: &'a str,
    username: &'a str,
    theme: &'a Theme,
    glyphs: &'a NavGlyphs,
}

fn type_label_plural(t: &TaskType) -> &'static str {
    match t {
        TaskType::Task => "tasks",
        TaskType::Bug => "bugs",
        TaskType::Incident => "incidents",
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ActiveView {
    Personal,
    Planner,
    Backlog,
}

fn render_top_bar(
    f: &mut Frame,
    area: Rect,
    active: ActiveView,
    repo_name: &str,
    username: &str,
    breadcrumb: Option<&str>,
    theme: &Theme,
) {
    f.render_widget(Block::default().style(Style::new().bg(theme.bg)), area);
    let tabs = [
        (ActiveView::Personal, "PERSONAL"),
        (ActiveView::Planner, "PLANNER"),
        (ActiveView::Backlog, "BACKLOG"),
    ];
    let inactive_sty = Style::new().bg(theme.bg).fg(theme.dim);
    let active_sty = Style::new()
        .bg(theme.bg)
        .fg(theme.accent)
        .add_modifier(Modifier::BOLD);
    let mut spans = vec![Span::raw("  ")];
    for (view, label) in &tabs {
        if *view == active {
            spans.push(Span::styled(
                format!("{} {label}  ", theme.cursor),
                active_sty,
            ));
        } else {
            spans.push(Span::styled(format!("  {label}  "), inactive_sty));
        }
        spans.push(Span::raw("   "));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
    let right = if let Some(crumb) = breadcrumb {
        format!(" {crumb} ")
    } else {
        format!(" {repo_name} · {username} ")
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            right,
            Style::new().bg(theme.bg).fg(theme.dim),
        )))
        .alignment(Alignment::Right),
        area,
    );
}

fn bar_make_line(items: &[(&str, &str)], chip: Style, _cap: Style, lbl: Style) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = vec![Span::raw(" ")];
    for (key, label) in items {
        spans.push(Span::styled(format!(" {key} "), chip));
        spans.push(Span::styled(format!(" {label}  "), lbl));
    }
    Line::from(spans)
}

fn list_view_hint_bar(width: u16, theme: &Theme, g: &NavGlyphs) -> Text<'static> {
    let items: Vec<(&str, &str)> = vec![
        (&g.nav, "nav"),
        (&g.detail, "open"),
        (&g.create, "create"),
        (&g.create_cake, "cake"),
        (&g.filter, "filter"),
        (&g.hide_done, "hide done"),
        (&g.assign, "assign"),
        (&g.backlog, "backlog"),
        (&g.delete, "delete"),
        (&g.pull, "pull"),
        (&g.push, "push"),
        (&g.quit, "quit"),
    ];
    theme.bar_text(&items, width)
}

fn detail_nav_bar(width: u16, theme: &Theme, g: &NavGlyphs) -> Text<'static> {
    let items: Vec<(&str, &str)> = vec![
        (&g.nav, "nav"),
        (&g.back, "back"),
        ("⇥", "sibling"),
        ("1-6", "fields"),
        (&g.field_cycle, "cycle"),
        (&g.status_cycle, "status"),
        (&g.edit, "edit"),
        (&g.assign, "assign"),
        (&g.pull, "pull"),
        (&g.push, "push"),
        (&g.quit, "quit"),
    ];
    theme.bar_text(&items, width)
}

fn create_hint_bar_text(width: u16, theme: &Theme, g: &NavGlyphs) -> Text<'static> {
    let items: Vec<(&str, &str)> = vec![
        ("1", "type"),
        ("2", "priority"),
        ("3", "assign"),
        ("4", "cake"),
        ("↵", "create"),
        (&g.create, "editor"),
        ("Esc", "cancel"),
        (&g.quit, "quit"),
    ];
    theme.bar_text(&items, width)
}

// ── shared helpers ────────────────────────────────────────────────────────────

fn draw_error_line(f: &mut Frame, area: Rect, err: Option<&str>, theme: &Theme) {
    if let Some(e) = err {
        f.render_widget(
            Paragraph::new(format!("✗ {e}"))
                .alignment(Alignment::Center)
                .style(Style::new().fg(theme.flag)),
            area,
        );
    }
}

fn render_popup(f: &mut Frame, title: &str, percent_x: u16, height: u16, theme: &Theme) -> Rect {
    let area = f.area();
    let popup = centered_rect(percent_x, height, area);
    f.render_widget(Clear, popup);
    let block = panel(title, theme).padding(Padding::new(1, 1, 1, 1));
    let inner = block.inner(popup);
    f.render_widget(block, popup);
    inner
}

fn centered_rect(percent_x: u16, height: u16, area: Rect) -> Rect {
    let width = area.width * percent_x / 100;
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect {
        x,
        y,
        width,
        height,
    }
}

// ── type / status / priority labels ──────────────────────────────────────────

fn type_label(t: &TaskType) -> &'static str {
    match t {
        TaskType::Task => "task",
        TaskType::Bug => "bug",
        TaskType::Incident => "incident",
    }
}

fn priority_label(p: &Priority) -> &'static str {
    match p {
        Priority::Urgent => "urgent",
        Priority::High => "high",
        Priority::Normal => "normal",
    }
}

// ── unicode title truncation ──────────────────────────────────────────────────

fn truncate_title(s: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(s) <= max_width {
        return s.to_string();
    }
    let budget = max_width.saturating_sub(1);
    let mut used = 0usize;
    let mut end = 0usize;
    for ch in s.chars() {
        let w = UnicodeWidthChar::width(ch).unwrap_or(1);
        if used + w > budget {
            break;
        }
        used += w;
        end += ch.len_utf8();
    }
    format!("{}…", &s[..end])
}
