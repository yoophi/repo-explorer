use super::{App, Dialog, Input};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use repo_explorer_lib::domain::{RepositoryApp, RepositoryRecord};

const ACCENT: Color = Color::Cyan;
const SELECTION: Style = Style::new()
    .fg(Color::Black)
    .bg(Color::Cyan)
    .add_modifier(Modifier::BOLD);

pub(super) fn draw(frame: &mut Frame, app: &mut App) {
    let [header, body, status, shortcuts] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(2),
        Constraint::Length(2),
    ])
    .areas(frame.area());

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            " REPO EXPLORER ".fg(Color::Black).bg(ACCENT).bold(),
            format!("  v{}   Terminal workspace", env!("CARGO_PKG_VERSION")).dim(),
        ]))
        .block(Block::new().borders(Borders::BOTTOM)),
        header,
    );

    app.wide_layout = body.width >= 76;
    if let Some(dialog) = &app.dialog {
        draw_dialog(frame, body, dialog);
    } else if app.wide_layout {
        let [sidebar, details] =
            Layout::horizontal([Constraint::Percentage(38), Constraint::Percentage(62)])
                .areas(body);
        draw_list(frame, sidebar, app);
        draw_details(frame, details, app);
    } else if app.detail_on_small_screen {
        draw_details(frame, body, app);
    } else {
        draw_list(frame, body, app);
    }

    frame.render_widget(
        Paragraph::new(app.status.as_str())
            .fg(if app.is_error { Color::Red } else { ACCENT })
            .wrap(Wrap { trim: true }),
        status,
    );
    let keys = match &app.dialog {
        Some(Dialog::Scan { .. }) => " Tab Next field   Enter Scan   Esc Cancel",
        Some(Dialog::Search(_)) => " Enter Apply   Esc Cancel",
        Some(Dialog::Edit { .. }) => " Tab Next field   Ctrl+S Save   Esc Cancel",
        Some(Dialog::Open(_)) => " ↑↓ Choose   Enter Open   Esc Cancel",
        Some(Dialog::Help) => " Esc Close",
        None if !app.wide_layout && app.detail_on_small_screen => {
            " Esc List   Tab Details/README   o Open   e Edit   c Copy   ? Help"
        }
        None if !app.wide_layout => " Enter Details   / Search   s Scan   r Refresh   ? Help   q Quit",
        None => " / Search   s Scan   r Refresh   e Edit   o Open   c Copy   Tab README   ? Help   q Quit",
    };
    frame.render_widget(
        Paragraph::new(keys)
            .block(Block::new().borders(Borders::TOP))
            .wrap(Wrap { trim: true }),
        shortcuts,
    );
}

fn draw_list(frame: &mut Frame, area: Rect, app: &mut App) {
    let title = format!(
        " Repositories · {} / {} ",
        app.rows.len(),
        app.repositories.len()
    );
    let panel = Block::bordered().title(title.bold().fg(ACCENT));
    let inner = panel.inner(area);
    frame.render_widget(panel, area);
    let [filter, list_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner);
    frame.render_widget(
        Paragraph::new(if app.query.is_empty() {
            " Filter: all repositories".to_owned()
        } else {
            format!(" Filter: {}", app.query)
        })
        .dim(),
        filter,
    );

    if app.rows.is_empty() {
        let message = if app.job.is_some() {
            "Working…"
        } else if app.query.is_empty() {
            "Press s to scan a directory."
        } else {
            "No matching repositories."
        };
        frame.render_widget(
            Paragraph::new(message).wrap(Wrap { trim: false }),
            list_area,
        );
        return;
    }

    let items = app.rows.iter().map(|row| {
        let repo = &app.repositories[row.repository];
        let branch = if row.has_children {
            if app.query.is_empty() && app.collapsed.contains(&repo.id) {
                "▸ "
            } else {
                "▾ "
            }
        } else {
            "  "
        };
        let prefix = format!(
            "{}{branch}{}",
            "  ".repeat(row.depth.min(8)),
            if repo.metadata.pinned { "★ " } else { "" }
        );
        let suffix = if repo.is_worktree { "  worktree" } else { "" };
        let dirty = repo.git_status.uncommitted_changes;
        let status = if dirty > 0 {
            format!("  ~{dirty}")
        } else {
            String::new()
        };
        ListItem::new(vec![
            Line::from(vec![
                prefix.into(),
                repo.name.as_str().bold(),
                suffix.dim(),
                status.fg(Color::Yellow),
            ]),
            Line::from(format!(
                "{}  {}",
                "  ".repeat(row.depth.min(8)),
                repo.relative_path
            ))
            .dim(),
        ])
    });
    frame.render_stateful_widget(
        List::new(items)
            .highlight_symbol("› ")
            .highlight_style(SELECTION),
        list_area,
        &mut app.list,
    );
}

fn draw_details(frame: &mut Frame, area: Rect, app: &mut App) {
    let Some(repo) = app.selected() else {
        frame.render_widget(
            Paragraph::new("Select a repository to view details.")
                .block(Block::bordered().title(" Details ").fg(ACCENT))
                .wrap(Wrap { trim: true }),
            area,
        );
        app.max_scroll = 0;
        return;
    };

    let title = if app.readme {
        " README · Tab for details "
    } else {
        " Details · Tab for README "
    };
    let block = Block::bordered().title(title.bold().fg(ACCENT));
    let inner = block.inner(area);
    let content = if app.readme {
        match &repo.readme {
            Some(readme) => Text::from_iter(
                [Line::from(readme.path.as_str()).dim(), Line::default()]
                    .into_iter()
                    .chain(readme.content.lines().map(Line::from)),
            ),
            None => Text::from("No README found."),
        }
    } else {
        details(repo)
    };
    let paragraph = Paragraph::new(content).wrap(Wrap { trim: false });
    let max_scroll = paragraph
        .line_count(inner.width)
        .saturating_sub(usize::from(inner.height))
        .min(usize::from(u16::MAX)) as u16;
    let scroll = app.scroll.min(max_scroll);
    frame.render_widget(paragraph.block(block).scroll((scroll, 0)), area);
    app.max_scroll = max_scroll;
    app.scroll = scroll;
}

fn details(repo: &RepositoryRecord) -> Text<'_> {
    let status = &repo.git_status;
    let git_status = if status.has_upstream {
        format!(
            "{} changed · {} ahead · {} behind",
            status.uncommitted_changes, status.ahead, status.behind
        )
    } else {
        format!("{} changed · no upstream", status.uncommitted_changes)
    };
    let pinned = if repo.metadata.pinned {
        "  ★ Pinned"
    } else {
        ""
    };
    let kind = if repo.is_worktree {
        "Linked worktree"
    } else {
        "Repository"
    };

    let mut lines = vec![
        Line::from(vec![repo.name.as_str().bold(), pinned.fg(Color::Yellow)]),
        Line::from(repo.path.as_str()),
        Line::default(),
        label("Type", kind),
        label("Origin", repo.origin_url.as_deref().unwrap_or("—")),
        label("Git", git_status),
        Line::default(),
        Line::from("METADATA").bold().fg(ACCENT),
        Line::from(repo.metadata_path.as_str()).dim(),
        label("Tags", repo.metadata.tags.join(", ")),
        Line::default(),
        Line::from("Description").bold(),
    ];
    if repo.metadata.description.is_empty() {
        lines.push(Line::from("—"));
    } else {
        lines.extend(repo.metadata.description.lines().map(Line::from));
    }
    Text::from(lines)
}

fn label<'a>(name: &'static str, value: impl Into<Span<'a>>) -> Line<'a> {
    Line::from(vec![format!("{name}  ").bold(), value.into()])
}

fn draw_dialog(frame: &mut Frame, area: Rect, dialog: &Dialog) {
    match dialog {
        Dialog::Scan { root, depth, field } => {
            let [root_area, depth_area, _] = Layout::vertical([
                Constraint::Length(5),
                Constraint::Length(3),
                Constraint::Min(0),
            ])
            .areas(area);
            draw_input(frame, root_area, "Scan directory", root, *field == 0);
            draw_input(frame, depth_area, "Maximum depth", depth, *field == 1);
        }
        Dialog::Search(input) => {
            let [input_area, hint_area] =
                Layout::vertical([Constraint::Length(5), Constraint::Min(0)]).areas(area);
            draw_input(frame, input_area, "Search repositories", input, true);
            frame.render_widget(
                Paragraph::new("Matches name, path, origin, description, tags, and README. Clear the field to show all.")
                    .wrap(Wrap { trim: true }),
                hint_area,
            );
        }
        Dialog::Edit {
            description,
            tags,
            pinned,
            field,
            ..
        } => {
            let [description_area, tags_area, pin_area] = Layout::vertical([
                Constraint::Min(3),
                Constraint::Length(3),
                Constraint::Length(3),
            ])
            .areas(area);
            draw_input(
                frame,
                description_area,
                "Description · Enter adds a line",
                description,
                *field == 0,
            );
            draw_input(
                frame,
                tags_area,
                "Tags · comma separated",
                tags,
                *field == 1,
            );
            frame.render_widget(
                Paragraph::new(if *pinned { "[x] Pinned" } else { "[ ] Pinned" })
                    .block(field_block("Space toggles pin", *field == 2)),
                pin_area,
            );
        }
        Dialog::Open(index) => {
            let mut state = ListState::default().with_selected(Some(*index));
            frame.render_stateful_widget(
                List::new(RepositoryApp::ALL.map(RepositoryApp::label))
                    .block(Block::bordered().title(" Open repository in "))
                    .highlight_style(SELECTION)
                    .highlight_symbol("› "),
                area,
                &mut state,
            );
        }
        Dialog::Help => {
            let lines = [
                label("↑↓ / j k", "Select a repository"),
                label("←→ / h l", "Collapse, expand, or move between tree levels"),
                label("Home / End", "First or last repository"),
                label(
                    "Enter / Esc",
                    "Open details or return to the list on narrow terminals",
                ),
                label("Tab", "Switch between details and README"),
                label("PgUp / PgDn", "Scroll details or README"),
                label("/", "Search the catalog"),
                label("s / r", "Scan a directory / refresh the full catalog"),
                label("e / o / c", "Edit metadata / open in app / copy path"),
                label("q / Ctrl+C", "Quit"),
            ];
            frame.render_widget(
                Paragraph::new(lines.to_vec())
                    .wrap(Wrap { trim: true })
                    .block(Block::bordered().title(" Keyboard shortcuts ")),
                area,
            );
        }
    }
}

fn field_block(title: &str, focused: bool) -> Block<'_> {
    Block::bordered()
        .title(format!(" {title} "))
        .border_style(if focused {
            Style::new().fg(ACCENT)
        } else {
            Style::default()
        })
}

fn draw_input(frame: &mut Frame, area: Rect, label: &str, input: &Input, focused: bool) {
    let block = field_block(label, focused);
    let inner = block.inner(area);
    let (text, scroll) = if focused {
        let (prefix, suffix) = input.value.split_at(input.cursor);
        let prefix = format!("{prefix}▏");
        let lines = Paragraph::new(prefix.as_str())
            .wrap(Wrap { trim: false })
            .line_count(inner.width);
        (
            format!("{prefix}{suffix}"),
            lines
                .saturating_sub(usize::from(inner.height))
                .min(usize::from(u16::MAX)) as u16,
        )
    } else {
        (input.value.clone(), 0)
    };
    frame.render_widget(
        Paragraph::new(text)
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        area,
    );
}
