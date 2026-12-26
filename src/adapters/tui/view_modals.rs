use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph};
use unicode_width::UnicodeWidthStr;

use crate::domain::{ContainerInspectDetails, HealthStatus, parse_inspect_details};
use crate::pkg::ui::theme::{THEMES, Theme};

use super::state::{App, ContainerItem, format_clean_ports, is_sensitive_key, mask_value};
use super::view::{
    brand_wordmark_spans, centered_rect_fixed, render_lines_with_scrollbar, truncate_display,
};

fn render_modal_frame(frame: &mut Frame, area: Rect, w: u16, h: u16, border_color: Color) -> Rect {
    let rect = centered_rect_fixed(area, w, h);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .padding(Padding::new(2, 2, 1, 1));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    inner
}

fn fmt_key_spans(k: &str, action: &str, t: &Theme) -> Vec<Span<'static>> {
    vec![
        Span::styled(k.to_string(), t.footer_key()),
        Span::raw(" "),
        Span::styled(action.to_string(), t.footer_action()),
    ]
}

pub fn render_clear_logs_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .selected_container()
        .map(|c| c.container.name.as_str())
        .unwrap_or("container");

    let mut actions = fmt_key_spans("y", "truncate engine logs", t);
    actions.push(Span::raw("   "));
    actions.extend(fmt_key_spans("v", "clear view only", t));
    actions.push(Span::raw("   "));
    actions.extend(fmt_key_spans("n/esc", "cancel", t));

    let lines = vec![
        Line::from(Span::styled(format!("Clear logs? — {name}"), t.warning())),
        Line::from(""),
        Line::from(Span::styled(
            "Choose whether to truncate the engine log file or clear only the current view.",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(actions),
    ];

    let inner = render_modal_frame(
        frame,
        area,
        84.min(area.width.saturating_sub(4)),
        9,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn render_remove_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .selected_container()
        .map(|c| c.container.name.as_str())
        .unwrap_or("container");

    let mut spans = vec![
        Span::styled(format!("Remove container {name}?"), t.error()),
        Span::raw("  "),
    ];
    spans.extend(fmt_key_spans("y", "yes", t));
    spans.push(Span::raw("  "));
    spans.extend(fmt_key_spans("n", "cancel", t));

    let w = (spans.iter().map(|s| s.content.width()).sum::<usize>() + 8) as u16;
    let inner = render_modal_frame(
        frame,
        area,
        w.min(area.width.saturating_sub(4)),
        5,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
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
    let msg = format!("{titled} all containers in '{}'?", app.batch_project_name);
    let style = if action == "stop" || action == "remove" || action == "compose_down" {
        t.error()
    } else {
        t.value()
    };

    let mut spans = vec![Span::styled(msg, style), Span::raw("  ")];
    spans.extend(fmt_key_spans("y", "yes", t));
    spans.push(Span::raw("  "));
    spans.extend(fmt_key_spans("n", "cancel", t));

    let w = (spans.iter().map(|s| s.content.width()).sum::<usize>() + 8) as u16;
    let inner = render_modal_frame(
        frame,
        area,
        w.min(area.width.saturating_sub(4)),
        5,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

pub fn render_port_conflict_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let lines = vec![
        Line::from(Span::styled(" ⚠️ PORT CONFLICT DETECTED ", t.warning())),
        Line::from(""),
        Line::from(vec![
            Span::styled("Host port ", t.value()),
            Span::styled(app.conflicting_port.clone(), t.highlight()),
            Span::styled(" is already in use by running container '", t.value()),
            Span::styled(app.conflicting_container.clone(), t.label()),
            Span::styled("'.", t.value()),
        ]),
        Line::from(Span::styled(
            "Starting this container may fail due to port binding conflict.",
            t.value(),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Do you want to start it anyway? [y/N]",
            t.subtle(),
        )),
    ];
    let inner = render_modal_frame(
        frame,
        area,
        72.min(area.width.saturating_sub(4)),
        10,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn render_redis_delete_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let mut actions = fmt_key_spans("y", "delete", t);
    actions.push(Span::raw("   "));
    actions.extend(fmt_key_spans("n/esc", "cancel", t));

    let lines = vec![
        Line::from(Span::styled(" ⚠️  DELETE REDIS KEY ", t.warning())),
        Line::from(""),
        Line::from(vec![
            Span::styled("Are you sure you want to delete key '", t.value()),
            Span::styled(app.redis_key_to_delete.clone(), t.highlight()),
            Span::styled("'?", t.value()),
        ]),
        Line::from(""),
        Line::from(actions),
    ];
    let inner = render_modal_frame(
        frame,
        area,
        66.min(area.width.saturating_sub(4)),
        9,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn render_redis_flush_confirmation(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .container_by_id(&app.redis_container_id)
        .map(|c| c.container.name.as_str())
        .unwrap_or("Redis");

    let mut actions = fmt_key_spans("y", "flush all", t);
    actions.push(Span::raw("   "));
    actions.extend(fmt_key_spans("n/esc", "cancel", t));

    let lines = vec![
        Line::from(Span::styled(
            " 🔥 FLUSH ALL REDIS KEYS (FLUSHDB) ",
            t.error(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("This will permanently delete ALL keys in '", t.value()),
            Span::styled(name.to_string(), t.highlight()),
            Span::styled("'!", t.value()),
        ]),
        Line::from(""),
        Line::from(actions),
    ];
    let inner = render_modal_frame(
        frame,
        area,
        68.min(area.width.saturating_sub(4)),
        9,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn render_prune_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let all_box = if app.prune_all {
        "[x] Remove all unused images (--all)"
    } else {
        "[ ] Remove all unused images (--all)"
    };

    let mut actions = fmt_key_spans("y", "prune now", t);
    actions.push(Span::raw("   "));
    actions.extend(fmt_key_spans("a", "toggle --all", t));
    actions.push(Span::raw("   "));
    actions.extend(fmt_key_spans("n/esc", "cancel", t));

    let lines = vec![
        Line::from(Span::styled(
            format!("⚠️  System Prune ({})", app.engine),
            t.warning(),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Remove all stopped containers, unused networks, and dangling images.",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(Span::styled(all_box, t.highlight())),
        Line::from(""),
        Line::from(actions),
    ];

    let inner = render_modal_frame(
        frame,
        area,
        76.min(area.width.saturating_sub(4)),
        11,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn render_settings_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let items = [
        ("Theme", app.cfg.theme.clone(), "Active color palette"),
        (
            "Metrics Interval",
            format!("{}s", app.cfg.metrics_interval),
            "Container resource stats polling rate",
        ),
        (
            "Log Line Limit",
            app.cfg.log_line_limit.to_string(),
            "Max log lines kept in memory",
        ),
        (
            "Log Tail Limit",
            app.cfg.log_tail_limit.to_string(),
            "Initial log lines to fetch",
        ),
        (
            "Show Timestamps",
            app.show_timestamps.to_string(),
            "Show ISO timestamps on log streams",
        ),
    ];

    let mut lines = vec![
        Line::from(vec![
            Span::styled("SETTINGS", t.brand_title()),
            Span::raw(" "),
            Span::styled("(S/esc to close)", t.subtle()),
        ]),
        Line::from(""),
    ];

    for (i, (name, val, desc)) in items.iter().enumerate() {
        let selected = i == app.settings_cursor;
        let cursor = if selected {
            Span::styled("▸ ", t.cursor())
        } else {
            Span::raw("  ")
        };
        let display_val = if app.settings_editing && selected {
            format!("{}▏", app.settings_input)
        } else {
            val.clone()
        };
        let mut name_style = t.label();
        let mut val_style = t.value();
        if selected {
            name_style = name_style.add_modifier(Modifier::BOLD);
            val_style = val_style.add_modifier(Modifier::BOLD);
        }
        lines.push(Line::from(vec![
            cursor,
            Span::styled(format!("{name:<18} "), name_style),
            Span::styled(format!("{display_val:<14} "), val_style),
            Span::styled(*desc, t.subtle()),
        ]));
    }

    lines.push(Line::from(""));
    let footer = if app.settings_editing {
        Span::styled("Editing value — Enter: Save  •  Esc: Cancel", t.highlight())
    } else {
        Span::styled(
            "↑↓/jk: Navigate  •  Enter: Edit/Select  •  Esc: Cancel",
            t.subtle(),
        )
    };
    lines.push(Line::from(footer));

    let inner = render_modal_frame(
        frame,
        area,
        82.min(area.width.saturating_sub(4)),
        13,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn render_theme_menu_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let mut lines = vec![
        Line::from(vec![
            Span::styled(" Select Theme ", t.highlight()),
            Span::raw(" "),
            Span::styled("(↑/↓ navigate • enter save • esc cancel)", t.subtle()),
        ]),
        Line::from(""),
    ];

    for (i, theme_opt) in THEMES.iter().enumerate() {
        let is_selected = i == app.theme_cursor;
        let is_saved = theme_opt.name.eq_ignore_ascii_case(&app.cfg.theme);

        let prefix = if is_selected {
            Span::styled("➔ ", t.pointer())
        } else {
            Span::raw("  ")
        };
        let item_style = if is_selected {
            t.selected_item()
        } else {
            t.normal_item()
        };
        let mut spans = vec![
            prefix,
            Span::styled(format!(" {} ", theme_opt.name), item_style),
            Span::styled(
                " ■ ",
                Style::default()
                    .fg(theme_opt.highlight)
                    .add_modifier(Modifier::BOLD),
            ),
        ];
        if is_saved {
            spans.push(Span::styled(" [active]", t.success()));
        }
        lines.push(Line::from(spans));
    }

    let inner = render_modal_frame(
        frame,
        area,
        62.min(area.width.saturating_sub(4)),
        (lines.len() + 4) as u16,
        t.highlight,
    );
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn render_inspect_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let c = app.selected_container().cloned();
    let name = c
        .as_ref()
        .map(|x| x.container.name.as_str())
        .unwrap_or("Container");

    let (mode_label, toggle_hint) = if app.inspect_raw_mode {
        ("Raw JSON", "tab: Details")
    } else {
        ("Details", "tab: Raw JSON")
    };

    let w = area.width.saturating_sub(6).max(36);
    let h = area.height.saturating_sub(4).max(10);
    let inner = render_modal_frame(frame, area, w, h, t.highlight);

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(1)])
        .split(inner);

    let header = Line::from(vec![
        Span::styled(format!("Inspect — {name}"), t.label()),
        Span::raw(" "),
        Span::styled(format!("[{mode_label}]"), t.cyan_bold()),
        Span::raw(" "),
        Span::styled(
            format!("({toggle_hint} • y: copy • esc/q/i: close)"),
            t.subtle(),
        ),
    ]);
    frame.render_widget(Paragraph::new(header), split[0]);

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

    render_scrollable_modal_body(frame, split[1], all_lines, &mut app.inspect_scroll, t);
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
            Span::styled(format!("  {:<15} ", format!("{label}:")), t.subtle()),
            Span::styled(val.to_string(), t.value()),
        ]));
    };

    rows.push(Line::from(Span::styled("OVERVIEW", t.cyan_bold())));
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
        rows.push(Line::from(Span::styled("PORTS", t.cyan_bold())));
        rows.push(Line::from(Span::styled(format!("  {clean}"), t.value())));
    }

    if !d.networks.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(Span::styled(
            format!("NETWORKS ({})", d.networks.len()),
            t.cyan_bold(),
        )));
        for n in &d.networks {
            let mut s = n.name.clone();
            if !n.ip_address.is_empty() {
                s.push_str(&format!("  IP: {}", n.ip_address));
            }
            if !n.gateway.is_empty() {
                s.push_str(&format!("  GW: {}", n.gateway));
            }
            rows.push(Line::from(Span::styled(format!("  • {s}"), t.value())));
        }
    }

    if !d.mounts.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(Span::styled(
            format!("MOUNTS ({})", d.mounts.len()),
            t.cyan_bold(),
        )));
        for m in &d.mounts {
            let mode = if m.mode.is_empty() { "rw" } else { &m.mode };
            rows.push(Line::from(Span::styled(
                format!(
                    "  • [{}] {} ➔ {} ({mode})",
                    m.mount_type, m.source, m.destination
                ),
                t.value(),
            )));
        }
    }

    if let Some(ref h) = d.health {
        rows.push(Line::from(""));
        rows.push(Line::from(Span::styled("HEALTHCHECK", t.cyan_bold())));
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
        rows.push(Line::from(Span::styled(
            format!("ENVIRONMENT ({} vars — press 'E' to inspect)", d.env.len()),
            t.cyan_bold(),
        )));
        let limit = d.env.len().min(10);
        for env in &d.env[..limit] {
            if let Some((k, v)) = env.split_once('=') {
                let display_v = if mask_secrets && is_sensitive_key(k) {
                    format!("{} 🔒", mask_value(v))
                } else {
                    v.to_string()
                };
                rows.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(k.to_string(), t.footer_key()),
                    Span::styled(" = ", t.subtle()),
                    Span::styled(display_v, t.value()),
                ]));
            } else {
                rows.push(Line::from(Span::styled(format!("  {env}"), t.value())));
            }
        }
        if d.env.len() > limit {
            rows.push(Line::from(Span::styled(
                format!("  … and {} more", d.env.len() - limit),
                t.subtle(),
            )));
        }
    }

    if !d.labels.is_empty() {
        rows.push(Line::from(""));
        rows.push(Line::from(Span::styled(
            format!("LABELS ({})", d.labels.len()),
            t.cyan_bold(),
        )));
        let mut keys: Vec<&String> = d.labels.keys().collect();
        keys.sort();
        for k in keys {
            rows.push(Line::from(vec![
                Span::raw("  "),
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

    let w = area.width.saturating_sub(10).max(36);
    let h = area.height.saturating_sub(6).max(10);
    let inner = render_modal_frame(frame, area, w, h, t.highlight);

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(1)])
        .split(inner);

    let header = Line::from(vec![
        Span::styled(format!("Environment Variables — {name}"), t.label()),
        Span::raw(" "),
        Span::styled("(m: toggle mask • esc/q/E: close)", t.subtle()),
    ]);
    frame.render_widget(Paragraph::new(header), split[0]);

    let env_list = c
        .as_ref()
        .and_then(|item| app.inspect_details_cache.get(&item.container.id))
        .map(|d| d.env.clone())
        .unwrap_or_default();

    if env_list.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No environment variables found or loading inspect details...",
                t.subtle(),
            ))),
            split[1],
        );
        return;
    }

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
                    Span::styled(format!("{k:<30}"), t.footer_key()),
                    Span::styled(" = ", t.subtle()),
                    Span::styled(val, t.value()),
                ];
                if masked {
                    spans.push(Span::raw(" 🔒"));
                }
                Line::from(spans)
            } else {
                Line::from(Span::styled(format!("  {env}"), t.value()))
            }
        })
        .collect();

    render_scrollable_modal_body(frame, split[1], rows, &mut app.env_scroll, t);
}

pub fn render_health_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let c = app.selected_container().cloned();
    let name = c
        .as_ref()
        .map(|x| x.container.name.as_str())
        .unwrap_or("Container");

    let w = area.width.saturating_sub(10).max(36);
    let h = area.height.saturating_sub(6).max(10);
    let inner = render_modal_frame(frame, area, w, h, t.highlight);

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(1)])
        .split(inner);

    let header = Line::from(vec![
        Span::styled(format!("Healthcheck Logs — {name}"), t.label()),
        Span::raw(" "),
        Span::styled("(esc/q/H to close)", t.subtle()),
    ]);
    frame.render_widget(Paragraph::new(header), split[0]);

    let health = c
        .as_ref()
        .and_then(|item| app.inspect_details_cache.get(&item.container.id))
        .and_then(|d| d.health.clone());

    let Some(h_detail) = health.filter(|h| !h.log.is_empty()) else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No healthcheck history found for this container.",
                t.subtle(),
            ))),
            split[1],
        );
        return;
    };

    let (status_txt, status_style) = match h_detail.status {
        HealthStatus::Healthy => ("● HEALTHY", t.success()),
        HealthStatus::Unhealthy => ("✖ UNHEALTHY", t.error()),
        HealthStatus::Starting => ("⏳ STARTING", t.warning()),
        HealthStatus::None => ("unknown", t.subtle()),
    };

    let mut rows = vec![
        Line::from(vec![
            Span::styled("  Status: ", t.value()),
            Span::styled(status_txt, status_style),
            Span::styled(
                format!("  •  Failing Streak: {}", h_detail.failing_streak),
                t.value(),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled("  PROBE LOGS (Recent):", t.label())),
    ];

    for (i, log) in h_detail.log.iter().enumerate() {
        let (exit_txt, exit_style) = if log.exit_code == 0 {
            ("Exit: 0 (Success)".to_string(), t.success())
        } else {
            (format!("Exit: {} (Failure)", log.exit_code), t.error())
        };
        rows.push(Line::from(vec![
            Span::styled(format!("  [{}] {}  •  ", i + 1, log.start), t.value()),
            Span::styled(exit_txt, exit_style),
        ]));
        if !log.output.trim().is_empty() {
            for l in log.output.trim().lines() {
                rows.push(Line::from(Span::styled(format!("      | {l}"), t.subtle())));
            }
        }
        rows.push(Line::from(""));
    }

    render_scrollable_modal_body(frame, split[1], rows, &mut app.health_scroll, t);
}

pub fn render_graph_modal(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let c = app.selected_container().cloned();
    let name = c
        .as_ref()
        .map(|x| x.container.name.as_str())
        .unwrap_or("Container");

    let w = area.width.saturating_sub(10).max(44);
    let h = area.height.saturating_sub(6).max(14);
    let inner = render_modal_frame(frame, area, w, h, t.highlight);

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(1)])
        .split(inner);

    let header = Line::from(vec![
        Span::styled(format!("Historical Metrics Graph — {name}"), t.label()),
        Span::raw(" "),
        Span::styled("(esc/q/M to close)", t.subtle()),
    ]);
    frame.render_widget(Paragraph::new(header), split[0]);

    let Some(item) = c else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No container selected.",
                t.subtle(),
            ))),
            split[1],
        );
        return;
    };

    let key = if !item.container.id.is_empty() {
        &item.container.id
    } else {
        &item.container.name
    };
    let (cpu_hist, mem_hist) = app.get_stats_history(key);
    let chart_w = (split[1].width as usize).saturating_sub(18).max(20);

    let mut rows = vec![
        Line::from(vec![
            Span::styled("  Container: ", t.subtle()),
            Span::styled(item.container.name.clone(), t.value()),
            Span::styled("  •  Status: ", t.subtle()),
            Span::styled(item.container.status.as_str().to_string(), t.value()),
        ]),
        Line::from(vec![
            Span::styled("  Current CPU: ", t.subtle()),
            Span::styled(item.container.cpu.clone(), t.value()),
            Span::styled("  •  Current Mem: ", t.subtle()),
            Span::styled(item.container.mem.clone(), t.value()),
        ]),
        Line::from(""),
        Line::from(Span::styled("  📈 CPU UTILIZATION HISTORY (%):", t.label())),
    ];
    rows.extend(render_detailed_history_graph(
        cpu_hist,
        chart_w,
        5,
        t.highlight,
        t,
    ));
    rows.push(Line::from(""));
    rows.push(Line::from(Span::styled(
        "  📊 MEMORY UTILIZATION HISTORY (%):",
        t.label(),
    )));
    rows.extend(render_detailed_history_graph(
        mem_hist, chart_w, 5, t.cyan, t,
    ));

    render_scrollable_modal_body(frame, split[1], rows, &mut app.graph_scroll, t);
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
            "    No stats history recorded yet.",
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
        let mut bar = String::with_capacity(data.len());
        for &val in data {
            if val >= next_threshold {
                bar.push('█');
            } else if val > level_threshold {
                let frac = (val - level_threshold) / (next_threshold - level_threshold);
                let idx = ((frac * (BLOCKS.len() - 1) as f64) as usize).min(BLOCKS.len() - 1);
                bar.push(BLOCKS[idx]);
            } else {
                bar.push(' ');
            }
        }
        lines.push(Line::from(vec![
            Span::styled(format!("    {level_threshold:5.1}% │ "), t.subtle()),
            Span::styled(bar, style),
        ]));
    }
    lines.push(Line::from(Span::styled(
        format!("           └{}", "─".repeat(data.len())),
        t.subtle(),
    )));
    lines
}

pub fn render_redis_modal(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let name = app
        .container_by_id(&app.redis_container_id)
        .map(|c| c.container.name.as_str())
        .unwrap_or("Redis");

    let w = area.width.saturating_sub(12).clamp(40, 80);
    let h = area.height.saturating_sub(6).clamp(12, 24);
    let inner = render_modal_frame(frame, area, w, h, t.highlight);

    let filtered = app.filtered_redis_keys();
    let count_str = if app.redis_loading {
        "(loading…)".to_string()
    } else if app.redis_keys.is_empty() {
        "(empty)".to_string()
    } else if !app.redis_filter_query.is_empty() {
        format!("({}/{} matches)", filtered.len(), app.redis_keys.len())
    } else {
        format!("({} keys)", app.redis_keys.len())
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("⚡ REDIS KEYS", t.brand_title()),
            Span::raw(" — "),
            Span::styled(name.to_string(), t.label()),
            Span::raw(" "),
            Span::styled(count_str, t.subtle()),
        ]),
        Line::from(""),
    ];

    if app.redis_filtering || !app.redis_filter_query.is_empty() {
        let filter_txt = if app.redis_filter_query.is_empty() {
            "  🔍 filter keys...".to_string()
        } else if app.redis_filtering {
            format!("  🔍 {}▏", app.redis_filter_query)
        } else {
            format!("  🔍 {}", app.redis_filter_query)
        };
        let style = if app.redis_filtering {
            t.highlight()
        } else {
            t.subtle()
        };
        lines.push(Line::from(Span::styled(filter_txt, style)));
        lines.push(Line::from(""));
    }

    if app.redis_loading {
        lines.push(Line::from(Span::styled(
            format!("  {} Fetching keys from redis-cli…", app.spinner_frame()),
            t.spinner(),
        )));
    } else if !app.redis_error.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  ✗ {}", app.redis_error),
            t.error(),
        )));
    } else if app.redis_keys.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No keys found in Redis database (DB 0).",
            t.subtle(),
        )));
    } else if filtered.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  No keys matching {:?}", app.redis_filter_query),
            t.subtle(),
        )));
    } else {
        let max_rows = (inner.height as usize)
            .saturating_sub(lines.len() + 3)
            .max(4);
        let start_idx = if app.redis_cursor >= max_rows {
            app.redis_cursor - max_rows + 1
        } else {
            0
        };
        let end_idx = (start_idx + max_rows).min(filtered.len());
        let max_key_len = (inner.width as usize).saturating_sub(6).max(10);

        for (i, k) in filtered.iter().enumerate().take(end_idx).skip(start_idx) {
            let display = truncate_display(k, max_key_len);
            if i == app.redis_cursor {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled("▸ ", t.cursor()),
                    Span::styled(display, t.selected_item()),
                ]));
            } else {
                lines.push(Line::from(vec![
                    Span::raw("    "),
                    Span::styled(display, t.value()),
                ]));
            }
        }
        if filtered.len() > max_rows {
            lines.push(Line::from(Span::styled(
                format!("   [{}/{}]", app.redis_cursor + 1, filtered.len()),
                t.subtle(),
            )));
        }
    }

    lines.push(Line::from(""));
    let footer = if app.redis_filtering {
        Span::styled(
            "Type to filter keys — Enter: Confirm • Esc: Clear/Cancel",
            t.highlight(),
        )
    } else {
        Span::styled(
            "↑↓/jk: Navigate • d: Delete key • X: Flush all • /: Filter • r: Refresh • esc: Close",
            t.subtle(),
        )
    };
    lines.push(Line::from(footer));

    frame.render_widget(Paragraph::new(lines), inner);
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
        heading: "CURSOR & PANELS",
        entries: &[
            HelpEntry {
                key: "jk | ↑↓",
                action: "Move cursor / scroll",
            },
            HelpEntry {
                key: "ctrl+d/u",
                action: "Half-page scroll",
            },
            HelpEntry {
                key: "g | G",
                action: "Jump top / bottom",
            },
            HelpEntry {
                key: "1 | 2 | tab",
                action: "Switch panels",
            },
            HelpEntry {
                key: "hl | ←→",
                action: "Focus / toggle group",
            },
            HelpEntry {
                key: "< | >",
                action: "Resize panel ratio",
            },
        ],
    },
    HelpSection {
        heading: "CONTAINER ACTIONS",
        entries: &[
            HelpEntry {
                key: "s",
                action: "Start / Stop",
            },
            HelpEntry {
                key: "r",
                action: "Restart container",
            },
            HelpEntry {
                key: "p",
                action: "Pause / Unpause",
            },
            HelpEntry {
                key: "d | delete",
                action: "Remove container",
            },
            HelpEntry {
                key: "e | x",
                action: "Exec shell (/bin/sh)",
            },
            HelpEntry {
                key: "i",
                action: "Details / Inspect JSON",
            },
            HelpEntry {
                key: "o",
                action: "Open host port URL",
            },
            HelpEntry {
                key: "M",
                action: "Metrics graph",
            },
            HelpEntry {
                key: "E | H",
                action: "Env vars / health logs",
            },
            HelpEntry {
                key: "K",
                action: "Redis keys manager",
            },
            HelpEntry {
                key: "y | Y",
                action: "Copy ID / info",
            },
        ],
    },
    HelpSection {
        heading: "COMPOSE STACKS",
        entries: &[
            HelpEntry {
                key: "space | enter",
                action: "Expand / collapse",
            },
            HelpEntry {
                key: "u",
                action: "Compose Up -d",
            },
            HelpEntry {
                key: "D",
                action: "Compose Down",
            },
            HelpEntry {
                key: "s (group)",
                action: "Batch Start / Stop",
            },
            HelpEntry {
                key: "r (group)",
                action: "Batch Restart",
            },
            HelpEntry {
                key: "d (group)",
                action: "Batch Remove",
            },
        ],
    },
    HelpSection {
        heading: "LOGS & SEARCH",
        entries: &[
            HelpEntry {
                key: "f",
                action: "Toggle live follow",
            },
            HelpEntry {
                key: "t",
                action: "Toggle timestamps",
            },
            HelpEntry {
                key: "c | ctrl+l",
                action: "Clear logs (engine / view)",
            },
            HelpEntry {
                key: "/",
                action: "Search / filter",
            },
            HelpEntry {
                key: "n | N",
                action: "Next / prev match",
            },
            HelpEntry {
                key: "!",
                action: "Cycle severity filter",
            },
            HelpEntry {
                key: "ctrl+r",
                action: "Toggle regex search",
            },
            HelpEntry {
                key: "s | ctrl+s",
                action: "Export logs to file",
            },
        ],
    },
    HelpSection {
        heading: "SYSTEM & MODALS",
        entries: &[
            HelpEntry {
                key: "S",
                action: "Settings modal",
            },
            HelpEntry {
                key: "P",
                action: "System prune modal",
            },
            HelpEntry {
                key: "T",
                action: "Theme menu",
            },
            HelpEntry {
                key: "m",
                action: "Mask secrets (Env)",
            },
            HelpEntry {
                key: "? | ctrl+p",
                action: "Toggle shortcuts help",
            },
            HelpEntry {
                key: "esc",
                action: "Back / cancel modal",
            },
            HelpEntry {
                key: "q | ctrl+c",
                action: "Quit MonoBox",
            },
        ],
    },
];

pub fn render_help_overlay(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let w = area.width.saturating_sub(4).clamp(36, 140);
    let h = area.height.saturating_sub(4).max(12);
    let inner = render_modal_frame(frame, area, w, h, t.cyan);

    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let mut title_spans = brand_wordmark_spans(t);
    title_spans.push(Span::raw(" "));
    title_spans.push(Span::styled("SHORTCUTS", t.brand_title()));
    frame.render_widget(
        Paragraph::new(Line::from(title_spans)).alignment(Alignment::Center),
        split[0],
    );

    let q = app.help_search_query.trim().to_ascii_lowercase();
    let mut matched_count = 0usize;
    let mut total_count = 0usize;
    let mut filtered: Vec<(&'static str, Vec<&'static HelpEntry>)> = Vec::new();
    for sec in HELP_SECTIONS {
        let sec_match = sec.heading.to_ascii_lowercase().contains(&q);
        let mut entries = Vec::new();
        for e in sec.entries {
            total_count += 1;
            if q.is_empty()
                || sec_match
                || e.key.to_ascii_lowercase().contains(&q)
                || e.action.to_ascii_lowercase().contains(&q)
            {
                matched_count += 1;
                entries.push(e);
            }
        }
        if !entries.is_empty() {
            filtered.push((sec.heading, entries));
        }
    }

    let count_str = if q.is_empty() {
        format!("{total_count} shortcuts")
    } else {
        format!("{matched_count}/{total_count} matches")
    };
    let search_display = if app.help_search_query.is_empty() {
        "🔍 Type to filter shortcuts...".to_string()
    } else {
        format!("🔍 {}▏", app.help_search_query)
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(search_display, t.highlight()),
            Span::raw("   "),
            Span::styled(count_str, t.subtle()),
        ]))
        .alignment(Alignment::Center),
        split[2],
    );

    if filtered.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    format!("No shortcuts matching {:?}", app.help_search_query),
                    t.subtle(),
                )),
                Line::from(""),
                Line::from(Span::styled("Press esc to clear search", t.subtle())),
            ])
            .alignment(Alignment::Center),
            split[4],
        );
    } else {
        let body_w = (split[4].width as usize).saturating_sub(2).max(20);
        let num_cols = if body_w >= 105 {
            3
        } else if body_w >= 72 {
            2
        } else {
            1
        };

        let body_lines = build_help_columns(&filtered, body_w, num_cols, t);
        render_scrollable_modal_body(frame, split[4], body_lines, &mut app.help_scroll, t);
    }

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "esc close / clear  •  ↑/↓ scroll  •  type to filter  •  ctrl+u clear",
            t.subtle(),
        )))
        .alignment(Alignment::Center),
        split[6],
    );
}

fn build_help_columns(
    sections: &[(&'static str, Vec<&'static HelpEntry>)],
    width: usize,
    num_cols: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    if num_cols <= 1 {
        return render_help_col_lines(sections, width, t);
    }

    let sep_w = 3usize;
    let avail = width.saturating_sub((num_cols - 1) * sep_w).max(num_cols);
    let base_w = avail / num_cols;
    let rem = avail % num_cols;
    let col_widths: Vec<usize> = (0..num_cols)
        .map(|i| base_w + if i + 1 == num_cols { rem } else { 0 })
        .collect();

    let mut col_sections: Vec<Vec<(&'static str, Vec<&'static HelpEntry>)>> =
        vec![Vec::new(); num_cols];
    let mut col_heights = vec![0usize; num_cols];

    for (heading, entries) in sections {
        let min_col = col_heights
            .iter()
            .enumerate()
            .min_by_key(|(_, h)| **h)
            .map(|(i, _)| i)
            .unwrap_or(0);
        col_heights[min_col] += entries.len() + 2;
        col_sections[min_col].push((*heading, entries.clone()));
    }

    let mut rendered_cols: Vec<Vec<Vec<Span<'static>>>> = (0..num_cols)
        .map(|c| render_help_col_spans(&col_sections[c], col_widths[c], t))
        .collect();

    let max_lines = rendered_cols.iter().map(Vec::len).max().unwrap_or(0);
    for (c, col) in rendered_cols.iter_mut().enumerate() {
        while col.len() < max_lines {
            col.push(vec![Span::raw(" ".repeat(col_widths[c]))]);
        }
    }

    let mut out = Vec::with_capacity(max_lines);
    for row in 0..max_lines {
        let mut line_spans = Vec::new();
        for (c, col) in rendered_cols.iter().enumerate() {
            if c > 0 {
                line_spans.push(Span::styled(" │ ", t.border()));
            }
            line_spans.extend(col[row].clone());
        }
        out.push(Line::from(line_spans));
    }
    out
}

fn render_help_col_lines(
    sections: &[(&'static str, Vec<&'static HelpEntry>)],
    c_width: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    render_help_col_spans(sections, c_width, t)
        .into_iter()
        .map(Line::from)
        .collect()
}

fn render_help_col_spans(
    sections: &[(&'static str, Vec<&'static HelpEntry>)],
    c_width: usize,
    t: &Theme,
) -> Vec<Vec<Span<'static>>> {
    let mut rows = Vec::new();
    for (idx, (heading, entries)) in sections.iter().enumerate() {
        if idx > 0 {
            rows.push(vec![Span::raw(" ".repeat(c_width))]);
        }
        let head = truncate_display(heading, c_width);
        let hw = head.width();
        let div_w = c_width.saturating_sub(hw + 1);
        let mut h_spans = vec![Span::styled(head, t.cyan_bold())];
        if div_w > 1 {
            h_spans.push(Span::raw(" "));
            h_spans.push(Span::styled("─".repeat(div_w), t.border()));
        } else {
            h_spans.push(Span::raw(" ".repeat(c_width.saturating_sub(hw))));
        }
        rows.push(h_spans);

        let key_w = entries
            .iter()
            .map(|e| e.key.width())
            .max()
            .unwrap_or(6)
            .clamp(6, 14)
            .min(c_width.saturating_sub(6).max(4));
        let act_w = c_width.saturating_sub(key_w + 2).max(1);

        for e in entries {
            let k_trunc = truncate_display(e.key, key_w);
            let k_pad = format!(
                "{k_trunc}{}",
                " ".repeat(key_w.saturating_sub(k_trunc.width()))
            );
            let a_trunc = truncate_display(e.action, act_w);
            let a_pad = format!(
                "{a_trunc}{}",
                " ".repeat(act_w.saturating_sub(a_trunc.width()))
            );
            rows.push(vec![
                Span::styled(k_pad, t.footer_key()),
                Span::raw("  "),
                Span::styled(a_pad, t.value()),
            ]);
        }
    }
    rows
}

fn render_scrollable_modal_body(
    frame: &mut Frame,
    area: Rect,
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
    let visible: Vec<Line<'static>> = all_lines
        .into_iter()
        .skip(start)
        .take(end - start)
        .collect();

    if total <= vh {
        frame.render_widget(Paragraph::new(visible), area);
    } else {
        render_lines_with_scrollbar(frame, area, visible, total, start, true, t);
    }
}
