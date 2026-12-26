pub mod inspect;

use std::collections::HashMap;
use std::fmt;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

pub use inspect::parse_inspect_details;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Docker,
    Podman,
}

impl Engine {
    pub fn as_str(&self) -> &'static str {
        match self {
            Engine::Docker => "docker",
            Engine::Podman => "podman",
        }
    }
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContainerStatus {
    Running,
    Exited,
    Paused,
    Created,
    Unknown,
}

impl ContainerStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContainerStatus::Running => "running",
            ContainerStatus::Exited => "exited",
            ContainerStatus::Paused => "paused",
            ContainerStatus::Created => "created",
            ContainerStatus::Unknown => "unknown",
        }
    }
}

impl fmt::Display for ContainerStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    #[default]
    None,
    Healthy,
    Unhealthy,
    Starting,
}

impl HealthStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            HealthStatus::None => "",
            HealthStatus::Healthy => "healthy",
            HealthStatus::Unhealthy => "unhealthy",
            HealthStatus::Starting => "starting",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "healthy" => HealthStatus::Healthy,
            "unhealthy" => HealthStatus::Unhealthy,
            "starting" => HealthStatus::Starting,
            _ => HealthStatus::None,
        }
    }
}

impl fmt::Display for HealthStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContainerStats {
    pub cpu: String,
    pub mem: String,
    pub mem_perc: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MountDetail {
    pub mount_type: String,
    pub source: String,
    pub destination: String,
    pub mode: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkDetail {
    pub name: String,
    pub ip_address: String,
    pub gateway: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthLogEntry {
    pub start: String,
    pub end: String,
    pub exit_code: i32,
    pub output: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthDetail {
    pub status: HealthStatus,
    pub failing_streak: i32,
    pub log: Vec<HealthLogEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerInspectDetails {
    pub image: String,
    pub created: String,
    pub platform: String,
    pub driver: String,
    pub restart_count: i32,
    pub exit_code: i32,
    pub started_at: String,
    pub finished_at: String,
    pub restart_policy: String,
    pub command: Vec<String>,
    pub entrypoint: Vec<String>,
    pub working_dir: String,
    pub user: String,
    pub hostname: String,
    pub log_driver: String,
    pub log_path: String,
    pub labels: HashMap<String, String>,
    pub env: Vec<String>,
    pub mounts: Vec<MountDetail>,
    pub networks: Vec<NetworkDetail>,
    pub health: Option<HealthDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: ContainerStatus,
    pub health: HealthStatus,
    pub running_for: String,
    pub engine: Engine,
    pub cpu: String,
    pub mem: String,
    pub ports: String,
    pub labels: HashMap<String, String>,
    pub compose_project: String,
}

impl Container {
    pub fn is_running(&self) -> bool {
        self.status == ContainerStatus::Running
    }

    pub fn is_redis(&self) -> bool {
        let lower = format!("{} {}", self.name, self.image).to_ascii_lowercase();
        if lower.contains("redis") {
            return true;
        }
        if self.ports.contains("6379") {
            return true;
        }
        for (k, v) in &self.labels {
            let combined = format!("{k}{v}").to_ascii_lowercase();
            if combined.contains("redis") {
                return true;
            }
        }
        false
    }
}

/// Handle returned when spawning a live log stream; dropping or cancelling stops the child process.
pub struct LogStreamHandle {
    pub rx: mpsc::UnboundedReceiver<String>,
    cancel_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

impl LogStreamHandle {
    pub fn new(
        rx: mpsc::UnboundedReceiver<String>,
        cancel_tx: tokio::sync::oneshot::Sender<()>,
    ) -> Self {
        Self {
            rx,
            cancel_tx: Some(cancel_tx),
        }
    }

    pub fn cancel(&mut self) {
        if let Some(tx) = self.cancel_tx.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for LogStreamHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[async_trait]
pub trait ContainerProvider: Send + Sync {
    fn engine_name(&self) -> Engine;
    fn binary_name(&self) -> &str;

    async fn list(&self) -> anyhow::Result<Vec<Container>>;
    async fn stats(&self) -> anyhow::Result<HashMap<String, ContainerStats>>;

    async fn start(&self, id: &str) -> anyhow::Result<()>;
    async fn stop(&self, id: &str) -> anyhow::Result<()>;
    async fn restart(&self, id: &str) -> anyhow::Result<()>;
    async fn pause(&self, id: &str) -> anyhow::Result<()>;
    async fn unpause(&self, id: &str) -> anyhow::Result<()>;
    async fn remove(&self, id: &str, force: bool) -> anyhow::Result<()>;

    async fn clear_logs(&self, id: &str) -> anyhow::Result<()>;
    async fn stream_logs(
        &self,
        id: &str,
        tail: Option<usize>,
        follow: bool,
        timestamps: bool,
    ) -> anyhow::Result<LogStreamHandle>;

    async fn inspect(&self, id: &str) -> anyhow::Result<String>;
    fn exec_shell_args(&self, id: &str) -> (String, Vec<String>);

    async fn system_prune(&self, all: bool) -> anyhow::Result<String>;
    async fn compose_up(&self, project: &str) -> anyhow::Result<()>;
    async fn compose_down(&self, project: &str) -> anyhow::Result<()>;

    async fn redis_keys(&self, id: &str) -> anyhow::Result<Vec<String>>;
    async fn redis_delete_key(&self, id: &str, key: &str) -> anyhow::Result<()>;
    async fn redis_flush_db(&self, id: &str) -> anyhow::Result<()>;
}
