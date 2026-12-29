use std::sync::OnceLock;

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Padding, Paragraph, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Wrap,
};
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

    // Paint cohesive theme canvas background across the entire frame.
    frame.render_widget(
        Block::default().style(Style::default().bg(app.theme.bg)),
        area,
    );

    if app.show_splash {
        render_splash(frame, area, app);
        return;
    }

    if area.width < MIN_TERMINAL_WIDTH || area.height < MIN_TERMINAL_HEIGHT {
        let msg = format!(
            "Terminal too small ({}×{}).\nResize to at least {}×{}.",
            area.width, area.height, MIN_TERMINAL_WIDTH, MIN_TERMINAL_HEIGHT
        );
        let p = Paragraph::new(msg)
            .style(app.theme.error())
            .alignment(Alignment::Center);
        let v_center = centered_rect_fixed(area, area.width, 2);
        frame.render_widget(p, v_center);
        return;
    }

    // Always render base workspace first so floating modals preserve spatial context.
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(5),
            Constraint::Length(1),
        ])
        .split(area);

    render_header(frame, chunks[0], app);
    render_body(frame, chunks[1], app);
    render_footer(frame, chunks[2], app);

    // Float active modal over dimmed backdrop (matching MonoGit overlay architecture).
    let has_modal = app.confirm_port_conflict
        || app.confirm_clear_logs
        || app.confirm_remove
        || app.confirm_batch_action.is_some()
        || app.confirm_redis_delete
        || app.confirm_redis_flush
        || app.show_redis_modal
        || app.show_help
        || app.show_prune_modal
        || app.show_settings_modal
        || app.show_theme_menu
        || app.show_graph_modal
        || app.show_env_modal
        || app.show_health_modal
        || app.show_inspect;

    if !has_modal {
        return;
    }

    dim_backdrop(frame, area);

    if app.confirm_port_conflict {
        view_modals::render_port_conflict_modal(frame, area, app);
    } else if app.confirm_clear_logs {
        view_modals::render_clear_logs_confirmation(frame, area, app);
    } else if app.confirm_remove {
        view_modals::render_remove_confirmation(frame, area, app);
    } else if app.confirm_batch_action.is_some() {
        view_modals::render_batch_confirmation(frame, area, app);
    } else if app.confirm_redis_delete {
        view_modals::render_redis_delete_confirmation(frame, area, app);
    } else if app.confirm_redis_flush {
        view_modals::render_redis_flush_confirmation(frame, area, app);
    } else if app.show_redis_modal {
        view_modals::render_redis_modal(frame, area, app);
    } else if app.show_help {
        view_modals::render_help_overlay(frame, area, app);
    } else if app.show_prune_modal {
        view_modals::render_prune_modal(frame, area, app);
    } else if app.show_settings_modal {
        view_modals::render_settings_modal(frame, area, app);
    } else if app.show_theme_menu {
        view_modals::render_theme_menu_modal(frame, area, app);
    } else if app.show_graph_modal {
        view_modals::render_graph_modal(frame, area, app);
    } else if app.show_env_modal {
        view_modals::render_env_modal(frame, area, app);
    } else if app.show_health_modal {
        view_modals::render_health_modal(frame, area, app);
    } else if app.show_inspect {
        view_modals::render_inspect_modal(frame, area, app);
    }
}

/// Applies a subtle dim modifier across the background buffer before drawing a floating modal.
fn dim_backdrop(frame: &mut Frame, area: Rect) {
    let buf = frame.buffer_mut();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_style(cell.style().add_modifier(Modifier::DIM));
            }
        }
    }
}

pub fn brand_wordmark_spans(theme: &Theme) -> Vec<Span<'static>> {
    vec![
        Span::styled("Mono", theme.brand_mono()),
        Span::styled("Box", theme.brand_box()),
    ]
}

pub fn pad_line_to_width<'a>(mut spans: Vec<Span<'a>>, width: usize, bg_style: Style) -> Line<'a> {
    let used: usize = spans.iter().map(|s| s.width()).sum();
    if used < width {
        spans.push(Span::styled(" ".repeat(width - used), bg_style));
    }
    Line::from(spans)
}

pub fn render_vertical_scrollbar(
    frame: &mut Frame,
    t: &Theme,
    area: Rect,
    total: usize,
    viewport: usize,
    position: usize,
) {
    if total <= viewport || viewport == 0 {
        return;
    }
    let mut state = ScrollbarState::new(total.saturating_sub(viewport)).position(position);
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(Some("│"))
        .thumb_symbol("┃")
        .track_style(Style::default().fg(t.border_dim))
        .thumb_style(Style::default().fg(t.highlight));
    frame.render_stateful_widget(scrollbar, area, &mut state);
}

fn render_splash(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let bar_width = 24usize;
    let filled = (app.splash_frame * 2) % (bar_width + 1);
    let bar_filled = "━".repeat(filled);
    let bar_empty = "─".repeat(bar_width - filled);

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(" Mono", t.brand_mono()),
            Span::styled("Box ", t.brand_box()),
        ]),
        Line::from(Span::styled(
            "Docker & Podman container dashboard",
            t.subtle(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(bar_filled, Style::default().fg(t.cyan)),
            Span::styled(bar_empty, Style::default().fg(t.border)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!("{} ", app.splash_scan_frame()),
                Style::default().fg(t.cyan),
            ),
            Span::styled("containers…", Style::default().fg(t.fg)),
        ]),
        Line::from(""),
        Line::from(Span::styled(format!("v{VERSION} · {}", t.name), t.subtle())),
    ];

    let card_w = 44u16.min(area.width.saturating_sub(4));
    let card_h = 11u16.min(area.height.saturating_sub(2));
    let rect = centered_rect_fixed(area, card_w, card_h);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(t.highlight))
        .style(Style::default().bg(t.surface));

    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .block(block),
        rect,
    );
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let surface_style = Style::default().bg(t.surface).fg(t.fg);

    // Fill entire header bar with layered surface color.
    frame.render_widget(Block::default().style(surface_style), area);

    let mut left_spans: Vec<Span<'static>> = vec![
        Span::styled(
            " Mono",
            Style::default()
                .bg(t.surface_alt)
                .fg(t.mono)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "Box ",
            Style::default()
                .bg(t.surface_alt)
                .fg(t.box_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ", surface_style),
    ];

    // Container counts & live resource summary on surface.
    let total = app.containers.len();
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

    if total == 0 {
        left_spans.push(Span::styled(
            "0 containers",
            Style::default().bg(t.surface).fg(t.subtle),
        ));
    } else {
        let count_txt = if !app.filter_query.is_empty() || app.filtering {
            format!("{}/{} containers", app.filtered_containers_count(), total)
        } else {
            format!("{total} containers")
        };
        left_spans.push(Span::styled(
            count_txt,
            Style::default()
                .bg(t.surface)
                .fg(t.fg)
                .add_modifier(Modifier::BOLD),
        ));

        if running > 0 {
            left_spans.push(Span::styled("  ", surface_style));
            left_spans.push(Span::styled(
                format!("● {running} running"),
                Style::default()
                    .bg(t.surface)
                    .fg(t.success)
                    .add_modifier(Modifier::BOLD),
            ));
        }
        if stopped > 0 {
            left_spans.push(Span::styled("  ", surface_style));
            left_spans.push(Span::styled(
                format!("○ {stopped} stopped"),
                Style::default().bg(t.surface).fg(t.subtle),
            ));
        }
        if high_load > 0 {
            left_spans.push(Span::styled("  ", surface_style));
            left_spans.push(Span::styled(
                format!(" ⚡ {high_load} high load "),
                t.badge_style(t.warning),
            ));
        }
        if running > 0 && area.width >= 82 {
            left_spans.push(Span::styled("  ", surface_style));
            left_spans.push(Span::styled(
                format!("{total_cpu:.1}% CPU"),
                Style::default()
                    .bg(t.surface)
                    .fg(t.cyan)
                    .add_modifier(Modifier::BOLD),
            ));
            left_spans.push(Span::styled("  ", surface_style));
            left_spans.push(Span::styled(
                format_bytes(total_mem_bytes),
                Style::default()
                    .bg(t.surface)
                    .fg(t.highlight)
                    .add_modifier(Modifier::BOLD),
            ));
        }
    }

    if !app.filter_query.is_empty() {
        left_spans.push(Span::styled("  ", surface_style));
        left_spans.push(Span::styled(
            format!(" /{} ", app.filter_query),
            t.pill_style(t.cyan),
        ));
    }

    // Right side: loading spinner, status toast pill, or engine badge.
    let mut right_spans: Vec<Span<'static>> = Vec::new();
    if app.loading {
        right_spans.push(Span::styled(
            format!("{} loading… ", app.spinner_frame()),
            Style::default().bg(t.surface).fg(t.cyan),
        ));
    }
    if !app.status_msg.is_empty() {
        let msg_color = if app.status_msg.starts_with('✗') || app.status_msg.starts_with("Error")
        {
            t.error
        } else if app.status_msg.starts_with('✓') || app.status_msg.starts_with('📋') {
            t.success
        } else if app.status_msg.starts_with('⚠') {
            t.warning
        } else {
            t.highlight
        };
        right_spans.push(Span::styled(
            format!(" {} ", app.status_msg),
            Style::default()
                .bg(t.surface_alt)
                .fg(msg_color)
                .add_modifier(Modifier::BOLD),
        ));
    }

    if right_spans.is_empty() {
        let engine = if app.engine.trim().is_empty() && app.provider.is_some() {
            "docker".to_string()
        } else {
            app.engine.trim().to_ascii_lowercase()
        };
        if app.provider.is_none() && app.containers.is_empty() {
            let label = if engine.is_empty() {
                "offline".to_string()
            } else {
                format!("{engine} (offline)")
            };
            right_spans.push(Span::styled(
                format!("{label} "),
                Style::default().bg(t.surface).fg(t.subtle),
            ));
        } else if !engine.is_empty() {
            right_spans.push(Span::styled(
                format!("{engine} "),
                Style::default().bg(t.surface).fg(t.subtle),
            ));
        }
    }

    if right_spans.is_empty() {
        frame.render_widget(Paragraph::new(Line::from(left_spans)), area);
    } else {
        let right_w: usize = right_spans.iter().map(|s| s.width()).sum();
        let right_w = (right_w as u16).min(area.width / 2);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(10), Constraint::Length(right_w)])
            .split(area);
        frame.render_widget(Paragraph::new(Line::from(left_spans)), cols[0]);
        frame.render_widget(
            Paragraph::new(Line::from(right_spans)).alignment(Alignment::Right),
            cols[1],
        );
    }
}

fn render_body(frame: &mut Frame, area: Rect, app: &mut App) {
    let left_w = app.left_panel_width();
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(left_w),
            Constraint::Length(1),
            Constraint::Min(20),
        ])
        .split(area);

    render_container_list_panel(frame, cols[0], app);
    render_detail_panel(frame, cols[2], app);
}

fn render_container_list_panel(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = app.theme;
    let active = app.active_panel == Panel::List;
    let border_color = if active { t.highlight } else { t.border_dim };
    let title_color = if active { t.cyan } else { t.subtle };

    let count_label = if !app.filter_query.is_empty() || app.filtering {
        format!(
            "{}/{}",
            app.filtered_containers_count(),
            app.containers.len()
        )
    } else {
        format!("{}", app.containers.len())
    };
    let title = format!(" Containers ({count_label}) ");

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
        .style(Style::default().bg(t.bg));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let show_filter = app.filtering || !app.filter_query.is_empty();
    let list_area = if show_filter && inner.height > 3 {
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(1)])
            .split(inner);

        let input_block = Block::default()
            .title(" Filter (/) · Esc clear · Enter apply ")
            .title_style(Style::default().fg(t.cyan).add_modifier(Modifier::BOLD))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(if app.filtering {
                t.highlight
            } else {
                t.border_dim
            }))
            .style(Style::default().bg(t.surface));

        let mut spans = vec![Span::styled(
            format!(" {}", app.filter_query),
            Style::default().fg(t.fg),
        )];
        if app.filtering {
            spans.push(Span::styled("▌", Style::default().fg(t.cyan)));
        }
        frame.render_widget(
            Paragraph::new(Line::from(spans)).block(input_block),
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
                    active,
                    max_w,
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
                        active,
                        max_w,
                        &t,
                    ));
                }
            }
        }
    }

    frame.render_widget(Paragraph::new(lines), list_area);
    render_vertical_scrollbar(frame, &t, area, nodes.len(), visible_h, start);
}

#[allow(clippy::too_many_arguments)]
fn render_project_header_row(
    project_name: &str,
    expanded: bool,
    total_count: usize,
    running_count: usize,
    selected: bool,
    focused: bool,
    max_width: usize,
    t: &Theme,
) -> Line<'static> {
    let row_bg = if selected {
        if focused {
            t.selection_bg
        } else {
            t.selection_dim_bg
        }
    } else {
        t.bg
    };
    let base = Style::default().bg(row_bg);

    let indicator = if selected {
        Span::styled(
            "▎",
            base.fg(if focused { t.cyan } else { t.subtle })
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(" ", base)
    };

    let toggle = Span::styled(
        if expanded { "▾ " } else { "▸ " },
        base.fg(t.box_color).add_modifier(Modifier::BOLD),
    );
    let name_style = base.fg(t.fg).add_modifier(Modifier::BOLD);
    let count_txt = if running_count > 0 {
        format!("{running_count}/{total_count} up ")
    } else {
        format!("{total_count} ")
    };
    let count_color = if running_count == total_count && total_count > 0 {
        t.success
    } else if running_count > 0 {
        t.cyan
    } else {
        t.subtle
    };

    let avail_name = max_width.saturating_sub(3 + count_txt.width() + 2).max(4);
    let display_name = truncate_display(project_name, avail_name);

    let mut spans = vec![indicator, toggle, Span::styled(display_name, name_style)];
    let used: usize = spans.iter().map(|s| s.width()).sum();
    let gap = max_width.saturating_sub(used + count_txt.width());
    if gap > 0 {
        spans.push(Span::styled(" ".repeat(gap), base));
    }
    spans.push(Span::styled(count_txt, base.fg(count_color)));
    Line::from(spans)
}

fn render_container_row(
    item: &ContainerItem,
    project_name: &str,
    is_last_in_group: bool,
    selected: bool,
    focused: bool,
    max_width: usize,
    t: &Theme,
) -> Line<'static> {
    let row_bg = if selected {
        if focused {
            t.selection_bg
        } else {
            t.selection_dim_bg
        }
    } else {
        t.bg
    };
    let base = Style::default().bg(row_bg);

    let indicator = if selected {
        Span::styled(
            "▎",
            base.fg(if focused { t.cyan } else { t.subtle })
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(" ", base)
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

    let (badge_text, badge_raw_style) = status_badge(item, max_width, t);
    let badge_text = format!("{badge_text} ");
    let badge_style = badge_raw_style.bg(row_bg);
    let badge_w = badge_text.width();

    let left_fixed = 1 + tree_branch.width() + icon_padded.width();
    let avail_for_name = max_width.saturating_sub(left_fixed + badge_w + 1).max(3);
    let name = truncate_display(&item.container.name, avail_for_name);

    let name_style = if selected {
        base.fg(t.fg).add_modifier(Modifier::BOLD)
    } else if item.container.is_running() {
        base.fg(t.fg)
    } else {
        base.fg(t.subtle)
    };

    let mut spans = vec![indicator];
    if !tree_branch.is_empty() {
        spans.push(Span::styled(tree_branch.to_string(), base.fg(t.border)));
    }
    spans.push(Span::styled(icon_padded, base));
    spans.push(Span::styled(name, name_style));

    let left_used: usize = spans.iter().map(|s| s.width()).sum();
    let gap = max_width.saturating_sub(left_used + badge_w);
    if gap > 0 {
        spans.push(Span::styled(" ".repeat(gap), base));
    }
    spans.push(Span::styled(badge_text, badge_style));

    Line::from(spans)
}

pub fn status_badge(item: &ContainerItem, max_width: usize, t: &Theme) -> (String, Style) {
    let compact = max_width < 32;
    if item.starting {
        let txt = if compact { "⏳ STR" } else { "⏳ STARTING" };
        return (txt.to_string(), t.warning());
    }

    if item.container.status == ContainerStatus::Running {
        let cpu = parse_cpu_val(&item.container.cpu);
        let mem = parse_mem_perc_val(&item.container.mem);
        if cpu >= 90.0 || mem >= 90.0 {
            return (
                if compact {
                    "🔥 CRIT"
                } else {
                    "🔥 CRITICAL"
                }
                .to_string(),
                t.error(),
            );
        }
        if cpu >= 80.0 || mem >= 80.0 {
            return (
                if compact { "⚡ LOAD" } else { "⚡ HIGH LOAD" }.to_string(),
                t.warning(),
            );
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
                let txt = if compact { "⏳ STR" } else { "⏳ STARTING" };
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
        ContainerStatus::Exited => {
            let txt = if compact { "○ STOP" } else { "○ STOPPED" };
            (txt.to_string(), t.subtle())
        }
        ContainerStatus::Created => {
            let txt = if compact { "○ NEW" } else { "○ CREATED" };
            (txt.to_string(), t.subtle())
        }
        _ => {
            let txt = if compact { "? UNK" } else { "? UNKNOWN" };
            (txt.to_string(), t.subtle())
        }
    }
}

fn build_detail_tabs_title(app: &App, active: bool) -> Line<'static> {
    let t = &app.theme;
    let in_logs = app.active_panel == Panel::Logs;
    let tabs = [
        ("Overview", "", !in_logs),
        ("Logs", "↵", in_logs),
        ("Inspect", "i", false),
        ("Env", "E", false),
        ("Metrics", "M", false),
    ];

    let mut spans = vec![Span::raw(" ")];
    for (i, (label, hint, is_cur)) in tabs.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", Style::default().fg(t.border)));
        }
        if *is_cur {
            spans.push(Span::styled(
                format!(" {label} "),
                Style::default()
                    .bg(t.surface_alt)
                    .fg(if active { t.cyan } else { t.highlight })
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            if !hint.is_empty() {
                spans.push(Span::styled(
                    format!("{hint} "),
                    Style::default().fg(t.border),
                ));
            }
            spans.push(Span::styled(
                (*label).to_string(),
                Style::default().fg(t.subtle),
            ));
        }
    }

    if in_logs {
        spans.push(Span::raw("  "));
        if app.log_follow {
            spans.push(Span::styled(" follow:ON ", t.pill_style(t.success)));
        } else {
            spans.push(Span::styled(" follow:OFF ", t.pill_style(t.subtle)));
        }
        if app.active_stream_cancel.is_some() {
            spans.push(Span::raw(" "));
            spans.push(Span::styled(" live ", t.pill_style(t.cyan)));
        }
        if app.show_timestamps {
            spans.push(Span::raw(" "));
            spans.push(Span::styled(" ts ", t.pill_style(t.accent)));
        }
        match app.log_severity_filter {
            1 => {
                spans.push(Span::raw(" "));
                spans.push(Span::styled(" INFO+ ", t.pill_style(t.cyan)));
            }
            2 => {
                spans.push(Span::raw(" "));
                spans.push(Span::styled(" WARN+ ", t.pill_style(t.warning)));
            }
            3 => {
                spans.push(Span::raw(" "));
                spans.push(Span::styled(" ERROR ", t.badge_style(t.error)));
            }
            _ => {}
        }
    }

    spans.push(Span::raw(" "));
    Line::from(spans)
}

fn render_detail_panel(frame: &mut Frame, area: Rect, app: &mut App) {
    let t = &app.theme;
    let active = app.active_panel == Panel::Logs;
    let border_color = if active { t.highlight } else { t.border_dim };

    let block = Block::default()
        .title(build_detail_tabs_title(app, active))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .padding(Padding::horizontal(1))
        .style(Style::default().bg(t.bg));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    if let Some(TreeNode::ProjectHeader {
        project_name,
        total_count,
        running_count,
        ..
    }) = app.selected_node()
    {
        render_project_stack_card(frame, inner, app, &project_name, total_count, running_count);
        return;
    }

    let Some(c) = app.selected_container().cloned() else {
        frame.render_widget(
            Paragraph::new("Select a container to inspect details and live logs.")
                .style(t.subtle()),
            inner,
        );
        return;
    };

    if app.active_panel == Panel::Logs {
        render_logs_view(frame, inner, area, app);
    } else {
        render_container_details_card(frame, inner, app, &c);
    }
}

fn render_project_stack_card(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    project_name: &str,
    total_count: usize,
    running_count: usize,
) {
    let t = &app.theme;
    let card_w = area.width as usize;
    let card_bg = Style::default().bg(t.surface);

    let status_pill = if running_count == total_count && total_count > 0 {
        Span::styled(
            format!(" ● {running_count}/{total_count} running "),
            t.pill_style(t.success),
        )
    } else if running_count > 0 {
        Span::styled(
            format!(" ● {running_count}/{total_count} running "),
            t.pill_style(t.warning),
        )
    } else {
        Span::styled(
            format!(" ○ 0/{total_count} running "),
            t.pill_style(t.subtle),
        )
    };

    let mut lines = vec![
        pad_line_to_width(
            vec![
                Span::styled(
                    format!(" {project_name} "),
                    card_bg.fg(t.fg).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  ", card_bg),
                Span::styled(" Compose Stack ", t.pill_style(t.cyan)),
                Span::styled("  ", card_bg),
                status_pill,
                Span::styled("  ", card_bg),
                Span::styled(format!(" {} ", app.engine), t.pill_style(t.subtle)),
            ],
            card_w,
            card_bg,
        ),
        Line::from(""),
        Line::from(vec![
            Span::styled("Batch Actions ", t.highlight()),
            Span::styled(
                "─".repeat(card_w.saturating_sub(14)),
                Style::default().fg(t.border_dim),
            ),
        ]),
    ];

    let batch_shortcuts = [
        ("s", "start/stop"),
        ("r", "restart"),
        ("u", "compose up"),
        ("D", "compose down"),
        ("d", "remove"),
        ("space", "toggle"),
    ];
    lines.extend(wrap_detail_shortcuts(&batch_shortcuts, card_w, t));

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(format!("Services ({total_count}) "), t.highlight()),
        Span::styled(
            "─".repeat(card_w.saturating_sub(15)),
            Style::default().fg(t.border_dim),
        ),
    ]));

    for item in &app.containers {
        if item.container.compose_project == project_name {
            let (icon, label) = container_icon_and_label(&item.container);
            let (badge_txt, badge_style) = status_badge(item, card_w, t);
            lines.push(Line::from(vec![
                Span::raw(format!(" {icon} ")),
                Span::styled(
                    format!("{:<22} ", truncate_display(&item.container.name, 22)),
                    t.value(),
                ),
                Span::styled(format!("{:<16} ", truncate_display(label, 16)), t.subtle()),
                Span::styled(badge_txt, badge_style),
            ]));
        }
    }

    frame.render_widget(Paragraph::new(lines), area);
}

fn render_logs_view(frame: &mut Frame, inner: Rect, outer_area: Rect, app: &mut App) {
    let t = app.theme;

    let show_search = app.log_searching || !app.log_search_query.is_empty();
    let logs_area = if show_search && inner.height > 3 {
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(1)])
            .split(inner);

        let counter = if app.log_match_count > 0 {
            format!(" {}/{} ", app.log_match_index, app.log_match_count)
        } else if !app.log_search_query.is_empty() {
            " 0/0 ".to_string()
        } else {
            String::new()
        };
        let regex_tag = if app.log_regex_search { " [regex]" } else { "" };
        let input_block = Block::default()
            .title(format!(
                " Search Logs{regex_tag} · n/N next/prev · Ctrl+R regex "
            ))
            .title_style(Style::default().fg(t.cyan).add_modifier(Modifier::BOLD))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(if app.log_searching {
                t.highlight
            } else {
                t.border_dim
            }))
            .style(Style::default().bg(t.surface));

        let mut spans = vec![Span::styled(
            format!(" {}", app.log_search_query),
            Style::default().fg(t.fg),
        )];
        if app.log_searching {
            spans.push(Span::styled("▌", Style::default().fg(t.cyan)));
        }
        if !counter.is_empty() {
            spans.push(Span::raw("  "));
            spans.push(Span::styled(counter, t.pill_style(t.highlight)));
        }
        frame.render_widget(
            Paragraph::new(Line::from(spans)).block(input_block),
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

    frame.render_widget(Paragraph::new(visible_lines), logs_area);
    render_vertical_scrollbar(frame, &t, outer_area, total, vh, start);
}

fn render_container_details_card(frame: &mut Frame, area: Rect, app: &App, c: &ContainerItem) {
    let t = &app.theme;
    let card_w = area.width as usize;
    let card_bg = Style::default().bg(t.surface);
    let (icon, label) = container_icon_and_label(&c.container);

    // 1) Top Summary Metadata Card on layered `surface` background (matching MonoGit Repo Card)
    let mut meta_lines: Vec<Line<'static>> = Vec::new();

    // Line 1: Container name + service type pill + status pill + uptime + engine
    let (badge_txt, badge_style) = status_badge(c, card_w, t);
    let status_fg = badge_style.fg.unwrap_or(t.fg);
    let mut line1 = vec![
        Span::styled(
            format!(" {icon} {} ", c.container.name),
            card_bg.fg(t.fg).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ", card_bg),
        Span::styled(format!(" {label} "), t.pill_style(t.cyan)),
        Span::styled(" ", card_bg),
        Span::styled(format!(" {badge_txt} "), t.pill_style(status_fg)),
    ];
    if !c.container.running_for.is_empty() {
        line1.push(Span::styled(
            format!("  {}", c.container.running_for),
            card_bg.fg(t.subtle),
        ));
    }
    meta_lines.push(pad_line_to_width(line1, card_w, card_bg));

    // Line 2: Image + short ID right-aligned
    let id_suffix = if !c.container.id.is_empty() {
        format!("  {} ", short_id(&c.container.id))
    } else {
        String::new()
    };
    let img_avail = card_w.saturating_sub(9 + id_suffix.width()).max(10);
    let mut line2 = vec![
        Span::styled(" Image  ", card_bg.fg(t.subtle)),
        Span::styled(
            truncate_display(&c.container.image, img_avail),
            card_bg.fg(t.fg),
        ),
    ];
    if !id_suffix.is_empty() {
        let used: usize = line2.iter().map(|s| s.width()).sum();
        let gap = card_w.saturating_sub(used + id_suffix.width());
        if gap > 0 {
            line2.push(Span::styled(" ".repeat(gap), card_bg));
        }
        line2.push(Span::styled(id_suffix, card_bg.fg(t.subtle)));
    }
    meta_lines.push(pad_line_to_width(line2, card_w, card_bg));

    // Line 3: Ports & clickable URL
    let (clean_ports, official_port) = format_clean_ports(&c.container.ports);
    if !clean_ports.is_empty() && clean_ports != "—" {
        let mut port_spans = vec![
            Span::styled(" Ports  ", card_bg.fg(t.subtle)),
            Span::styled(
                truncate_display(&clean_ports, card_w.saturating_sub(38).max(12)),
                card_bg.fg(t.fg),
            ),
        ];
        if !official_port.is_empty() {
            port_spans.push(Span::styled("   ", card_bg));
            port_spans.push(Span::styled(
                format!("http://localhost:{official_port}"),
                card_bg.fg(t.cyan).add_modifier(Modifier::BOLD),
            ));
            port_spans.push(Span::styled(" (o)", card_bg.fg(t.subtle)));
        }
        meta_lines.push(pad_line_to_width(port_spans, card_w, card_bg));
    }

    // Line 4 & 5: Live CPU & Memory with mini-bar + sparkline (when running)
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

        let cpu_color = if cpu_f >= 90.0 {
            t.error
        } else if cpu_f >= 80.0 {
            t.warning
        } else {
            t.cyan
        };
        let mem_color = if mem_f >= 90.0 {
            t.error
        } else if mem_f >= 80.0 {
            t.warning
        } else {
            t.highlight
        };

        let key = if !c.container.id.is_empty() {
            &c.container.id
        } else {
            &c.container.name
        };
        let (cpu_hist, mem_hist) = app.get_stats_history(key);

        let mut cpu_spans = vec![
            Span::styled(" CPU    ", card_bg.fg(t.subtle)),
            Span::styled(
                format!("{cpu_val:<8}"),
                card_bg.fg(cpu_color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ", card_bg),
        ];
        for s in render_mini_bar(cpu_f, 10, t) {
            cpu_spans.push(Span::styled(s.content, s.style.bg(t.surface)));
        }
        cpu_spans.push(Span::styled("  ", card_bg));
        for s in render_styled_sparkline(cpu_hist, 14, t) {
            cpu_spans.push(Span::styled(s.content, s.style.bg(t.surface)));
        }
        meta_lines.push(pad_line_to_width(cpu_spans, card_w, card_bg));

        let mut mem_spans = vec![
            Span::styled(" Mem    ", card_bg.fg(t.subtle)),
            Span::styled(
                format!("{mem_val:<22}"),
                card_bg.fg(mem_color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ", card_bg),
        ];
        for s in render_mini_bar(mem_f, 10, t) {
            mem_spans.push(Span::styled(s.content, s.style.bg(t.surface)));
        }
        mem_spans.push(Span::styled("  ", card_bg));
        for s in render_styled_sparkline(mem_hist, 14, t) {
            mem_spans.push(Span::styled(s.content, s.style.bg(t.surface)));
        }
        meta_lines.push(pad_line_to_width(mem_spans, card_w, card_bg));
    }

    // Optional inspect metadata strip (Networks / Env / Health)
    if let Some(details) = app.inspect_details_cache.get(&c.container.id) {
        let mut extra_spans: Vec<Span<'static>> =
            vec![Span::styled(" Meta   ", card_bg.fg(t.subtle))];
        let mut has_extra = false;
        if !details.networks.is_empty() {
            let net_str = details
                .networks
                .iter()
                .map(|n| {
                    if n.ip_address.is_empty() {
                        n.name.clone()
                    } else {
                        format!("{} ({})", n.name, n.ip_address)
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            extra_spans.push(Span::styled(
                truncate_display(&net_str, card_w.saturating_sub(32).max(12)),
                card_bg.fg(t.fg),
            ));
            has_extra = true;
        }
        if !details.env.is_empty() {
            if has_extra {
                extra_spans.push(Span::styled("  ", card_bg));
            }
            extra_spans.push(Span::styled(
                format!(" {} env ", details.env.len()),
                t.pill_style(t.accent),
            ));
            has_extra = true;
        }
        if !details.mounts.is_empty() {
            if has_extra {
                extra_spans.push(Span::styled(" ", card_bg));
            }
            extra_spans.push(Span::styled(
                format!(" {} vol ", details.mounts.len()),
                t.pill_style(t.subtle),
            ));
            has_extra = true;
        }
        if has_extra {
            meta_lines.push(pad_line_to_width(extra_spans, card_w, card_bg));
        }
    }

    let card_h = meta_lines.len() as u16;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(card_h),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(area);

    frame.render_widget(Paragraph::new(meta_lines), chunks[0]);

    // 2) Body below card: Quick Actions + Recent Logs
    let mut body_lines: Vec<Line<'static>> = Vec::new();

    body_lines.push(Line::from(vec![
        Span::styled(
            "Quick Actions ",
            Style::default()
                .fg(t.highlight)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "─".repeat(card_w.saturating_sub(14)),
            Style::default().fg(t.border_dim),
        ),
    ]));

    let mut shortcuts: Vec<(&str, &str)> = vec![("↵", "logs"), ("i", "inspect"), ("r", "restart")];
    if c.container.is_running() {
        shortcuts.extend([
            ("e", "shell"),
            ("E", "env"),
            ("M", "metrics"),
            ("H", "health"),
        ]);
        if c.container.is_redis() {
            shortcuts.push(("K", "redis"));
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
    shortcuts.push(("d", "remove"));

    body_lines.extend(wrap_detail_shortcuts(&shortcuts, card_w, t));

    // Recent Logs section
    body_lines.push(Line::from(""));
    body_lines.push(Line::from(vec![
        Span::styled(
            "Recent Logs ",
            Style::default()
                .fg(t.highlight)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Live ", t.pill_style(t.cyan)),
        Span::styled("  (↵ stream)  ", t.subtle()),
    ]));
    body_lines.push(Line::from(Span::styled(
        "─".repeat(card_w),
        Style::default().fg(t.border_dim),
    )));

    let avail_log_rows = (chunks[2].height as usize).saturating_sub(body_lines.len());
    if app.log_lines.is_empty() {
        body_lines.push(Line::from(Span::styled(
            " No recent log output. Press Enter to open live log stream.",
            t.subtle(),
        )));
    } else {
        let take_n = avail_log_rows.max(5);
        let start = app.log_lines.len().saturating_sub(take_n);
        for raw in &app.log_lines[start..] {
            body_lines.push(format_recent_log_line(raw, card_w.saturating_sub(2), t));
        }
    }

    frame.render_widget(
        Paragraph::new(body_lines).wrap(Wrap { trim: false }),
        chunks[2],
    );
}

fn wrap_detail_shortcuts(
    shortcuts: &[(&str, &str)],
    max_width: usize,
    t: &Theme,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut current_spans: Vec<Span<'static>> = Vec::new();
    let mut current_w = 0usize;

    for &(k, label) in shortcuts {
        let item_w = k.chars().count() + 2 + 1 + label.len();
        let sep_w = if current_w > 0 { 2 } else { 0 };
        if current_w > 0 && current_w + sep_w + item_w > max_width {
            lines.push(Line::from(current_spans));
            current_spans = Vec::new();
            current_w = 0;
        }
        if current_w > 0 {
            current_spans.push(Span::raw("  "));
            current_w += 2;
        }
        current_spans.push(Span::styled(format!(" {k} "), t.keycap()));
        current_spans.push(Span::styled(format!(" {label}"), Style::default().fg(t.fg)));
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
            let mut spans = vec![Span::raw(" ")];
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
        Span::raw(" "),
        Span::styled(truncate_display(trimmed, max_width), style),
    ])
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let t = &app.theme;
    let surface_style = Style::default().bg(t.surface).fg(t.fg);
    frame.render_widget(Block::default().style(surface_style), area);

    let hints: Vec<(&str, &str)> = if app.filtering {
        vec![("esc", "clear"), ("↵", "apply"), ("jk", "nav")]
    } else if app.log_searching {
        vec![
            ("esc", "clear"),
            ("↵", "done"),
            ("n/N", "match"),
            ("ctrl+r", "regex"),
        ]
    } else if app.active_panel == Panel::Logs {
        vec![
            ("jk", "scroll"),
            (
                "f",
                if app.log_follow {
                    "follow:ON"
                } else {
                    "follow:OFF"
                },
            ),
            ("t", "time"),
            ("!", "level"),
            ("/", "search"),
            ("c", "clear"),
            ("s", "export"),
            ("esc", "back"),
        ]
    } else if matches!(app.selected_node(), Some(TreeNode::ProjectHeader { .. })) {
        vec![
            ("jk", "nav"),
            ("space", "toggle"),
            ("s", "start/stop"),
            ("r", "restart"),
            ("u", "up"),
            ("D", "down"),
            ("d", "remove"),
            ("S", "settings"),
        ]
    } else {
        vec![
            ("jk", "nav"),
            ("↵", "logs"),
            ("s", "start/stop"),
            ("r", "restart"),
            ("e", "shell"),
            ("i", "inspect"),
            ("E", "env"),
            ("M", "metrics"),
            ("S", "settings"),
            ("/", "filter"),
        ]
    };

    let right_spans = vec![
        Span::styled(" ? ", t.footer_key()),
        Span::styled(" help ", Style::default().bg(t.surface).fg(t.fg)),
        Span::styled(
            format!("· MonoBox v{VERSION} "),
            Style::default().bg(t.surface).fg(t.subtle),
        ),
    ];
    let right_len: usize = right_spans.iter().map(|s| s.width()).sum();
    let right_w = (right_len as u16).min(area.width.saturating_sub(10));
    let avail_left = area.width.saturating_sub(right_w + 1) as usize;

    let mut left_spans = vec![Span::styled(" ", surface_style)];
    let mut used = 1usize;
    for (idx, (k, desc)) in hints.iter().enumerate() {
        let sep_w = if idx > 0 { 2 } else { 0 };
        let item_w = sep_w + k.chars().count() + 2 + 1 + desc.chars().count();
        if used + item_w > avail_left {
            break;
        }
        if idx > 0 {
            left_spans.push(Span::styled("  ", surface_style));
        }
        left_spans.push(Span::styled(format!(" {k} "), t.footer_key()));
        left_spans.push(Span::styled(format!(" {desc}"), t.footer_action()));
        used += item_w;
    }

    let layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(10), Constraint::Length(right_w)])
        .split(area);

    frame.render_widget(Paragraph::new(Line::from(left_spans)), layout[0]);
    frame.render_widget(
        Paragraph::new(Line::from(right_spans)).alignment(Alignment::Right),
        layout[1],
    );
}

pub fn panel_block<'a>(title: &'a str, active: bool, accent: Color, t: &Theme) -> Block<'a> {
    let border_color = if active { accent } else { t.border_dim };
    let title_style = if active {
        Style::default().fg(accent).add_modifier(Modifier::BOLD)
    } else {
        t.subtle()
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(t.bg))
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
    _active: bool,
    t: &Theme,
) {
    let vh = area.height as usize;
    frame.render_widget(Paragraph::new(lines), area);
    render_vertical_scrollbar(frame, t, area, total_lines, vh, scroll);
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
