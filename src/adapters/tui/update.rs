use std::time::{Duration, Instant};

use chrono::Local;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use crate::adapters::engine;
use crate::domain::{ContainerStatus, parse_inspect_details};
use crate::pkg::clipboard;
use crate::pkg::config;
use crate::pkg::logging;
use crate::pkg::ui::theme::{THEMES, Theme};

use super::state::{
    App, AppEvent, DEFAULT_LOG_TAIL_LINES, ExecShellRequest, InspectPurpose, MAX_LEFT_PANEL_RATIO,
    MIN_LEFT_PANEL_RATIO, Panel, RESIZE_STEP, TreeNode, WHEEL_DEBOUNCE, extract_host_port,
    sanitize_filename_part, short_id, sort_container_items,
};

impl App {
    pub fn spawn_load_containers(&self) {
        let provider = self.provider.clone();
        let eng = self.engine.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                if let Ok((detected_p, detected_eng)) = engine::detect_engine().await {
                    let _ = tx.send(AppEvent::EngineDetected {
                        provider: detected_p,
                        engine: detected_eng,
                    });
                } else {
                    let _ = tx.send(AppEvent::ContainersLoaded(Ok(Vec::new())));
                }
                return;
            };

            match p.list().await {
                Ok(list) => {
                    let _ = tx.send(AppEvent::ContainersLoaded(Ok(list)));
                }
                Err(err) => {
                    logging::error(&format!("list containers ({eng}): {err}"));
                    if let Ok((detected_p, detected_eng)) = engine::detect_engine().await
                        && detected_eng != eng
                    {
                        let _ = tx.send(AppEvent::EngineDetected {
                            provider: detected_p,
                            engine: detected_eng,
                        });
                        return;
                    }
                    let _ = tx.send(AppEvent::ContainersLoaded(Err(err.to_string())));
                }
            }
        });
    }

    pub fn spawn_load_stats(&self) {
        let Some(p) = self.provider.clone() else {
            return;
        };
        let eng = self.engine.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            match p.stats().await {
                Ok(stats) => {
                    let _ = tx.send(AppEvent::StatsLoaded(Ok(stats)));
                }
                Err(err) => {
                    logging::error(&format!("load stats ({eng}): {err}"));
                    let _ = tx.send(AppEvent::StatsLoaded(Err(err.to_string())));
                }
            }
        });
    }

    pub fn spawn_refresh_after_action(&self) {
        self.spawn_load_containers();
        self.spawn_load_stats();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(800)).await;
            let _ = tx.send(AppEvent::ActionRefresh);
        });
    }

    pub fn spawn_container_action(&self, id: String, action: &'static str) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::ContainerActionDone {
                    id,
                    action: action.to_string(),
                    result: Err("no container engine connected".to_string()),
                });
                return;
            };
            let res = match action {
                "start" => p.start(&id).await,
                "stop" => p.stop(&id).await,
                "restart" => p.restart(&id).await,
                "pause" => p.pause(&id).await,
                "unpause" => p.unpause(&id).await,
                "remove" => p.remove(&id, true).await,
                _ => Ok(()),
            };
            let _ = tx.send(AppEvent::ContainerActionDone {
                id,
                action: action.to_string(),
                result: res.map_err(|e| e.to_string()),
            });
        });
    }

    pub fn spawn_batch_action(&self, project_name: String, action: String, ids: Vec<String>) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let count = ids.len();
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::BatchActionDone {
                    project_name,
                    action,
                    count,
                    success: 0,
                    err: Some("no container engine connected".to_string()),
                });
                return;
            };
            let mut last_err = None;
            let mut success = 0;
            for id in ids {
                let res = match action.as_str() {
                    "start" => p.start(&id).await,
                    "stop" => p.stop(&id).await,
                    "restart" => p.restart(&id).await,
                    "pause" => p.pause(&id).await,
                    "unpause" => p.unpause(&id).await,
                    "remove" => p.remove(&id, true).await,
                    _ => Ok(()),
                };
                match res {
                    Ok(()) => success += 1,
                    Err(e) => last_err = Some(e.to_string()),
                }
            }
            let _ = tx.send(AppEvent::BatchActionDone {
                project_name,
                action,
                count,
                success,
                err: last_err,
            });
        });
    }

    pub fn spawn_inspect(&self, container_id: String, purpose: InspectPurpose) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::InspectDone {
                    container_id,
                    purpose,
                    result: Err("no container engine connected".to_string()),
                });
                return;
            };
            let res = p.inspect(&container_id).await.map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::InspectDone {
                container_id,
                purpose,
                result: res,
            });
        });
    }

    pub fn maybe_fetch_inspect_details(&mut self, container_id: &str) {
        if self.provider.is_none() || container_id.is_empty() {
            return;
        }
        if self.inspect_details_cache.contains_key(container_id)
            || self.inspect_fetching.contains(container_id)
        {
            return;
        }
        self.inspect_fetching.insert(container_id.to_string());
        self.spawn_inspect(container_id.to_string(), InspectPurpose::Background);
    }

    pub fn start_log_stream(&mut self, container_id: String) {
        self.cancel_stream();
        self.log_container_id = container_id.clone();
        let stream_id = self.log_stream_id;
        let Some(p) = self.provider.clone() else {
            return;
        };
        let tail = if self.log_cleared_view.contains(&container_id) {
            Some(0)
        } else {
            let max_tail = if self.cfg.log_tail_limit > 0 {
                self.cfg.log_tail_limit
            } else {
                DEFAULT_LOG_TAIL_LINES
            };
            let vh = self.log_view_height;
            Some(if vh == 0 { max_tail } else { vh.min(max_tail) })
        };
        let timestamps = self.show_timestamps;
        let tx = self.tx.clone();
        tokio::spawn(async move {
            match p.stream_logs(&container_id, tail, true, timestamps).await {
                Ok(handle) => {
                    let _ = tx.send(AppEvent::LogStreamOpened {
                        container_id,
                        stream_id,
                        handle,
                    });
                }
                Err(err) => {
                    logging::error(&format!("open log stream ({container_id}): {err}"));
                    let _ = tx.send(AppEvent::LogStreamDone {
                        container_id,
                        stream_id,
                    });
                }
            }
        });
    }

    pub fn select_and_stream_container_logs(&mut self) {
        self.cancel_stream();
        self.log_lines.clear();
        self.log_scroll = 0;
        self.recompute_log_matches();
        if let Some(c) = self.selected_container() {
            let id = c.container.id.clone();
            self.start_log_stream(id.clone());
            self.maybe_fetch_inspect_details(&id);
        }
    }

    pub fn spawn_clear_logs(&self, container_id: String) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::LogsCleared {
                    container_id,
                    result: Err("no container engine connected".to_string()),
                });
                return;
            };
            let res = p.clear_logs(&container_id).await.map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::LogsCleared {
                container_id,
                result: res,
            });
        });
    }

    pub fn spawn_prune(&self, all: bool) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::PruneDone(Err(
                    "no container engine connected".to_string()
                )));
                return;
            };
            let res = p.system_prune(all).await.map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::PruneDone(res));
        });
    }

    pub fn spawn_compose(&self, project: String, action: &'static str) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::ComposeActionDone {
                    project,
                    action: action.to_string(),
                    result: Err("no container engine connected".to_string()),
                });
                return;
            };
            let res = if action == "up" {
                p.compose_up(&project).await
            } else {
                p.compose_down(&project).await
            };
            let _ = tx.send(AppEvent::ComposeActionDone {
                project,
                action: action.to_string(),
                result: res.map_err(|e| e.to_string()),
            });
        });
    }

    pub fn spawn_load_redis_keys(&self, container_id: String) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::RedisKeysLoaded {
                    container_id,
                    result: Err("no container engine connected".to_string()),
                });
                return;
            };
            let res = p.redis_keys(&container_id).await.map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::RedisKeysLoaded {
                container_id,
                result: res,
            });
        });
    }

    pub fn spawn_delete_redis_key(&self, container_id: String, key: String) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::RedisKeyDeleted {
                    container_id,
                    key,
                    result: Err("no container engine connected".to_string()),
                });
                return;
            };
            let res = p
                .redis_delete_key(&container_id, &key)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::RedisKeyDeleted {
                container_id,
                key,
                result: res,
            });
        });
    }

    pub fn spawn_flush_redis_db(&self, container_id: String) {
        let provider = self.provider.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let Some(p) = provider else {
                let _ = tx.send(AppEvent::RedisFlushDone {
                    container_id,
                    result: Err("no container engine connected".to_string()),
                });
                return;
            };
            let res = p
                .redis_flush_db(&container_id)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::RedisFlushDone {
                container_id,
                result: res,
            });
        });
    }

    pub fn handle_app_event(&mut self, event: AppEvent) {
        match event {
            AppEvent::EngineDetected { provider, engine } => {
                self.provider = Some(provider);
                self.engine = engine.clone();
                self.set_status(format!("✓ Connected to {engine}"));
                self.spawn_load_containers();
                self.spawn_load_stats();
            }
            AppEvent::ContainersLoaded(res) => match res {
                Ok(list) => {
                    if self.status_msg.starts_with("✗ Error loading containers:") {
                        self.status_msg.clear();
                    }
                    self.apply_containers_loaded(list);
                    if let Some(c) = self.selected_container() {
                        let id = c.container.id.clone();
                        if self.active_stream_cancel.is_none() {
                            self.start_log_stream(id.clone());
                        }
                        self.maybe_fetch_inspect_details(&id);
                    }
                }
                Err(err) => {
                    self.loading = false;
                    self.splash_ready = true;
                    self.maybe_hide_splash();
                    self.set_status(format!("✗ Error loading containers: {err}"));
                }
            },
            AppEvent::StatsLoaded(res) => {
                if let Ok(stats) = res {
                    self.apply_stats(&stats);
                }
            }
            AppEvent::ActionRefresh => {
                self.spawn_load_containers();
                self.spawn_load_stats();
            }
            AppEvent::ContainerActionDone { id, action, result } => {
                self.inspect_details_cache.remove(&id);
                for item in &mut self.containers {
                    if item.container.id == id {
                        item.loading = false;
                        item.starting = false;
                        if result.is_ok() {
                            match action.as_str() {
                                "stop" => {
                                    item.container.status = ContainerStatus::Exited;
                                    item.container.running_for.clear();
                                }
                                "start" | "restart" => {
                                    item.container.status = ContainerStatus::Running;
                                }
                                _ => {}
                            }
                        }
                        break;
                    }
                }
                match result {
                    Ok(()) => self.set_status(format!("✓ {action} {}", short_id(&id))),
                    Err(e) => self.set_status(format!("✗ {action} failed: {e}")),
                }
                self.spawn_refresh_after_action();
            }
            AppEvent::BatchActionDone {
                project_name,
                action,
                count,
                success,
                err,
            } => {
                for item in &mut self.containers {
                    if item.container.compose_project == project_name {
                        item.loading = false;
                        self.inspect_details_cache.remove(&item.container.id);
                    }
                }
                if let Some(e) = err {
                    if success == 0 {
                        self.set_status(format!("✗ batch {action} failed for {project_name}: {e}"));
                    } else {
                        self.set_status(format!(
                            "⚠ batch {action} for {project_name} ({success}/{count} succeeded): {e}"
                        ));
                    }
                } else {
                    self.set_status(format!(
                        "✓ batch {action} completed for {project_name} ({count} containers)"
                    ));
                }
                self.spawn_refresh_after_action();
            }
            AppEvent::LogsCleared {
                container_id,
                result,
            } => {
                match result {
                    Ok(()) => {
                        self.log_lines.clear();
                        self.log_cleared_view.remove(&container_id);
                        self.recompute_log_matches();
                        self.set_status(format!("✓ {} logs cleared", self.engine));
                    }
                    Err(e) => {
                        self.set_status(format!(
                            "✗ Engine clear failed: {e} (press c → v to clear view)"
                        ));
                    }
                }
                if let Some(c) = self.selected_container()
                    && c.container.id == container_id
                {
                    self.start_log_stream(container_id);
                }
            }
            AppEvent::LogStreamOpened {
                container_id,
                stream_id,
                mut handle,
            } => {
                if stream_id != self.log_stream_id || container_id != self.log_container_id {
                    handle.cancel();
                    return;
                }
                let (cancel_tx, mut cancel_rx) = tokio::sync::oneshot::channel();
                self.active_stream_cancel = Some(cancel_tx);
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    loop {
                        tokio::select! {
                            _ = &mut cancel_rx => {
                                handle.cancel();
                                break;
                            }
                            line = handle.rx.recv() => {
                                match line {
                                    Some(line) => {
                                        if tx.send(AppEvent::LogLine {
                                            container_id: container_id.clone(),
                                            stream_id,
                                            line,
                                        }).is_err() {
                                            handle.cancel();
                                            break;
                                        }
                                    }
                                    None => {
                                        let _ = tx.send(AppEvent::LogStreamDone {
                                            container_id,
                                            stream_id,
                                        });
                                        break;
                                    }
                                }
                            }
                        }
                    }
                });
            }
            AppEvent::LogLine {
                container_id,
                stream_id,
                line,
            } => {
                if stream_id != self.log_stream_id || container_id != self.log_container_id {
                    return;
                }
                self.append_log_line(line);
                self.recompute_log_matches();
            }
            AppEvent::LogStreamDone {
                container_id,
                stream_id,
            } => {
                if stream_id == self.log_stream_id && container_id == self.log_container_id {
                    self.active_stream_cancel = None;
                }
            }
            AppEvent::InspectDone {
                container_id,
                purpose,
                result,
            } => {
                self.inspect_fetching.remove(&container_id);
                match result {
                    Ok(content) => {
                        let details = parse_inspect_details(&content);
                        self.inspect_details_cache.insert(container_id, details);
                        if purpose == InspectPurpose::Modal {
                            self.show_inspect = true;
                            self.inspect_raw_mode = false;
                            self.inspect_content = content;
                            self.inspect_scroll = 0;
                        }
                    }
                    Err(e) => {
                        if purpose != InspectPurpose::Background {
                            self.set_status(format!("✗ Inspect failed: {e}"));
                        }
                    }
                }
            }
            AppEvent::LogsExported {
                filename,
                lines,
                result,
            } => match result {
                Ok(()) => self.set_status(format!("✓ Saved {lines} log lines to {filename}")),
                Err(e) => self.set_status(format!("✗ Failed to export logs: {e}")),
            },
            AppEvent::PruneDone(res) => {
                match res {
                    Ok(_) => self.set_status("✓ System prune complete"),
                    Err(e) => self.set_status(format!("✗ Prune failed: {e}")),
                }
                self.spawn_load_containers();
                self.spawn_load_stats();
            }
            AppEvent::ComposeActionDone {
                project,
                action,
                result,
            } => {
                for item in &mut self.containers {
                    if item.container.compose_project == project {
                        item.loading = false;
                        self.inspect_details_cache.remove(&item.container.id);
                    }
                }
                match result {
                    Ok(()) => self.set_status(format!("✓ Compose {action} {project}")),
                    Err(e) => {
                        self.set_status(format!("✗ Compose {action} for {project} failed: {e}"))
                    }
                }
                self.spawn_refresh_after_action();
            }
            AppEvent::RedisKeysLoaded { result, .. } => {
                self.redis_loading = false;
                match result {
                    Ok(keys) => {
                        let count = keys.len();
                        self.redis_error.clear();
                        self.redis_keys = keys;
                        let filtered_len = self.filtered_redis_keys().len();
                        if self.redis_cursor >= filtered_len {
                            self.redis_cursor = filtered_len.saturating_sub(1);
                        }
                        self.set_status(format!("✓ Loaded {count} Redis keys"));
                    }
                    Err(e) => {
                        self.redis_error = e.clone();
                        self.set_status(format!("✗ Redis keys error: {e}"));
                    }
                }
            }
            AppEvent::RedisKeyDeleted {
                container_id,
                key,
                result,
            } => match result {
                Ok(()) => {
                    self.set_status(format!("✓ Deleted Redis key {key}"));
                    self.redis_loading = true;
                    self.spawn_load_redis_keys(container_id);
                }
                Err(e) => {
                    self.redis_loading = false;
                    self.set_status(format!("✗ Failed to delete Redis key: {e}"));
                }
            },
            AppEvent::RedisFlushDone {
                container_id,
                result,
            } => match result {
                Ok(()) => {
                    self.set_status("✓ Flushed all Redis keys (FLUSHDB)");
                    self.redis_loading = true;
                    self.spawn_load_redis_keys(container_id);
                }
                Err(e) => {
                    self.redis_loading = false;
                    self.set_status(format!("✗ Failed to flush Redis: {e}"));
                }
            },
            AppEvent::ClearStatus(id) => {
                if self.status_msg_id == id {
                    self.status_msg.clear();
                }
            }
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if self.show_splash && self.splash_ready {
            self.show_splash = false;
            return;
        }
        if self.show_splash {
            if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                self.quitting = true;
                self.cancel_stream();
            }
            return;
        }

        if self.confirm_redis_delete || self.confirm_redis_flush || self.show_redis_modal {
            self.handle_redis_modal_keys(key);
            return;
        }
        if self.show_help {
            self.handle_help_keys(key);
            return;
        }
        if self.show_theme_menu {
            self.handle_theme_menu_keys(key);
            return;
        }
        if self.show_settings_modal {
            self.handle_settings_modal_keys(key);
            return;
        }
        if self.show_prune_modal {
            self.handle_prune_modal_keys(key);
            return;
        }
        if self.show_graph_modal {
            self.handle_graph_modal_keys(key);
            return;
        }
        if self.show_env_modal {
            self.handle_env_modal_keys(key);
            return;
        }
        if self.show_health_modal {
            self.handle_health_modal_keys(key);
            return;
        }
        if self.show_inspect {
            self.handle_inspect_keys(key);
            return;
        }
        if self.confirm_port_conflict {
            self.handle_port_conflict_keys(key);
            return;
        }
        if self.confirm_clear_logs {
            self.handle_clear_logs_keys(key);
            return;
        }
        if self.confirm_remove {
            self.handle_remove_keys(key);
            return;
        }
        if self.confirm_batch_action.is_some() {
            self.handle_batch_keys(key);
            return;
        }
        if self.filtering {
            self.handle_filter_keys(key);
            return;
        }
        if self.log_searching {
            self.handle_log_search_keys(key);
            return;
        }

        // Global shortcuts
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match (key.code, ctrl) {
            (KeyCode::Char('q'), false) | (KeyCode::Char('c'), true) => {
                self.quitting = true;
                self.cancel_stream();
                return;
            }
            (KeyCode::Char('?'), false) | (KeyCode::Char('p'), true) => {
                self.show_help = true;
                self.help_search_query.clear();
                self.help_scroll = 0;
                return;
            }
            (KeyCode::Char('E'), false) => {
                if let Some(c) = self.selected_container() {
                    let id = c.container.id.clone();
                    self.show_env_modal = true;
                    self.env_scroll = 0;
                    if !self.inspect_details_cache.contains_key(&id) {
                        self.spawn_inspect(id, InspectPurpose::Env);
                    }
                }
                return;
            }
            (KeyCode::Char('H'), false) => {
                if let Some(c) = self.selected_container() {
                    let id = c.container.id.clone();
                    self.show_health_modal = true;
                    self.health_scroll = 0;
                    if !self.inspect_details_cache.contains_key(&id) {
                        self.spawn_inspect(id, InspectPurpose::Health);
                    }
                }
                return;
            }
            (KeyCode::Char('T'), false) => {
                self.open_theme_menu();
                return;
            }
            (KeyCode::Char('1'), false) | (KeyCode::Char('h'), false) | (KeyCode::Left, false) => {
                if self.active_panel == Panel::List
                    && matches!(key.code, KeyCode::Left | KeyCode::Char('h'))
                    && let Some(TreeNode::ProjectHeader {
                        project_name,
                        expanded: true,
                        ..
                    }) = self.selected_node()
                {
                    self.toggle_project_expanded(&project_name);
                    self.ensure_cursor_visible();
                    return;
                }
                self.active_panel = Panel::List;
                return;
            }
            (KeyCode::Char('2'), false) | (KeyCode::Char('l'), false) | (KeyCode::Right, false) => {
                if self.active_panel == Panel::List
                    && matches!(key.code, KeyCode::Right | KeyCode::Char('l'))
                    && let Some(TreeNode::ProjectHeader {
                        project_name,
                        expanded: false,
                        ..
                    }) = self.selected_node()
                {
                    self.toggle_project_expanded(&project_name);
                    self.ensure_cursor_visible();
                    return;
                }
                self.active_panel = Panel::Logs;
                self.log_follow = true;
                self.scroll_logs_to_bottom();
                if self.selected_container().is_some() && self.active_stream_cancel.is_none() {
                    self.select_and_stream_container_logs();
                }
                return;
            }
            (KeyCode::Tab, false) => {
                if self.active_panel == Panel::List {
                    self.active_panel = Panel::Logs;
                    self.log_follow = true;
                    self.scroll_logs_to_bottom();
                    if self.selected_container().is_some() && self.active_stream_cancel.is_none() {
                        self.select_and_stream_container_logs();
                    }
                } else {
                    self.active_panel = Panel::List;
                }
                return;
            }
            (KeyCode::Char('<'), false) | (KeyCode::Char(','), false) => {
                self.left_panel_ratio =
                    (self.left_panel_ratio - RESIZE_STEP).max(MIN_LEFT_PANEL_RATIO);
                return;
            }
            (KeyCode::Char('>'), false) | (KeyCode::Char('.'), false) => {
                self.left_panel_ratio =
                    (self.left_panel_ratio + RESIZE_STEP).min(MAX_LEFT_PANEL_RATIO);
                return;
            }
            (KeyCode::Char('c'), false) | (KeyCode::Char('l'), true) => {
                if self.selected_container().is_some() {
                    self.confirm_clear_logs = true;
                }
                return;
            }
            _ => {}
        }

        if self.active_panel == Panel::Logs {
            self.handle_logs_keys(key);
        } else {
            self.handle_list_keys(key);
        }
    }

    fn handle_list_keys(&mut self, key: KeyEvent) {
        let nodes = self.visible_tree_nodes();
        let node = self.selected_node();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        match (key.code, ctrl) {
            (KeyCode::Char('/'), false) => {
                self.filtering = true;
            }
            (KeyCode::Char('P'), false) => {
                self.show_prune_modal = true;
                self.prune_all = false;
            }
            (KeyCode::Char('S'), false) => {
                self.show_settings_modal = true;
                self.settings_cursor = 0;
                self.settings_editing = false;
            }
            (KeyCode::Char('u'), false) => {
                if let Some(TreeNode::ProjectHeader { project_name, .. }) = node {
                    self.set_status(format!("⟳ compose up for {project_name}…"));
                    for item in &mut self.containers {
                        if item.container.compose_project == project_name {
                            item.loading = true;
                        }
                    }
                    self.spawn_compose(project_name, "up");
                }
            }
            (KeyCode::Char('D'), false) => {
                if let Some(TreeNode::ProjectHeader { project_name, .. }) = node {
                    self.confirm_batch_action = Some("compose_down".to_string());
                    self.batch_project_name = project_name;
                }
            }
            (KeyCode::Char(' '), false) => {
                if let Some(TreeNode::ProjectHeader { project_name, .. }) = node {
                    self.toggle_project_expanded(&project_name);
                    self.ensure_cursor_visible();
                }
            }
            (KeyCode::Char('e'), false) | (KeyCode::Char('x'), false) => {
                let Some(c) = self.selected_container() else {
                    return;
                };
                if !c.container.is_running() {
                    self.set_status("✗ Container must be running to exec shell");
                    return;
                }
                let Some(ref p) = self.provider else {
                    self.set_status("✗ No container engine connected");
                    return;
                };
                let (binary, args) = p.exec_shell_args(&c.container.id);
                self.pending_exec = Some(ExecShellRequest { binary, args });
            }
            (KeyCode::Char('i'), false) => {
                if let Some(c) = self.selected_container() {
                    let id = c.container.id.clone();
                    let name = c.container.name.clone();
                    self.set_status(format!("⟳ inspecting {name}…"));
                    self.spawn_inspect(id, InspectPurpose::Modal);
                }
            }
            (KeyCode::Char('d'), false) | (KeyCode::Delete, false) => {
                if let Some(TreeNode::ProjectHeader { project_name, .. }) = node {
                    self.confirm_batch_action = Some("batch_remove".to_string());
                    self.batch_project_name = project_name;
                    return;
                }
                if self.selected_container().is_some() {
                    self.confirm_remove = true;
                }
            }
            (KeyCode::Char('p'), false) => {
                let Some(c) = self.selected_container() else {
                    return;
                };
                if c.loading {
                    return;
                }
                let id = c.container.id.clone();
                let name = c.container.name.clone();
                let status = c.container.status;
                if status == ContainerStatus::Paused {
                    self.mark_container_loading(&id);
                    self.set_status(format!("⟳ unpausing {name}…"));
                    self.spawn_container_action(id, "unpause");
                } else if status == ContainerStatus::Running {
                    self.mark_container_loading(&id);
                    self.set_status(format!("⟳ pausing {name}…"));
                    self.spawn_container_action(id, "pause");
                } else {
                    self.set_status("✗ Container must be running to pause");
                }
            }
            (KeyCode::Char('o'), false) => {
                let Some(c) = self.selected_container() else {
                    return;
                };
                let name = c.container.name.clone();
                let Some(port) = extract_host_port(&c.container.ports) else {
                    self.set_status(format!("✗ No exposed host ports found for {name}"));
                    return;
                };
                self.set_status(format!("✓ Opening http://localhost:{port}…"));
                open_in_browser(&port);
            }
            (KeyCode::Char('Y'), false) => {
                let Some(c) = self.selected_container() else {
                    return;
                };
                let info = format!(
                    "ID: {}\nName: {}\nImage: {}\nStatus: {}\nPorts: {}",
                    c.container.id,
                    c.container.name,
                    c.container.image,
                    c.container.status,
                    c.container.ports
                );
                if clipboard::write(&info).is_err() {
                    self.set_status("✗ Clipboard not available");
                } else {
                    self.set_status("📋 Container info copied");
                }
            }
            (KeyCode::Char('y'), false) => {
                let Some(c) = self.selected_container() else {
                    return;
                };
                let id = c.container.id.clone();
                if clipboard::write(&id).is_err() {
                    self.set_status("✗ Clipboard not available");
                } else {
                    self.set_status(format!("📋 Copied ID: {}", short_id(&id)));
                }
            }
            (KeyCode::PageUp, false) | (KeyCode::Char('u'), true) => {
                if !nodes.is_empty() {
                    self.cursor = self.cursor.saturating_sub(5);
                    self.ensure_cursor_visible();
                    self.select_and_stream_container_logs();
                }
            }
            (KeyCode::PageDown, false) | (KeyCode::Char('d'), true) => {
                if !nodes.is_empty() {
                    self.cursor = (self.cursor + 5).min(nodes.len() - 1);
                    self.ensure_cursor_visible();
                    self.select_and_stream_container_logs();
                }
            }
            (KeyCode::Char('g'), false) | (KeyCode::Home, false) => {
                if !nodes.is_empty() && self.cursor != 0 {
                    self.cursor = 0;
                    self.ensure_cursor_visible();
                    self.select_and_stream_container_logs();
                }
            }
            (KeyCode::Char('G'), false) | (KeyCode::End, false) => {
                if !nodes.is_empty() && self.cursor != nodes.len() - 1 {
                    self.cursor = nodes.len() - 1;
                    self.ensure_cursor_visible();
                    self.select_and_stream_container_logs();
                }
            }
            (KeyCode::Up, false) | (KeyCode::Char('k'), false) => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.ensure_cursor_visible();
                    self.select_and_stream_container_logs();
                }
            }
            (KeyCode::Down, false) | (KeyCode::Char('j'), false) => {
                if self.cursor + 1 < nodes.len() {
                    self.cursor += 1;
                    self.ensure_cursor_visible();
                    self.select_and_stream_container_logs();
                }
            }
            (KeyCode::Enter, false) => {
                if let Some(TreeNode::ProjectHeader { project_name, .. }) = node {
                    self.toggle_project_expanded(&project_name);
                    self.ensure_cursor_visible();
                    return;
                }
                if self.selected_container().is_some() {
                    self.active_panel = Panel::Logs;
                    self.log_follow = true;
                    self.select_and_stream_container_logs();
                }
            }
            (KeyCode::Char('M'), false) => {
                if self.selected_container().is_some() {
                    self.show_graph_modal = true;
                    self.graph_scroll = 0;
                }
            }
            (KeyCode::Char('s'), false) => {
                if let Some(TreeNode::ProjectHeader {
                    project_name,
                    running_count,
                    total_count,
                    ..
                }) = node
                {
                    let action = if running_count == total_count {
                        "batch_stop"
                    } else {
                        "batch_start"
                    };
                    self.confirm_batch_action = Some(action.to_string());
                    self.batch_project_name = project_name;
                    return;
                }
                let Some(c) = self.selected_container().cloned() else {
                    return;
                };
                if c.loading {
                    return;
                }
                if c.container.is_running() {
                    self.mark_container_loading(&c.container.id);
                    self.set_status("⟳ stop…");
                    self.spawn_container_action(c.container.id, "stop");
                    return;
                }
                if let Some((other_name, port)) = self.detect_port_conflict(&c) {
                    self.confirm_port_conflict = true;
                    self.conflicting_container = other_name;
                    self.conflicting_port = port;
                    self.pending_start_target = c.container.id;
                    return;
                }
                self.start_container_optimistic(&c.container.id, &c.container.name);
            }
            (KeyCode::Char('r'), false) => {
                if let Some(TreeNode::ProjectHeader { project_name, .. }) = node {
                    self.confirm_batch_action = Some("batch_restart".to_string());
                    self.batch_project_name = project_name;
                    return;
                }
                let Some(c) = self.selected_container() else {
                    return;
                };
                if c.loading {
                    return;
                }
                let id = c.container.id.clone();
                self.mark_container_loading(&id);
                self.set_status("⟳ restarting…");
                self.spawn_container_action(id, "restart");
            }
            (KeyCode::Char('K'), false) => {
                let Some(c) = self.selected_container() else {
                    return;
                };
                if !c.container.is_redis() {
                    self.set_status("✗ Selected container is not a Redis instance");
                    return;
                }
                if !c.container.is_running() {
                    self.set_status("✗ Container must be running to inspect Redis keys");
                    return;
                }
                let id = c.container.id.clone();
                let name = c.container.name.clone();
                self.show_redis_modal = true;
                self.redis_loading = true;
                self.redis_container_id = id.clone();
                self.redis_keys.clear();
                self.redis_cursor = 0;
                self.redis_filter_query.clear();
                self.redis_filtering = false;
                self.confirm_redis_delete = false;
                self.confirm_redis_flush = false;
                self.redis_error.clear();
                self.set_status(format!("⟳ Loading Redis keys for {name}…"));
                self.spawn_load_redis_keys(id);
            }
            _ => {}
        }
    }

    fn handle_logs_keys(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let total = self.filtered_log_lines().len();
        let vh = self.log_view_height.max(1);
        let max_scroll = total.saturating_sub(vh);

        match (key.code, ctrl) {
            (KeyCode::Char('/'), false) => {
                self.log_searching = true;
            }
            (KeyCode::Char('s'), false) | (KeyCode::Char('s'), true) => {
                if self.log_lines.is_empty() {
                    self.set_status("✗ No logs to export");
                    return;
                }
                let name = self
                    .selected_container()
                    .map(|c| sanitize_filename_part(&c.container.name))
                    .unwrap_or_else(|| "app".to_string());
                let date = Local::now().format("%Y-%m-%d");
                let filename = format!("./{name}-logs-{date}.log");
                let lines: Vec<String> = self
                    .filtered_log_lines()
                    .into_iter()
                    .map(ToString::to_string)
                    .collect();
                let count = lines.len();
                self.set_status("⟳ Exporting logs…");
                let tx = self.tx.clone();
                tokio::spawn(async move {
                    let content = format!("{}\n", lines.join("\n"));
                    let res = write_export_file(&filename, content.as_bytes());
                    let _ = tx.send(AppEvent::LogsExported {
                        filename,
                        lines: count,
                        result: res,
                    });
                });
            }
            (KeyCode::Char('t'), false) => {
                self.show_timestamps = !self.show_timestamps;
                self.set_status(if self.show_timestamps {
                    "Timestamps: ON"
                } else {
                    "Timestamps: OFF"
                });
                if let Some(c) = self.selected_container() {
                    let id = c.container.id.clone();
                    self.log_lines.clear();
                    self.log_scroll = 0;
                    self.recompute_log_matches();
                    self.start_log_stream(id);
                }
            }
            (KeyCode::Char('r'), true) => {
                self.log_regex_search = !self.log_regex_search;
                self.set_status(if self.log_regex_search {
                    "Regex search: ON"
                } else {
                    "Regex search: OFF"
                });
                self.recompile_log_regex();
                self.recompute_log_matches();
            }
            (KeyCode::Char('!'), false) => {
                self.log_severity_filter = (self.log_severity_filter + 1) % 4;
                let names = ["ALL", "INFO+", "WARN+", "ERROR only"];
                self.set_status(format!(
                    "Severity filter: {}",
                    names[self.log_severity_filter]
                ));
                self.recompute_log_matches();
            }
            (KeyCode::Char('n'), false) => {
                if self.log_match_count > 0 && !self.log_match_line_indices.is_empty() {
                    self.log_match_index = (self.log_match_index % self.log_match_count) + 1;
                    self.log_scroll = self.log_match_line_indices[self.log_match_index - 1];
                    self.log_follow = false;
                    self.set_status(format!(
                        "Match [{}/{}]",
                        self.log_match_index, self.log_match_count
                    ));
                }
            }
            (KeyCode::Char('N'), false) => {
                if self.log_match_count > 0 && !self.log_match_line_indices.is_empty() {
                    self.log_match_index = ((self.log_match_index + self.log_match_count - 2)
                        % self.log_match_count)
                        + 1;
                    self.log_scroll = self.log_match_line_indices[self.log_match_index - 1];
                    self.log_follow = false;
                    self.set_status(format!(
                        "Match [{}/{}]",
                        self.log_match_index, self.log_match_count
                    ));
                }
            }
            (KeyCode::Esc, false) => {
                if !self.log_search_query.is_empty() {
                    self.log_search_query.clear();
                    self.log_compiled_regex = None;
                    self.log_regex_error.clear();
                    self.recompute_log_matches();
                    return;
                }
                self.cancel_stream();
                self.active_panel = Panel::List;
                self.log_lines.clear();
                self.log_scroll = 0;
                self.recompute_log_matches();
            }
            (KeyCode::Char('f'), false) => {
                self.log_follow = !self.log_follow;
                if self.log_follow {
                    self.scroll_logs_to_bottom();
                    self.set_status("Follow: ON");
                } else {
                    self.set_status("Follow: OFF");
                }
            }
            (KeyCode::Char('g'), false) | (KeyCode::Home, false) => {
                self.log_scroll = 0;
                self.log_follow = false;
            }
            (KeyCode::Up, false) | (KeyCode::Char('k'), false) => {
                self.log_scroll = self.log_scroll.saturating_sub(1);
                self.log_follow = false;
            }
            (KeyCode::Down, false) | (KeyCode::Char('j'), false) => {
                self.log_scroll = (self.log_scroll + 1).min(max_scroll);
                if self.log_scroll >= max_scroll {
                    self.log_follow = true;
                }
            }
            (KeyCode::PageUp, false) | (KeyCode::Char('u'), true) => {
                self.log_scroll = self.log_scroll.saturating_sub(vh.max(1));
                self.log_follow = false;
            }
            (KeyCode::PageDown, false) | (KeyCode::Char('d'), true) => {
                self.log_scroll = (self.log_scroll + vh.max(1)).min(max_scroll);
                if self.log_scroll >= max_scroll {
                    self.log_follow = true;
                }
            }
            (KeyCode::End, false) | (KeyCode::Char('G'), false) => {
                self.scroll_logs_to_bottom();
                self.log_follow = true;
            }
            _ => {}
        }
    }

    fn handle_filter_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.filtering = false;
                self.filter_query.clear();
                self.cursor = 0;
                self.ensure_cursor_visible();
            }
            KeyCode::Enter => {
                self.filtering = false;
            }
            KeyCode::Up | KeyCode::Down => {
                self.filtering = false;
                self.handle_list_keys(key);
            }
            KeyCode::Backspace => {
                self.filter_query.pop();
                self.ensure_cursor_visible();
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && self.filter_query.chars().count() < 50 =>
            {
                self.filter_query.push(c);
                self.ensure_cursor_visible();
            }
            _ => {}
        }
    }

    fn handle_log_search_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.log_searching = false;
                self.log_search_query.clear();
                self.log_compiled_regex = None;
                self.log_regex_error.clear();
                self.recompute_log_matches();
            }
            KeyCode::Enter => {
                self.log_searching = false;
                self.recompute_log_matches();
            }
            KeyCode::Backspace => {
                self.log_search_query.pop();
                self.recompile_log_regex();
                self.recompute_log_matches();
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && self.log_search_query.chars().count() < 50 =>
            {
                self.log_search_query.push(c);
                self.recompile_log_regex();
                self.recompute_log_matches();
            }
            _ => {}
        }
    }

    fn handle_inspect_keys(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match (key.code, ctrl) {
            (KeyCode::Esc, false) | (KeyCode::Char('q'), false) | (KeyCode::Char('i'), false) => {
                self.show_inspect = false;
                self.inspect_content.clear();
            }
            (KeyCode::Tab, false) => {
                self.inspect_raw_mode = !self.inspect_raw_mode;
                self.inspect_scroll = 0;
            }
            (KeyCode::Char('y'), false) => {
                if !self.inspect_content.is_empty() {
                    if clipboard::write(&self.inspect_content).is_err() {
                        self.set_status("✗ Clipboard not available");
                    } else {
                        self.set_status("📋 Inspect JSON copied");
                    }
                }
            }
            _ => scroll_offset(&mut self.inspect_scroll, key),
        }
    }

    fn handle_remove_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.confirm_remove = false;
                if let Some(c) = self.selected_container() {
                    let id = c.container.id.clone();
                    let name = c.container.name.clone();
                    self.mark_container_loading(&id);
                    self.set_status(format!("⟳ removing {name}…"));
                    self.spawn_container_action(id, "remove");
                }
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                self.confirm_remove = false;
            }
            _ => {}
        }
    }

    fn handle_batch_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                let action = self.confirm_batch_action.take().unwrap_or_default();
                let proj = std::mem::take(&mut self.batch_project_name);

                if action == "compose_down" {
                    self.set_status(format!("⟳ compose down for {proj}…"));
                    for item in &mut self.containers {
                        if item.container.compose_project == proj {
                            item.loading = true;
                        }
                    }
                    self.spawn_compose(proj, "down");
                    return;
                }

                let mut ids = Vec::new();
                for item in &mut self.containers {
                    if item.container.compose_project == proj {
                        ids.push(item.container.id.clone());
                        item.loading = true;
                    }
                }
                if ids.is_empty() {
                    return;
                }
                let real_action = action.strip_prefix("batch_").unwrap_or(&action).to_string();
                self.set_status(format!("⟳ {real_action} all containers in {proj}…"));
                self.spawn_batch_action(proj, real_action, ids);
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                self.confirm_batch_action = None;
                self.batch_project_name.clear();
            }
            _ => {}
        }
    }

    fn handle_clear_logs_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') => {
                self.confirm_clear_logs = false;
                if let Some(c) = self.selected_container() {
                    let id = c.container.id.clone();
                    let name = c.container.name.clone();
                    self.cancel_stream();
                    self.set_status(format!("⟳ Clearing {} logs for {name}…", self.engine));
                    self.spawn_clear_logs(id);
                }
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.confirm_clear_logs = false;
                if let Some(c) = self.selected_container() {
                    let id = c.container.id.clone();
                    let name = c.container.name.clone();
                    self.log_cleared_view.insert(id.clone());
                    self.log_lines.clear();
                    self.log_scroll = 0;
                    self.recompute_log_matches();
                    self.set_status(format!("✓ Log view cleared for {name} (new logs only)"));
                    self.start_log_stream(id);
                }
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                self.confirm_clear_logs = false;
            }
            _ => {}
        }
    }

    fn handle_port_conflict_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                self.confirm_port_conflict = false;
                let target_id = std::mem::take(&mut self.pending_start_target);
                if let Some(c) = self.container_by_id(&target_id).cloned() {
                    self.start_container_optimistic(&c.container.id, &c.container.name);
                }
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                self.confirm_port_conflict = false;
                self.pending_start_target.clear();
                self.set_status("Port conflict start cancelled");
            }
            _ => {}
        }
    }

    fn handle_prune_modal_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                self.show_prune_modal = false;
                if self.provider.is_none() {
                    self.set_status("✗ No container engine connected");
                    return;
                }
                self.set_status("⟳ running system prune…");
                self.spawn_prune(self.prune_all);
            }
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.prune_all = !self.prune_all;
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc | KeyCode::Char('q') => {
                self.show_prune_modal = false;
                self.set_status("System prune cancelled");
            }
            _ => {}
        }
    }

    fn handle_theme_menu_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('T') => {
                self.show_theme_menu = false;
                self.theme = Theme::by_name(&self.initial_theme);
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.theme_cursor > 0 {
                    self.theme_cursor -= 1;
                } else {
                    self.theme_cursor = THEMES.len() - 1;
                }
                self.theme = Theme::from_spec(THEMES[self.theme_cursor]);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.theme_cursor = (self.theme_cursor + 1) % THEMES.len();
                self.theme = Theme::from_spec(THEMES[self.theme_cursor]);
            }
            KeyCode::Enter => {
                let selected = THEMES[self.theme_cursor];
                self.cfg.theme = selected.name.to_string();
                self.theme = Theme::from_spec(selected);
                self.show_theme_menu = false;
                match config::save(&self.cfg) {
                    Ok(()) => self.set_status(format!("✓ Theme set to {}", selected.name)),
                    Err(e) => self.set_status(format!("✗ Failed to save config: {e}")),
                }
            }
            _ => {}
        }
    }

    fn handle_env_modal_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('E') | KeyCode::Char('e') => {
                self.show_env_modal = false;
            }
            KeyCode::Char('m') => {
                self.env_mask_secrets = !self.env_mask_secrets;
                self.set_status(if self.env_mask_secrets {
                    "🔒 Secrets masked"
                } else {
                    "🔓 Secrets revealed"
                });
            }
            _ => scroll_offset(&mut self.env_scroll, key),
        }
    }

    fn handle_health_modal_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('H') | KeyCode::Char('h') => {
                self.show_health_modal = false;
            }
            _ => scroll_offset(&mut self.health_scroll, key),
        }
    }

    fn handle_graph_modal_keys(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('M') | KeyCode::Char('m') => {
                self.show_graph_modal = false;
            }
            _ => scroll_offset(&mut self.graph_scroll, key),
        }
    }

    fn handle_help_keys(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match (key.code, ctrl) {
            (KeyCode::Char('c'), true) => {
                self.quitting = true;
                self.cancel_stream();
            }
            (KeyCode::Esc, false) => {
                if !self.help_search_query.is_empty() {
                    self.help_search_query.clear();
                    self.help_scroll = 0;
                } else {
                    self.show_help = false;
                }
            }
            (KeyCode::Char('?'), false) | (KeyCode::Char('p'), true) => {
                self.show_help = false;
                self.help_search_query.clear();
            }
            (KeyCode::Up, false) => {
                self.help_scroll = self.help_scroll.saturating_sub(1);
            }
            (KeyCode::Down, false) => {
                self.help_scroll = self.help_scroll.saturating_add(1);
            }
            (KeyCode::PageUp, false) => {
                self.help_scroll = self.help_scroll.saturating_sub(6);
            }
            (KeyCode::PageDown, false) | (KeyCode::Char('d'), true) => {
                self.help_scroll = self.help_scroll.saturating_add(6);
            }
            (KeyCode::Char('u'), true) => {
                if !self.help_search_query.is_empty() {
                    self.help_search_query.clear();
                    self.help_scroll = 0;
                } else {
                    self.help_scroll = self.help_scroll.saturating_sub(6);
                }
            }
            (KeyCode::Home, false) => self.help_scroll = 0,
            (KeyCode::End, false) => self.help_scroll = usize::MAX / 2,
            (KeyCode::Backspace, false) => {
                self.help_search_query.pop();
                self.help_scroll = 0;
            }
            (KeyCode::Char(c), false)
                if is_valid_help_char(c) && self.help_search_query.chars().count() < 50 =>
            {
                self.help_search_query.push(c);
                self.help_scroll = 0;
            }
            _ => {}
        }
    }

    fn handle_settings_modal_keys(&mut self, key: KeyEvent) {
        if self.settings_editing {
            match key.code {
                KeyCode::Esc => {
                    self.settings_editing = false;
                }
                KeyCode::Enter => {
                    let val = self.settings_input.trim();
                    match self.settings_cursor {
                        1 => {
                            if let Ok(n) = val.parse::<u64>()
                                && n > 0
                            {
                                self.cfg.metrics_interval = n;
                                self.refresh_interval = Duration::from_secs(n);
                            }
                        }
                        2 => {
                            if let Ok(n) = val.parse::<usize>()
                                && n > 0
                            {
                                self.cfg.log_line_limit = n;
                                self.log_line_limit = n;
                            }
                        }
                        3 => {
                            if let Ok(n) = val.parse::<usize>()
                                && n > 0
                            {
                                self.cfg.log_tail_limit = n;
                            }
                        }
                        _ => {}
                    }
                    self.settings_editing = false;
                    self.cfg = self.cfg.clone().normalized();
                    let _ = config::save(&self.cfg);
                    self.set_status("✓ Setting updated");
                }
                KeyCode::Backspace => {
                    self.settings_input.pop();
                }
                KeyCode::Char(c)
                    if !key.modifiers.contains(KeyModifiers::CONTROL)
                        && self.settings_input.chars().count() < 40 =>
                {
                    self.settings_input.push(c);
                }
                _ => {}
            }
            return;
        }

        const NUM_SETTINGS: usize = 5;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('S') => {
                self.show_settings_modal = false;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.settings_cursor > 0 {
                    self.settings_cursor -= 1;
                } else {
                    self.settings_cursor = NUM_SETTINGS - 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.settings_cursor = (self.settings_cursor + 1) % NUM_SETTINGS;
            }
            KeyCode::Left | KeyCode::Char('h') => match self.settings_cursor {
                0 => {
                    let cur = THEMES
                        .iter()
                        .position(|t| t.name.eq_ignore_ascii_case(&self.cfg.theme))
                        .unwrap_or(0);
                    let prev = if cur > 0 { cur - 1 } else { THEMES.len() - 1 };
                    let spec = THEMES[prev];
                    self.cfg.theme = spec.name.to_string();
                    self.theme = Theme::from_spec(spec);
                    let _ = config::save(&self.cfg);
                    self.set_status(format!("✓ Theme set to {}", spec.name));
                }
                4 => {
                    self.cfg.show_timestamps = !self.cfg.show_timestamps;
                    self.show_timestamps = self.cfg.show_timestamps;
                    let _ = config::save(&self.cfg);
                    self.set_status(format!("Timestamps: {}", self.show_timestamps));
                }
                _ => {}
            },
            KeyCode::Right | KeyCode::Char('l') => match self.settings_cursor {
                0 => {
                    let cur = THEMES
                        .iter()
                        .position(|t| t.name.eq_ignore_ascii_case(&self.cfg.theme))
                        .unwrap_or(0);
                    let next = (cur + 1) % THEMES.len();
                    let spec = THEMES[next];
                    self.cfg.theme = spec.name.to_string();
                    self.theme = Theme::from_spec(spec);
                    let _ = config::save(&self.cfg);
                    self.set_status(format!("✓ Theme set to {}", spec.name));
                }
                4 => {
                    self.cfg.show_timestamps = !self.cfg.show_timestamps;
                    self.show_timestamps = self.cfg.show_timestamps;
                    let _ = config::save(&self.cfg);
                    self.set_status(format!("Timestamps: {}", self.show_timestamps));
                }
                _ => {}
            },
            KeyCode::Enter | KeyCode::Char(' ') => match self.settings_cursor {
                0 => {
                    self.show_settings_modal = false;
                    self.open_theme_menu();
                }
                1 => {
                    self.settings_editing = true;
                    self.settings_input = self.cfg.metrics_interval.to_string();
                }
                2 => {
                    self.settings_editing = true;
                    self.settings_input = self.cfg.log_line_limit.to_string();
                }
                3 => {
                    self.settings_editing = true;
                    self.settings_input = self.cfg.log_tail_limit.to_string();
                }
                4 => {
                    self.cfg.show_timestamps = !self.cfg.show_timestamps;
                    self.show_timestamps = self.cfg.show_timestamps;
                    let _ = config::save(&self.cfg);
                    self.set_status(format!("Timestamps: {}", self.show_timestamps));
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn handle_redis_modal_keys(&mut self, key: KeyEvent) {
        if self.confirm_redis_delete {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.confirm_redis_delete = false;
                    let key_to_del = std::mem::take(&mut self.redis_key_to_delete);
                    self.redis_loading = true;
                    self.set_status(format!("⟳ deleting Redis key {key_to_del}…"));
                    self.spawn_delete_redis_key(self.redis_container_id.clone(), key_to_del);
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_redis_delete = false;
                    self.redis_key_to_delete.clear();
                }
                _ => {}
            }
            return;
        }

        if self.confirm_redis_flush {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.confirm_redis_flush = false;
                    self.redis_loading = true;
                    self.set_status("⟳ flushing all Redis keys…");
                    self.spawn_flush_redis_db(self.redis_container_id.clone());
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_redis_flush = false;
                }
                _ => {}
            }
            return;
        }

        if self.redis_filtering {
            match key.code {
                KeyCode::Esc => {
                    self.redis_filtering = false;
                    self.redis_filter_query.clear();
                    self.redis_cursor = 0;
                    return;
                }
                KeyCode::Enter => {
                    self.redis_filtering = false;
                    return;
                }
                KeyCode::Up | KeyCode::Down => {
                    self.redis_filtering = false;
                }
                KeyCode::Backspace => {
                    self.redis_filter_query.pop();
                    self.redis_cursor = 0;
                    return;
                }
                KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    if self.redis_filter_query.chars().count() < 50 {
                        self.redis_filter_query.push(c);
                        self.redis_cursor = 0;
                    }
                    return;
                }
                _ => return,
            }
        }

        let filtered = self.filtered_redis_keys();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match (key.code, ctrl) {
            (KeyCode::Esc, false) | (KeyCode::Char('q'), false) | (KeyCode::Char('K'), false) => {
                self.show_redis_modal = false;
                self.redis_filtering = false;
                self.redis_filter_query.clear();
            }
            (KeyCode::Char('/'), false) => {
                self.redis_filtering = true;
            }
            (KeyCode::Up, false) | (KeyCode::Char('k'), false) => {
                self.redis_cursor = self.redis_cursor.saturating_sub(1);
            }
            (KeyCode::Down, false) | (KeyCode::Char('j'), false) => {
                if self.redis_cursor + 1 < filtered.len() {
                    self.redis_cursor += 1;
                }
            }
            (KeyCode::PageUp, false) | (KeyCode::Char('u'), true) => {
                self.redis_cursor = self.redis_cursor.saturating_sub(5);
            }
            (KeyCode::PageDown, false) | (KeyCode::Char('d'), true) => {
                if !filtered.is_empty() {
                    self.redis_cursor = (self.redis_cursor + 5).min(filtered.len() - 1);
                }
            }
            (KeyCode::Home, false) | (KeyCode::Char('g'), false) => {
                self.redis_cursor = 0;
            }
            (KeyCode::End, false) | (KeyCode::Char('G'), false) => {
                self.redis_cursor = filtered.len().saturating_sub(1);
            }
            (KeyCode::Char('r'), false) => {
                self.redis_loading = true;
                self.set_status("⟳ refreshing Redis keys…");
                self.spawn_load_redis_keys(self.redis_container_id.clone());
            }
            (KeyCode::Char('d'), false) | (KeyCode::Delete, false) => {
                if let Some(k) = filtered.get(self.redis_cursor) {
                    self.confirm_redis_delete = true;
                    self.redis_key_to_delete = k.clone();
                }
            }
            (KeyCode::Char('X'), false) | (KeyCode::Char('F'), false)
                if !self.redis_keys.is_empty() =>
            {
                self.confirm_redis_flush = true;
            }
            _ => {}
        }
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.show_splash {
            return;
        }

        match mouse.kind {
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let now = Instant::now();
                if let Some(last) = self.last_wheel_time
                    && now.duration_since(last) < WHEEL_DEBOUNCE
                {
                    return;
                }
                self.last_wheel_time = Some(now);
                let up = mouse.kind == MouseEventKind::ScrollUp;

                if self.show_help {
                    step_scroll(&mut self.help_scroll, up);
                    return;
                }
                if self.show_inspect {
                    step_scroll(&mut self.inspect_scroll, up);
                    return;
                }
                if self.show_env_modal {
                    step_scroll(&mut self.env_scroll, up);
                    return;
                }
                if self.show_health_modal {
                    step_scroll(&mut self.health_scroll, up);
                    return;
                }
                if self.show_graph_modal {
                    step_scroll(&mut self.graph_scroll, up);
                    return;
                }
                if self.show_theme_menu {
                    if up && self.theme_cursor > 0 {
                        self.theme_cursor -= 1;
                    } else if !up && self.theme_cursor + 1 < THEMES.len() {
                        self.theme_cursor += 1;
                    }
                    self.theme = Theme::from_spec(THEMES[self.theme_cursor]);
                    return;
                }
                if self.show_settings_modal {
                    if !self.settings_editing {
                        if up && self.settings_cursor > 0 {
                            self.settings_cursor -= 1;
                        } else if !up && self.settings_cursor < 4 {
                            self.settings_cursor += 1;
                        }
                    }
                    return;
                }
                if self.confirm_redis_delete || self.confirm_redis_flush {
                    return;
                }
                if self.show_redis_modal {
                    if !self.redis_filtering {
                        let len = self.filtered_redis_keys().len();
                        if len > 0 {
                            if up && self.redis_cursor > 0 {
                                self.redis_cursor -= 1;
                            } else if !up && self.redis_cursor + 1 < len {
                                self.redis_cursor += 1;
                            }
                        }
                    }
                    return;
                }
                if self.has_any_modal() || self.filtering || self.log_searching {
                    return;
                }

                if mouse.column < self.left_panel_width() {
                    self.active_panel = Panel::List;
                    let nodes_len = self.visible_tree_nodes().len();
                    if nodes_len == 0 {
                        return;
                    }
                    let next = if up {
                        self.cursor.saturating_sub(1)
                    } else {
                        (self.cursor + 1).min(nodes_len - 1)
                    };
                    if next != self.cursor {
                        self.cursor = next;
                        self.ensure_cursor_visible();
                        self.select_and_stream_container_logs();
                    }
                } else {
                    self.active_panel = Panel::Logs;
                    self.log_follow = false;
                    let total = self.filtered_log_lines().len();
                    let max_scroll = total.saturating_sub(self.log_view_height.max(1));
                    if up {
                        self.log_scroll = self.log_scroll.saturating_sub(1);
                    } else {
                        self.log_scroll = (self.log_scroll + 1).min(max_scroll);
                    }
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if self.has_any_modal() {
                    return;
                }
                if mouse.column < self.left_panel_width() {
                    self.active_panel = Panel::List;
                } else if self.active_panel != Panel::Logs {
                    self.active_panel = Panel::Logs;
                    self.log_follow = true;
                    self.scroll_logs_to_bottom();
                    if self.selected_container().is_some() && self.active_stream_cancel.is_none() {
                        self.select_and_stream_container_logs();
                    }
                }
            }
            _ => {}
        }
    }

    fn mark_container_loading(&mut self, id: &str) {
        for item in &mut self.containers {
            if item.container.id == id {
                item.loading = true;
                break;
            }
        }
    }

    fn start_container_optimistic(&mut self, id: &str, name: &str) {
        for item in &mut self.containers {
            if item.container.id == id {
                item.loading = true;
                item.starting = true;
                break;
            }
        }
        sort_container_items(&mut self.containers);
        let nodes = self.visible_tree_nodes();
        if let Some(pos) = nodes.iter().position(|n| match n {
            TreeNode::ContainerItem { container_idx, .. } => {
                self.containers[*container_idx].container.id == id
            }
            _ => false,
        }) {
            self.cursor = pos;
            self.ensure_cursor_visible();
        }
        self.set_status(format!("⟳ starting {name}…"));
        self.spawn_container_action(id.to_string(), "start");
    }
}

fn step_scroll(offset: &mut usize, up: bool) {
    if up {
        *offset = offset.saturating_sub(1);
    } else {
        *offset = offset.saturating_add(1);
    }
}

fn scroll_offset(offset: &mut usize, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match (key.code, ctrl) {
        (KeyCode::Up, false) | (KeyCode::Char('k'), false) => {
            *offset = offset.saturating_sub(1);
        }
        (KeyCode::Down, false) | (KeyCode::Char('j'), false) => {
            *offset = offset.saturating_add(1);
        }
        (KeyCode::PageUp, false) | (KeyCode::Char('u'), true) => {
            *offset = offset.saturating_sub(10);
        }
        (KeyCode::PageDown, false) | (KeyCode::Char('d'), true) => {
            *offset = offset.saturating_add(10);
        }
        (KeyCode::Home, false) | (KeyCode::Char('g'), false) => {
            *offset = 0;
        }
        (KeyCode::End, false) | (KeyCode::Char('G'), false) => {
            *offset = usize::MAX / 2;
        }
        _ => {}
    }
}

fn is_valid_help_char(c: char) -> bool {
    if "[]<>;~\\`^=".contains(c) {
        return false;
    }
    c.is_alphanumeric() || " -_/+.:@".contains(c)
}

fn write_export_file(path: &str, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())
}

fn open_in_browser(port: &str) {
    let Ok(port_num) = port.parse::<u16>() else {
        logging::error(&format!("invalid port for browser: {port}"));
        return;
    };
    if port_num == 0 {
        return;
    }
    let url = format!("http://localhost:{port_num}");
    tokio::spawn(async move {
        #[cfg(target_os = "macos")]
        let _ = tokio::process::Command::new("open")
            .arg(&url)
            .status()
            .await;
        #[cfg(target_os = "windows")]
        let _ = tokio::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .status()
            .await;
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let _ = tokio::process::Command::new("xdg-open")
            .arg(&url)
            .status()
            .await;
    });
}
