use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy)]
pub struct ThemeSpec {
    pub name: &'static str,
    pub bg: &'static str,
    pub fg: &'static str,
    pub highlight: &'static str,
    pub selected: &'static str,
    pub accent: &'static str,
    pub success: &'static str,
    pub error: &'static str,
    pub warning: &'static str,
    pub subtle: &'static str,
    pub border: &'static str,
    pub cyan: &'static str,
    pub orange: &'static str,
    pub indigo: &'static str,
    pub rose: &'static str,
    pub emerald: &'static str,
    pub amber: &'static str,
    pub mono: &'static str,
    pub box_color: &'static str,
}

pub const THEMES: &[ThemeSpec] = &[
    ThemeSpec {
        name: "Tokyo Night",
        bg: "#1a1b26",
        fg: "#c0caf5",
        highlight: "#7aa2f7",
        selected: "#364a82",
        accent: "#bb9af7",
        success: "#9ece6a",
        error: "#f7768e",
        warning: "#e0af68",
        subtle: "#565f89",
        border: "#414868",
        cyan: "#7dcfff",
        orange: "#ff9e64",
        indigo: "#6366f1",
        rose: "#fb7185",
        emerald: "#34d399",
        amber: "#fbbf24",
        mono: "#e2e8f0",
        box_color: "#b8ff3d",
    },
    ThemeSpec {
        name: "Catppuccin Mocha",
        bg: "#1e1e2e",
        fg: "#cdd6f4",
        highlight: "#89b4fa",
        selected: "#45475a",
        accent: "#cba6f7",
        success: "#a6e3a1",
        error: "#f38ba8",
        warning: "#f9e2af",
        subtle: "#6c7086",
        border: "#45475a",
        cyan: "#89dceb",
        orange: "#fab387",
        indigo: "#b4befe",
        rose: "#f38ba8",
        emerald: "#a6e3a1",
        amber: "#f9e2af",
        mono: "#cdd6f4",
        box_color: "#a6e3a1",
    },
    ThemeSpec {
        name: "Rose Pine",
        bg: "#191724",
        fg: "#e0def4",
        highlight: "#9ccfd8",
        selected: "#26233a",
        accent: "#c4a7e7",
        success: "#31748f",
        error: "#eb6f92",
        warning: "#f6c177",
        subtle: "#6e6a86",
        border: "#403d52",
        cyan: "#9ccfd8",
        orange: "#ebbcba",
        indigo: "#c4a7e7",
        rose: "#eb6f92",
        emerald: "#9ccfd8",
        amber: "#f6c177",
        mono: "#e0def4",
        box_color: "#9ccfd8",
    },
    ThemeSpec {
        name: "Dracula",
        bg: "#282a36",
        fg: "#f8f8f2",
        highlight: "#bd93f9",
        selected: "#44475a",
        accent: "#ff79c6",
        success: "#50fa7b",
        error: "#ff5555",
        warning: "#f1fa8c",
        subtle: "#6272a4",
        border: "#44475a",
        cyan: "#8be9fd",
        orange: "#ffb86c",
        indigo: "#6272a4",
        rose: "#ff79c6",
        emerald: "#50fa7b",
        amber: "#f1fa8c",
        mono: "#f8f8f2",
        box_color: "#50fa7b",
    },
    ThemeSpec {
        name: "Nord",
        bg: "#2e3440",
        fg: "#d8dee9",
        highlight: "#88c0d0",
        selected: "#434c5e",
        accent: "#b48ead",
        success: "#a3be8c",
        error: "#bf616a",
        warning: "#ebcb8b",
        subtle: "#7b88a1",
        border: "#434c5e",
        cyan: "#8fbcbb",
        orange: "#d08770",
        indigo: "#5e81ac",
        rose: "#b48ead",
        emerald: "#a3be8c",
        amber: "#ebcb8b",
        mono: "#e5e9f0",
        box_color: "#8fbcbb",
    },
    ThemeSpec {
        name: "Gruvbox",
        bg: "#282828",
        fg: "#ebdbb2",
        highlight: "#fe8019",
        selected: "#504945",
        accent: "#b8bb26",
        success: "#b8bb26",
        error: "#fb4934",
        warning: "#fabd2f",
        subtle: "#928374",
        border: "#504945",
        cyan: "#8ec07c",
        orange: "#fe8019",
        indigo: "#83a598",
        rose: "#d3869b",
        emerald: "#b8bb26",
        amber: "#fabd2f",
        mono: "#ebdbb2",
        box_color: "#b8bb26",
    },
    ThemeSpec {
        name: "Monokai",
        bg: "#272822",
        fg: "#f8f8f2",
        highlight: "#a6e22e",
        selected: "#49483e",
        accent: "#f92672",
        success: "#a6e22e",
        error: "#f92672",
        warning: "#e6db74",
        subtle: "#75715e",
        border: "#49483e",
        cyan: "#66d9ef",
        orange: "#fd971f",
        indigo: "#ae81ff",
        rose: "#f92672",
        emerald: "#a6e22e",
        amber: "#e6db74",
        mono: "#f8f8f2",
        box_color: "#a6e22e",
    },
    ThemeSpec {
        name: "One Dark",
        bg: "#282c34",
        fg: "#abb2bf",
        highlight: "#61afef",
        selected: "#3e4452",
        accent: "#c678dd",
        success: "#98c379",
        error: "#e06c75",
        warning: "#d19a66",
        subtle: "#5c6370",
        border: "#3e4452",
        cyan: "#56b6c2",
        orange: "#d19a66",
        indigo: "#61afef",
        rose: "#c678dd",
        emerald: "#98c379",
        amber: "#e2c08d",
        mono: "#abb2bf",
        box_color: "#98c379",
    },
];

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub fg: Color,
    pub highlight: Color,
    pub selected: Color,
    pub accent: Color,
    pub success: Color,
    pub error: Color,
    pub warning: Color,
    pub subtle: Color,
    pub border: Color,
    pub cyan: Color,
    pub orange: Color,
    pub indigo: Color,
    pub rose: Color,
    pub emerald: Color,
    pub amber: Color,
    pub mono: Color,
    pub box_color: Color,

    // Layered surface & interactive state tokens (matching MonoGit design system)
    pub surface: Color,
    pub surface_alt: Color,
    pub selection_bg: Color,
    pub selection_dim_bg: Color,
    pub border_dim: Color,
}

impl Theme {
    pub fn by_name(name: &str) -> Self {
        let spec = THEMES
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
            .copied()
            .unwrap_or(THEMES[0]);
        Self::from_spec(spec)
    }

    pub fn from_spec(spec: ThemeSpec) -> Self {
        Self {
            name: spec.name,
            bg: hex_color(spec.bg),
            fg: hex_color(spec.fg),
            highlight: hex_color(spec.highlight),
            selected: hex_color(spec.selected),
            accent: hex_color(spec.accent),
            success: hex_color(spec.success),
            error: hex_color(spec.error),
            warning: hex_color(spec.warning),
            subtle: hex_color(spec.subtle),
            border: hex_color(spec.border),
            cyan: hex_color(spec.cyan),
            orange: hex_color(spec.orange),
            indigo: hex_color(spec.indigo),
            rose: hex_color(spec.rose),
            emerald: hex_color(spec.emerald),
            amber: hex_color(spec.amber),
            mono: hex_color(spec.mono),
            box_color: hex_color(spec.box_color),
            surface: blend_color(spec.bg, spec.border, 0.28),
            surface_alt: blend_color(spec.bg, spec.border, 0.52),
            selection_bg: blend_color(spec.bg, spec.selected, 0.76),
            selection_dim_bg: blend_color(spec.bg, spec.border, 0.42),
            border_dim: blend_color(spec.bg, spec.border, 0.90),
        }
    }

    pub fn brand_mono(&self) -> Style {
        Style::default().fg(self.mono).add_modifier(Modifier::BOLD)
    }

    pub fn brand_box(&self) -> Style {
        Style::default()
            .fg(self.box_color)
            .add_modifier(Modifier::BOLD)
    }

    pub fn brand_title(&self) -> Style {
        Style::default().fg(self.fg).add_modifier(Modifier::BOLD)
    }

    pub fn footer_key(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .bg(self.surface_alt)
            .add_modifier(Modifier::BOLD)
    }

    pub fn footer_action(&self) -> Style {
        Style::default().fg(self.fg).bg(self.surface)
    }

    pub fn keycap(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .bg(self.surface_alt)
            .add_modifier(Modifier::BOLD)
    }

    pub fn pill_style(&self, fg: Color) -> Style {
        Style::default()
            .fg(fg)
            .bg(self.surface_alt)
            .add_modifier(Modifier::BOLD)
    }

    pub fn badge_style(&self, bg: Color) -> Style {
        Style::default()
            .fg(self.bg)
            .bg(bg)
            .add_modifier(Modifier::BOLD)
    }

    pub fn row_selected_style(&self, focused: bool) -> Style {
        Style::default()
            .bg(if focused {
                self.selection_bg
            } else {
                self.selection_dim_bg
            })
            .fg(self.fg)
            .add_modifier(Modifier::BOLD)
    }

    pub fn label(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn selected_item(&self) -> Style {
        Style::default().fg(self.fg).add_modifier(Modifier::BOLD)
    }

    pub fn normal_item(&self) -> Style {
        Style::default().fg(self.fg)
    }

    pub fn pointer(&self) -> Style {
        Style::default().fg(self.cyan).add_modifier(Modifier::BOLD)
    }

    pub fn running(&self) -> Style {
        Style::default()
            .fg(self.success)
            .add_modifier(Modifier::BOLD)
    }

    pub fn stopped(&self) -> Style {
        Style::default().fg(self.subtle)
    }

    pub fn error(&self) -> Style {
        Style::default().fg(self.error).add_modifier(Modifier::BOLD)
    }

    pub fn success(&self) -> Style {
        Style::default()
            .fg(self.success)
            .add_modifier(Modifier::BOLD)
    }

    pub fn warning(&self) -> Style {
        Style::default()
            .fg(self.warning)
            .add_modifier(Modifier::BOLD)
    }

    pub fn subtle(&self) -> Style {
        Style::default().fg(self.subtle)
    }

    pub fn spinner(&self) -> Style {
        Style::default().fg(self.cyan)
    }

    pub fn value(&self) -> Style {
        Style::default().fg(self.fg)
    }

    pub fn highlight(&self) -> Style {
        Style::default()
            .fg(self.highlight)
            .add_modifier(Modifier::BOLD)
    }

    pub fn cursor(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn cyan_bold(&self) -> Style {
        Style::default().fg(self.cyan).add_modifier(Modifier::BOLD)
    }

    pub fn cyan(&self) -> Style {
        Style::default().fg(self.cyan)
    }

    pub fn border(&self) -> Style {
        Style::default().fg(self.border)
    }

    pub fn log_match(&self) -> Style {
        Style::default()
            .bg(self.warning)
            .fg(self.bg)
            .add_modifier(Modifier::BOLD)
    }

    pub fn log_err_keyword(&self) -> Style {
        Style::default().fg(self.error).add_modifier(Modifier::BOLD)
    }

    pub fn log_warn_keyword(&self) -> Style {
        Style::default()
            .fg(self.warning)
            .add_modifier(Modifier::BOLD)
    }
}

pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return None;
    }
    let val = u32::from_str_radix(clean, 16).ok()?;
    Some((
        ((val >> 16) & 0xff) as u8,
        ((val >> 8) & 0xff) as u8,
        (val & 0xff) as u8,
    ))
}

pub fn hex_color(hex: &str) -> Color {
    match parse_hex_rgb(hex) {
        Some((r, g, b)) => Color::Rgb(r, g, b),
        None => Color::Reset,
    }
}

pub fn blend_color(base_hex: &str, tint_hex: &str, alpha: f64) -> Color {
    let (Some((br, bg, bb)), Some((tr, tg, tb))) =
        (parse_hex_rgb(base_hex), parse_hex_rgb(tint_hex))
    else {
        return hex_color(base_hex);
    };
    let mix = |a: u8, b: u8| -> u8 {
        let v = (f64::from(a) * (1.0 - alpha) + f64::from(b) * alpha + 0.5).floor();
        v.clamp(0.0, 255.0) as u8
    };
    Color::Rgb(mix(br, tr), mix(bg, tg), mix(bb, tb))
}
