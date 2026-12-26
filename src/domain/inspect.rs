use std::collections::HashMap;

use serde::Deserialize;

use super::{
    ContainerInspectDetails, HealthDetail, HealthLogEntry, HealthStatus, MountDetail, NetworkDetail,
};

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawDockerInspect {
    created: String,
    platform: String,
    driver: String,
    restart_count: i32,
    log_path: String,
    config: Option<RawConfig>,
    host_config: Option<RawHostConfig>,
    mounts: Vec<RawMount>,
    network_settings: Option<RawNetworkSettings>,
    state: Option<RawState>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawConfig {
    image: String,
    hostname: String,
    user: String,
    working_dir: String,
    entrypoint: Option<Vec<String>>,
    cmd: Option<Vec<String>>,
    env: Option<Vec<String>>,
    labels: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawHostConfig {
    restart_policy: Option<RawRestartPolicy>,
    log_config: Option<RawLogConfig>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawRestartPolicy {
    name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawLogConfig {
    #[serde(rename = "Type")]
    log_type: String,
    path: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawMount {
    #[serde(rename = "Type")]
    mount_type: String,
    source: String,
    destination: String,
    mode: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawNetworkSettings {
    networks: Option<HashMap<String, RawNetwork>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawNetwork {
    #[serde(rename = "IPAddress")]
    ip_address: String,
    gateway: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawState {
    exit_code: i32,
    started_at: String,
    finished_at: String,
    health: Option<RawHealth>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawHealth {
    status: String,
    failing_streak: i32,
    log: Option<Vec<RawHealthLog>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct RawHealthLog {
    start: String,
    end: String,
    exit_code: i32,
    output: String,
}

pub fn parse_inspect_details(raw_json: &str) -> ContainerInspectDetails {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() {
        return ContainerInspectDetails::default();
    }

    let item = match serde_json::from_str::<Vec<RawDockerInspect>>(trimmed) {
        Ok(mut list) if !list.is_empty() => list.remove(0),
        _ => match serde_json::from_str::<RawDockerInspect>(trimmed) {
            Ok(single) => single,
            Err(_) => return ContainerInspectDetails::default(),
        },
    };

    let mut details = ContainerInspectDetails {
        created: item.created,
        platform: item.platform,
        driver: item.driver,
        restart_count: item.restart_count,
        log_path: item.log_path,
        ..Default::default()
    };

    if let Some(cfg) = item.config {
        details.image = cfg.image;
        details.hostname = cfg.hostname;
        details.user = cfg.user;
        details.working_dir = cfg.working_dir;
        details.entrypoint = cfg.entrypoint.unwrap_or_default();
        details.command = cfg.cmd.unwrap_or_default();
        details.env = cfg.env.unwrap_or_default();
        details.labels = cfg.labels.unwrap_or_default();
    }

    if let Some(hc) = item.host_config {
        if let Some(rp) = hc.restart_policy {
            details.restart_policy = rp.name;
        }
        if let Some(lc) = hc.log_config {
            details.log_driver = lc.log_type;
            if details.log_path.is_empty() && !lc.path.is_empty() {
                details.log_path = lc.path;
            }
        }
    }

    for m in item.mounts {
        details.mounts.push(MountDetail {
            mount_type: m.mount_type,
            source: m.source,
            destination: m.destination,
            mode: m.mode,
        });
    }

    if let Some(ns) = item.network_settings
        && let Some(nets) = ns.networks
    {
        for (name, net) in nets {
            details.networks.push(NetworkDetail {
                name,
                ip_address: net.ip_address,
                gateway: net.gateway,
            });
        }
        details.networks.sort_by(|a, b| a.name.cmp(&b.name));
    }

    if let Some(state) = item.state {
        details.exit_code = state.exit_code;
        details.started_at = state.started_at;
        details.finished_at = state.finished_at;
        if let Some(h) = state.health {
            let log = h
                .log
                .unwrap_or_default()
                .into_iter()
                .map(|entry| HealthLogEntry {
                    start: entry.start,
                    end: entry.end,
                    exit_code: entry.exit_code,
                    output: entry.output,
                })
                .collect();
            details.health = Some(HealthDetail {
                status: HealthStatus::from_str_loose(&h.status),
                failing_streak: h.failing_streak,
                log,
            });
        }
    }

    details
}
