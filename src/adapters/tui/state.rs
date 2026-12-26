use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use regex::Regex;
use tokio::sync::mpsc;

use crate::domain::{
    Container, ContainerInspectDetails, ContainerProvider, ContainerStats, ContainerStatus, Engine,
    LogStreamHandle,
};
use crate::pkg::config::Config;
use crate::pkg::ui::sparkline::parse_percent;
use crate::pkg::ui::theme::{THEMES, Theme};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const MIN_TERMINAL_WIDTH: u16 = 40;
pub const MIN_TERMINAL_HEIGHT: u16 = 10;

pub const DEFAULT_LOG_TAIL_LINES: usize = 100;
pub const DEFAULT_LOG_LINE_LIMIT: usize = 100;
pub const DEFAULT_REFRESH_INTERVAL: Duration = Duration::from_secs(5);

pub const STATUS_CLEAR_DURATION: Duration = Duration::from_secs(3);
pub const SPLASH_MIN_DURATION: Duration = Duration::from_millis(650);
pub const SPLASH_TICK_INTERVAL: Duration = Duration::from_millis(90);
pub const WHEEL_DEBOUNCE: Duration = Duration::from_millis(90);

pub const DEFAULT_RATIO: f64 = 0.40;
pub const MIN_LEFT_PANEL_RATIO: f64 = 0.20;
pub const MAX_LEFT_PANEL_RATIO: f64 = 0.80;
pub const RESIZE_STEP: f64 = 0.05;
pub const MAX_STATS_HISTORY_LEN: usize = 20;

pub const SPINNER_FRAMES: &[&str] = &["⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"];
pub const SPLASH_SCAN_FRAMES: &[&str] = &[
    "⠋ scanning",
    "⠙ scanning",
    "⠹ scanning",
    "⠸ scanning",
    "⠼ scanning",
    "⠴ scanning",
    "⠦ scanning",
    "⠧ scanning",
    "⠇ scanning",
    "⠏ scanning",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    List,
    Logs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeNode {
    ProjectHeader {
        project_name: String,
        expanded: bool,
        total_count: usize,
        running_count: usize,
    },
    ContainerItem {
        project_name: String,
        container_idx: usize,
        is_last_in_group: bool,
    },
}

#[derive(Debug, Clone)]
pub struct ContainerItem {
    pub container: Container,
    pub loading: bool,
    pub starting: bool,
}

#[derive(Debug, Clone, Default)]
pub struct StatsHistory {
    pub cpu: Vec<f64>,
    pub mem: Vec<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectPurpose {
    Modal,
    Background,
    Env,
    Health,
}

pub enum AppEvent {
    ContainersLoaded(Result<Vec<Container>, String>),
    StatsLoaded(Result<HashMap<String, ContainerStats>, String>),
    EngineDetected {
        provider: Arc<dyn ContainerProvider>,
        engine: String,
    },
    ContainerActionDone {
        id: String,
        action: String,
        result: Result<(), String>,
    },
    BatchActionDone {
        project_name: String,
        action: String,
        count: usize,
        success: usize,
        err: Option<String>,
    },
    LogsCleared {
        container_id: String,
        result: Result<(), String>,
    },
    LogStreamOpened {
        container_id: String,
        stream_id: u64,
        handle: LogStreamHandle,
    },
    LogLine {
        container_id: String,
        stream_id: u64,
        line: String,
    },
    LogStreamDone {
        container_id: String,
        stream_id: u64,
    },
    InspectDone {
        container_id: String,
        purpose: InspectPurpose,
        result: Result<String, String>,
    },
    LogsExported {
        filename: String,
        lines: usize,
        result: Result<(), String>,
    },
    PruneDone(Result<String, String>),
    ComposeActionDone {
        project: String,
        action: String,
        result: Result<(), String>,
    },
    RedisKeysLoaded {
        container_id: String,
        result: Result<Vec<String>, String>,
    },
    RedisKeyDeleted {
        container_id: String,
        key: String,
        result: Result<(), String>,
    },
    RedisFlushDone {
        container_id: String,
        result: Result<(), String>,
    },
    ClearStatus(u64),
    ActionRefresh,
}

pub struct ExecShellRequest {
    pub binary: String,
    pub args: Vec<String>,
}

pub struct App {
    pub provider: Option<Arc<dyn ContainerProvider>>,
    pub engine: String,
    pub tx: mpsc::UnboundedSender<AppEvent>,

    pub cfg: Config,
    pub theme: Theme,
    pub log_line_limit: usize,
    pub refresh_interval: Duration,

    pub containers: Vec<ContainerItem>,
    pub expanded_projects: HashMap<String, bool>,
    pub stats_history: HashMap<String, StatsHistory>,
    pub cursor: usize,
    pub list_scroll: usize,
    pub active_panel: Panel,

    pub filtering: bool,
    pub filter_query: String,

    pub log_lines: Vec<String>,
    pub log_follow: bool,
    pub log_container_id: String,
    pub log_stream_id: u64,
    pub active_stream_cancel: Option<tokio::sync::oneshot::Sender<()>>,
    pub log_scroll: usize,
    pub log_view_height: usize,

    pub log_searching: bool,
    pub log_search_query: String,
    pub show_timestamps: bool,

    pub confirm_clear_logs: bool,
    pub confirm_remove: bool,
    pub confirm_batch_action: Option<String>,
    pub batch_project_name: String,

    pub show_inspect: bool,
    pub inspect_raw_mode: bool,
    pub inspect_content: String,
    pub inspect_scroll: usize,

    pub show_help: bool,
    pub help_search_query: String,
    pub help_scroll: usize,

    pub show_env_modal: bool,
    pub env_mask_secrets: bool,
    pub env_scroll: usize,

    pub show_health_modal: bool,
    pub health_scroll: usize,

    pub show_graph_modal: bool,
    pub graph_scroll: usize,

    pub show_theme_menu: bool,
    pub theme_cursor: usize,
    pub initial_theme: String,

    pub show_prune_modal: bool,
    pub prune_all: bool,

    pub show_settings_modal: bool,
    pub settings_cursor: usize,
    pub settings_editing: bool,
    pub settings_input: String,

    pub show_redis_modal: bool,
    pub redis_loading: bool,
    pub redis_container_id: String,
    pub redis_keys: Vec<String>,
    pub redis_cursor: usize,
    pub redis_filtering: bool,
    pub redis_filter_query: String,
    pub confirm_redis_delete: bool,
    pub confirm_redis_flush: bool,
    pub redis_key_to_delete: String,
    pub redis_error: String,

    pub log_severity_filter: usize, // 0: ALL, 1: INFO+, 2: WARN+, 3: ERROR
    pub log_match_count: usize,
    pub log_match_index: usize,
    pub log_match_line_indices: Vec<usize>,

    pub log_regex_search: bool,
    pub log_compiled_regex: Option<Regex>,
    pub log_regex_error: String,

    pub confirm_port_conflict: bool,
    pub conflicting_container: String,
    pub conflicting_port: String,
    pub pending_start_target: String,

    pub inspect_details_cache: HashMap<String, ContainerInspectDetails>,
    pub inspect_fetching: HashSet<String>,
    pub log_cleared_view: HashSet<String>,

    pub width: u16,
    pub height: u16,
    pub left_panel_ratio: f64,

    pub show_splash: bool,
    pub splash_ready: bool,
    pub splash_started_at: Instant,
    pub splash_frame: usize,

    pub status_msg: String,
    pub status_msg_id: u64,

    pub loading: bool,
    pub quitting: bool,
    pub pending_exec: Option<ExecShellRequest>,

    pub last_wheel_time: Option<Instant>,
}

impl App {
    pub fn new(
        provider: Option<Arc<dyn ContainerProvider>>,
        engine: String,
        cfg: Config,
        tx: mpsc::UnboundedSender<AppEvent>,
    ) -> Self {
        let cfg = cfg.normalized();
        let theme = Theme::by_name(&cfg.theme);
        let refresh_interval = Duration::from_secs(cfg.metrics_interval.max(1));
        let log_line_limit = cfg.log_line_limit.max(10);
        let show_timestamps = cfg.show_timestamps;
        let initial_theme = cfg.theme.clone();

        Self {
            provider,
            engine,
            tx,
            cfg,
            theme,
            log_line_limit,
            refresh_interval,
            containers: Vec::new(),
            expanded_projects: HashMap::new(),
            stats_history: HashMap::new(),
            cursor: 0,
            list_scroll: 0,
            active_panel: Panel::List,
            filtering: false,
            filter_query: String::new(),
            log_lines: Vec::new(),
            log_follow: true,
            log_container_id: String::new(),
            log_stream_id: 0,
            active_stream_cancel: None,
            log_scroll: 0,
            log_view_height: 20,
            log_searching: false,
            log_search_query: String::new(),
            show_timestamps,
            confirm_clear_logs: false,
            confirm_remove: false,
            confirm_batch_action: None,
            batch_project_name: String::new(),
            show_inspect: false,
            inspect_raw_mode: false,
            inspect_content: String::new(),
            inspect_scroll: 0,
            show_help: false,
            help_search_query: String::new(),
            help_scroll: 0,
            show_env_modal: false,
            env_mask_secrets: true,
            env_scroll: 0,
            show_health_modal: false,
            health_scroll: 0,
            show_graph_modal: false,
            graph_scroll: 0,
            show_theme_menu: false,
            theme_cursor: 0,
            initial_theme,
            show_prune_modal: false,
            prune_all: false,
            show_settings_modal: false,
            settings_cursor: 0,
            settings_editing: false,
            settings_input: String::new(),
            show_redis_modal: false,
            redis_loading: false,
            redis_container_id: String::new(),
            redis_keys: Vec::new(),
            redis_cursor: 0,
            redis_filtering: false,
            redis_filter_query: String::new(),
            confirm_redis_delete: false,
            confirm_redis_flush: false,
            redis_key_to_delete: String::new(),
            redis_error: String::new(),
            log_severity_filter: 0,
            log_match_count: 0,
            log_match_index: 0,
            log_match_line_indices: Vec::new(),
            log_regex_search: false,
            log_compiled_regex: None,
            log_regex_error: String::new(),
            confirm_port_conflict: false,
            conflicting_container: String::new(),
            conflicting_port: String::new(),
            pending_start_target: String::new(),
            inspect_details_cache: HashMap::new(),
            inspect_fetching: HashSet::new(),
            log_cleared_view: HashSet::new(),
            width: 120,
            height: 36,
            left_panel_ratio: DEFAULT_RATIO,
            show_splash: true,
            splash_ready: false,
            splash_started_at: Instant::now(),
            splash_frame: 0,
            status_msg: String::new(),
            status_msg_id: 0,
            loading: true,
            quitting: false,
            pending_exec: None,
            last_wheel_time: None,
        }
    }

    pub fn maybe_hide_splash(&mut self) {
        if self.show_splash
            && self.splash_ready
            && self.splash_started_at.elapsed() >= SPLASH_MIN_DURATION
        {
            self.show_splash = false;
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        if msg == self.status_msg {
            return;
        }
        self.status_msg = msg;
        if !self.status_msg.is_empty() {
            self.status_msg_id = self.status_msg_id.wrapping_add(1);
            let id = self.status_msg_id;
            let tx = self.tx.clone();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    tokio::time::sleep(STATUS_CLEAR_DURATION).await;
                    let _ = tx.send(AppEvent::ClearStatus(id));
                });
            }
        }
    }

    pub fn spinner_frame(&self) -> &'static str {
        SPINNER_FRAMES[self.splash_frame % SPINNER_FRAMES.len()]
    }

    pub fn splash_scan_frame(&self) -> &'static str {
        SPLASH_SCAN_FRAMES[self.splash_frame % SPLASH_SCAN_FRAMES.len()]
    }

    pub fn left_panel_width(&self) -> u16 {
        let w = (f64::from(self.width) * self.left_panel_ratio) as u16;
        w.max(20).min(self.width.saturating_sub(20).max(20))
    }

    pub fn list_inner_height(&self) -> usize {
        let body_h = self.height.saturating_sub(3).max(5);
        let mut inner = body_h.saturating_sub(2) as usize;
        if self.filtering || !self.filter_query.is_empty() {
            inner = inner.saturating_sub(1);
        }
        inner.max(1)
    }

    pub fn ensure_cursor_visible(&mut self) {
        let nodes_len = self.visible_tree_nodes().len();
        if nodes_len == 0 {
            self.cursor = 0;
            self.list_scroll = 0;
            return;
        }
        if self.cursor >= nodes_len {
            self.cursor = nodes_len - 1;
        }
        let vh = self.list_inner_height();
        if self.cursor < self.list_scroll {
            self.list_scroll = self.cursor;
        } else if self.cursor >= self.list_scroll + vh {
            self.list_scroll = self.cursor + 1 - vh;
        }
    }

    pub fn is_project_expanded(&self, proj: &str) -> bool {
        *self.expanded_projects.get(proj).unwrap_or(&true)
    }

    pub fn toggle_project_expanded(&mut self, proj: &str) {
        let next = !self.is_project_expanded(proj);
        self.expanded_projects.insert(proj.to_string(), next);
    }

    pub fn filtered_containers_count(&self) -> usize {
        let q = self.filter_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.containers.len();
        }
        self.containers
            .iter()
            .filter(|c| matches_container(&c.container, &q))
            .count()
    }

    pub fn visible_tree_nodes(&self) -> Vec<TreeNode> {
        let q = self.filter_query.trim().to_ascii_lowercase();
        if self.containers.is_empty() {
            return Vec::new();
        }

        let mut project_containers: HashMap<String, Vec<usize>> = HashMap::new();
        let mut project_order: Vec<String> = Vec::new();
        let mut standalone: Vec<usize> = Vec::new();

        for (i, item) in self.containers.iter().enumerate() {
            if !q.is_empty() && !matches_container(&item.container, &q) {
                continue;
            }
            if !item.container.compose_project.is_empty() {
                let proj = item.container.compose_project.clone();
                if !project_containers.contains_key(&proj) {
                    project_order.push(proj.clone());
                }
                project_containers.entry(proj).or_default().push(i);
            } else {
                standalone.push(i);
            }
        }

        if project_containers.is_empty() && standalone.is_empty() {
            return Vec::new();
        }

        project_order.sort();

        let mut nodes = Vec::new();
        for proj in project_order {
            let indices = &project_containers[&proj];
            let running_count = indices
                .iter()
                .filter(|&&idx| self.containers[idx].container.is_running())
                .count();
            let expanded = if !q.is_empty() {
                true
            } else {
                self.is_project_expanded(&proj)
            };

            nodes.push(TreeNode::ProjectHeader {
                project_name: proj.clone(),
                expanded,
                total_count: indices.len(),
                running_count,
            });

            if expanded {
                for (pos, &idx) in indices.iter().enumerate() {
                    nodes.push(TreeNode::ContainerItem {
                        project_name: proj.clone(),
                        container_idx: idx,
                        is_last_in_group: pos + 1 == indices.len(),
                    });
                }
            }
        }

        for idx in standalone {
            nodes.push(TreeNode::ContainerItem {
                project_name: String::new(),
                container_idx: idx,
                is_last_in_group: false,
            });
        }

        nodes
    }

    pub fn selected_node(&self) -> Option<TreeNode> {
        let nodes = self.visible_tree_nodes();
        nodes.get(self.cursor).cloned()
    }

    pub fn selected_container(&self) -> Option<&ContainerItem> {
        match self.selected_node()? {
            TreeNode::ContainerItem { container_idx, .. } => self.containers.get(container_idx),
            TreeNode::ProjectHeader { .. } => None,
        }
    }

    pub fn container_by_id(&self, id: &str) -> Option<&ContainerItem> {
        self.containers.iter().find(|c| c.container.id == id)
    }

    pub fn cancel_stream(&mut self) {
        self.log_stream_id = self.log_stream_id.wrapping_add(1);
        if let Some(tx) = self.active_stream_cancel.take() {
            let _ = tx.send(());
        }
    }

    pub fn append_log_line(&mut self, line: String) {
        let limit = self.log_line_limit.max(10);
        self.log_lines.push(line);
        if self.log_lines.len() > limit {
            let drain = self.log_lines.len() - limit;
            self.log_lines.drain(0..drain);
        }
    }

    pub fn recompile_log_regex(&mut self) {
        let q = self.log_search_query.trim();
        if q.is_empty() || !self.log_regex_search {
            self.log_compiled_regex = None;
            self.log_regex_error.clear();
            return;
        }
        match Regex::new(&format!("(?i){q}")) {
            Ok(re) => {
                self.log_compiled_regex = Some(re);
                self.log_regex_error.clear();
            }
            Err(e) => {
                self.log_compiled_regex = None;
                self.log_regex_error = e.to_string();
            }
        }
    }

    pub fn filtered_log_lines(&self) -> Vec<&str> {
        let q = self.log_search_query.trim();
        let q_lower = q.to_ascii_lowercase();
        let mut out = Vec::new();
        for line in &self.log_lines {
            if !match_severity(line, self.log_severity_filter) {
                continue;
            }
            if !q.is_empty() {
                if self.log_regex_search {
                    if let Some(ref re) = self.log_compiled_regex {
                        if !re.is_match(line) {
                            continue;
                        }
                    } else {
                        continue;
                    }
                } else if !line.to_ascii_lowercase().contains(&q_lower) {
                    continue;
                }
            }
            out.push(line.as_str());
        }
        out
    }

    pub fn recompute_log_matches(&mut self) {
        let q = self.log_search_query.trim();
        let q_lower = q.to_ascii_lowercase();
        let mut match_indices = Vec::new();
        let mut visible_idx = 0usize;

        for line in &self.log_lines {
            if !match_severity(line, self.log_severity_filter) {
                continue;
            }
            if !q.is_empty() {
                if self.log_regex_search {
                    if let Some(ref re) = self.log_compiled_regex {
                        if !re.is_match(line) {
                            continue;
                        }
                        match_indices.push(visible_idx);
                    } else {
                        continue;
                    }
                } else {
                    if !line.to_ascii_lowercase().contains(&q_lower) {
                        continue;
                    }
                    match_indices.push(visible_idx);
                }
            }
            visible_idx += 1;
        }

        self.log_match_count = match_indices.len();
        self.log_match_line_indices = match_indices;
        if self.log_match_count > 0 {
            if self.log_match_index == 0 || self.log_match_index > self.log_match_count {
                self.log_match_index = 1;
            }
        } else {
            self.log_match_index = 0;
        }

        if self.log_follow {
            self.scroll_logs_to_bottom();
        }
    }

    pub fn scroll_logs_to_bottom(&mut self) {
        let total = self.filtered_log_lines().len();
        let vh = self.log_view_height.max(1);
        self.log_scroll = total.saturating_sub(vh);
    }

    pub fn apply_stats(&mut self, stats_map: &HashMap<String, ContainerStats>) {
        for item in &mut self.containers {
            if let Some(st) =
                lookup_by_container(stats_map, &item.container.id, &item.container.name)
            {
                item.container.cpu = st.cpu.clone();
                if !st.mem_perc.is_empty() {
                    item.container.mem = format!("{} ({})", st.mem, st.mem_perc);
                } else {
                    item.container.mem = st.mem.clone();
                }
            }
        }

        for item in &self.containers {
            let key = if !item.container.id.is_empty() {
                item.container.id.clone()
            } else {
                item.container.name.clone()
            };
            if key.is_empty() {
                continue;
            }
            let h = self.stats_history.entry(key).or_default();
            if let Some(cpu_val) = parse_percent(&item.container.cpu) {
                h.cpu.push(cpu_val);
                if h.cpu.len() > MAX_STATS_HISTORY_LEN {
                    let drain = h.cpu.len() - MAX_STATS_HISTORY_LEN;
                    h.cpu.drain(0..drain);
                }
            }
            if let Some(mem_val) = parse_percent(&item.container.mem) {
                h.mem.push(mem_val);
                if h.mem.len() > MAX_STATS_HISTORY_LEN {
                    let drain = h.mem.len() - MAX_STATS_HISTORY_LEN;
                    h.mem.drain(0..drain);
                }
            }
        }
    }

    pub fn apply_containers_loaded(&mut self, list: Vec<Container>) {
        self.loading = false;
        self.splash_ready = true;
        self.maybe_hide_splash();

        let (prev_id, prev_proj) = match self.selected_node() {
            Some(TreeNode::ContainerItem { container_idx, .. }) => (
                self.containers
                    .get(container_idx)
                    .map(|c| c.container.id.clone())
                    .unwrap_or_default(),
                String::new(),
            ),
            Some(TreeNode::ProjectHeader { project_name, .. }) => (String::new(), project_name),
            None => (String::new(), String::new()),
        };

        #[derive(Clone)]
        struct PrevState {
            cpu: String,
            mem: String,
            loading: bool,
            starting: bool,
        }

        let mut prev_by_key: HashMap<String, PrevState> = HashMap::new();
        for item in &self.containers {
            let st = PrevState {
                cpu: item.container.cpu.clone(),
                mem: item.container.mem.clone(),
                loading: item.loading,
                starting: item.starting,
            };
            if !item.container.id.is_empty() {
                prev_by_key.insert(item.container.id.clone(), st.clone());
                if item.container.id.len() > 12 {
                    prev_by_key.insert(item.container.id[..12].to_string(), st.clone());
                }
            }
            if !item.container.name.is_empty() {
                prev_by_key.insert(item.container.name.clone(), st.clone());
                let trimmed = item.container.name.trim_start_matches('/');
                if trimmed != item.container.name {
                    prev_by_key.insert(trimmed.to_string(), st);
                }
            }
        }

        let mut active_ids: HashSet<String> = HashSet::new();
        let mut items: Vec<ContainerItem> = Vec::with_capacity(list.len());
        for c in list {
            if !c.id.is_empty() {
                active_ids.insert(c.id.clone());
                if c.id.len() > 12 {
                    active_ids.insert(c.id[..12].to_string());
                }
            }
            if !c.name.is_empty() {
                active_ids.insert(c.name.clone());
            }

            let mut ci = ContainerItem {
                container: c,
                loading: false,
                starting: false,
            };
            if let Some(st) =
                lookup_by_container(&prev_by_key, &ci.container.id, &ci.container.name)
            {
                if ci.container.is_running() {
                    ci.container.cpu = st.cpu.clone();
                    ci.container.mem = st.mem.clone();
                }
                ci.loading = st.loading;
                if !ci.container.is_running() {
                    ci.starting = st.starting;
                }
            }
            items.push(ci);
        }

        self.stats_history.retain(|k, _| active_ids.contains(k));
        self.inspect_details_cache
            .retain(|k, _| active_ids.contains(k));
        self.log_cleared_view.retain(|k| active_ids.contains(k));

        sort_container_items(&mut items);
        self.containers = items;

        let nodes = self.visible_tree_nodes();
        if !prev_id.is_empty()
            && let Some(pos) = nodes.iter().position(|n| match n {
                TreeNode::ContainerItem { container_idx, .. } => {
                    self.containers[*container_idx].container.id == prev_id
                }
                _ => false,
            })
        {
            self.cursor = pos;
            self.ensure_cursor_visible();
            return;
        }
        if !prev_proj.is_empty()
            && let Some(pos) = nodes.iter().position(|n| match n {
                TreeNode::ProjectHeader { project_name, .. } => project_name == &prev_proj,
                _ => false,
            })
        {
            self.cursor = pos;
            self.ensure_cursor_visible();
            return;
        }
        self.ensure_cursor_visible();
    }

    pub fn detect_port_conflict(&self, c: &ContainerItem) -> Option<(String, String)> {
        if c.container.ports.is_empty() {
            return None;
        }
        let target_ports = parse_host_ports(&c.container.ports);
        if target_ports.is_empty() {
            return None;
        }
        for other in &self.containers {
            if !other.container.is_running() || other.container.id == c.container.id {
                continue;
            }
            let other_ports = parse_host_ports(&other.container.ports);
            for p1 in &target_ports {
                if other_ports.contains(p1) {
                    return Some((other.container.name.clone(), p1.clone()));
                }
            }
        }
        None
    }

    pub fn get_stats_history(&self, key: &str) -> (&[f64], &[f64]) {
        if let Some(h) = lookup_by_container(&self.stats_history, key, key) {
            (&h.cpu, &h.mem)
        } else {
            (&[], &[])
        }
    }

    pub fn filtered_redis_keys(&self) -> Vec<String> {
        let q = self.redis_filter_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.redis_keys.clone();
        }
        self.redis_keys
            .iter()
            .filter(|k| k.to_ascii_lowercase().contains(&q))
            .cloned()
            .collect()
    }

    pub fn open_theme_menu(&mut self) {
        self.show_theme_menu = true;
        self.initial_theme = self.cfg.theme.clone();
        self.theme_cursor = THEMES
            .iter()
            .position(|t| t.name.eq_ignore_ascii_case(&self.cfg.theme))
            .unwrap_or(0);
    }

    pub fn has_any_modal(&self) -> bool {
        self.confirm_port_conflict
            || self.confirm_clear_logs
            || self.confirm_remove
            || self.confirm_batch_action.is_some()
            || self.confirm_redis_delete
            || self.confirm_redis_flush
            || self.show_redis_modal
            || self.show_help
            || self.show_prune_modal
            || self.show_settings_modal
            || self.show_theme_menu
            || self.show_graph_modal
            || self.show_env_modal
            || self.show_health_modal
            || self.show_inspect
    }
}

pub fn short_id(id: &str) -> &str {
    if id.len() > 12 { &id[..12] } else { id }
}

pub fn lookup_by_container<'a, T>(
    map: &'a HashMap<String, T>,
    id: &str,
    name: &str,
) -> Option<&'a T> {
    if !id.is_empty() {
        if let Some(v) = map.get(id) {
            return Some(v);
        }
        if id.len() > 12
            && let Some(v) = map.get(&id[..12])
        {
            return Some(v);
        }
    }
    if !name.is_empty() {
        if let Some(v) = map.get(name) {
            return Some(v);
        }
        let trimmed = name.trim_start_matches('/');
        if trimmed != name
            && let Some(v) = map.get(trimmed)
        {
            return Some(v);
        }
    }
    None
}

fn status_rank(item: &ContainerItem) -> i32 {
    if item.starting {
        return -1;
    }
    match item.container.status {
        ContainerStatus::Running => 0,
        ContainerStatus::Paused => 1,
        ContainerStatus::Created => 2,
        ContainerStatus::Exited => 3,
        ContainerStatus::Unknown => 4,
    }
}

pub fn sort_container_items(items: &mut [ContainerItem]) {
    items.sort_by(|a, b| {
        status_rank(a).cmp(&status_rank(b)).then_with(|| {
            a.container
                .name
                .to_ascii_lowercase()
                .cmp(&b.container.name.to_ascii_lowercase())
        })
    });
}

pub fn container_icon_and_label(c: &Container) -> (&'static str, &'static str) {
    let lower = format!("{} {}", c.name, c.image).to_ascii_lowercase();
    if lower.contains("postgres") || lower.contains("postgre") || lower.contains("pg") {
        ("🐘", "Postgres")
    } else if c.is_redis() {
        ("⚡", "Redis")
    } else if lower.contains("mongo") {
        ("🍃", "MongoDB")
    } else if lower.contains("mysql") || lower.contains("mariadb") {
        ("🐬", "MySQL")
    } else if lower.contains("nginx")
        || lower.contains("caddy")
        || lower.contains("httpd")
        || lower.contains("web")
    {
        ("🌐", "Web Server")
    } else if lower.contains("grpc")
        || lower.contains("api")
        || lower.contains("service")
        || lower.contains("node")
    {
        ("🔧", "gRPC / API Service")
    } else if lower.contains("openfga") || lower.contains("auth") || lower.contains("keycloak") {
        ("🔐", "Auth Service")
    } else if lower.contains("ministack")
        || lower.contains("ministask")
        || lower.contains("localstack")
        || lower.contains("minio")
        || lower.contains("aws")
    {
        ("☁️", "Cloud / LocalStack")
    } else if lower.contains("queue") || lower.contains("rabbitmq") || lower.contains("kafka") {
        ("📬", "Message Queue")
    } else if lower.contains("podman") {
        ("🦭", "Podman Container")
    } else if lower.contains("docker") {
        ("🐳", "Docker Container")
    } else if c.engine == Engine::Podman {
        ("🦭", "Podman Container")
    } else {
        ("🐳", "Docker Container")
    }
}

pub fn matches_container(c: &Container, query: &str) -> bool {
    if c.name.to_ascii_lowercase().contains(query)
        || c.image.to_ascii_lowercase().contains(query)
        || c.ports.to_ascii_lowercase().contains(query)
        || c.status.as_str().contains(query)
        || c.compose_project.to_ascii_lowercase().contains(query)
    {
        return true;
    }
    let (icon, label) = container_icon_and_label(c);
    icon.to_ascii_lowercase().contains(query) || label.to_ascii_lowercase().contains(query)
}

pub fn match_severity(line: &str, severity: usize) -> bool {
    if severity == 0 {
        return true;
    }
    let upper = line.to_ascii_uppercase();
    let is_err = upper.contains("ERROR")
        || upper.contains("FATAL")
        || upper.contains("PANIC")
        || upper.contains(" 500 ")
        || upper.contains("ERR");
    let is_warn = upper.contains("WARN") || upper.contains("WARNING");
    let is_info = upper.contains("INFO");
    match severity {
        1 => is_info || is_warn || is_err,
        2 => is_warn || is_err,
        3 => is_err,
        _ => true,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortBinding {
    pub host_port: String,
    pub container_port: String,
    pub proto: String,
}

pub fn parse_port_bindings(raw: &str) -> Vec<PortBinding> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    let mut bindings = Vec::new();
    let mut seen = HashSet::new();

    for p in raw.split(',') {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        let (host_port, container_part) = if let Some((h, c)) = p.split_once("->") {
            let h = h.trim();
            let hp = h.rsplit_once(':').map(|(_, port)| port).unwrap_or(h);
            (hp.to_string(), c.trim())
        } else {
            (String::new(), p)
        };

        let (container_port, proto) = if let Some((cp, pr)) = container_part.split_once('/') {
            (cp.to_string(), pr.to_string())
        } else {
            (container_part.to_string(), "tcp".to_string())
        };

        let key = format!("{host_port}:{container_port}/{proto}");
        if seen.insert(key) {
            bindings.push(PortBinding {
                host_port,
                container_port,
                proto,
            });
        }
    }
    bindings
}

pub fn format_clean_ports(raw: &str) -> (String, String) {
    let bindings = parse_port_bindings(raw);
    if bindings.is_empty() {
        return ("none".to_string(), String::new());
    }
    let mut items = Vec::with_capacity(bindings.len());
    let mut official_host_port = String::new();
    for b in bindings {
        if !b.host_port.is_empty() {
            if official_host_port.is_empty() {
                official_host_port = b.host_port.clone();
            }
            items.push(format!(
                "{} ➔ {}/{}",
                b.host_port, b.container_port, b.proto
            ));
        } else {
            items.push(format!("{}/{}", b.container_port, b.proto));
        }
    }
    (items.join(", "), official_host_port)
}

pub fn parse_host_ports(raw: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for b in parse_port_bindings(raw) {
        if !b.host_port.is_empty() && seen.insert(b.host_port.clone()) {
            result.push(b.host_port);
        }
    }
    result
}

pub fn extract_host_port(ports_str: &str) -> Option<String> {
    parse_host_ports(ports_str).into_iter().next()
}

pub fn parse_cpu_val(cpu_str: &str) -> f64 {
    cpu_str
        .trim()
        .trim_end_matches('%')
        .parse::<f64>()
        .unwrap_or(0.0)
}

pub fn parse_mem_perc_val(mem_str: &str) -> f64 {
    if let Some(idx) = mem_str.find('(')
        && let Some(end) = mem_str[idx..].find("%)")
    {
        return mem_str[idx + 1..idx + end]
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0);
    }
    parse_cpu_val(mem_str)
}

pub fn parse_mem_bytes_val(mem_str: &str) -> f64 {
    if mem_str.is_empty() {
        return 0.0;
    }
    let used = mem_str.split('/').next().unwrap_or("").trim();
    let token = used.split_whitespace().next().unwrap_or("");
    parse_size_to_bytes(token)
}

fn parse_size_to_bytes(s: &str) -> f64 {
    let s = s.trim();
    if s.is_empty() || s == "N/A" {
        return 0.0;
    }
    let split = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(s.len());
    let num_str = &s[..split];
    let unit_str = s[split..].trim().to_ascii_uppercase();
    let Ok(val) = num_str.parse::<f64>() else {
        return 0.0;
    };
    if unit_str.starts_with('T') {
        val * 1024.0 * 1024.0 * 1024.0 * 1024.0
    } else if unit_str.starts_with('G') {
        val * 1024.0 * 1024.0 * 1024.0
    } else if unit_str.starts_with('M') {
        val * 1024.0 * 1024.0
    } else if unit_str.starts_with('K') {
        val * 1024.0
    } else {
        val
    }
}

pub fn format_bytes(bytes: f64) -> String {
    if bytes <= 0.0 {
        return "0 B".to_string();
    }
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;

    if bytes >= TIB {
        format!("{:.2} TiB", bytes / TIB)
    } else if bytes >= GIB {
        format!("{:.2} GiB", bytes / GIB)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes / MIB)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes / KIB)
    } else {
        format!("{:.0} B", bytes)
    }
}

const SENSITIVE_KEY_PATTERNS: &[&str] = &[
    "KEY",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "TOKEN",
    "CREDENTIAL",
    "PASS",
    "PRIVATE",
    "AUTH",
    "JWT",
    "BEARER",
    "DSN",
    "DATABASE_URL",
    "REDIS_URL",
    "CONN_STR",
    "CONNECTION_STRING",
];

pub fn is_sensitive_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    SENSITIVE_KEY_PATTERNS.iter().any(|p| upper.contains(p))
}

pub fn mask_value(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 4 {
        return "••••••••".to_string();
    }
    let start: String = chars[..2].iter().collect();
    let end: String = chars[chars.len() - 2..].iter().collect();
    format!("{start}••••••{end}")
}

pub fn sanitize_filename_part(name: &str) -> String {
    let trimmed = name.trim().trim_start_matches('/');
    let mut out = String::new();
    for c in trimmed.chars() {
        if c.is_alphanumeric() || c == '-' || c == '_' {
            out.push(c);
        } else if c == ' ' || c == '.' {
            out.push('-');
        }
    }
    let res = out.trim_matches('-').to_string();
    if res.is_empty() {
        "app".to_string()
    } else {
        res
    }
}
