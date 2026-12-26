use std::sync::OnceLock;

use ratatui::style::Style;
use ratatui::text::Span;
use regex::Regex;

use super::theme::Theme;

const SPARKLINE_BLOCKS: &[char] = &[' ', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

pub fn render_styled_sparkline(values: &[f64], width: usize, theme: &Theme) -> Vec<Span<'static>> {
    let width = if width == 0 { 14 } else { width };
    let data = if values.len() > width {
        &values[values.len() - width..]
    } else {
        values
    };

    let offset = width - data.len();
    let mut max_val: f64 = 100.0;
    for &v in data {
        if v > max_val {
            max_val = v;
        }
    }

    let mut spans = Vec::with_capacity(width);
    if offset > 0 {
        spans.push(Span::styled("░".repeat(offset), theme.border()));
    }

    for &v in data {
        let ratio = if max_val <= 100.0 && v <= 100.0 {
            v / 100.0
        } else {
            v / max_val
        }
        .clamp(0.0, 1.0);

        let idx = ((ratio * (SPARKLINE_BLOCKS.len() - 1) as f64) as usize)
            .min(SPARKLINE_BLOCKS.len() - 1);
        let ch = SPARKLINE_BLOCKS[idx].to_string();

        let style = if v >= 90.0 {
            Style::default().fg(theme.error)
        } else if v >= 75.0 {
            Style::default().fg(theme.warning)
        } else if v >= 40.0 {
            Style::default().fg(theme.cyan)
        } else if v <= 0.0 {
            theme.border()
        } else {
            Style::default().fg(theme.success)
        };
        spans.push(Span::styled(ch, style));
    }

    spans
}

pub fn render_mini_bar(percent: f64, width: usize, theme: &Theme) -> Vec<Span<'static>> {
    let width = if width == 0 { 10 } else { width };
    let percent = percent.max(0.0);
    let ratio = (percent / 100.0).min(1.0);
    let mut filled = (width as f64 * ratio) as usize;
    if filled == 0 && percent > 0.0 {
        filled = 1;
    }
    let empty = width.saturating_sub(filled);

    let fill_style = if percent >= 90.0 {
        Style::default().fg(theme.error)
    } else if percent >= 80.0 {
        Style::default().fg(theme.warning)
    } else if percent >= 50.0 {
        Style::default().fg(theme.cyan)
    } else {
        Style::default().fg(theme.success)
    };

    vec![
        Span::styled("■".repeat(filled), fill_style),
        Span::styled("▱".repeat(empty), theme.border()),
    ]
}

pub fn parse_percent(s: &str) -> Option<f64> {
    static PERCENT_RE: OnceLock<Regex> = OnceLock::new();
    let re = PERCENT_RE.get_or_init(|| Regex::new(r"([0-9]+(?:\.[0-9]+)?)\s*%").unwrap());
    let caps = re.captures(s)?;
    caps.get(1)?.as_str().parse::<f64>().ok()
}
