use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const MIN_METRICS_INTERVAL: u64 = 1;
const MAX_METRICS_INTERVAL: u64 = 3600;
const MIN_LOG_LINE_LIMIT: usize = 10;
const MAX_LOG_LINE_LIMIT: usize = 100_000;
const MIN_LOG_TAIL_LIMIT: usize = 10;
const MAX_LOG_TAIL_LIMIT: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub theme: String,
    pub metrics_interval: u64,
    pub log_line_limit: usize,
    pub log_tail_limit: usize,
    pub show_timestamps: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "Tokyo Night".to_string(),
            metrics_interval: 5,
            log_line_limit: 100,
            log_tail_limit: 100,
            show_timestamps: false,
        }
    }
}

impl Config {
    pub fn normalized(mut self) -> Self {
        self.theme = sanitize_single_line(&self.theme);
        if self.theme.is_empty() {
            self.theme = "Tokyo Night".to_string();
        }
        self.metrics_interval = self
            .metrics_interval
            .clamp(MIN_METRICS_INTERVAL, MAX_METRICS_INTERVAL);
        self.log_line_limit = self
            .log_line_limit
            .clamp(MIN_LOG_LINE_LIMIT, MAX_LOG_LINE_LIMIT);
        self.log_tail_limit = self
            .log_tail_limit
            .clamp(MIN_LOG_TAIL_LIMIT, MAX_LOG_TAIL_LIMIT);
        self
    }
}

fn sanitize_single_line(s: &str) -> String {
    s.replace(['\r', '\n'], "").trim().to_string()
}

pub fn get_config_path() -> Result<PathBuf> {
    let home = dirs::home_dir().context("could not resolve home directory")?;
    Ok(home.join(".config").join("monobox").join("config.yaml"))
}

pub fn load() -> Config {
    let Ok(path) = get_config_path() else {
        return Config::default();
    };
    load_from_path(&path).unwrap_or_default()
}

pub fn load_from_path(path: &Path) -> Result<Config> {
    let mut cfg = Config::default();
    let data = match fs::read_to_string(path) {
        Ok(d) => d,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let _ = save_to_path(path, &cfg);
            return Ok(cfg);
        }
        Err(e) => return Err(e.into()),
    };

    for raw_line in data.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim().trim_matches(|c| c == '"' || c == '\'');

        match key {
            "theme" if !val.is_empty() => cfg.theme = val.to_string(),
            "metrics_interval" => {
                if let Ok(n) = val.parse::<u64>()
                    && n > 0
                {
                    cfg.metrics_interval = n;
                }
            }
            "log_line_limit" => {
                if let Ok(n) = val.parse::<usize>()
                    && n > 0
                {
                    cfg.log_line_limit = n;
                }
            }
            "log_tail_limit" => {
                if let Ok(n) = val.parse::<usize>()
                    && n > 0
                {
                    cfg.log_tail_limit = n;
                }
            }
            "show_timestamps" => {
                if let Ok(b) = val.parse::<bool>() {
                    cfg.show_timestamps = b;
                }
            }
            _ => {}
        }
    }

    Ok(cfg.normalized())
}

pub fn save(cfg: &Config) -> Result<()> {
    let path = get_config_path()?;
    save_to_path(&path, cfg)
}

pub fn save_to_path(path: &Path, cfg: &Config) -> Result<()> {
    let cfg = cfg.clone().normalized();
    let content = format!(
        "# Monobox Configuration\n\
         theme: {}\n\
         metrics_interval: {}\n\
         log_line_limit: {}\n\
         log_tail_limit: {}\n\
         show_timestamps: {}\n",
        cfg.theme,
        cfg.metrics_interval,
        cfg.log_line_limit,
        cfg.log_tail_limit,
        cfg.show_timestamps,
    );
    write_file_atomic(path, content.as_bytes())
}

fn write_file_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().context("config path has no parent")?;
    fs::create_dir_all(dir)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }

    let tmp_name = format!(
        ".monobox-{}-{}.tmp",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    );
    let tmp_path = dir.join(tmp_name);

    let write_res = (|| -> Result<()> {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp_path)?;
        file.write_all(data)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e.into());
    }
    Ok(())
}
