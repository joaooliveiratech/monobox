use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use async_trait::async_trait;
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use crate::domain::{
    Container, ContainerProvider, ContainerStats, ContainerStatus, Engine, HealthStatus,
    LogStreamHandle,
};

const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const CMD_TIMEOUT_SHORT: Duration = Duration::from_secs(10);
const CMD_TIMEOUT_DEFAULT: Duration = Duration::from_secs(30);
const CMD_TIMEOUT_LONG: Duration = Duration::from_secs(120);
const MAX_REDIS_KEYS: usize = 10_000;

pub async fn detect_engine() -> Result<(Arc<dyn ContainerProvider>, String)> {
    if let Ok(p) = probe_docker().await {
        return Ok((p, Engine::Docker.as_str().to_string()));
    }
    if let Ok(p) = probe_podman().await {
        return Ok((p, Engine::Podman.as_str().to_string()));
    }
    Err(anyhow!(
        "monobox: no container engine found — install Docker or Podman and make sure the daemon is running"
    ))
}

async fn probe_docker() -> Result<Arc<dyn ContainerProvider>> {
    let out = timeout(
        PROBE_TIMEOUT,
        Command::new("docker")
            .args(["info", "--format", "{{.ServerVersion}}"])
            .output(),
    )
    .await
    .context("docker probe timed out")?
    .context("docker not reachable")?;

    if !out.status.success() {
        bail!(
            "docker daemon not reachable: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(Arc::new(CliProvider::docker()))
}

async fn probe_podman() -> Result<Arc<dyn ContainerProvider>> {
    let out = timeout(
        PROBE_TIMEOUT,
        Command::new("podman")
            .args(["info", "--format", "{{.Version.Version}}"])
            .output(),
    )
    .await
    .context("podman probe timed out")?
    .context("podman not reachable")?;

    if !out.status.success() {
        bail!(
            "podman not reachable: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(Arc::new(CliProvider::podman()))
}

pub fn validate_arg(name: &str, value: &str) -> Result<()> {
    if value.is_empty() {
        bail!("empty {name}");
    }
    if value.starts_with('-') {
        bail!("invalid {name}: must not start with '-'");
    }
    if value.chars().any(|c| c == '\0' || c == '\n' || c == '\r') {
        bail!("invalid {name}: contains control character");
    }
    Ok(())
}

pub fn validate_redis_key(key: &str) -> Result<()> {
    if key.is_empty() {
        bail!("empty redis key");
    }
    if key.contains('\0') {
        bail!("invalid redis key: contains NUL byte");
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct CliProvider {
    binary: String,
    engine: Engine,
}

impl CliProvider {
    pub fn docker() -> Self {
        Self {
            binary: "docker".to_string(),
            engine: Engine::Docker,
        }
    }

    pub fn podman() -> Self {
        Self {
            binary: "podman".to_string(),
            engine: Engine::Podman,
        }
    }

    async fn run_cmd(&self, args: &[&str]) -> Result<()> {
        self.run_cmd_timeout(CMD_TIMEOUT_DEFAULT, args).await
    }

    async fn run_cmd_timeout(&self, dur: Duration, args: &[&str]) -> Result<()> {
        let out = timeout(dur, Command::new(&self.binary).args(args).output())
            .await
            .map_err(|_| {
                anyhow!(
                    "{} {}: timed out after {}s",
                    self.binary,
                    args.join(" "),
                    dur.as_secs()
                )
            })?
            .with_context(|| format!("{} {}", self.binary, args.join(" ")))?;

        if !out.status.success() {
            let mut combined = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if combined.is_empty() {
                combined = String::from_utf8_lossy(&out.stdout).trim().to_string();
            }
            bail!("{} {}: {}", self.binary, args.join(" "), combined);
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawDockerContainer {
    #[serde(rename = "ID", default)]
    id: String,
    #[serde(default)]
    names: String,
    #[serde(default)]
    image: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    ports: String,
    #[serde(default)]
    labels: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawDockerStats {
    #[serde(rename = "ID", default)]
    id: String,
    #[serde(default)]
    container: String,
    #[serde(default)]
    name: String,
    #[serde(rename = "CPUPerc", default)]
    cpu_perc: String,
    #[serde(default)]
    mem_usage: String,
    #[serde(default)]
    mem_perc: String,
}

pub fn parse_docker_json(raw: &str, eng: Engine) -> Vec<Container> {
    let mut containers = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(dc) = serde_json::from_str::<RawDockerContainer>(trimmed) else {
            continue;
        };
        let (labels, compose_project) = parse_labels(dc.labels.as_ref());
        containers.push(Container {
            id: dc.id,
            name: dc.names.trim_start_matches('/').to_string(),
            image: dc.image,
            status: parse_docker_state(&dc.state),
            health: parse_health_status(&dc.status),
            running_for: parse_running_for(&dc.status),
            engine: eng,
            cpu: String::new(),
            mem: String::new(),
            ports: clean_ports(&dc.ports),
            labels,
            compose_project,
        });
    }
    containers
}

pub fn parse_labels(raw: Option<&serde_json::Value>) -> (HashMap<String, String>, String) {
    let mut labels = HashMap::new();
    match raw {
        Some(serde_json::Value::String(s)) => {
            for part in s.split(',') {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                if let Some((k, v)) = part.split_once('=') {
                    labels.insert(k.trim().to_string(), v.trim().to_string());
                } else {
                    labels.insert(part.to_string(), String::new());
                }
            }
        }
        Some(serde_json::Value::Object(map)) => {
            for (k, v) in map {
                if let Some(s) = v.as_str() {
                    labels.insert(k.clone(), s.to_string());
                }
            }
        }
        _ => {}
    }

    let compose_proj = labels
        .get("com.docker.compose.project")
        .filter(|s| !s.is_empty())
        .or_else(|| labels.get("io.podman.compose.project"))
        .cloned()
        .unwrap_or_default();

    (labels, compose_proj)
}

pub fn clean_ports(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut cleaned = Vec::new();
    let mut seen = HashSet::new();
    for p in trimmed.split(',') {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        let p_clean = p.trim_start_matches("0.0.0.0:").trim_start_matches(":::");
        if seen.insert(p_clean.to_string()) {
            cleaned.push(p_clean.to_string());
        }
    }
    cleaned.join(", ")
}

pub fn parse_docker_state(state: &str) -> ContainerStatus {
    match state.to_ascii_lowercase().as_str() {
        "running" => ContainerStatus::Running,
        "exited" => ContainerStatus::Exited,
        "paused" => ContainerStatus::Paused,
        "created" => ContainerStatus::Created,
        _ => ContainerStatus::Unknown,
    }
}

pub fn parse_running_for(status: &str) -> String {
    let status = status.trim();
    let lower = status.to_ascii_lowercase();
    if lower.starts_with("up ") {
        return status[3..].trim().to_string();
    }
    let parts: Vec<&str> = status.split_whitespace().collect();
    if parts.len() >= 3 {
        return parts[parts.len() - 3..].join(" ");
    }
    status.to_string()
}

pub fn parse_health_status(status: &str) -> HealthStatus {
    let lower = status.to_ascii_lowercase();
    if lower.contains("(healthy)") {
        HealthStatus::Healthy
    } else if lower.contains("(unhealthy)") {
        HealthStatus::Unhealthy
    } else if lower.contains("(health: starting)") || lower.contains("(starting)") {
        HealthStatus::Starting
    } else {
        HealthStatus::None
    }
}

pub fn parse_redis_keys_output(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut keys: Vec<String> = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(MAX_REDIS_KEYS)
        .map(ToString::to_string)
        .collect();
    keys.sort();
    keys
}

pub fn is_docker_json_log_path(log_path: &str) -> bool {
    let clean = clean_path(Path::new(log_path));
    let s = clean.to_string_lossy();
    s.starts_with("/var/lib/docker/containers/") && s.ends_with("-json.log")
}

fn clean_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn clear_log_file(log_path: &str) -> Result<()> {
    let path = Path::new(log_path);
    let cleaned = clean_path(path);
    if !cleaned.is_absolute() || cleaned.to_string_lossy() != log_path {
        bail!("invalid engine log path");
    }
    let meta = std::fs::symlink_metadata(&cleaned).context("access log path")?;
    if !meta.file_type().is_file() {
        bail!("engine log path is not a regular file");
    }
    std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&cleaned)
        .context("truncate engine log")?;
    Ok(())
}

async fn clear_docker_desktop_log(log_path: &str) -> Result<()> {
    let args = [
        "run",
        "--rm",
        "--network",
        "none",
        "--read-only",
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "-v",
        "/var/lib/docker:/var/lib/docker",
        "alpine:3.22",
        "truncate",
        "-s",
        "0",
        log_path,
    ];
    let out = timeout(
        CMD_TIMEOUT_DEFAULT,
        Command::new("docker").args(args).output(),
    )
    .await
    .map_err(|_| anyhow!("clear Docker Desktop log: timed out"))?
    .context("clear Docker Desktop log")?;

    if !out.status.success() {
        bail!(
            "clear Docker Desktop log: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

#[async_trait]
impl ContainerProvider for CliProvider {
    fn engine_name(&self) -> Engine {
        self.engine
    }

    fn binary_name(&self) -> &str {
        &self.binary
    }

    async fn list(&self) -> Result<Vec<Container>> {
        let out = timeout(
            CMD_TIMEOUT_SHORT,
            Command::new(&self.binary)
                .args(["ps", "-a", "--no-trunc", "--format", "{{json .}}"])
                .output(),
        )
        .await
        .map_err(|_| anyhow!("{} ps: timed out", self.binary))?
        .with_context(|| format!("{} ps", self.binary))?;

        if !out.status.success() {
            let err_str = String::from_utf8_lossy(&out.stderr).trim().to_string();
            bail!("{} ps: {}", self.binary, err_str);
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(parse_docker_json(&stdout, self.engine))
    }

    async fn stats(&self) -> Result<HashMap<String, ContainerStats>> {
        let out = timeout(
            CMD_TIMEOUT_SHORT,
            Command::new(&self.binary)
                .args(["stats", "--no-stream", "--format", "{{json .}}"])
                .output(),
        )
        .await
        .map_err(|_| anyhow!("{} stats: timed out", self.binary))?
        .with_context(|| format!("{} stats", self.binary))?;

        if !out.status.success() {
            let err_str = String::from_utf8_lossy(&out.stderr).trim().to_string();
            bail!("{} stats: {}", self.binary, err_str);
        }

        let mut res = HashMap::new();
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(s) = serde_json::from_str::<RawDockerStats>(trimmed) {
                let stats = ContainerStats {
                    cpu: s.cpu_perc,
                    mem: s.mem_usage,
                    mem_perc: s.mem_perc,
                };
                if !s.id.is_empty() {
                    res.insert(s.id, stats.clone());
                }
                if !s.container.is_empty() {
                    res.insert(s.container, stats.clone());
                }
                if !s.name.is_empty() {
                    let clean = s.name.trim_start_matches('/').to_string();
                    res.insert(s.name, stats.clone());
                    res.insert(clean, stats);
                }
            }
        }
        Ok(res)
    }

    async fn start(&self, id: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        self.run_cmd(&["start", id]).await
    }

    async fn stop(&self, id: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        self.run_cmd(&["stop", id]).await
    }

    async fn restart(&self, id: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        self.run_cmd(&["restart", id]).await
    }

    async fn pause(&self, id: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        self.run_cmd(&["pause", id]).await
    }

    async fn unpause(&self, id: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        self.run_cmd(&["unpause", id]).await
    }

    async fn remove(&self, id: &str, force: bool) -> Result<()> {
        validate_arg("container ID", id)?;
        if force {
            self.run_cmd(&["rm", "-f", id]).await
        } else {
            self.run_cmd(&["rm", id]).await
        }
    }

    async fn clear_logs(&self, id: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        match self.engine {
            Engine::Docker => {
                let out = timeout(
                    CMD_TIMEOUT_DEFAULT,
                    Command::new("docker")
                        .args(["inspect", "--format", "{{.LogPath}}", id])
                        .output(),
                )
                .await
                .map_err(|_| anyhow!("inspect log path: timed out"))?
                .context("inspect log path")?;

                if !out.status.success() {
                    bail!(
                        "inspect log path: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    );
                }
                let log_path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if log_path.is_empty() {
                    bail!("no log path found for container {id}");
                }
                match clear_log_file(&log_path) {
                    Ok(()) => Ok(()),
                    Err(e) if !is_docker_json_log_path(&log_path) => Err(e),
                    Err(_) => clear_docker_desktop_log(&log_path).await,
                }
            }
            Engine::Podman => {
                let out = timeout(
                    CMD_TIMEOUT_DEFAULT,
                    Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.LogConfig.Path}}", id])
                        .output(),
                )
                .await
                .map_err(|_| anyhow!("inspect log path: timed out"))?
                .context("inspect log path")?;

                let mut log_path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if log_path.is_empty() || log_path == "<no value>" {
                    let out2 = timeout(
                        CMD_TIMEOUT_DEFAULT,
                        Command::new("podman")
                            .args(["inspect", "--format", "{{.LogPath}}", id])
                            .output(),
                    )
                    .await
                    .map_err(|_| anyhow!("inspect log path: timed out"))?
                    .context("inspect log path")?;
                    log_path = String::from_utf8_lossy(&out2.stdout).trim().to_string();
                }
                if log_path.is_empty() || log_path == "<no value>" {
                    bail!("no local log path found for container {id}");
                }
                clear_log_file(&log_path)
            }
        }
    }

    async fn stream_logs(
        &self,
        id: &str,
        tail: Option<usize>,
        follow: bool,
        timestamps: bool,
    ) -> Result<LogStreamHandle> {
        validate_arg("container ID", id)?;
        let mut args: Vec<String> = vec!["logs".to_string()];
        if timestamps {
            args.push("--timestamps".to_string());
        }
        if follow {
            args.push("-f".to_string());
        }
        args.push("--tail".to_string());
        match tail {
            Some(n) => args.push(n.to_string()),
            None => args.push("all".to_string()),
        }
        args.push(id.to_string());

        let mut child = Command::new(&self.binary)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .with_context(|| format!("{} logs {}", self.binary, id))?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let (tx, rx) = mpsc::unbounded_channel();
        let (cancel_tx, mut cancel_rx) = oneshot::channel();

        if let Some(out) = stdout {
            let tx_out = tx.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(out).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    if tx_out.send(line).is_err() {
                        break;
                    }
                }
            });
        }

        if let Some(err) = stderr {
            let tx_err = tx.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(err).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    if tx_err.send(line).is_err() {
                        break;
                    }
                }
            });
        }

        tokio::spawn(async move {
            tokio::select! {
                _ = &mut cancel_rx => {
                    let _ = child.kill().await;
                }
                _ = child.wait() => {}
            }
        });

        Ok(LogStreamHandle::new(rx, cancel_tx))
    }

    async fn inspect(&self, id: &str) -> Result<String> {
        validate_arg("container ID", id)?;
        let out = timeout(
            CMD_TIMEOUT_DEFAULT,
            Command::new(&self.binary).args(["inspect", id]).output(),
        )
        .await
        .map_err(|_| anyhow!("{} inspect {}: timed out", self.binary, id))?
        .with_context(|| format!("{} inspect {}", self.binary, id))?;

        if !out.status.success() {
            let err_str = String::from_utf8_lossy(&out.stderr).trim().to_string();
            bail!("{} inspect {}: {}", self.binary, id, err_str);
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            && let Ok(pretty) = serde_json::to_string_pretty(&val)
        {
            return Ok(pretty);
        }
        Ok(raw.into_owned())
    }

    fn exec_shell_args(&self, id: &str) -> (String, Vec<String>) {
        (
            self.binary.clone(),
            vec![
                "exec".to_string(),
                "-it".to_string(),
                id.to_string(),
                "sh".to_string(),
                "-c".to_string(),
                "[ -x /bin/bash ] && exec /bin/bash || ([ -x /bin/sh ] && exec /bin/sh || exec /bin/ash)".to_string(),
            ],
        )
    }

    async fn system_prune(&self, all: bool) -> Result<String> {
        let mut args = vec!["system", "prune", "-f"];
        if all {
            args.push("--all");
        }
        let out = timeout(
            CMD_TIMEOUT_LONG,
            Command::new(&self.binary).args(&args).output(),
        )
        .await
        .map_err(|_| anyhow!("{} system prune: timed out", self.binary))?
        .with_context(|| format!("{} system prune", self.binary))?;

        if !out.status.success() {
            bail!(
                "{} system prune: {}",
                self.binary,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    async fn compose_up(&self, project: &str) -> Result<()> {
        validate_arg("compose project", project)?;
        self.run_cmd_timeout(CMD_TIMEOUT_LONG, &["compose", "-p", project, "up", "-d"])
            .await
    }

    async fn compose_down(&self, project: &str) -> Result<()> {
        validate_arg("compose project", project)?;
        self.run_cmd_timeout(CMD_TIMEOUT_LONG, &["compose", "-p", project, "down"])
            .await
    }

    async fn redis_keys(&self, id: &str) -> Result<Vec<String>> {
        validate_arg("container ID", id)?;
        let out = timeout(
            CMD_TIMEOUT_DEFAULT,
            Command::new(&self.binary)
                .args(["exec", id, "redis-cli", "--scan"])
                .output(),
        )
        .await
        .map_err(|_| anyhow!("{} redis-cli --scan: timed out", self.binary))?
        .context("redis-cli --scan")?;

        if out.status.success() {
            return Ok(parse_redis_keys_output(&String::from_utf8_lossy(
                &out.stdout,
            )));
        }

        let out_keys = timeout(
            CMD_TIMEOUT_DEFAULT,
            Command::new(&self.binary)
                .args(["exec", id, "redis-cli", "KEYS", "*"])
                .output(),
        )
        .await
        .map_err(|_| anyhow!("{} redis-cli KEYS *: timed out", self.binary))?
        .context("redis-cli KEYS *")?;

        if !out_keys.status.success() {
            bail!(
                "{} redis-cli keys: {}",
                self.binary,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(parse_redis_keys_output(&String::from_utf8_lossy(
            &out_keys.stdout,
        )))
    }

    async fn redis_delete_key(&self, id: &str, key: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        validate_redis_key(key)?;
        self.run_cmd(&["exec", id, "redis-cli", "DEL", key]).await
    }

    async fn redis_flush_db(&self, id: &str) -> Result<()> {
        validate_arg("container ID", id)?;
        self.run_cmd(&["exec", id, "redis-cli", "FLUSHDB"]).await
    }
}
