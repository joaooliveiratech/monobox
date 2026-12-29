use std::collections::HashMap;
use std::fs;
use std::path::Path;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::{Color, Modifier};
use serde::Serialize;
use tokio::sync::mpsc;

use monobox::adapters::tui::state::{App, AppEvent, Panel, StatsHistory};
use monobox::adapters::tui::view;
use monobox::domain::{
    Container, ContainerInspectDetails, ContainerStatus, Engine, HealthDetail, HealthLogEntry,
    HealthStatus, MountDetail, NetworkDetail,
};
use monobox::pkg::config::Config;
use monobox::pkg::ui::theme::Theme;

const COLS: u16 = 124;
const ROWS: u16 = 34;

#[derive(Serialize)]
struct CellDump {
    s: String,
    fg: [u8; 3],
    bg: [u8; 3],
    bold: bool,
    dim: bool,
}

#[derive(Serialize)]
struct FrameDump {
    cols: u16,
    rows: u16,
    bg: [u8; 3],
    title: String,
    cells: Vec<CellDump>,
}

fn color_to_rgb(c: Color, fallback: [u8; 3]) -> [u8; 3] {
    match c {
        Color::Rgb(r, g, b) => [r, g, b],
        Color::Black => [0, 0, 0],
        Color::White => [255, 255, 255],
        Color::Red => [247, 118, 142],
        Color::Green => [158, 206, 106],
        Color::Yellow => [224, 175, 104],
        Color::Blue => [122, 162, 247],
        Color::Magenta => [187, 154, 247],
        Color::Cyan => [125, 207, 255],
        Color::Gray => [169, 177, 214],
        Color::DarkGray => [86, 95, 137],
        _ => fallback,
    }
}

fn capture(
    terminal: &mut Terminal<TestBackend>,
    app: &mut App,
    out_dir: &Path,
    name: &str,
    idx: usize,
) {
    terminal.clear().expect("clear frame");
    terminal.draw(|f| view::draw(f, app)).expect("draw frame");
    let buf = terminal.backend().buffer();
    let default_fg = color_to_rgb(app.theme.fg, [192, 202, 245]);
    let default_bg = color_to_rgb(app.theme.bg, [26, 27, 38]);

    let mut cells = Vec::with_capacity((COLS as usize) * (ROWS as usize));
    for y in 0..ROWS {
        for x in 0..COLS {
            let cell = &buf[(x, y)];
            let fg = color_to_rgb(cell.fg, default_fg);
            let bg = color_to_rgb(cell.bg, default_bg);
            let bold = cell.modifier.contains(Modifier::BOLD);
            let dim = cell.modifier.contains(Modifier::DIM);
            cells.push(CellDump {
                s: cell.symbol().to_string(),
                fg,
                bg,
                bold,
                dim,
            });
        }
    }

    let dump = FrameDump {
        cols: COLS,
        rows: ROWS,
        bg: default_bg,
        title: "monobox — docker".to_string(),
        cells,
    };
    let path = out_dir.join(format!("{name}-{idx:02}.json"));
    let json = serde_json::to_vec(&dump).expect("serialize frame");
    fs::write(path, json).expect("write frame");
}

fn sample_containers() -> Vec<Container> {
    vec![
        Container {
            id: "a1b2c3d4e5f60123456789abcdef".to_string(),
            name: "api-gateway".to_string(),
            image: "ghcr.io/joaooliveiratech/api-gateway:v2.4.0".to_string(),
            status: ContainerStatus::Running,
            health: HealthStatus::Healthy,
            running_for: "3 hours (healthy)".to_string(),
            engine: Engine::Docker,
            cpu: "14.20%".to_string(),
            mem: "128.4MiB / 2GiB (6.27%)".to_string(),
            ports: "0.0.0.0:8080->8080/tcp".to_string(),
            labels: HashMap::from([
                (
                    "com.docker.compose.project".to_string(),
                    "platform".to_string(),
                ),
                ("service.tier".to_string(), "edge".to_string()),
            ]),
            compose_project: "platform".to_string(),
        },
        Container {
            id: "b2c3d4e5f60123456789abcdef01".to_string(),
            name: "auth-keycloak".to_string(),
            image: "quay.io/keycloak/keycloak:26.1".to_string(),
            status: ContainerStatus::Running,
            health: HealthStatus::Healthy,
            running_for: "3 hours (healthy)".to_string(),
            engine: Engine::Docker,
            cpu: "6.85%".to_string(),
            mem: "312.0MiB / 2GiB (15.23%)".to_string(),
            ports: "0.0.0.0:8180->8080/tcp".to_string(),
            labels: HashMap::from([(
                "com.docker.compose.project".to_string(),
                "platform".to_string(),
            )]),
            compose_project: "platform".to_string(),
        },
        Container {
            id: "c3d4e5f60123456789abcdef0123".to_string(),
            name: "postgres-primary".to_string(),
            image: "postgres:17-alpine".to_string(),
            status: ContainerStatus::Running,
            health: HealthStatus::Healthy,
            running_for: "2 days (healthy)".to_string(),
            engine: Engine::Docker,
            cpu: "4.40%".to_string(),
            mem: "248.6MiB / 2GiB (12.14%)".to_string(),
            ports: "0.0.0.0:5432->5432/tcp".to_string(),
            labels: HashMap::from([(
                "com.docker.compose.project".to_string(),
                "platform".to_string(),
            )]),
            compose_project: "platform".to_string(),
        },
        Container {
            id: "d4e5f60123456789abcdef012345".to_string(),
            name: "rabbitmq-broker".to_string(),
            image: "rabbitmq:4-management-alpine".to_string(),
            status: ContainerStatus::Running,
            health: HealthStatus::Healthy,
            running_for: "2 days (healthy)".to_string(),
            engine: Engine::Docker,
            cpu: "3.15%".to_string(),
            mem: "96.2MiB / 2GiB (4.70%)".to_string(),
            ports: "0.0.0.0:5672->5672/tcp, 0.0.0.0:15672->15672/tcp".to_string(),
            labels: HashMap::from([(
                "com.docker.compose.project".to_string(),
                "platform".to_string(),
            )]),
            compose_project: "platform".to_string(),
        },
        Container {
            id: "e5f60123456789abcdef01234567".to_string(),
            name: "redis-cache".to_string(),
            image: "redis:7.4-alpine".to_string(),
            status: ContainerStatus::Running,
            health: HealthStatus::Healthy,
            running_for: "2 days (healthy)".to_string(),
            engine: Engine::Docker,
            cpu: "1.95%".to_string(),
            mem: "28.4MiB / 1GiB (2.77%)".to_string(),
            ports: "0.0.0.0:6379->6379/tcp".to_string(),
            labels: HashMap::from([(
                "com.docker.compose.project".to_string(),
                "platform".to_string(),
            )]),
            compose_project: "platform".to_string(),
        },
        Container {
            id: "f60123456789abcdef0123456789".to_string(),
            name: "nginx-ingress".to_string(),
            image: "nginx:1.27-alpine".to_string(),
            status: ContainerStatus::Running,
            health: HealthStatus::None,
            running_for: "5 hours".to_string(),
            engine: Engine::Docker,
            cpu: "0.60%".to_string(),
            mem: "14.2MiB / 512MiB (2.77%)".to_string(),
            ports: "0.0.0.0:80->80/tcp, 0.0.0.0:443->443/tcp".to_string(),
            labels: HashMap::new(),
            compose_project: String::new(),
        },
        Container {
            id: "0123456789abcdef0123456789ab".to_string(),
            name: "billing-migrator".to_string(),
            image: "ghcr.io/joaooliveiratech/billing-migrator:v1.9.2".to_string(),
            status: ContainerStatus::Exited,
            health: HealthStatus::None,
            running_for: "Exited (0) 42 minutes ago".to_string(),
            engine: Engine::Docker,
            cpu: String::new(),
            mem: String::new(),
            ports: String::new(),
            labels: HashMap::new(),
            compose_project: String::new(),
        },
    ]
}

fn sample_inspect_details() -> ContainerInspectDetails {
    ContainerInspectDetails {
        image: "ghcr.io/joaooliveiratech/api-gateway:v2.4.0".to_string(),
        created: "2026-12-29T08:12:04Z".to_string(),
        started_at: "2026-12-29T08:12:05Z".to_string(),
        finished_at: String::new(),
        restart_policy: "unless-stopped".to_string(),
        restart_count: 0,
        exit_code: 0,
        platform: "linux/arm64".to_string(),
        driver: "overlay2".to_string(),
        log_driver: "json-file".to_string(),
        log_path: "/var/lib/docker/containers/a1b2c3d4e5f6/a1b2c3d4e5f6-json.log".to_string(),
        hostname: "api-gateway-01".to_string(),
        working_dir: "/app".to_string(),
        user: "nonroot".to_string(),
        entrypoint: vec!["/app/api-gateway".to_string()],
        command: vec![
            "--port".to_string(),
            "8080".to_string(),
            "--metrics".to_string(),
        ],
        env: vec![
            "APP_ENV=production".to_string(),
            "HTTP_PORT=8080".to_string(),
            "LOG_LEVEL=info".to_string(),
            "DATABASE_URL=postgres://gateway:s3cr3tP@ssw0rd@postgres-primary:5432/platform"
                .to_string(),
            "REDIS_URL=redis://redis-cache:6379/0".to_string(),
            "JWT_SECRET=eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9_prod_signing_key".to_string(),
            "PAYMENT_API_KEY=demo_gateway_key_98a7b6c5d4e3f2a1".to_string(),
            "KEYCLOAK_CLIENT_SECRET=kc_prod_98a7b6c5d4e3f2a1".to_string(),
            "OTEL_EXPORTER_OTLP_ENDPOINT=http://otel-collector:4317".to_string(),
            "RATE_LIMIT_BURST=120".to_string(),
        ],
        mounts: vec![
            MountDetail {
                mount_type: "bind".to_string(),
                source: "/etc/platform/tls".to_string(),
                destination: "/app/certs".to_string(),
                mode: "ro".to_string(),
            },
            MountDetail {
                mount_type: "volume".to_string(),
                source: "gateway_cache".to_string(),
                destination: "/var/cache/gateway".to_string(),
                mode: "rw".to_string(),
            },
        ],
        networks: vec![NetworkDetail {
            name: "platform_default".to_string(),
            ip_address: "172.19.0.14".to_string(),
            gateway: "172.19.0.1".to_string(),
        }],
        labels: HashMap::from([
            (
                "com.docker.compose.project".to_string(),
                "platform".to_string(),
            ),
            (
                "com.docker.compose.service".to_string(),
                "api-gateway".to_string(),
            ),
            (
                "org.opencontainers.image.version".to_string(),
                "2.4.0".to_string(),
            ),
        ]),
        health: Some(HealthDetail {
            status: HealthStatus::Healthy,
            failing_streak: 0,
            log: vec![
                HealthLogEntry {
                    start: "2026-12-29T11:10:00Z".to_string(),
                    end: "2026-12-29T11:10:00Z".to_string(),
                    exit_code: 0,
                    output: "{\"status\":\"ok\",\"db\":\"up\",\"redis\":\"up\"}".to_string(),
                },
                HealthLogEntry {
                    start: "2026-12-29T11:12:00Z".to_string(),
                    end: "2026-12-29T11:12:00Z".to_string(),
                    exit_code: 0,
                    output: "{\"status\":\"ok\",\"db\":\"up\",\"redis\":\"up\"}".to_string(),
                },
            ],
        }),
    }
}

fn sample_logs() -> Vec<String> {
    vec![
        "2026-12-29T11:08:01Z INFO  api-gateway v2.4.0 listening on 0.0.0.0:8080".to_string(),
        "2026-12-29T11:08:02Z INFO  connected to postgres-primary (pool=16) and redis-cache"
            .to_string(),
        "2026-12-29T11:08:14Z INFO  GET /v1/orders/summary status=200 latency=4.2ms".to_string(),
        "2026-12-29T11:08:29Z INFO  POST /v1/auth/token status=200 latency=11.8ms".to_string(),
        "2026-12-29T11:08:45Z WARN  rate limiter near burst threshold client=partner-eu (92/120)"
            .to_string(),
        "2026-12-29T11:09:03Z INFO  GET /v1/catalog/items?limit=50 status=200 latency=3.1ms"
            .to_string(),
        "2026-12-29T11:09:17Z ERROR upstream timeout service=webhook-relay attempt=1/3 latency=2501ms"
            .to_string(),
        "2026-12-29T11:09:19Z WARN  retrying webhook-relay delivery id=evt_9481a backoff=500ms"
            .to_string(),
        "2026-12-29T11:09:20Z INFO  webhook-relay recovered on retry=2 latency=18.4ms".to_string(),
        "2026-12-29T11:09:32Z INFO  GET /v1/healthz status=200 db=ok redis=ok".to_string(),
        "2026-12-29T11:09:44Z INFO  POST /v1/payments/authorize status=201 latency=24.6ms"
            .to_string(),
        "2026-12-29T11:09:58Z ERROR upstream timeout service=invoice-pdf attempt=1/2 latency=3004ms"
            .to_string(),
        "2026-12-29T11:10:01Z INFO  invoice-pdf completed on retry=2 latency=42.0ms".to_string(),
        "2026-12-29T11:10:15Z INFO  GET /v1/metrics status=200 latency=1.9ms".to_string(),
    ]
}

fn sample_raw_json() -> String {
    serde_json::to_string_pretty(&serde_json::json!([{
        "Id": "a1b2c3d4e5f60123456789abcdef",
        "Name": "/api-gateway",
        "State": {
            "Status": "running",
            "Running": true,
            "Health": { "Status": "healthy", "FailingStreak": 0 }
        },
        "Config": {
            "Image": "ghcr.io/joaooliveiratech/api-gateway:v2.4.0",
            "WorkingDir": "/app",
            "User": "nonroot",
            "ExposedPorts": { "8080/tcp": {} }
        },
        "NetworkSettings": {
            "Networks": {
                "platform_default": {
                    "IPAddress": "172.19.0.14",
                    "Gateway": "172.19.0.1"
                }
            }
        }
    }]))
    .expect("pretty json")
}

#[tokio::main]
async fn main() {
    let out_dir = Path::new("target/tour");
    let _ = fs::remove_dir_all(out_dir);
    fs::create_dir_all(out_dir).expect("create target/tour");

    let (tx, _rx) = mpsc::unbounded_channel::<AppEvent>();
    let mut app = App::new(None, "docker".to_string(), Config::default(), tx);
    app.width = COLS;
    app.height = ROWS;
    app.show_splash = false;
    app.loading = false;

    let containers = sample_containers();
    let api_id = containers[0].id.clone();
    let pg_id = containers[2].id.clone();
    app.apply_containers_loaded(containers);
    app.inspect_details_cache
        .insert(api_id.clone(), sample_inspect_details());
    app.inspect_content = sample_raw_json();
    app.log_lines = sample_logs();

    // Rich stats history for sparklines and metrics graph
    app.stats_history.insert(
        api_id.clone(),
        StatsHistory {
            cpu: vec![
                6.2, 8.4, 11.1, 9.8, 15.6, 22.4, 18.9, 14.3, 12.1, 16.8, 28.5, 34.2, 26.7, 19.4,
                15.0, 13.8, 17.2, 14.9, 13.6, 14.2,
            ],
            mem: vec![
                4.8, 4.9, 5.1, 5.2, 5.4, 5.7, 5.8, 5.9, 6.0, 6.1, 6.3, 6.5, 6.4, 6.3, 6.2, 6.2,
                6.3, 6.2, 6.3, 6.27,
            ],
        },
    );
    app.stats_history.insert(
        pg_id,
        StatsHistory {
            cpu: vec![
                3.1, 3.8, 4.2, 5.0, 4.7, 4.1, 3.9, 4.5, 5.2, 4.8, 4.3, 4.0, 4.6, 4.4,
            ],
            mem: vec![
                11.2, 11.4, 11.5, 11.7, 11.8, 11.9, 12.0, 12.0, 12.1, 12.1, 12.1, 12.1, 12.1, 12.14,
            ],
        },
    );

    let backend = TestBackend::new(COLS, ROWS);
    let mut terminal = Terminal::new(backend).expect("test terminal");

    // 1. Dashboard (cursor on api-gateway -> postgres-primary -> api-gateway)
    app.cursor = 1; // api-gateway (index 0 is platform header)
    capture(&mut terminal, &mut app, out_dir, "dashboard", 0);
    app.cursor = 3; // postgres-primary
    capture(&mut terminal, &mut app, out_dir, "dashboard", 1);
    app.cursor = 1; // back to api-gateway for clean still
    capture(&mut terminal, &mut app, out_dir, "dashboard", 2);

    // 2. Live Logs Panel (streaming + search highlight)
    app.active_panel = Panel::Logs;
    app.log_follow = true;
    capture(&mut terminal, &mut app, out_dir, "logs", 0);
    app.log_searching = true;
    app.log_search_query = "timeout".to_string();
    app.recompute_log_matches();
    capture(&mut terminal, &mut app, out_dir, "logs", 1);
    app.log_searching = false;
    app.log_search_query.clear();
    app.recompute_log_matches();
    capture(&mut terminal, &mut app, out_dir, "logs", 2);

    // 3. Container Inspect Modal (structured + raw JSON)
    app.active_panel = Panel::List;
    app.show_inspect = true;
    app.inspect_raw_mode = false;
    app.inspect_scroll = 0;
    capture(&mut terminal, &mut app, out_dir, "inspect", 0);
    app.inspect_raw_mode = true;
    capture(&mut terminal, &mut app, out_dir, "inspect", 1);
    app.inspect_raw_mode = false;
    capture(&mut terminal, &mut app, out_dir, "inspect", 2);
    app.show_inspect = false;

    // 4. Environment Variables & Secret Masking
    app.show_env_modal = true;
    app.env_mask_secrets = true;
    app.env_scroll = 0;
    capture(&mut terminal, &mut app, out_dir, "env", 0);
    app.env_mask_secrets = false;
    capture(&mut terminal, &mut app, out_dir, "env", 1);
    app.env_mask_secrets = true;
    capture(&mut terminal, &mut app, out_dir, "env", 2);
    app.show_env_modal = false;

    // 5. Historical Metrics Graph
    app.show_graph_modal = true;
    app.graph_scroll = 0;
    capture(&mut terminal, &mut app, out_dir, "metrics", 0);
    app.show_graph_modal = false;

    // 6. Confirmation Safeguard (floating over dimmed dashboard)
    app.confirm_remove = true;
    capture(&mut terminal, &mut app, out_dir, "confirm", 0);
    app.confirm_remove = false;

    // 7. Settings & 8 Curated Dark Themes
    app.show_settings_modal = true;
    app.settings_cursor = 0;
    capture(&mut terminal, &mut app, out_dir, "settings", 0);
    app.cfg.theme = "Catppuccin Mocha".to_string();
    app.theme = Theme::by_name("Catppuccin Mocha");
    capture(&mut terminal, &mut app, out_dir, "settings", 1);
    app.cfg.theme = "Dracula".to_string();
    app.theme = Theme::by_name("Dracula");
    capture(&mut terminal, &mut app, out_dir, "settings", 2);
    app.cfg.theme = "Tokyo Night".to_string();
    app.theme = Theme::by_name("Tokyo Night");
    capture(&mut terminal, &mut app, out_dir, "settings", 3);
    app.show_settings_modal = false;

    // 8. Shortcuts Reference Overlay
    app.show_help = true;
    app.help_search_query.clear();
    app.help_scroll = 0;
    capture(&mut terminal, &mut app, out_dir, "shortcuts", 0);

    println!("Captured MonoBox tour frames in {}", out_dir.display());
}
