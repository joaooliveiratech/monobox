use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph, Wrap};

use crate::domain::{ContainerInspectDetails, HealthStatus, parse_inspect_details};
use crate::pkg::ui::theme::{THEMES, Theme, hex_color};

use super::state::{App, ContainerItem, format_clean_ports, is_sensitive_key, mask_value};
use super::view::{
    centered_rect_fixed, pad_line_to_width, render_vertical_scrollbar, truncate_display,
};

#[allow(clippy::too_many_arguments)]
fn render_titled_modal(
    frame: &mut Frame,
    area: Rect,
    w: u16,
    h: u16,
    title: impl Into<Line<'static>>,
    border_color: Color,
    title_color: Color,
    t: &Theme,
) -> (Rect, Rect) {
    let rect = centered_rect_fixed(
        area,
        w.min(area.width.saturating_sub(4)).max(24),
        h.min(area.height.saturating_sub(2)).max(6),
    );
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .title(title)
        .title_style(
            Style::default()
                .fg(title_color)
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .padding(Padding::horizontal(1))
        .style(Style::default().bg(t.surface));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    (rect, inner)
}

fn keycap_hint_line(items: &[(&str, &str)], t: &Theme) -> Line<'static> {
    let mut spans = Vec::new();
    for (i, &(k, desc)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", Style::default().bg(t.surface)));
        }
        spans.push(Span::styled(format!(" {k} "), t.footer_key()));
        spans.push(Span::styled(
            format!(" {desc}"),
            Style::default().fg(t.subtle).bg(t.surface),
        ));
    }
    Line::from(spans)
}

pub fn render_clear_logs_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .selected_container()
        .map(|c| c.container.name.as_str())
        .unwrap_or("container");

    let (_, inner) = render_titled_modal(
        frame,
        area,
        66,
        10,
        " ⚠ Clear Container Logs ",
        t.warning,
        t.warning,
        t,
    );

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("Clear logs for {name}?"),
            Style::default().fg(t.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Truncate the engine log file on disk, or clear only the current view.",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(" y ", t.badge_style(t.warning)),
            Span::styled(" truncate engine", Style::default().fg(t.fg)),
            Span::raw("   "),
            Span::styled(" v ", t.badge_style(t.cyan)),
            Span::styled(" clear view", Style::default().fg(t.fg)),
            Span::raw("   "),
            Span::styled(" n / esc ", t.badge_style(t.error)),
            Span::styled(" cancel", Style::default().fg(t.fg)),
        ]),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

pub fn render_remove_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .selected_container()
        .map(|c| c.container.name.as_str())
        .unwrap_or("container");

    let (_, inner) = render_titled_modal(
        frame,
        area,
        58,
        10,
        " ⚠ Confirm Removal ",
        t.error,
        t.error,
        t,
    );

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("Remove container '{name}'?"),
            Style::default().fg(t.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "This stops and permanently removes the container from the engine.",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(" y / ↵ ", t.badge_style(t.error)),
            Span::styled(" remove", Style::default().fg(t.fg)),
            Span::raw("     "),
            Span::styled(" n / esc ", t.badge_style(t.subtle)),
            Span::styled(" cancel", Style::default().fg(t.fg)),
        ]),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

pub fn render_batch_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let raw_action = app.confirm_batch_action.as_deref().unwrap_or("");
    let action = raw_action.strip_prefix("batch_").unwrap_or(raw_action);
    let mut chars = action.chars();
    let titled = match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => String::new(),
    };
    let destructive = matches!(action, "stop" | "remove" | "compose_down");
    let border_col = if destructive { t.error } else { t.warning };

    let (_, inner) = render_titled_modal(
        frame,
        area,
        60,
        10,
        " ⚠ Confirm Stack Action ",
        border_col,
        border_col,
        t,
    );

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("{titled} all containers in '{}'?", app.batch_project_name),
            Style::default().fg(t.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "This batch operation applies to every service in the Compose stack.",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                " y / ↵ ",
                t.badge_style(if destructive { t.error } else { t.success }),
            ),
            Span::styled(" confirm", Style::default().fg(t.fg)),
            Span::raw("     "),
            Span::styled(" n / esc ", t.badge_style(t.subtle)),
            Span::styled(" cancel", Style::default().fg(t.fg)),
        ]),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

pub fn render_port_conflict_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let (_, inner) = render_titled_modal(
        frame,
        area,
        64,
        11,
        " ⚠ Port Conflict Detected ",
        t.warning,
        t.warning,
        t,
    );

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("Host port ", Style::default().fg(t.fg)),
            Span::styled(
                format!(" {} ", app.conflicting_port),
                t.pill_style(t.warning),
            ),
            Span::styled(" is in use by ", Style::default().fg(t.fg)),
            Span::styled(
                app.conflicting_container.clone(),
                Style::default().fg(t.cyan).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Starting this container may fail due to a host port binding conflict.",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(" y ", t.badge_style(t.warning)),
            Span::styled(" start anyway", Style::default().fg(t.fg)),
            Span::raw("     "),
            Span::styled(" n / esc ", t.badge_style(t.error)),
            Span::styled(" cancel", Style::default().fg(t.fg)),
        ]),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

pub fn render_redis_delete_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let (_, inner) = render_titled_modal(
        frame,
        area,
        60,
        10,
        " ⚠ Delete Redis Key ",
        t.warning,
        t.warning,
        t,
    );

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("Delete key ", Style::default().fg(t.fg)),
            Span::styled(
                app.redis_key_to_delete.clone(),
                Style::default().fg(t.cyan).add_modifier(Modifier::BOLD),
            ),
            Span::styled("?", Style::default().fg(t.fg)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "This key will be permanently removed from Redis DB 0.",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(" y / ↵ ", t.badge_style(t.error)),
            Span::styled(" delete", Style::default().fg(t.fg)),
            Span::raw("     "),
            Span::styled(" n / esc ", t.badge_style(t.subtle)),
            Span::styled(" cancel", Style::default().fg(t.fg)),
        ]),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

pub fn render_redis_flush_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .container_by_id(&app.redis_container_id)
        .map(|c| c.container.name.as_str())
        .unwrap_or("Redis");

    let (_, inner) = render_titled_modal(
        frame,
        area,
        62,
        10,
        " ⚠ Flush Redis DB (FLUSHDB) ",
        t.error,
        t.error,
        t,
    );

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("Permanently delete ALL keys in ", Style::default().fg(t.fg)),
            Span::styled(
                name.to_string(),
                Style::default().fg(t.error).add_modifier(Modifier::BOLD),
            ),
            Span::styled("?", Style::default().fg(t.fg)),
        ]),
        Line::from(""),
        Line::from(Span::styled("This action cannot be undone.", t.subtle())),
        Line::from(""),
        Line::from(vec![
            Span::styled(" y / ↵ ", t.badge_style(t.error)),
            Span::styled(" flush all", Style::default().fg(t.fg)),
            Span::raw("     "),
            Span::styled(" n / esc ", t.badge_style(t.subtle)),
            Span::styled(" cancel", Style::default().fg(t.fg)),
        ]),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

pub fn render_prune_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let (_, inner) = render_titled_modal(
        frame,
        area,
        66,
        12,
        format!(" ⚠ System Prune ({}) ", app.engine),
        t.warning,
        t.warning,
        t,
    );

    let all_badge = if app.prune_all {
        Span::styled(" ✓ ", t.badge_style(t.warning))
    } else {
        Span::styled("   ", t.pill_style(t.subtle))
    };

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            "Remove stopped containers, unused networks, and dangling images.",
            Style::default().fg(t.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            all_badge,
            Span::styled(
                " Remove all unused images (--all)",
                Style::default().fg(if app.prune_all { t.warning } else { t.subtle }),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(" y ", t.badge_style(t.warning)),
            Span::styled(" prune now", Style::default().fg(t.fg)),
            Span::raw("   "),
            Span::styled(" a ", t.footer_key()),
            Span::styled(" toggle --all", Style::default().fg(t.fg)),
            Span::raw("   "),
            Span::styled(" n / esc ", t.badge_style(t.error)),
            Span::styled(" cancel", Style::default().fg(t.fg)),
        ]),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        inner,
    );
}

pub fn render_settings_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let w = area.width.saturating_sub(8).clamp(64, 108);
    let h = area.height.saturating_sub(6).clamp(18, 24);
    let (_, inner) =
        render_titled_modal(frame, area, w, h, " Configuration ", t.highlight, t.cyan, t);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let theme_idx = THEMES
        .iter()
        .position(|spec| spec.name.eq_ignore_ascii_case(&app.cfg.theme))
        .unwrap_or(0);
    let theme_display = format!("◄ {} ► ({}/{})", app.cfg.theme, theme_idx + 1, THEMES.len());

    let items: [(&str, &str, String, &str); 5] = [
        (
            "◑",
            "Color Theme",
            theme_display,
            "Use ← / → to cycle themes live or Enter to open Theme Picker",
        ),
        (
            "⚙",
            "Metrics Interval",
            format!("{}s", app.cfg.metrics_interval),
            "Press Enter to edit container resource stats polling interval",
        ),
        (
            "≡",
            "Log Line Limit",
            app.cfg.log_line_limit.to_string(),
            "Maximum log lines kept in memory per container stream",
        ),
        (
            "⇣",
            "Log Tail Limit",
            app.cfg.log_tail_limit.to_string(),
            "Initial historical log lines fetched when opening a stream",
        ),
        (
            "◷",
            "Show Timestamps",
            if app.show_timestamps {
                "● ON".to_string()
            } else {
                "○ OFF".to_string()
            },
            "Press Enter or ← / → to toggle ISO timestamps on log streams",
        ),
    ];

    let row_w = chunks[0].width as usize;
    let mut lines: Vec<Line<'static>> = vec![Line::from("")];

    for (i, (icon, name, val, desc)) in items.iter().enumerate() {
        let selected = i == app.settings_cursor;
        let row_bg = if selected { t.selection_bg } else { t.surface };
        let base = Style::default().bg(row_bg);

        let display_val = if app.settings_editing && selected {
            format!("{}▌", app.settings_input)
        } else {
            val.clone()
        };

        let val_style = if i == 4 {
            if app.show_timestamps {
                base.fg(t.success).add_modifier(Modifier::BOLD)
            } else {
                base.fg(t.subtle)
            }
        } else {
            base.fg(t.cyan).add_modifier(Modifier::BOLD)
        };

        let mut header_spans = vec![
            Span::styled(
                if selected { "▎ " } else { "  " },
                base.fg(t.cyan).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{icon} "), base.fg(t.accent)),
            Span::styled(
                format!("{name:<22}"),
                if selected {
                    base.fg(t.fg).add_modifier(Modifier::BOLD)
                } else {
                    base.fg(t.fg)
                },
            ),
            Span::styled(display_val, val_style),
        ];

        // Live 6-color swatch preview on the Color Theme row (matching MonoGit Configuration)
        if i == 0 {
            header_spans.push(Span::styled("   ", base));
            for swatch in [t.highlight, t.accent, t.cyan, t.success, t.warning, t.error] {
                header_spans.push(Span::styled("██", Style::default().fg(swatch).bg(row_bg)));
            }
        }

        lines.push(pad_line_to_width(header_spans, row_w, base));

        if selected {
            lines.push(pad_line_to_width(
                vec![
                    Span::styled("▎   ", base.fg(t.cyan)),
                    Span::styled((*desc).to_string(), base.fg(t.subtle)),
                ],
                row_w,
                base,
            ));
            if i == 0 {
                let mut pills = vec![Span::styled("▎   ", base.fg(t.cyan))];
                for (ti, spec) in THEMES.iter().enumerate() {
                    if ti > 0 {
                        pills.push(Span::styled(" ", base));
                    }
                    let is_cur = spec.name.eq_ignore_ascii_case(&app.cfg.theme);
                    let pill_style = if is_cur {
                        t.badge_style(t.cyan)
                    } else {
                        Style::default().fg(t.subtle).bg(t.surface_alt)
                    };
                    pills.push(Span::styled(format!(" {} ", spec.name), pill_style));
                }
                lines.push(pad_line_to_width(pills, row_w, base));
            }
        }
        lines.push(Line::from(""));
    }

    frame.render_widget(Paragraph::new(lines), chunks[0]);

    let footer = if app.settings_editing {
        keycap_hint_line(&[("↵", "save"), ("esc", "cancel")], t)
    } else {
        keycap_hint_line(
            &[
                ("↑↓", "nav"),
                ("←→/↵", "change"),
                ("T", "themes"),
                ("esc", "close"),
            ],
            t,
        )
    };
    frame.render_widget(
        Paragraph::new(footer).alignment(Alignment::Center),
        chunks[1],
    );
}

pub fn render_theme_menu_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let (_, inner) = render_titled_modal(
        frame,
        area,
        66,
        (THEMES.len() as u16) + 6,
        " Color Themes (8 dark themes) ",
        t.highlight,
        t.cyan,
        t,
    );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let row_w = chunks[0].width as usize;
    let mut lines: Vec<Line<'static>> = vec![Line::from("")];

    for (i, spec) in THEMES.iter().enumerate() {
        let is_selected = i == app.theme_cursor;
        let is_saved = spec.name.eq_ignore_ascii_case(&app.cfg.theme);
        let row_bg = if is_selected {
            t.selection_bg
        } else {
            t.surface
        };
        let base = Style::default().bg(row_bg);

        let mut spans = vec![
            Span::styled(
                if is_selected { "▎ " } else { "  " },
                base.fg(t.cyan).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<20}", spec.name),
                if is_selected {
                    base.fg(t.cyan).add_modifier(Modifier::BOLD)
                } else {
                    base.fg(t.fg)
                },
            ),
        ];

        for swatch in [
            spec.highlight,
            spec.accent,
            spec.cyan,
            spec.success,
            spec.warning,
            spec.error,
        ] {
            spans.push(Span::styled(
                "██",
                Style::default().fg(hex_color(swatch)).bg(row_bg),
            ));
        }

        if is_saved {
            spans.push(Span::styled(
                "  ✓ active",
                base.fg(t.success).add_modifier(Modifier::BOLD),
            ));
        }
        lines.push(pad_line_to_width(spans, row_w, base));
    }

    frame.render_widget(Paragraph::new(lines), chunks[0]);
    frame.render_widget(
        Paragraph::new(keycap_hint_line(
            &[("↑↓", "preview"), ("↵", "apply"), ("esc", "cancel")],
            t,
        ))
        .alignment(Alignment::Center),
        chunks[1],
    );
}

pub fn render_inspect_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let c = app.selected_container().cloned();
    let name = c
        .as_ref()
        .map(|x| x.container.name.as_str())
        .unwrap_or("Container");

    let (mode_label, toggle_hint) = if app.inspect_raw_mode {
        ("Raw JSON", "details")
    } else {
        ("Details", "raw JSON")
    };

    let w = area.width.saturating_sub(8).max(44);
    let h = area.height.saturating_sub(4).max(12);
    let title = Line::from(vec![
        Span::styled(
            format!(" Inspect — {name} "),
            Style::default().fg(t.cyan).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {mode_label} "), t.pill_style(t.accent)),
        Span::raw(" "),
    ]);
    let (rect, inner) = render_titled_modal(frame, area, w, h, title, t.highlight, t.cyan, t);

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let all_lines: Vec<Line<'static>> = if app.inspect_raw_mode {
        app.inspect_content
            .lines()
            .map(|l| Line::from(Span::styled(l.to_string(), t.value())))
            .collect()
    } else if let Some(ref item) = c {
        let parsed = app
            .inspect_details_cache
            .get(&item.container.id)
            .cloned()
            .unwrap_or_else(|| parse_inspect_details(&app.inspect_content));
        build_structured_inspect_lines(item, &parsed, app.env_mask_secrets, t)
    } else {
        app.inspect_content
            .lines()
            .map(|l| Line::from(Span::styled(l.to_string(), t.value())))
            .collect()
    };

    render_scrollable_modal_body(frame, split[0], rect, all_lines, &mut app.inspect_scroll, t);
    frame.render_widget(
        Paragraph::new(keycap_hint_line(
            &[
                ("↑↓", "scroll"),
                ("tab", toggle_hint),
                ("y", "copy"),
                ("esc", "close"),
            ],
            t,
        ))
        .alignment(Alignment::Center),
        split[1],
    );
}

fn build_structured_inspect_lines(
    c: &ContainerItem,
    d: &ContainerInspectDetails,
    mask_secrets: bool,
    t: &Theme,
) -> Vec<Line<'static>> {
    let mut rows: Vec<Line<'static>> = Vec::new();
    let add_row = |rows: &mut Vec<Line<'static>>, label: &str, val: &str| {
        if val.trim().is_empty() {
            return;
        }
        rows.push(Line::from(vec![
            Span::styled(format!("   {:<15} ", format!("{label}:")), t.subtle()),
            Span::styled(val.to_string(), t.value()),
        ]));
    };

    rows.push(Line::from(vec![
        Span::styled(" ● ", Style::default().fg(t.cyan)),
        Span::styled("Overview", t.cyan_bold()),
    ]));
    add_row(&mut rows, "Name", &c.container.name);
    add_row(&mut rows, "ID", &c.container.id);
    let img = if d.image.is_empty() {
        &c.container.image
    } else {
        &d.image
    };
    add_row(&mut rows, "Image", img);
    add_row(&mut rows, "Status", c.container.status.as_str());
    add_row(&mut rows, "Engine", c.container.engine.as_str());
    add_row(&mut rows, "Platform", &d.platform);
    add_row(&mut rows, "Driver", &d.driver);
    add_row(&mut rows, "Hostname", &d.hostname);
    add_row(&mut rows, "User", &d.user);
    add_row(&mut rows, "WorkingDir", &d.working_dir);
    add_row(&mut rows, "Created", &d.created);
    add_row(&mut rows, "StartedAt", &d.started_at);
    if !d.finished_at.is_empty() && !d.finished_at.starts_with("0001-01-01") {
        add_row(&mut rows, "FinishedAt", &d.finished_at);
    }
    if !d.restart_policy.is_empty() {
        add_row(
            &mut rows,
            "RestartPolicy",
            &format!("{} (restarts: {})", d.restart_policy, d.restart_count),
        );
    } else if d.restart_count > 0 {
        add_row(&mut rows, "RestartCount", &d.restart_count.to_string());
    }
    if !c.container.is_running() {
        add_row(&mut rows, "ExitCode", &d.exit_code.to_string());
    }
    if !d.entrypoint.is_empty() {
        add_row(&mut rows, "Entrypoint", &d.entrypoint.join(" "));
    }
    if !d.command.is_empty() {
        add_row(&mut rows, "Command", &d.command.join(" "));
    }
    if !d.log_driver.is_empty() || !d.log_path.is_empty() {
        let log_info = if !d.log_driver.is_empty() && !d.log_path.is_empty() {
            format!("{} ({})", d.log_driver, d.log_path)
        } else if !d.log_driver.is_empty() {
            d.log_driver.clone()
        } else {
            d.log_path.clone()
        };
        add_row(&mut rows, "Logs", &log_info);
    }

    if !c.container.ports.is_empty() {
        let (clean, _) = format_clean_ports(&c.container.ports);
        rows.push(Line::from(""));
        rows.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(t.highlight)),
            Span::styled("Ports", t.highlight()),
        ]));
        rows.push(Line::from(Span::styled(format!("   {clean}"), t.value())));
    }

    if !d.networks.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(t.accent)),
            Span::styled(
                format!("Networks ({})", d.networks.len()),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
        ]));
        for n in &d.networks {
            let mut s = n.name.clone();
            if !n.ip_address.is_empty() {
                s.push_str(&format!("  IP: {}", n.ip_address));
            }
            if !n.gateway.is_empty() {
                s.push_str(&format!("  GW: {}", n.gateway));
            }
            rows.push(Line::from(Span::styled(format!("   • {s}"), t.value())));
        }
    }

    if !d.mounts.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(t.warning)),
            Span::styled(
                format!("Mounts ({})", d.mounts.len()),
                Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
            ),
        ]));
        for m in &d.mounts {
            let mode = if m.mode.is_empty() { "rw" } else { &m.mode };
            rows.push(Line::from(vec![
                Span::raw("   "),
                Span::styled(format!(" {} ", m.mount_type), t.pill_style(t.subtle)),
                Span::styled(
                    format!(" {} ➔ {} ({mode})", m.source, m.destination),
                    t.value(),
                ),
            ]));
        }
    }

    if let Some(ref h) = d.health {
        rows.push(Line::from(""));
        rows.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(t.success)),
            Span::styled("Healthcheck", t.success()),
        ]));
        add_row(&mut rows, "Status", h.status.as_str());
        add_row(&mut rows, "FailingStreak", &h.failing_streak.to_string());
        if let Some(last) = h.log.last() {
            add_row(
                &mut rows,
                "LastProbe",
                &format!("exit={} {}", last.exit_code, last.output.trim()),
            );
        }
    }

    if !d.env.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(t.cyan)),
            Span::styled(
                format!("Environment ({} vars — press E to inspect)", d.env.len()),
                t.cyan_bold(),
            ),
        ]));
        let limit = d.env.len().min(10);
        for env in &d.env[..limit] {
            if let Some((k, v)) = env.split_once('=') {
                let display_v = if mask_secrets && is_sensitive_key(k) {
                    format!("{} 🔒", mask_value(v))
                } else {
                    v.to_string()
                };
                rows.push(Line::from(vec![
                    Span::raw("   "),
                    Span::styled(
                        k.to_string(),
                        Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" = ", t.subtle()),
                    Span::styled(display_v, t.value()),
                ]));
            } else {
                rows.push(Line::from(Span::styled(format!("   {env}"), t.value())));
            }
        }
        if d.env.len() > limit {
            rows.push(Line::from(Span::styled(
                format!("   … and {} more", d.env.len() - limit),
                t.subtle(),
            )));
        }
    }

    if !d.labels.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(t.subtle)),
            Span::styled(format!("Labels ({})", d.labels.len()), t.subtle()),
        ]));
        let mut keys: Vec<&String> = d.labels.keys().collect();
        keys.sort();
        for k in keys {
            rows.push(Line::from(vec![
                Span::raw("   "),
                Span::styled(k.clone(), t.subtle()),
                Span::styled(" = ", t.subtle()),
                Span::styled(d.labels[k].clone(), t.value()),
            ]));
        }
    }

    rows
}

pub fn render_env_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let c = app.selected_container().cloned();
    let name = c
        .as_ref()
        .map(|x| x.container.name.as_str())
        .unwrap_or("Container");

    let mask_pill = if app.env_mask_secrets {
        Span::styled(" 🔒 Masked ", t.pill_style(t.success))
    } else {
        Span::styled(" 🔓 Revealed ", t.pill_style(t.warning))
    };

    let w = area.width.saturating_sub(10).max(44);
    let h = area.height.saturating_sub(6).max(12);
    let title = Line::from(vec![
        Span::styled(
            format!(" Environment — {name} "),
            Style::default().fg(t.cyan).add_modifier(Modifier::BOLD),
        ),
        mask_pill,
        Span::raw(" "),
    ]);
    let (rect, inner) = render_titled_modal(frame, area, w, h, title, t.highlight, t.cyan, t);

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let env_list = c
        .as_ref()
        .and_then(|item| app.inspect_details_cache.get(&item.container.id))
        .map(|d| d.env.clone())
        .unwrap_or_default();

    if env_list.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                " No environment variables found or loading inspect details…",
                t.subtle(),
            ))),
            split[0],
        );
    } else {
        let rows: Vec<Line<'static>> = env_list
            .into_iter()
            .map(|env| {
                if let Some((k, v)) = env.split_once('=') {
                    let (val, masked) = if app.env_mask_secrets && is_sensitive_key(k) {
                        (mask_value(v), true)
                    } else {
                        (v.to_string(), false)
                    };
                    let mut spans = vec![
                        Span::raw("  "),
                        Span::styled(
                            format!("{k:<28}"),
                            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(" = ", t.subtle()),
                        Span::styled(
                            val,
                            if masked {
                                Style::default().fg(t.warning)
                            } else {
                                t.value()
                            },
                        ),
                    ];
                    if masked {
                        spans.push(Span::styled("  🔒", t.subtle()));
                    }
                    Line::from(spans)
                } else {
                    Line::from(Span::styled(format!("  {env}"), t.value()))
                }
            })
            .collect();

        render_scrollable_modal_body(frame, split[0], rect, rows, &mut app.env_scroll, t);
    }

    frame.render_widget(
        Paragraph::new(keycap_hint_line(
            &[("↑↓", "scroll"), ("m", "toggle mask"), ("esc", "close")],
            t,
        ))
        .alignment(Alignment::Center),
        split[1],
    );
}

pub fn render_health_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let c = app.selected_container().cloned();
    let name = c
        .as_ref()
        .map(|x| x.container.name.as_str())
        .unwrap_or("Container");

    let w = area.width.saturating_sub(10).max(44);
    let h = area.height.saturating_sub(6).max(12);
    let (rect, inner) = render_titled_modal(
        frame,
        area,
        w,
        h,
        format!(" Healthcheck Logs — {name} "),
        t.highlight,
        t.cyan,
        t,
    );

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    let health = c
        .as_ref()
        .and_then(|item| app.inspect_details_cache.get(&item.container.id))
        .and_then(|d| d.health.clone());

    if let Some(h_detail) = health.filter(|h| !h.log.is_empty()) {
        let (status_txt, status_col) = match h_detail.status {
            HealthStatus::Healthy => (" ● HEALTHY ", t.success),
            HealthStatus::Unhealthy => (" ✖ UNHEALTHY ", t.error),
            HealthStatus::Starting => (" ⏳ STARTING ", t.warning),
            HealthStatus::None => (" unknown ", t.subtle),
        };

        let mut rows = vec![
            Line::from(""),
            Line::from(vec![
                Span::raw("  "),
                Span::styled(status_txt, t.pill_style(status_col)),
                Span::styled(
                    format!("   Failing Streak: {}", h_detail.failing_streak),
                    t.subtle(),
                ),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled(" ● ", Style::default().fg(t.cyan)),
                Span::styled("Recent Probe Logs", t.cyan_bold()),
            ]),
            Line::from(""),
        ];

        for (i, log) in h_detail.log.iter().enumerate() {
            let exit_pill = if log.exit_code == 0 {
                Span::styled(" OK (0) ", t.pill_style(t.success))
            } else {
                Span::styled(format!(" EXIT {} ", log.exit_code), t.badge_style(t.error))
            };
            rows.push(Line::from(vec![
                Span::styled(format!("  #{}  ", i + 1), t.subtle()),
                exit_pill,
                Span::styled(format!("  {}", log.start), t.value()),
            ]));
            if !log.output.trim().is_empty() {
                for l in log.output.trim().lines() {
                    rows.push(Line::from(Span::styled(format!("      │ {l}"), t.subtle())));
                }
            }
            rows.push(Line::from(""));
        }

        render_scrollable_modal_body(frame, split[0], rect, rows, &mut app.health_scroll, t);
    } else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                " No healthcheck history found for this container.",
                t.subtle(),
            ))),
            split[0],
        );
    }

    frame.render_widget(
        Paragraph::new(keycap_hint_line(&[("↑↓", "scroll"), ("esc", "close")], t))
            .alignment(Alignment::Center),
        split[1],
    );
}

pub fn render_graph_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let c = app.selected_container().cloned();
    let name = c
        .as_ref()
        .map(|x| x.container.name.as_str())
        .unwrap_or("Container");

    let w = area.width.saturating_sub(10).max(52);
    let h = area.height.saturating_sub(6).max(18);
    let (rect, inner) = render_titled_modal(
        frame,
        area,
        w,
        h,
        format!(" Resource Metrics — {name} "),
        t.highlight,
        t.cyan,
        t,
    );

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    if let Some(item) = c {
        let key = if !item.container.id.is_empty() {
            &item.container.id
        } else {
            &item.container.name
        };
        let (cpu_hist, mem_hist) = app.get_stats_history(key);
        let chart_w = (split[0].width as usize).saturating_sub(16).max(20);

        let mut rows = vec![
            Line::from(""),
            Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!(" CPU {} ", item.container.cpu),
                    t.pill_style(t.cyan),
                ),
                Span::raw("  "),
                Span::styled(
                    format!(" Mem {} ", item.container.mem),
                    t.pill_style(t.highlight),
                ),
                Span::raw("  "),
                Span::styled(
                    format!(" {} ", item.container.status.as_str()),
                    t.pill_style(t.success),
                ),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled(" ● ", Style::default().fg(t.cyan)),
                Span::styled("CPU Utilization History (%)", t.cyan_bold()),
            ]),
        ];
        rows.extend(render_detailed_history_graph(
            cpu_hist, chart_w, 5, t.cyan, t,
        ));
        rows.push(Line::from(""));
        rows.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(t.highlight)),
            Span::styled("Memory Utilization History (%)", t.highlight()),
        ]));
        rows.extend(render_detailed_history_graph(
            mem_hist,
            chart_w,
            5,
            t.highlight,
            t,
        ));

        render_scrollable_modal_body(frame, split[0], rect, rows, &mut app.graph_scroll, t);
    } else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                " No container selected.",
                t.subtle(),
            ))),
            split[0],
        );
    }

    frame.render_widget(
        Paragraph::new(keycap_hint_line(&[("↑↓", "scroll"), ("esc", "close")], t))
            .alignment(Alignment::Center),
        split[1],
    );
}

fn render_detailed_history_graph(
    history: &[f64],
    width: usize,
    height: usize,
    bar_color: Color,
    t: &Theme,
) -> Vec<Line<'static>> {
    if history.is_empty() {
        return vec![Line::from(Span::styled(
            "   No stats history recorded yet.",
            t.subtle(),
        ))];
    }

    let data = if history.len() > width {
        &history[history.len() - width..]
    } else {
        history
    };
    let max_val = data.iter().copied().fold(1.0f64, f64::max);
    const BLOCKS: &[char] = &[' ', ' ', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let style = Style::default().fg(bar_color);

    let mut lines = Vec::with_capacity(height + 1);
    for r in (0..height).rev() {
        let level_threshold = max_val * (r as f64) / (height as f64);
        let next_threshold = max_val * ((r + 1) as f64) / (height as f64);
        let mut bar = String::with_capacity(data.len() * 2);
        for &val in data {
            let ch = if val >= next_threshold {
                '█'
            } else if val > level_threshold {
                let frac = (val - level_threshold) / (next_threshold - level_threshold);
                let idx = ((frac * (BLOCKS.len() - 1) as f64) as usize).min(BLOCKS.len() - 1);
                BLOCKS[idx]
            } else {
                ' '
            };
            bar.push(ch);
            bar.push(ch);
        }
        lines.push(Line::from(vec![
            Span::styled(format!("   {level_threshold:5.1}% │ "), t.subtle()),
            Span::styled(bar, style),
        ]));
    }
    lines.push(Line::from(Span::styled(
        format!("          └{}", "─".repeat(data.len() * 2 + 1)),
        Style::default().fg(t.border_dim),
    )));
    lines
}

pub fn render_redis_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .container_by_id(&app.redis_container_id)
        .map(|c| c.container.name.as_str())
        .unwrap_or("Redis");

    let filtered = app.filtered_redis_keys();
    let count_str = if app.redis_loading {
        "loading…".to_string()
    } else if app.redis_keys.is_empty() {
        "empty".to_string()
    } else if !app.redis_filter_query.is_empty() {
        format!("{}/{}", filtered.len(), app.redis_keys.len())
    } else {
        format!("{} keys", app.redis_keys.len())
    };

    let w = area.width.saturating_sub(12).clamp(48, 82);
    let h = area.height.saturating_sub(6).clamp(14, 24);
    let (_, inner) = render_titled_modal(
        frame,
        area,
        w,
        h,
        format!(" ⚡ Redis Keys — {name} ({count_str}) "),
        t.highlight,
        t.cyan,
        t,
    );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let filter_line = if app.redis_filtering || !app.redis_filter_query.is_empty() {
        Line::from(vec![
            Span::styled(" Filter: ", t.cyan_bold()),
            Span::styled(app.redis_filter_query.clone(), t.value()),
            if app.redis_filtering {
                Span::styled("▌", Style::default().fg(t.cyan))
            } else {
                Span::raw("")
            },
        ])
    } else {
        Line::from(Span::styled(" Press / to filter keys in DB 0", t.subtle()))
    };
    frame.render_widget(
        Paragraph::new(vec![
            filter_line,
            Line::from(Span::styled(
                "─".repeat(chunks[0].width as usize),
                Style::default().fg(t.border_dim),
            )),
        ]),
        chunks[0],
    );

    let mut lines: Vec<Line<'static>> = Vec::new();
    let row_w = chunks[1].width as usize;

    if app.redis_loading {
        lines.push(Line::from(Span::styled(
            format!(" {} Fetching keys from redis-cli…", app.spinner_frame()),
            t.spinner(),
        )));
    } else if !app.redis_error.is_empty() {
        lines.push(Line::from(Span::styled(
            format!(" ✗ {}", app.redis_error),
            t.error(),
        )));
    } else if app.redis_keys.is_empty() {
        lines.push(Line::from(Span::styled(
            " No keys found in Redis database (DB 0).",
            t.subtle(),
        )));
    } else if filtered.is_empty() {
        lines.push(Line::from(Span::styled(
            format!(" No keys matching {:?}", app.redis_filter_query),
            t.subtle(),
        )));
    } else {
        let max_rows = chunks[1].height as usize;
        let start_idx = if app.redis_cursor >= max_rows && max_rows > 0 {
            app.redis_cursor - max_rows + 1
        } else {
            0
        };
        let end_idx = (start_idx + max_rows).min(filtered.len());
        let max_key_len = row_w.saturating_sub(4).max(10);

        for (i, k) in filtered.iter().enumerate().take(end_idx).skip(start_idx) {
            let selected = i == app.redis_cursor;
            let row_bg = if selected { t.selection_bg } else { t.surface };
            let base = Style::default().bg(row_bg);
            let display = truncate_display(k, max_key_len);
            let spans = vec![
                Span::styled(
                    if selected { "▎ " } else { "  " },
                    base.fg(t.cyan).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    display,
                    if selected {
                        base.fg(t.fg).add_modifier(Modifier::BOLD)
                    } else {
                        base.fg(t.fg)
                    },
                ),
            ];
            lines.push(pad_line_to_width(spans, row_w, base));
        }
    }

    frame.render_widget(Paragraph::new(lines), chunks[1]);

    let footer = if app.redis_filtering {
        keycap_hint_line(&[("↵", "apply"), ("esc", "clear")], t)
    } else {
        keycap_hint_line(
            &[
                ("↑↓", "nav"),
                ("/", "filter"),
                ("d", "delete"),
                ("X", "flush"),
                ("r", "refresh"),
                ("esc", "close"),
            ],
            t,
        )
    };
    frame.render_widget(
        Paragraph::new(footer).alignment(Alignment::Center),
        chunks[2],
    );
}

struct HelpEntry {
    key: &'static str,
    action: &'static str,
}

struct HelpSection {
    heading: &'static str,
    entries: &'static [HelpEntry],
}

const HELP_SECTIONS: &[HelpSection] = &[
    HelpSection {
        heading: "Container Actions",
        entries: &[
            HelpEntry {
                key: "s / r / p",
                action: "Start/Stop, Restart, or Pause/Unpause container",
            },
            HelpEntry {
                key: "d / delete",
                action: "Remove container (confirmation required)",
            },
            HelpEntry {
                key: "e / x",
                action: "Exec interactive shell (bash / sh / ash fallback)",
            },
            HelpEntry {
                key: "i",
                action: "Inspect container details & Raw JSON (Tab toggles)",
            },
            HelpEntry {
                key: "E / H",
                action: "Environment variables (secret masking) / Healthcheck logs",
            },
            HelpEntry {
                key: "M",
                action: "Historical CPU & Memory metrics graph",
            },
            HelpEntry {
                key: "K",
                action: "Redis keys manager (filter, delete, flush)",
            },
            HelpEntry {
                key: "o / y / Y",
                action: "Open host port URL / Copy ID / Copy container info",
            },
        ],
    },
    HelpSection {
        heading: "Logs & Search",
        entries: &[
            HelpEntry {
                key: "enter / 2",
                action: "Open live log stream panel",
            },
            HelpEntry {
                key: "f / t",
                action: "Toggle live follow mode / ISO timestamps",
            },
            HelpEntry {
                key: "/ / n / N",
                action: "Search logs and jump to next / previous match",
            },
            HelpEntry {
                key: "! / ctrl+r",
                action: "Cycle severity filter (ALL/INFO+/WARN+/ERROR) / Regex",
            },
            HelpEntry {
                key: "c / s",
                action: "Clear logs (engine or view) / Export logs to file",
            },
        ],
    },
    HelpSection {
        heading: "Compose Stacks",
        entries: &[
            HelpEntry {
                key: "space / enter",
                action: "Expand or collapse Compose project group",
            },
            HelpEntry {
                key: "u / D",
                action: "Compose Up (-d) / Compose Down (confirmation required)",
            },
            HelpEntry {
                key: "s / r / d",
                action: "Batch Start/Stop, Restart, or Remove stack services",
            },
        ],
    },
    HelpSection {
        heading: "Settings, Themes & Navigation",
        entries: &[
            HelpEntry {
                key: "S / T",
                action: "Open Settings (8 dark themes, intervals, limits) / Theme Picker",
            },
            HelpEntry {
                key: "P",
                action: "System Prune modal (stopped containers, networks, images)",
            },
            HelpEntry {
                key: "j / k / ↑ / ↓",
                action: "Move cursor down / up (ctrl+d/u half-page, g/G top/bottom)",
            },
            HelpEntry {
                key: "h / l / tab",
                action: "Switch focus between Containers & Logs panels (< / > resize)",
            },
            HelpEntry {
                key: "? / q",
                action: "Toggle Shortcuts Reference / Quit MonoBox",
            },
        ],
    },
];

pub fn render_help_overlay(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let w = (area.width * 84 / 100).max(52);
    let h = (area.height * 86 / 100).max(14);

    let q = app.help_search_query.trim().to_ascii_lowercase();
    let total_shortcuts: usize = HELP_SECTIONS.iter().map(|s| s.entries.len()).sum();
    let mut matched_shortcuts = 0usize;
    let mut lines: Vec<Line<'static>> = Vec::new();

    for (section_idx, sec) in HELP_SECTIONS.iter().enumerate() {
        let sec_match = sec.heading.to_ascii_lowercase().contains(&q);
        let matching: Vec<&HelpEntry> = sec
            .entries
            .iter()
            .filter(|e| {
                q.is_empty()
                    || sec_match
                    || e.key.to_ascii_lowercase().contains(&q)
                    || e.action.to_ascii_lowercase().contains(&q)
            })
            .collect();
        if matching.is_empty() {
            continue;
        }
        matched_shortcuts += matching.len();
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        let accent_col = match section_idx {
            0 => t.cyan,
            1 => t.accent,
            2 => t.warning,
            _ => t.highlight,
        };
        lines.push(Line::from(vec![
            Span::styled(" ● ", Style::default().fg(accent_col)),
            Span::styled(
                sec.heading.to_string(),
                Style::default().fg(accent_col).add_modifier(Modifier::BOLD),
            ),
        ]));
        for e in matching {
            let key_label = format!(" {} ", e.key);
            let pad = 18usize.saturating_sub(key_label.chars().count());
            lines.push(Line::from(vec![
                Span::raw("   "),
                Span::styled(key_label, t.footer_key()),
                Span::raw(" ".repeat(pad)),
                Span::styled(e.action.to_string(), Style::default().fg(t.fg)),
            ]));
        }
    }

    if lines.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "   No shortcuts match your filter.",
            t.subtle(),
        )));
    }

    let (rect, inner) = render_titled_modal(
        frame,
        area,
        w,
        h,
        format!(" Shortcuts Reference ({matched_shortcuts}/{total_shortcuts}) "),
        t.highlight,
        t.cyan,
        t,
    );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let search_lines = vec![
        Line::from(vec![
            Span::styled(
                " Search: ",
                Style::default().fg(t.cyan).add_modifier(Modifier::BOLD),
            ),
            Span::styled(app.help_search_query.clone(), Style::default().fg(t.fg)),
            Span::styled("▌", Style::default().fg(t.cyan)),
        ]),
        Line::from(Span::styled(
            "─".repeat(chunks[0].width as usize),
            Style::default().fg(t.border_dim),
        )),
    ];
    frame.render_widget(Paragraph::new(search_lines), chunks[0]);

    let viewport_h = chunks[1].height as usize;
    let total_lines = lines.len();
    let max_scroll = total_lines.saturating_sub(viewport_h);
    if app.help_scroll > max_scroll {
        app.help_scroll = max_scroll;
    }
    let scroll = app.help_scroll;
    let visible: Vec<Line<'static>> = lines.into_iter().skip(scroll).take(viewport_h).collect();
    frame.render_widget(Paragraph::new(visible), chunks[1]);

    frame.render_widget(
        Paragraph::new(keycap_hint_line(
            &[
                ("↑↓", "scroll"),
                ("type", "filter"),
                ("S", "settings"),
                ("T", "themes"),
                ("esc", "close"),
            ],
            t,
        ))
        .alignment(Alignment::Center),
        chunks[2],
    );

    render_vertical_scrollbar(frame, t, rect, total_lines, viewport_h, scroll);
}

fn render_scrollable_modal_body(
    frame: &mut Frame,
    area: Rect,
    outer_rect: Rect,
    all_lines: Vec<Line<'static>>,
    scroll: &mut usize,
    t: &Theme,
) {
    let vh = area.height as usize;
    let total = all_lines.len();
    let max_scroll = total.saturating_sub(vh);
    if *scroll > max_scroll {
        *scroll = max_scroll;
    }
    let start = *scroll;
    let end = (start + vh).min(total);
    let visible = all_lines[start..end].to_vec();
    frame.render_widget(Paragraph::new(visible), area);
    render_vertical_scrollbar(frame, t, outer_rect, total, vh, start);
}
