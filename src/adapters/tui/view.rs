use std::sync::OnceLock;

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Wrap};
use regex::Regex;
use unicode_width::UnicodeWidthStr;

use crate::domain::{ContainerStatus, HealthStatus};
use crate::pkg::ui::sparkline::{render_mini_bar, render_styled_sparkline};
use crate::pkg::ui::theme::Theme;

use super::state::{
    App, ContainerItem, MIN_TERMINAL_HEIGHT, MIN_TERMINAL_WIDTH, Panel, TreeNode, VERSION,
    container_icon_and_label, extract_host_port, format_bytes, format_clean_ports, parse_cpu_val,
    parse_mem_bytes_val, parse_mem_perc_val, short_id,
};
use super::view_modals;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    app.width = area.width;
    app.height = area.height;

    if app.quitting {
        return;
    }

    if app.show_splash {
        render_splash(frame, area, app);
        return;
    }

    if area.width < MIN_TERMINAL_WIDTH || area.height < MIN_TERMINAL_HEIGHT {
        let msg = format!(
            "Terminal too small.\nResize to at least {}×{}.",
            MIN_TERMINAL_WIDTH, MIN_TERMINAL_HEIGHT
        );
        let p = Paragraph::new(msg)
            .style(app.theme.error())
            .alignment(Alignment::Center);
        let v_center = centered_rect_fixed(area, area.width, 2);
        frame.render_widget(p, v_center);
        return;
    }

    // Check full-screen/centered modals
    if app.confirm_port_conflict {
        view_modals::render_port_conflict_modal(frame, area, app);
        return;
    }
    if app.confirm_clear_logs {
        view_modals::render_clear_logs_confirmation(frame, area, app);
        return;
    }
    if app.confirm_remove {
        view_modals::render_remove_confirmation(frame, area, app);
        return;
    }
    if app.confirm_batch_action.is_some() {
        view_modals::render_batch_confirmation(frame, area, app);
        return;
    }
    if app.confirm_redis_delete {
        view_modals::render_redis_delete_confirmation(frame, area, app);
        return;
    }
    if app.confirm_redis_flush {
        view_modals::render_redis_flush_confirmation(frame, area, app);
        return;
    }
    if app.show_redis_modal {
        view_modals::render_redis_modal(frame, area, app);
        return;
    }
    if app.show_help {
        view_modals::render_help_overlay(frame, area, app);
        return;
    }
    if app.show_prune_modal {
        view_modals::render_prune_modal(frame, area, app);
        return;
    }
    if app.show_settings_modal {
        view_modals::render_settings_modal(frame, area, app);
        return;
    }
    if app.show_theme_menu {
        view_modals::render_theme_menu_modal(frame, area, app);
        return;
    }
    if app.show_graph_modal {
        view_modals::render_graph_modal(frame, area, app);
        return;
    }
    if app.show_env_modal {
        view_modals::render_env_modal(frame, area, app);
        return;
    }
    if app.show_health_modal {
        view_modals::render_health_modal(frame, area, app);
        return;
    }
    if app.show_inspect {
        view_modals::render_inspect_modal(frame, area, app);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(5),
            Constraint::Length(1),
        ])
        .split(area);

    render_header(frame, chunks[0], app);
    render_body(frame, chunks[1], app);
    render_footer(frame, chunks[2], app);
}

pub fn brand_wordmark_spans(theme: &Theme) -> Vec<Span<'static>> {
    vec![
        Span::styled("Mono", theme.brand_mono()),
        Span::styled("Box", theme.brand_box()),
    ]
}

fn render_splash(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let bar_width = 20usize;
    let filled = (app.splash_frame * 2) % (bar_width + 1);
    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_width - filled));

    let lines = vec![
        Line::from(brand_wordmark_spans(t)),
        Line::from(Span::styled("container dashboard", t.subtle())),
        Line::from(""),
        Line::from(Span::styled(
            "Docker & Podman container manager for your terminal",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(Span::styled(bar, t.spinner())),
        Line::from(""),
        Line::from(Span::styled(
            format!("{}…", app.splash_scan_frame()),
            t.spinner(),
        )),
        Line::from(""),
        Line::from(Span::styled(format!("v{VERSION}"), t.subtle())),
    ];

    let rect = centered_rect_fixed(area, area.width, lines.len() as u16);
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), rect);
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let width = area.width as usize;

    let mut left_spans: Vec<Span<'static>> = Vec::new();
    left_spans.push(Span::raw(" "));
    if width < 30 {
        left_spans.push(Span::styled("MB", t.brand_mono()));
    } else {
        left_spans.extend(brand_wordmark_spans(t));
    }

    let engine = if app.engine.trim().is_empty() && app.provider.is_some() {
        "docker".to_string()
    } else {
        app.engine.trim().to_ascii_lowercase()
    };

    if width >= 45 {
        if app.provider.is_none() {
            let badge = if app.engine.is_empty() {
                "offline".to_string()
            } else {
                format!("{} (offline)", app.engine)
            };
            left_spans.push(Span::styled(" │ ", t.subtle()));
            left_spans.push(Span::styled(badge, t.subtle()));
        } else if !engine.is_empty() {
            left_spans.push(Span::styled(" │ ", t.subtle()));
            left_spans.push(Span::styled(engine, t.cyan_bold()));
        }
    }

    let summary_spans = build_header_summary_spans(app, width);
    if !summary_spans.is_empty() {
        left_spans.push(Span::styled(" │ ", t.subtle()));
        left_spans.extend(summary_spans);
    }

    if app.loading {
        if width >= 60 {
            left_spans.push(Span::styled(
                format!("  {} loading…", app.spinner_frame()),
                t.spinner(),
            ));
        } else {
            left_spans.push(Span::styled(
                format!("  {}", app.spinner_frame()),
                t.spinner(),
            ));
        }
    }

    let left_w: usize = left_spans.iter().map(|s| s.content.width()).sum();
    let mut right_span: Option<Span<'static>> = None;
    if !app.status_msg.is_empty() {
        let style = if app.status_msg.starts_with('✓') {
            t.success()
        } else if app.status_msg.starts_with('✗') || app.status_msg.starts_with("Error") {
            t.error()
        } else if app.status_msg.starts_with('⚠') || app.status_msg.starts_with("Warn") {
            t.warning()
        } else {
            Style::default().fg(t.highlight)
        };
        let msg = format!("{} ", app.status_msg);
        let avail = width.saturating_sub(left_w + 2);
        if avail > 6 {
            let truncated = truncate_display(&msg, avail);
            right_span = Some(Span::styled(truncated, style));
        }
    }

    let mut line1 = left_spans;
    if let Some(rs) = right_span {
        let rw = rs.content.width();
        let pad = width.saturating_sub(left_w + rw).max(1);
        line1.push(Span::raw(" ".repeat(pad)));
        line1.push(rs);
    }

    let border_line = Line::from(Span::styled("─".repeat(width), t.border()));
    let header_lines = vec![Line::from(line1), border_line];
    frame.render_widget(Paragraph::new(header_lines), area);
}

fn build_header_summary_spans(app: &App, total_width: usize) -> Vec<Span<'static>> {
    let t = &app.theme;
    let total = app.containers.len();
    if total == 0 {
        return vec![Span::styled("● No containers", t.subtle())];
    }

    let mut running = 0usize;
    let mut stopped = 0usize;
    let mut high_load = 0usize;
    let mut total_cpu = 0.0f64;
    let mut total_mem_bytes = 0.0f64;

    for c in &app.containers {
        if c.container.is_running() {
            running += 1;
            let cpu = parse_cpu_val(&c.container.cpu);
            total_cpu += cpu;
            total_mem_bytes += parse_mem_bytes_val(&c.container.mem);
            if cpu >= 80.0 {
                high_load += 1;
            }
        } else {
            stopped += 1;
        }
    }

    let mut parts: Vec<Vec<Span<'static>>> = Vec::new();
    if !app.filter_query.is_empty() || app.filtering {
        let filtered = app.filtered_containers_count();
        parts.push(vec![
            Span::styled("●", t.subtle()),
            Span::styled(format!(" {filtered}/{total} containers"), t.value()),
        ]);
    } else {
        parts.push(vec![
            Span::styled("●", t.subtle()),
            Span::styled(format!(" {total} containers"), t.value()),
        ]);
    }

    if running > 0 {
        parts.push(vec![Span::styled(
            format!("{running} running"),
            t.running(),
        )]);
    }
    if stopped > 0 {
        parts.push(vec![Span::styled(
            format!("{stopped} stopped"),
            t.stopped(),
        )]);
    }
    if high_load > 0 {
        parts.push(vec![Span::styled(
            format!("⚡ {high_load} high load"),
            t.warning(),
        )]);
    }
    if running > 0 {
        parts.push(vec![Span::styled(
            format!("{total_cpu:.2}% CPU"),
            t.highlight(),
        )]);
        parts.push(vec![Span::styled(
            format_bytes(total_mem_bytes),
            t.cyan_bold(),
        )]);
    }

    let max_w = total_width.saturating_sub(24).max(15);
    while !parts.is_empty() {
        let joined_w: usize = parts
            .iter()
            .map(|p| p.iter().map(|s| s.content.width()).sum::<usize>())
            .sum::<usize>()
            + (parts.len().saturating_sub(1) * 3);
        if joined_w <= max_w {
            break;
        }
        parts.pop();
    }

    let mut out = Vec::new();
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            out.push(Span::styled(" · ", t.subtle()));
        }
        out.extend(part);
    }
    out
}

fn render_body(frame: &mut Frame, area: Rect, app: &mut App) {
    let left_w = app.left_panel_width();
    let right_w = area.width.saturating_sub(left_w);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(left_w), Constraint::Length(right_w)])
        .split(area);

    render_container_list_panel(frame, cols[0], app);
    render_detail_panel(frame, cols[1], app);
}

fn render_container_list_panel(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = app.theme;
    let active = app.active_panel == Panel::List;
    let title = if !app.filter_query.is_empty() || app.filtering {
        format!(
            "[1] Containers ({}/{})",
            app.filtered_containers_count(),
            app.containers.len()
        )
    } else {
        "[1] Containers".to_string()
    };

    let block = panel_block(&title, active, t.cyan, &t);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let show_filter = app.filtering || !app.filter_query.is_empty();
    let list_area = if show_filter && inner.height > 1 {
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(1)])
            .split(inner);

        let filter_text = if app.filter_query.is_empty() {
            "  🔍 filter containers...".to_string()
        } else if app.filtering {
            format!("  🔍 {}▏", app.filter_query)
        } else {
            format!("  🔍 {}", app.filter_query)
        };
        let style = if app.filtering {
            t.highlight()
        } else {
            t.subtle()
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(filter_text, style))),
            split[0],
        );
        split[1]
    } else {
        inner
    };

    if app.loading {
        let p = Paragraph::new(Line::from(Span::styled(
            format!(" {} Loading containers…", app.spinner_frame()),
            t.spinner(),
        )));
        frame.render_widget(p, list_area);
        return;
    }

    if app.containers.is_empty() {
        let p = Paragraph::new(vec![
            Line::from(Span::styled(" No containers found.", t.subtle())),
            Line::from(Span::styled(
                " Make sure Docker or Podman is running.",
                t.subtle(),
            )),
        ]);
        frame.render_widget(p, list_area);
        return;
    }

    let nodes = app.visible_tree_nodes();
    if nodes.is_empty() {
        let p = Paragraph::new(Line::from(Span::styled(
            format!(" No containers matching {:?}", app.filter_query),
            t.subtle(),
        )));
        frame.render_widget(p, list_area);
        return;
    }

    app.ensure_cursor_visible();
    let visible_h = list_area.height as usize;
    let max_w = list_area.width as usize;
    let start = app.list_scroll.min(nodes.len().saturating_sub(1));
    let end = (start + visible_h).min(nodes.len());

    let mut lines: Vec<Line<'static>> = Vec::with_capacity(end - start);
    for (idx, node) in nodes.iter().enumerate().take(end).skip(start) {
        let selected = idx == app.cursor;
        match node {
            TreeNode::ProjectHeader {
                project_name,
                expanded,
                total_count,
                running_count,
            } => {
                lines.push(render_project_header_row(
                    project_name,
                    *expanded,
                    *total_count,
                    *running_count,
                    selected,
                    &t,
                ));
            }
            TreeNode::ContainerItem {
                project_name,
                container_idx,
                is_last_in_group,
            } => {
                if let Some(item) = app.containers.get(*container_idx) {
                    lines.push(render_container_row(
                        item,
                        project_name,
                        *is_last_in_group,
                        selected,
                        max_w,
                        &t,
                    ));
                }
            }
        }
    }

    frame.render_widget(Paragraph::new(lines), list_area);
}

fn render_project_header_row(
    project_name: &str,
    expanded: bool,
    total_count: usize,
    running_count: usize,
    selected: bool,
    t: &Theme,
) -> Line<'static> {
    let prefix = if selected {
        Span::styled("▶ ", t.cyan_bold())
    } else {
        Span::raw("  ")
    };
    let toggle = Span::styled(if expanded { "[-] " } else { "[+] " }, t.brand_box());
    let name_style = if selected {
        t.selected_item()
    } else {
        t.normal_item()
    };
    let badge = if running_count > 0 {
        format!(" ({running_count}/{total_count} running)")
    } else {
        format!(" ({total_count} containers)")
    };
    Line::from(vec![
        prefix,
        toggle,
        Span::styled(project_name.to_string(), name_style),
        Span::styled(badge, t.subtle()),
    ])
}

fn render_container_row(
    item: &ContainerItem,
    project_name: &str,
    is_last_in_group: bool,
    selected: bool,
    max_width: usize,
    t: &Theme,
) -> Line<'static> {
    let prefix = if selected {
        Span::styled("▶ ", t.cyan_bold())
    } else {
        Span::raw("  ")
    };

    let tree_branch = if !project_name.is_empty() {
        if is_last_in_group {
            "└─ "
        } else {
            "├─ "
        }
    } else {
        ""
    };

    let (icon, _) = container_icon_and_label(&item.container);
    let icon_w = icon.width();
    let icon_padded = if icon_w < 3 {
        format!("{icon}{}", " ".repeat(3 - icon_w))
    } else {
        icon.to_string()
    };

    let (badge_text, badge_style) = status_badge(item, max_width, t);
    let badge_w = badge_text.width();

    let prefix_w = 2usize;
    let tree_w = tree_branch.width();
    let icon_cols = 3usize;
    let avail_for_name = max_width
        .saturating_sub(prefix_w + tree_w + icon_cols + 1 + badge_w + 1)
        .max(3);

    let name = truncate_display(&item.container.name, avail_for_name);
    let name_w = name.width();

    let left_w = prefix_w + tree_w + icon_cols + 1 + name_w;
    let gap = max_width.saturating_sub(left_w + badge_w).max(1);

    let name_style = if selected {
        t.selected_item()
    } else {
        t.normal_item()
    };

    let mut spans = vec![prefix];
    if !tree_branch.is_empty() {
        spans.push(Span::styled(tree_branch.to_string(), t.subtle()));
    }
    spans.push(Span::raw(icon_padded));
    spans.push(Span::raw(" "));
    spans.push(Span::styled(name, name_style));
    spans.push(Span::raw(" ".repeat(gap)));
    spans.push(Span::styled(badge_text, badge_style));

    Line::from(spans)
}

pub fn status_badge(item: &ContainerItem, max_width: usize, t: &Theme) -> (String, Style) {
    let compact = max_width < 25;
    if item.starting {
        let txt = if compact {
            "⏳ STR..."
        } else {
            "⏳ STARTING..."
        };
        return (txt.to_string(), t.warning());
    }

    if item.container.status == ContainerStatus::Running {
        let cpu = parse_cpu_val(&item.container.cpu);
        let mem = parse_mem_perc_val(&item.container.mem);
        if cpu >= 90.0 || mem >= 90.0 {
            return ("🔥 CRITICAL".to_string(), t.error());
        }
        if cpu >= 80.0 || mem >= 80.0 {
            return ("⚡ HIGH LOAD".to_string(), t.warning());
        }
        match item.container.health {
            HealthStatus::Healthy => {
                let txt = if compact { "● HLTH" } else { "● HEALTHY" };
                return (txt.to_string(), t.success());
            }
            HealthStatus::Unhealthy => {
                let txt = if compact { "✖ UNH" } else { "✖ UNHEALTHY" };
                return (txt.to_string(), t.error());
            }
            HealthStatus::Starting => {
                let txt = if compact {
                    "⏳ STR..."
                } else {
                    "⏳ STARTING..."
                };
                return (txt.to_string(), t.warning());
            }
            HealthStatus::None => {
                let txt = if compact { "● RUN" } else { "● RUNNING" };
                return (txt.to_string(), t.success());
            }
        }
    }

    match item.container.status {
        ContainerStatus::Paused => {
            let txt = if compact { "⏸ PAUS" } else { "⏸ PAUSED" };
            (txt.to_string(), t.warning())
        }
        ContainerStatus::Exited => ("○ STOPPED".to_string(), t.subtle()),
        ContainerStatus::Created => ("○ CREATED".to_string(), t.subtle()),
        _ => {
            let txt = if compact { "? UNK" } else { "? UNKNOWN" };
            (txt.to_string(), t.subtle())
        }
    }
}

fn render_detail_panel(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let active = app.active_panel == Panel::Logs;

    if let Some(TreeNode::ProjectHeader {
        project_name,
        total_count,
        running_count,
        ..
    }) = app.selected_node()
    {
        let title = format!("[2] Project Stack — {project_name}");
        let block = panel_block(&title, active, t.highlight, t);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let div_w = (inner.width as usize).saturating_sub(4).max(10);
        let mut lines = vec![
            kv_line("PROJECT:", &project_name, t.value(), t),
            kv_line("TYPE:", "📦 Docker Compose Stack", t.value(), t),
            kv_line(
                "CONTAINERS:",
                &format!("{total_count} ({running_count} running)"),
                t.value(),
                t,
            ),
            kv_line("ENGINE:", &app.engine, t.subtle(), t),
            Line::from(""),
            Line::from(Span::styled(format!("  {}", "─".repeat(div_w)), t.subtle())),
            Line::from(Span::styled("  BATCH ACTIONS:", t.label())),
            Line::from(Span::styled(
                "   ▸ Press s to START/STOP all containers in stack",
                t.subtle(),
            )),
            Line::from(Span::styled(
                "   ▸ Press r to RESTART all containers in stack",
                t.subtle(),
            )),
            Line::from(Span::styled(
                "   ▸ Press d to REMOVE all containers in stack",
                t.subtle(),
            )),
            Line::from(Span::styled(
                "   ▸ Press Space / Enter to toggle collapse/expand",
                t.subtle(),
            )),
            Line::from(""),
            Line::from(Span::styled(format!("  {}", "─".repeat(div_w)), t.subtle())),
            Line::from(Span::styled("  STACK CONTAINERS:", t.label())),
        ];

        for item in &app.containers {
            if item.container.compose_project == project_name {
                let (badge_txt, badge_style) = status_badge(item, inner.width as usize, t);
                lines.push(Line::from(vec![
                    Span::styled(format!("   • {:<20} ", item.container.name), t.value()),
                    Span::styled(badge_txt, badge_style),
                ]));
            }
        }

        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }

    let Some(c) = app.selected_container().cloned() else {
        let block = panel_block("[2] Logs", false, t.border, t);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                " No container selected",
                t.subtle(),
            ))),
            inner,
        );
        return;
    };

    if app.active_panel == Panel::Logs {
        render_logs_view(frame, area, app, &c);
    } else {
        render_container_details_card(frame, area, app, &c);
    }
}

fn render_logs_view(frame: &mut Frame, area: Rect, app: &mut App, c: &ContainerItem) {
    let t = &app.theme;
    let follow_s = if app.log_follow {
        "[follow: ON]"
    } else {
        "[follow: OFF]"
    };
    let ts_s = if app.show_timestamps { " [ts: ON]" } else { "" };
    let live_s = if app.active_stream_cancel.is_some() {
        " [live]"
    } else {
        ""
    };
    let sev_s = match app.log_severity_filter {
        1 => " [sev: INFO+]",
        2 => " [sev: WARN+]",
        3 => " [sev: ERROR]",
        _ => "",
    };
    let title = format!(
        "[2] Logs — {} {follow_s}{ts_s}{live_s}{sev_s}",
        c.container.name
    );

    let block = panel_block(&title, true, t.highlight, t);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let show_search = app.log_searching || !app.log_search_query.is_empty();
    let logs_area = if show_search && inner.height > 1 {
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(1)])
            .split(inner);

        let counter = if app.log_match_count > 0 {
            format!(" [{}/{}]", app.log_match_index, app.log_match_count)
        } else if !app.log_search_query.is_empty() {
            " [0/0]".to_string()
        } else {
            String::new()
        };
        let regex_tag = if app.log_regex_search { " [regex]" } else { "" };
        let search_txt = if app.log_search_query.is_empty() {
            format!("  🔍 search logs...{regex_tag}")
        } else if app.log_searching {
            format!("  🔍 {}▏{regex_tag}", app.log_search_query)
        } else {
            format!("  🔍 {}{regex_tag}", app.log_search_query)
        };
        let style = if app.log_searching {
            t.highlight()
        } else {
            t.subtle()
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(search_txt, style),
                Span::styled(counter, t.highlight()),
            ])),
            split[0],
        );
        split[1]
    } else {
        inner
    };

    app.log_view_height = logs_area.height as usize;

    if app.log_lines.is_empty() {
        let lines = if app.active_stream_cancel.is_some() {
            vec![
                Line::from(Span::styled(" Waiting for container output…", t.subtle())),
                Line::from(Span::styled(" Live follow is enabled.", t.subtle())),
            ]
        } else {
            vec![Line::from(Span::styled(
                " No log output received yet.",
                t.subtle(),
            ))]
        };
        frame.render_widget(Paragraph::new(lines), logs_area);
        return;
    }

    if app.log_regex_search && !app.log_regex_error.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" Invalid regex pattern: {}", app.log_regex_error),
                t.error(),
            ))),
            logs_area,
        );
        return;
    }

    let t = app.theme;
    let vh = logs_area.height as usize;
    let (total, start, visible_lines) = {
        let filtered = app.filtered_log_lines();
        if filtered.is_empty() {
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    " No logs matching filter",
                    t.subtle(),
                ))),
                logs_area,
            );
            return;
        }
        let total = filtered.len();
        let max_scroll = total.saturating_sub(vh);
        let start = if app.log_follow {
            max_scroll
        } else {
            app.log_scroll.min(max_scroll)
        };
        let end = (start + vh).min(total);
        let q = app.log_search_query.trim();
        let visible_lines: Vec<Line<'static>> = filtered[start..end]
            .iter()
            .map(|line| {
                highlight_log_line(
                    line,
                    q,
                    app.log_regex_search,
                    app.log_compiled_regex.as_ref(),
                    &t,
                )
            })
            .collect();
        (total, start, visible_lines)
    };
    app.log_scroll = start;

    render_lines_with_scrollbar(frame, logs_area, visible_lines, total, start, true, &t);
}

fn render_container_details_card(frame: &mut Frame, area: Rect, app: &App, c: &ContainerItem) {
    let t = &app.theme;
    let title = format!("[2] Container — {}", c.container.name);
    let block = panel_block(&title, false, t.highlight, t);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let width = inner.width as usize;
    let ports_max = width.saturating_sub(14).max(10);
    let (icon, label) = container_icon_and_label(&c.container);

    let mut lines: Vec<Line<'static>> = Vec::new();
    lines.push(kv_line("NAME:", &c.container.name, t.value(), t));
    lines.push(kv_line("TYPE:", &format!("{icon}  {label}"), t.value(), t));
    lines.push(kv_line("IMAGE:", &c.container.image, t.value(), t));

    let (clean_ports, official_port) = format_clean_ports(&c.container.ports);
    lines.push(kv_line(
        "PORTS:",
        &truncate_display(&clean_ports, ports_max),
        t.value(),
        t,
    ));

    if !official_port.is_empty() {
        lines.push(Line::from(vec![
            Span::styled(format!("  {:<10} ", "URL:"), t.normal_item()),
            Span::styled(format!("http://localhost:{official_port}"), t.cyan_bold()),
            Span::styled(" (press 'o' to open)", t.subtle()),
        ]));
    }

    if let Some(details) = app.inspect_details_cache.get(&c.container.id) {
        if !details.command.is_empty() || !details.entrypoint.is_empty() {
            let mut cmd_parts = details.entrypoint.clone();
            cmd_parts.extend(details.command.clone());
            let cmd_str = truncate_display(&cmd_parts.join(" "), ports_max);
            lines.push(kv_line("CMD:", &cmd_str, t.subtle(), t));
        }
        if !details.restart_policy.is_empty() && details.restart_policy != "no" {
            let rp = if details.restart_count > 0 {
                format!(
                    "{} ({} restarts)",
                    details.restart_policy, details.restart_count
                )
            } else {
                details.restart_policy.clone()
            };
            lines.push(kv_line("RESTART:", &rp, t.value(), t));
        }
        if !details.networks.is_empty() {
            let nets: Vec<String> = details
                .networks
                .iter()
                .map(|n| {
                    if n.ip_address.is_empty() {
                        n.name.clone()
                    } else {
                        format!("{} ({})", n.name, n.ip_address)
                    }
                })
                .collect();
            lines.push(kv_line("NETWORKS:", &nets.join(", "), t.value(), t));
        }
        if !details.mounts.is_empty() {
            let mounts: Vec<String> = details
                .mounts
                .iter()
                .map(|m| {
                    let src = if m.source.len() > 25 {
                        format!("…{}", &m.source[m.source.len() - 24..])
                    } else {
                        m.source.clone()
                    };
                    format!("{} ➔ {} ({})", src, m.destination, m.mount_type)
                })
                .collect();
            lines.push(kv_line("VOLUMES:", &mounts.join(", "), t.value(), t));
        }
        if !details.env.is_empty() {
            lines.push(Line::from(vec![
                Span::styled(format!("  {:<10} ", "ENV:"), t.normal_item()),
                Span::styled(format!("{} variables", details.env.len()), t.value()),
                Span::styled(" (press 'E' to view)", t.subtle()),
            ]));
        }
        if let Some(ref h) = details.health {
            let (h_txt, h_style) = match h.status {
                HealthStatus::Healthy => ("● HEALTHY".to_string(), t.success()),
                HealthStatus::Unhealthy => (
                    format!("✖ UNHEALTHY (Failing streak: {})", h.failing_streak),
                    t.error(),
                ),
                HealthStatus::Starting => ("⏳ STARTING".to_string(), t.warning()),
                HealthStatus::None => (h.status.as_str().to_string(), t.subtle()),
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  {:<10} ", "HEALTH:"), t.normal_item()),
                Span::styled(h_txt, h_style),
                Span::styled(" (press 'H' for logs)", t.subtle()),
            ]));
        }
    }

    let (badge_txt, badge_style) = status_badge(c, width, t);
    let mut status_spans = vec![
        Span::styled(format!("  {:<10} ", "STATUS:"), t.normal_item()),
        Span::styled(badge_txt, badge_style),
    ];
    if !c.container.running_for.is_empty() {
        status_spans.push(Span::styled(
            format!(" ({})", c.container.running_for),
            t.subtle(),
        ));
    }
    lines.push(Line::from(status_spans));
    lines.push(kv_line(
        "ENGINE:",
        c.container.engine.as_str(),
        t.subtle(),
        t,
    ));
    if !c.container.id.is_empty() {
        lines.push(kv_line("ID:", short_id(&c.container.id), t.subtle(), t));
    }

    if c.container.is_running() {
        let cpu_val = if c.container.cpu.is_empty() {
            "0.0%"
        } else {
            &c.container.cpu
        };
        let mem_val = if c.container.mem.is_empty() {
            "N/A"
        } else {
            &c.container.mem
        };
        let cpu_f = parse_cpu_val(cpu_val);
        let mem_f = parse_mem_perc_val(mem_val);

        let (cpu_txt, cpu_style) = if cpu_f >= 90.0 {
            (format!("🔥 {cpu_val} (CRITICAL)"), t.error())
        } else if cpu_f >= 80.0 {
            (format!("⚡ {cpu_val} (HIGH CPU)"), t.warning())
        } else {
            (cpu_val.to_string(), t.value())
        };

        let (mem_txt, mem_style) = if mem_f >= 90.0 {
            (format!("🔥 {mem_val} (CRITICAL)"), t.error())
        } else if mem_f >= 80.0 {
            (format!("⚡ {mem_val} (HIGH MEMORY)"), t.warning())
        } else {
            (mem_val.to_string(), t.value())
        };

        let key = if !c.container.id.is_empty() {
            &c.container.id
        } else {
            &c.container.name
        };
        let (cpu_hist, mem_hist) = app.get_stats_history(key);

        let mut cpu_spans = vec![
            Span::styled(format!("  {:<10} ", "CPU:"), t.normal_item()),
            Span::styled(cpu_txt, cpu_style),
            Span::raw("  "),
        ];
        cpu_spans.extend(render_mini_bar(cpu_f, 8, t));
        cpu_spans.push(Span::raw(" "));
        cpu_spans.extend(render_styled_sparkline(cpu_hist, 10, t));
        lines.push(Line::from(cpu_spans));

        let mut mem_spans = vec![
            Span::styled(format!("  {:<10} ", "MEMORY:"), t.normal_item()),
            Span::styled(mem_txt, mem_style),
            Span::raw("  "),
        ];
        mem_spans.extend(render_mini_bar(mem_f, 8, t));
        mem_spans.push(Span::raw(" "));
        mem_spans.extend(render_styled_sparkline(mem_hist, 10, t));
        lines.push(Line::from(mem_spans));
    }

    let div_w = width.saturating_sub(4).max(10);
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", "─".repeat(div_w)),
        t.subtle(),
    )));
    lines.push(Line::from(Span::styled("  QUICK ACTIONS", t.label())));

    let mut shortcuts: Vec<(&str, &str)> = vec![
        ("enter", "logs"),
        ("i", "details"),
        ("c", "clear logs"),
        ("r", "restart"),
    ];
    if c.container.is_running() {
        shortcuts.extend([
            ("e", "shell"),
            ("M", "metrics"),
            ("E", "env"),
            ("H", "health"),
        ]);
        if c.container.is_redis() {
            shortcuts.push(("K", "redis keys"));
        }
        shortcuts.extend([("s", "stop"), ("p", "pause")]);
    } else if c.container.status == ContainerStatus::Paused {
        shortcuts.push(("p", "unpause"));
    } else {
        shortcuts.push(("s", "start"));
    }
    if extract_host_port(&c.container.ports).is_some() {
        shortcuts.push(("o", "open"));
    }
    shortcuts.extend([("d", "remove"), ("?", "all shortcuts")]);

    for line in wrap_detail_shortcuts(&shortcuts, div_w, t) {
        lines.push(line);
    }

    if !app.log_lines.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("  {}", "─".repeat(div_w)),
            t.subtle(),
        )));
        lines.push(Line::from(Span::styled("  RECENT LOGS", t.label())));
        let start = app.log_lines.len().saturating_sub(5);
        for raw in &app.log_lines[start..] {
            lines.push(format_recent_log_line(raw, div_w, t));
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn kv_line(key: &str, val: &str, val_style: Style, t: &Theme) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {key:<10} "), t.normal_item()),
        Span::styled(val.to_string(), val_style),
    ])
}

fn wrap_detail_shortcuts(
    shortcuts: &[(&str, &str)],
    max_width: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut current_spans: Vec<Span<'static>> = vec![Span::raw("  ")];
    let mut current_w = 0usize;

    for &(k, label) in shortcuts {
        let item_w = k.len() + 2 + 1 + label.len();
        let sep_w = if current_w > 0 { 2 } else { 0 };
        if current_w > 0 && current_w + sep_w + item_w > max_width {
            lines.push(Line::from(current_spans));
            current_spans = vec![Span::raw("  ")];
            current_w = 0;
        }
        if current_w > 0 {
            current_spans.push(Span::raw("  "));
            current_w += 2;
        }
        current_spans.push(Span::styled(format!("[{k}]"), t.footer_key()));
        current_spans.push(Span::raw(" "));
        current_spans.push(Span::styled(label.to_string(), t.footer_action()));
        current_w += item_w;
    }
    if current_w > 0 {
        lines.push(Line::from(current_spans));
    }
    lines
}

fn format_recent_log_line(raw: &str, max_width: usize, t: &Theme) -> Line<'static> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{')
        && trimmed.ends_with('}')
        && let Ok(serde_json::Value::Object(map)) =
            serde_json::from_str::<serde_json::Value>(trimmed)
    {
        let mut ts_str = String::new();
        let mut lvl_str = String::new();
        let mut msg_str = String::new();
        for (k, v) in &map {
            let lk = k.to_ascii_lowercase();
            match lk.as_str() {
                "timestamp" | "time" | "ts" => {
                    if let Some(s) = v.as_str() {
                        if s.len() >= 19 && s.contains('T') {
                            if let Some((_, time_part)) = s.split_once('T')
                                && time_part.len() >= 8
                            {
                                ts_str = time_part[..8].to_string();
                            }
                        } else {
                            ts_str = s.to_string();
                        }
                    }
                }
                "level" | "severity" => {
                    if let Some(s) = v.as_str() {
                        lvl_str = s.to_ascii_uppercase();
                    }
                }
                "message" | "msg" | "messagetemplate" => {
                    if msg_str.is_empty()
                        && let Some(s) = v.as_str()
                    {
                        msg_str = s.to_string();
                    }
                }
                _ => {}
            }
        }
        if !msg_str.is_empty() {
            let mut spans = vec![Span::raw("   ")];
            if !ts_str.is_empty() {
                spans.push(Span::styled(format!("{ts_str} "), t.subtle()));
            }
            if !lvl_str.is_empty() {
                let short_lvl = if lvl_str.len() > 4 {
                    &lvl_str[..3]
                } else {
                    &lvl_str
                };
                let style = if lvl_str.starts_with("ERR") || lvl_str.starts_with("FATAL") {
                    t.error()
                } else if lvl_str.starts_with("WARN") {
                    t.warning()
                } else {
                    t.cyan()
                };
                spans.push(Span::styled(format!("[{short_lvl}] "), style));
            }
            let used: usize = spans.iter().map(|s| s.content.width()).sum();
            let avail = max_width.saturating_sub(used).max(4);
            spans.push(Span::styled(truncate_display(&msg_str, avail), t.value()));
            return Line::from(spans);
        }
    }

    let upper = trimmed.to_ascii_uppercase();
    let style = if upper.contains("ERROR") || upper.contains("FATAL") {
        Style::default().fg(t.error)
    } else if upper.contains("WARN") {
        Style::default().fg(t.warning)
    } else {
        t.subtle()
    };
    Line::from(vec![
        Span::raw("   "),
        Span::styled(truncate_display(trimmed, max_width), style),
    ])
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let width = area.width as usize;

    let parts: Vec<(&str, String)> = if app.filtering {
        vec![
            ("esc", "clear".into()),
            ("enter", "apply".into()),
            ("↑↓/jk", "nav".into()),
        ]
    } else if app.log_searching {
        vec![
            ("esc", "clear".into()),
            ("enter", "done".into()),
            ("n/N", "next/prev".into()),
        ]
    } else if app.active_panel == Panel::Logs {
        let follow = if app.log_follow {
            "follow:ON"
        } else {
            "follow:OFF"
        };
        vec![
            ("jk", "scroll".into()),
            ("ctrl+d/u", "page".into()),
            ("/", "search".into()),
            ("f", follow.into()),
            ("c", "clear".into()),
            ("1/esc", "back".into()),
            ("q", "quit".into()),
        ]
    } else if matches!(app.selected_node(), Some(TreeNode::ProjectHeader { .. })) {
        vec![
            ("jk", "nav".into()),
            ("ctrl+d/u", "page".into()),
            ("space/enter", "toggle".into()),
            ("s", "batch start/stop".into()),
            ("r", "batch restart".into()),
            ("d", "batch remove".into()),
            ("/", "filter".into()),
            ("q", "quit".into()),
        ]
    } else {
        vec![
            ("jk", "nav".into()),
            ("ctrl+d/u", "page".into()),
            ("enter/2", "logs".into()),
            ("s", "start/stop".into()),
            ("r", "restart".into()),
            ("/", "filter".into()),
            ("q", "quit".into()),
        ]
    };

    let right_text_w = "? help  ".width() + format!("monobox {VERSION}").width();
    let max_left_w = width.saturating_sub(right_text_w + 3);

    let mut visible_parts = parts;
    while !visible_parts.is_empty() {
        let w: usize = visible_parts
            .iter()
            .map(|(k, a)| k.width() + 1 + a.width())
            .sum::<usize>()
            + visible_parts.len().saturating_sub(1) * 3;
        if w <= max_left_w {
            break;
        }
        visible_parts.pop();
    }

    let mut spans = vec![Span::raw(" ")];
    for (i, (k, a)) in visible_parts.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", t.subtle()));
        }
        spans.push(Span::styled(k.to_string(), t.footer_key()));
        spans.push(Span::raw(" "));
        spans.push(Span::styled(a.clone(), t.footer_action()));
    }

    let left_w: usize = spans.iter().map(|s| s.content.width()).sum();
    let pad = width.saturating_sub(left_w + right_text_w + 1);
    spans.push(Span::raw(" ".repeat(pad)));
    spans.push(Span::styled("?", t.footer_key()));
    spans.push(Span::raw(" "));
    spans.push(Span::styled("help", t.footer_action()));
    spans.push(Span::raw("  "));
    spans.push(Span::styled(format!("monobox {VERSION}"), t.subtle()));

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

pub fn panel_block<'a>(title: &'a str, active: bool, accent: Color, t: &Theme) -> Block<'a> {
    let border_color = if active { accent } else { t.border };
    let title_style = if active {
        Style::default().fg(accent).add_modifier(Modifier::BOLD)
    } else {
        t.subtle()
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(title, title_style))
}

pub fn centered_rect_fixed(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w, h)
}

pub fn render_lines_with_scrollbar(
    frame: &mut Frame,
    area: Rect,
    lines: Vec<Line<'static>>,
    total_lines: usize,
    scroll: usize,
    active: bool,
    t: &Theme,
) {
    if area.width < 3 || area.height == 0 {
        frame.render_widget(Paragraph::new(lines), area);
        return;
    }

    let split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(1), Constraint::Length(2)])
        .split(area);

    frame.render_widget(Paragraph::new(lines), split[0]);

    let h = area.height as usize;
    let max_scroll = total_lines.saturating_sub(h);
    let thumb_pos = if max_scroll == 0 {
        0
    } else {
        ((scroll.min(max_scroll) as f64 / max_scroll as f64) * (h.saturating_sub(1) as f64)).round()
            as usize
    };
    let thumb_style = if active { t.highlight() } else { t.subtle() };
    let track_style = t.border();

    let bar: Vec<Line<'static>> = (0..h)
        .map(|i| {
            if i == thumb_pos {
                Line::from(vec![Span::raw(" "), Span::styled("█", thumb_style)])
            } else {
                Line::from(vec![Span::raw(" "), Span::styled("│", track_style)])
            }
        })
        .collect();
    frame.render_widget(Paragraph::new(bar), split[1]);
}

pub fn truncate_display(s: &str, max_width: usize) -> String {
    if s.width() <= max_width {
        return s.to_string();
    }
    if max_width <= 1 {
        return "…".to_string();
    }
    let mut out = String::new();
    let mut w = 0usize;
    for ch in s.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if w + cw + 1 > max_width {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}

fn highlight_log_line(
    line: &str,
    query: &str,
    use_regex: bool,
    compiled_re: Option<&Regex>,
    t: &Theme,
) -> Line<'static> {
    static KEYWORD_RE: OnceLock<Regex> = OnceLock::new();
    let kw_re = KEYWORD_RE
        .get_or_init(|| Regex::new(r"(?i)\b(?:ERROR|FATAL|PANIC|ERR|WARNING|WARN|500)\b").unwrap());

    // Collect highlight ranges: (start, end, style, priority)
    // Priority 2 = search match, Priority 1 = severity keyword
    let mut ranges: Vec<(usize, usize, Style, u8)> = Vec::new();
    for m in kw_re.find_iter(line) {
        let upper = m.as_str().to_ascii_uppercase();
        let style = if upper == "WARN" || upper == "WARNING" {
            t.log_warn_keyword()
        } else {
            t.log_err_keyword()
        };
        ranges.push((m.start(), m.end(), style, 1));
    }

    if !query.is_empty() {
        if use_regex {
            if let Some(re) = compiled_re {
                for m in re.find_iter(line) {
                    if m.start() < m.end() {
                        ranges.push((m.start(), m.end(), t.log_match(), 2));
                    }
                }
            }
        } else {
            let lower_line = line.to_ascii_lowercase();
            let lower_q = query.to_ascii_lowercase();
            let mut offset = 0usize;
            while let Some(pos) = lower_line[offset..].find(&lower_q) {
                let s = offset + pos;
                let e = (s + lower_q.len()).min(line.len());
                if line.is_char_boundary(s) && line.is_char_boundary(e) {
                    ranges.push((s, e, t.log_match(), 2));
                }
                offset = s + lower_q.len().max(1);
                if offset >= lower_line.len() {
                    break;
                }
            }
        }
    }

    if ranges.is_empty() {
        return Line::from(Span::styled(line.to_string(), t.value()));
    }

    ranges.sort_by(|a, b| a.0.cmp(&b.0).then(b.3.cmp(&a.3)));

    let mut spans = Vec::new();
    let mut cursor = 0usize;
    for (s, e, style, _) in ranges {
        if s < cursor {
            continue;
        }
        if s > cursor {
            spans.push(Span::styled(line[cursor..s].to_string(), t.value()));
        }
        spans.push(Span::styled(line[s..e].to_string(), style));
        cursor = e;
    }
    if cursor < line.len() {
        spans.push(Span::styled(line[cursor..].to_string(), t.value()));
    }
    Line::from(spans)
}
