use std::collections::HashMap;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tokio::sync::mpsc;

use monobox::adapters::engine::{
    clean_ports, is_docker_json_log_path, parse_docker_json, parse_docker_state,
    parse_health_status, parse_redis_keys_output, parse_running_for, validate_arg,
    validate_redis_key,
};
use monobox::adapters::tui::state::{
    App, AppEvent, Panel, TreeNode, container_icon_and_label, extract_host_port, format_bytes,
    format_clean_ports, is_sensitive_key, mask_value, match_severity, parse_cpu_val,
    parse_mem_bytes_val, parse_mem_perc_val,
};
use monobox::adapters::tui::view;
use monobox::domain::{
    Container, ContainerStats, ContainerStatus, Engine, HealthStatus, parse_inspect_details,
};
use monobox::pkg::config::{Config, load_from_path, save_to_path};
use monobox::pkg::ui::sparkline::{parse_percent, render_mini_bar, render_styled_sparkline};
use monobox::pkg::ui::theme::{THEMES, Theme};

fn make_container(id: &str, name: &str, image: &str, status: ContainerStatus) -> Container {
    Container {
        id: id.to_string(),
        name: name.to_string(),
        image: image.to_string(),
        status,
        health: HealthStatus::None,
        running_for: "2 hours".to_string(),
        engine: Engine::Docker,
        cpu: String::new(),
        mem: String::new(),
        ports: String::new(),
        labels: HashMap::new(),
        compose_project: String::new(),
    }
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn test_parse_docker_json_and_labels() {
    let raw = r#"{"ID":"abc123456789000","Names":"/api-server","Image":"node:20","State":"running","Status":"Up 3 hours (healthy)","Ports":"0.0.0.0:8080->8080/tcp, :::8080->8080/tcp","Labels":"com.docker.compose.project=my-stack,env=dev"}
{"ID":"def456789000111","Names":"redis-cache","Image":"redis:7-alpine","State":"exited","Status":"Exited (0) 2 hours ago","Ports":"6379/tcp","Labels":{"io.podman.compose.project":"pod-stack"}}"#;

    let list = parse_docker_json(raw, Engine::Docker);
    assert_eq!(list.len(), 2);

    assert_eq!(list[0].name, "api-server");
    assert_eq!(list[0].status, ContainerStatus::Running);
    assert_eq!(list[0].health, HealthStatus::Healthy);
    assert_eq!(list[0].compose_project, "my-stack");
    assert_eq!(list[0].ports, "8080->8080/tcp");

    assert_eq!(list[1].name, "redis-cache");
    assert_eq!(list[1].status, ContainerStatus::Exited);
    assert_eq!(list[1].compose_project, "pod-stack");
    assert!(list[1].is_redis());
}

#[test]
fn test_parse_inspect_details_array_and_object() {
    let raw = r#"[{
        "Created": "2026-01-01T00:00:00Z",
        "Platform": "linux",
        "Driver": "overlay2",
        "RestartCount": 2,
        "LogPath": "/var/lib/docker/containers/abc/abc-json.log",
        "Config": {
            "Image": "postgres:16",
            "Hostname": "pg-host",
            "User": "postgres",
            "WorkingDir": "/var/lib/postgresql",
            "Entrypoint": ["docker-entrypoint.sh"],
            "Cmd": ["postgres"],
            "Env": ["POSTGRES_PASSWORD=supersecret", "PGDATA=/var/lib/postgresql/data"],
            "Labels": {"app": "db"}
        },
        "HostConfig": {
            "RestartPolicy": {"Name": "unless-stopped"},
            "LogConfig": {"Type": "json-file"}
        },
        "Mounts": [{"Type": "volume", "Source": "pgdata", "Destination": "/var/lib/postgresql/data", "Mode": "rw"}],
        "NetworkSettings": {
            "Networks": {
                "backend": {"IPAddress": "172.18.0.2", "Gateway": "172.18.0.1"}
            }
        },
        "State": {
            "ExitCode": 0,
            "StartedAt": "2026-01-01T00:01:00Z",
            "Health": {
                "Status": "healthy",
                "FailingStreak": 0,
                "Log": [{"Start": "t1", "End": "t2", "ExitCode": 0, "Output": "ok"}]
            }
        }
    }]"#;

    let details = parse_inspect_details(raw);
    assert_eq!(details.image, "postgres:16");
    assert_eq!(details.restart_policy, "unless-stopped");
    assert_eq!(details.restart_count, 2);
    assert_eq!(details.networks.len(), 1);
    assert_eq!(details.networks[0].ip_address, "172.18.0.2");
    assert_eq!(details.mounts.len(), 1);
    assert_eq!(details.env.len(), 2);
    let h = details.health.expect("health present");
    assert_eq!(h.status, HealthStatus::Healthy);
    assert_eq!(h.log.len(), 1);
}

#[test]
fn test_engine_helpers_and_validation() {
    assert!(validate_arg("id", "abc123").is_ok());
    assert!(validate_arg("id", "").is_err());
    assert!(validate_arg("id", "--force").is_err());
    assert!(validate_arg("id", "abc\ndef").is_err());

    assert!(validate_redis_key("session:123").is_ok());
    assert!(validate_redis_key("").is_err());
    assert!(validate_redis_key("bad\0key").is_err());

    assert_eq!(
        clean_ports("0.0.0.0:5432->5432/tcp, :::5432->5432/tcp"),
        "5432->5432/tcp"
    );
    assert_eq!(parse_docker_state("RUNNING"), ContainerStatus::Running);
    assert_eq!(parse_docker_state("paused"), ContainerStatus::Paused);
    assert_eq!(
        parse_health_status("Up 2m (unhealthy)"),
        HealthStatus::Unhealthy
    );
    assert_eq!(parse_running_for("Up 4 hours"), "4 hours");
    assert_eq!(
        parse_redis_keys_output("z:key\na:key\n\nm:key\n"),
        vec!["a:key", "m:key", "z:key"]
    );
    assert!(is_docker_json_log_path(
        "/var/lib/docker/containers/1234/1234-json.log"
    ));
    assert!(!is_docker_json_log_path("/tmp/not-docker.log"));
}

#[test]
fn test_config_roundtrip_and_normalization() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");

    let cfg = Config {
        theme: "Dracula".to_string(),
        metrics_interval: 10,
        log_line_limit: 500,
        log_tail_limit: 200,
        show_timestamps: true,
    };
    save_to_path(&path, &cfg).unwrap();

    let loaded = load_from_path(&path).unwrap();
    assert_eq!(loaded, cfg);

    let clamped = Config {
        theme: "  \n ".to_string(),
        metrics_interval: 0,
        log_line_limit: 1,
        log_tail_limit: 999_999,
        show_timestamps: false,
    }
    .normalized();
    assert_eq!(clamped.theme, "Tokyo Night");
    assert_eq!(clamped.metrics_interval, 1);
    assert_eq!(clamped.log_line_limit, 10);
    assert_eq!(clamped.log_tail_limit, 10_000);
}

#[test]
fn test_sparkline_and_theme() {
    let theme = Theme::by_name("Tokyo Night");
    assert_eq!(THEMES.len(), 8);
    assert_eq!(Theme::by_name("unknown-theme").name, "Tokyo Night");
    assert_eq!(Theme::by_name("dracula").name, "Dracula");
    assert_eq!(Theme::by_name("catppuccin mocha").name, "Catppuccin Mocha");
    assert_eq!(Theme::by_name("rose pine").name, "Rose Pine");

    assert_eq!(parse_percent("42.5%"), Some(42.5));
    assert_eq!(parse_percent("128MiB / 4GiB (12.3%)"), Some(12.3));
    assert_eq!(parse_percent("N/A"), None);

    let spark = render_styled_sparkline(&[10.0, 50.0, 80.0, 95.0], 10, &theme);
    assert!(!spark.is_empty());
    let bar = render_mini_bar(65.0, 8, &theme);
    assert_eq!(bar.len(), 2);
}

#[test]
fn test_port_conflict_and_secret_masking() {
    let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
    let mut app = App::new(None, "docker".to_string(), Config::default(), tx);

    let mut c1 = make_container("id1", "web-1", "nginx", ContainerStatus::Running);
    c1.ports = "0.0.0.0:8080->80/tcp".to_string();
    let mut c2 = make_container("id2", "web-2", "nginx", ContainerStatus::Exited);
    c2.ports = "0.0.0.0:8080->80/tcp".to_string();

    app.apply_containers_loaded(vec![c1, c2]);
    let stopped = app.container_by_id("id2").unwrap();
    let conflict = app.detect_port_conflict(stopped);
    assert_eq!(conflict, Some(("web-1".to_string(), "8080".to_string())));

    assert_eq!(
        extract_host_port("0.0.0.0:5115->8080/tcp"),
        Some("5115".to_string())
    );
    let (clean, official) = format_clean_ports("0.0.0.0:5115->8080/tcp, :::5115->8080/tcp");
    assert_eq!(clean, "5115 ➔ 8080/tcp");
    assert_eq!(official, "5115");

    assert!(is_sensitive_key("DATABASE_URL"));
    assert!(is_sensitive_key("JWT_SECRET"));
    assert!(!is_sensitive_key("APP_ENV"));
    assert_eq!(mask_value("abcd"), "••••••••");
    assert_eq!(mask_value("supersecret"), "su••••••et");
}

#[test]
fn test_tui_tree_grouping_filtering_modals_and_rendering() {
    let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
    let mut app = App::new(None, "docker".to_string(), Config::default(), tx);
    app.show_splash = false;

    let mut c1 = make_container("id1", "app-api", "node:20", ContainerStatus::Running);
    c1.compose_project = "demo".to_string();
    let mut c2 = make_container("id2", "app-redis", "redis:7", ContainerStatus::Running);
    c2.compose_project = "demo".to_string();
    let c3 = make_container(
        "id3",
        "standalone-pg",
        "postgres:16",
        ContainerStatus::Exited,
    );

    app.apply_containers_loaded(vec![c1, c2, c3]);
    let nodes = app.visible_tree_nodes();
    assert_eq!(nodes.len(), 4); // 1 header + 2 compose + 1 standalone
    assert!(matches!(nodes[0], TreeNode::ProjectHeader { .. }));

    // Collapse group with space
    app.handle_key(key(KeyCode::Char(' ')));
    assert_eq!(app.visible_tree_nodes().len(), 2);

    // Re-expand group
    app.handle_key(key(KeyCode::Char(' ')));
    assert_eq!(app.visible_tree_nodes().len(), 4);

    // Move to redis container and check icon
    app.cursor = 2;
    let selected = app.selected_container().unwrap();
    assert_eq!(
        container_icon_and_label(&selected.container),
        ("⚡", "Redis")
    );

    // Apply stats and verify history
    let mut stats = HashMap::new();
    stats.insert(
        "id2".to_string(),
        ContainerStats {
            cpu: "12.5%".to_string(),
            mem: "64MiB / 1GiB".to_string(),
            mem_perc: "6.25%".to_string(),
        },
    );
    app.apply_stats(&stats);
    let (cpu_h, mem_h) = app.get_stats_history("id2");
    assert_eq!(cpu_h, &[12.5]);
    assert_eq!(mem_h, &[6.25]);

    // Check severity & formatting helpers
    assert!(match_severity("2026-01-01 ERROR failed", 3));
    assert!(!match_severity("2026-01-01 INFO ok", 3));
    assert_eq!(parse_cpu_val("15.2%"), 15.2);
    assert_eq!(parse_mem_perc_val("64MiB / 1GiB (6.25%)"), 6.25);
    assert!(parse_mem_bytes_val("64MiB / 1GiB") > 0.0);
    assert_eq!(format_bytes(1024.0 * 1024.0), "1.0 MiB");

    // Render main dashboard + help + settings + theme + graph + prune modals without panic
    let backend = TestBackend::new(120, 36);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| view::draw(f, &mut app)).unwrap();

    // Open Help modal
    app.handle_key(key(KeyCode::Char('?')));
    assert!(app.show_help);
    terminal.draw(|f| view::draw(f, &mut app)).unwrap();
    app.handle_key(key(KeyCode::Esc));
    assert!(!app.show_help);

    // Open Theme menu
    app.handle_key(key(KeyCode::Char('T')));
    assert!(app.show_theme_menu);
    terminal.draw(|f| view::draw(f, &mut app)).unwrap();
    app.handle_key(key(KeyCode::Esc));
    assert!(!app.show_theme_menu);

    // Open Settings modal
    app.handle_key(key(KeyCode::Char('S')));
    assert!(app.show_settings_modal);
    terminal.draw(|f| view::draw(f, &mut app)).unwrap();
    app.handle_key(key(KeyCode::Esc));
    assert!(!app.show_settings_modal);

    // Open Prune modal
    app.handle_key(key(KeyCode::Char('P')));
    assert!(app.show_prune_modal);
    terminal.draw(|f| view::draw(f, &mut app)).unwrap();
    app.handle_key(key(KeyCode::Esc));
    assert!(!app.show_prune_modal);

    // Switch to Logs panel
    app.handle_key(key(KeyCode::Char('2')));
    assert_eq!(app.active_panel, Panel::Logs);
    app.append_log_line("INFO server started".to_string());
    app.append_log_line("ERROR connection refused".to_string());
    app.recompute_log_matches();
    terminal.draw(|f| view::draw(f, &mut app)).unwrap();
}
