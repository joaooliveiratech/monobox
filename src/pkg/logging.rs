use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::sync::{Mutex, OnceLock};

use chrono::Local;

const MAX_LOG_SIZE: u64 = 2 * 1024 * 1024;
const LOG_FILE_NAME: &str = "monobox.log";

static LOG_WRITER: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub fn init() {
    let base_dir = dirs::config_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let log_dir = base_dir.join("monobox");

    if fs::create_dir_all(&log_dir).is_err() {
        return;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&log_dir, fs::Permissions::from_mode(0o700));
    }

    let log_path = log_dir.join(LOG_FILE_NAME);
    if let Ok(meta) = fs::metadata(&log_path)
        && meta.len() > MAX_LOG_SIZE
    {
        let old_path = log_dir.join(format!("{LOG_FILE_NAME}.old"));
        let _ = fs::rename(&log_path, old_path);
    }

    let mut opts = OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    if let Ok(file) = opts.open(&log_path) {
        let cell = LOG_WRITER.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = cell.lock() {
            *guard = Some(file);
        }
    }
}

fn write_log(level: &str, msg: &str) {
    let Some(cell) = LOG_WRITER.get() else {
        return;
    };
    if let Ok(mut guard) = cell.lock()
        && let Some(ref mut f) = *guard
    {
        let ts = Local::now().format("%Y-%m-%dT%H:%M:%S%.3f");
        let _ = writeln!(f, "time={ts} level={level} msg={msg:?}");
    }
}

pub fn info(msg: &str) {
    write_log("INFO", msg);
}

pub fn warn(msg: &str) {
    write_log("WARN", msg);
}

pub fn error(msg: &str) {
    write_log("ERROR", msg);
}
